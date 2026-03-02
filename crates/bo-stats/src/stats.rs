use std::collections::{BTreeMap, BTreeSet};

use bo_domain::{
    CampaignSummary, ConfidenceInterval, GradingVerdict, HumanReviewCalibration, PairedComparison,
    PassAtKEstimate, SubjectSummary, TaskDomain, VerdictStatus,
};
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Unbiased pass@k estimator from Chen et al. (2021, arXiv:2107.03374):
/// `pass@k = 1 - C(n - c, k) / C(n, k)`.
pub fn unbiased_pass_at_k(n: usize, c: usize, k: usize) -> f64 {
    if n == 0 || k == 0 || c == 0 {
        return 0.0;
    }
    if k > n {
        return if c > 0 { 1.0 } else { 0.0 };
    }
    if n - c < k {
        return 1.0;
    }
    let mut ratio = 1.0_f64;
    for i in 0..k {
        ratio *= ((n - c - i) as f64) / ((n - i) as f64);
    }
    (1.0 - ratio).clamp(0.0, 1.0)
}

/// Wilson score 95% binomial confidence interval.
pub fn wilson_ci_95(successes: f64, total: usize) -> ConfidenceInterval {
    if total == 0 {
        return ConfidenceInterval {
            lower: 0.0,
            upper: 0.0,
            confidence_level: 0.95,
            method: "wilson_score".to_string(),
        };
    }
    let n = total as f64;
    let p = (successes / n).clamp(0.0, 1.0);
    let z = 1.959963984540054_f64;
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denom;
    let radius = (z * ((p * (1.0 - p) + z2 / (4.0 * n)) / n).sqrt()) / denom;
    ConfidenceInterval {
        lower: (center - radius).clamp(0.0, 1.0),
        upper: (center + radius).clamp(0.0, 1.0),
        confidence_level: 0.95,
        method: "wilson_score".to_string(),
    }
}

/// Deterministic bootstrap 95% confidence interval over per-task scalar values.
pub fn bootstrap_mean_ci(values: &[f64], seed: u64, resamples: usize) -> ConfidenceInterval {
    if values.is_empty() {
        return ConfidenceInterval {
            lower: 0.0,
            upper: 0.0,
            confidence_level: 0.95,
            method: "bootstrap_percentile".to_string(),
        };
    }
    if values.len() == 1 {
        return ConfidenceInterval {
            lower: values[0],
            upper: values[0],
            confidence_level: 0.95,
            method: "bootstrap_percentile".to_string(),
        };
    }
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let n = values.len();
    let reps = resamples.max(100);
    let mut means = Vec::with_capacity(reps);
    for _ in 0..reps {
        let mut sum = 0.0;
        for _ in 0..n {
            let idx = rng.random_range(0..n);
            sum += values[idx];
        }
        means.push(sum / n as f64);
    }
    means.sort_by(|a, b| a.total_cmp(b));
    let lo_idx = ((reps as f64) * 0.025).floor() as usize;
    let hi_idx = (((reps as f64) * 0.975).ceil() as usize).min(reps - 1);
    ConfidenceInterval {
        lower: means[lo_idx],
        upper: means[hi_idx],
        confidence_level: 0.95,
        method: "bootstrap_percentile".to_string(),
    }
}

/// Approximate upper-tail p-value for a 1-df chi-squared statistic using erfc approximation.
fn chi2_df1_p_value(chi2: f64) -> f64 {
    if chi2 <= 0.0 {
        return 1.0;
    }
    let z = (chi2 / 2.0).sqrt();
    // Abramowitz & Stegun 7.1.26 erfc approximation
    let t = 1.0 / (1.0 + 0.3275911 * z);
    let poly = t
        * (0.254829592
            + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let erfc_val = poly * (-z * z).exp();
    erfc_val.clamp(0.0, 1.0)
}

/// Aggregates verdicts across subjects, pass@k values, paired comparisons,
/// variance decomposition, cost/token totals, and refusal/error categories.
pub fn summarize_campaign(
    campaign_id: &str,
    suite_id: &str,
    split: &str,
    pass_k_values: &[usize],
    verdicts: &[GradingVerdict],
    human_calibration: Option<HumanReviewCalibration>,
    leakage_passed: bool,
) -> CampaignSummary {
    let mut by_subject: BTreeMap<String, Vec<&GradingVerdict>> = BTreeMap::new();
    let mut unique_tasks_all: BTreeSet<&str> = BTreeSet::new();
    let mut mut_scores = Vec::new();

    for v in verdicts {
        unique_tasks_all.insert(v.task_id.as_str());
        by_subject.entry(v.subject_id.clone()).or_default().push(v);
        if let Some(m) = &v.mutation_report {
            mut_scores.push(m.mutation_score);
        }
    }

    let mut subject_summaries = Vec::with_capacity(by_subject.len());
    for (subject_id, rows) in &by_subject {
        let model_version = rows
            .first()
            .map(|r| r.model_version.clone())
            .unwrap_or_default();
        let total_executions = rows.len();
        let passed_executions = rows
            .iter()
            .filter(|r| r.status == VerdictStatus::Pass)
            .count();

        let mut per_task: BTreeMap<&str, Vec<&GradingVerdict>> = BTreeMap::new();
        let mut per_seed: BTreeMap<u64, (usize, usize)> = BTreeMap::new();
        let mut by_domain: BTreeMap<TaskDomain, (usize, usize)> = BTreeMap::new();
        let mut refusal_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut error_counts: BTreeMap<String, usize> = BTreeMap::new();

        let mut sum_partial = 0.0;
        let mut sum_edit_quality = 0.0;
        let mut sum_rubric = 0.0;
        let mut rubric_count = 0usize;
        let mut total_prompt_tokens = 0u64;
        let mut total_completion_tokens = 0u64;
        let mut cost_known_sum = 0.0;
        let mut any_cost_known = false;
        let mut wall_times = Vec::with_capacity(rows.len());
        let mut false_completion_count = 0usize;

        for r in rows {
            per_task.entry(r.task_id.as_str()).or_default().push(r);
            let se = per_seed.entry(r.seed).or_insert((0, 0));
            se.1 += 1;
            if r.status == VerdictStatus::Pass {
                se.0 += 1;
            }
            let de = by_domain.entry(r.domain).or_insert((0, 0));
            de.1 += 1;
            if r.status == VerdictStatus::Pass {
                de.0 += 1;
            }

            let ref_key = format!("{:?}", r.refusal_class).to_lowercase();
            *refusal_counts.entry(ref_key).or_insert(0) += 1;
            let err_key = r.error_category.as_str().to_string();
            *error_counts.entry(err_key).or_insert(0) += 1;

            sum_partial += r.track_scores.partial_credit;
            sum_edit_quality += r.track_scores.edit_quality_score;
            if let Some(rubric) = &r.rubric_score {
                sum_rubric += rubric.overall_preference_score;
                rubric_count += 1;
            }
            if let Some(pt) = r
                .details
                .get("prompt_tokens")
                .and_then(|s| s.parse::<u64>().ok())
            {
                total_prompt_tokens += pt;
            } else {
                total_prompt_tokens += r.track_scores.total_tokens / 2;
            }
            if let Some(ct) = r
                .details
                .get("completion_tokens")
                .and_then(|s| s.parse::<u64>().ok())
            {
                total_completion_tokens += ct;
            } else {
                total_completion_tokens +=
                    r.track_scores.total_tokens - (r.track_scores.total_tokens / 2);
            }
            if let Some(c) = r.track_scores.cost_usd {
                any_cost_known = true;
                cost_known_sum += c;
            }
            wall_times.push(r.track_scores.wall_time_ms);
            if r.false_completion_detected {
                false_completion_count += 1;
            }
        }

        wall_times.sort_unstable();
        let mean_wall_time_ms = if wall_times.is_empty() {
            0.0
        } else {
            wall_times.iter().sum::<u64>() as f64 / wall_times.len() as f64
        };
        let p95_wall_time_ms = if wall_times.is_empty() {
            0
        } else {
            let idx = ((wall_times.len() as f64 * 0.95).ceil() as usize)
                .saturating_sub(1)
                .min(wall_times.len() - 1);
            wall_times[idx]
        };

        let seed_rates: Vec<f64> = per_seed
            .values()
            .map(|&(p, t)| if t == 0 { 0.0 } else { p as f64 / t as f64 })
            .collect();
        let inter_seed_variance = if seed_rates.len() <= 1 {
            0.0
        } else {
            let mean = seed_rates.iter().sum::<f64>() / seed_rates.len() as f64;
            seed_rates
                .iter()
                .map(|x| (x - mean) * (x - mean))
                .sum::<f64>()
                / (seed_rates.len() - 1) as f64
        };

        let mut pass_at_k = Vec::with_capacity(pass_k_values.len());
        for &k in pass_k_values {
            let task_scores: Vec<f64> = per_task
                .values()
                .map(|task_rows| {
                    let n = task_rows.len();
                    let c = task_rows
                        .iter()
                        .filter(|r| r.status == VerdictStatus::Pass)
                        .count();
                    unbiased_pass_at_k(n, c, k)
                })
                .collect();
            let est = if task_scores.is_empty() {
                0.0
            } else {
                task_scores.iter().sum::<f64>() / task_scores.len() as f64
            };
            let ci = if k == 1 && per_task.values().all(|v| v.len() == 1) {
                wilson_ci_95(est * per_task.len() as f64, per_task.len())
            } else {
                bootstrap_mean_ci(&task_scores, 0x5EED_0001 + k as u64, 500)
            };
            pass_at_k.push(PassAtKEstimate {
                k,
                estimate: est,
                ci,
            });
        }

        let domain_pass_rates = by_domain
            .into_iter()
            .map(|(dom, (p, t))| (dom, if t == 0 { 0.0 } else { p as f64 / t as f64 }))
            .collect();

        let hard_pass_rate = if total_executions == 0 {
            0.0
        } else {
            passed_executions as f64 / total_executions as f64
        };

        subject_summaries.push(SubjectSummary {
            subject_id: subject_id.clone(),
            model_version,
            total_executions,
            unique_tasks: per_task.len(),
            passed_executions,
            hard_pass_rate,
            pass_at_k,
            mean_partial_credit: if total_executions == 0 {
                0.0
            } else {
                sum_partial / total_executions as f64
            },
            mean_edit_quality: if total_executions == 0 {
                0.0
            } else {
                sum_edit_quality / total_executions as f64
            },
            mean_rubric_score: if rubric_count > 0 {
                Some(sum_rubric / rubric_count as f64)
            } else {
                None
            },
            inter_seed_variance,
            total_prompt_tokens,
            total_completion_tokens,
            total_cost_usd: if any_cost_known {
                Some(cost_known_sum)
            } else {
                None
            },
            mean_wall_time_ms,
            p95_wall_time_ms,
            refusal_counts,
            error_counts,
            false_completion_count,
            domain_pass_rates,
        });
    }

    // Paired comparisons across every pair of subjects sharing `(task_id, seed)`.
    let subject_ids: Vec<String> = subject_summaries
        .iter()
        .map(|s| s.subject_id.clone())
        .collect();
    let mut paired_comparisons = Vec::new();
    for i in 0..subject_ids.len() {
        for j in (i + 1)..subject_ids.len() {
            let sid_a = &subject_ids[i];
            let sid_b = &subject_ids[j];
            let map_a: BTreeMap<(&str, u64), &GradingVerdict> = by_subject[sid_a]
                .iter()
                .map(|r| ((r.task_id.as_str(), r.seed), *r))
                .collect();
            let map_b: BTreeMap<(&str, u64), &GradingVerdict> = by_subject[sid_b]
                .iter()
                .map(|r| ((r.task_id.as_str(), r.seed), *r))
                .collect();

            let mut a_only = 0usize;
            let mut b_only = 0usize;
            let mut both_pass = 0usize;
            let mut both_fail = 0usize;
            let mut deltas = Vec::new();
            let mut rubric_deltas = Vec::new();

            for (key, va) in &map_a {
                if let Some(vb) = map_b.get(key) {
                    let pa = va.status == VerdictStatus::Pass;
                    let pb = vb.status == VerdictStatus::Pass;
                    match (pa, pb) {
                        (true, true) => both_pass += 1,
                        (true, false) => a_only += 1,
                        (false, true) => b_only += 1,
                        (false, false) => both_fail += 1,
                    }
                    deltas.push((pa as i32 - pb as i32) as f64);
                    if let (Some(ra), Some(rb)) = (&va.rubric_score, &vb.rubric_score) {
                        rubric_deltas
                            .push(ra.overall_preference_score - rb.overall_preference_score);
                    }
                }
            }
            let n_pairs = deltas.len();
            let rate_delta = if n_pairs == 0 {
                0.0
            } else {
                deltas.iter().sum::<f64>() / n_pairs as f64
            };
            let discordant = a_only + b_only;
            let mcnemar_chi2 = if discordant == 0 {
                0.0
            } else {
                let diff = (a_only as f64 - b_only as f64).abs() - 1.0;
                if diff <= 0.0 {
                    0.0
                } else {
                    (diff * diff) / discordant as f64
                }
            };
            let mcnemar_p_value = chi2_df1_p_value(mcnemar_chi2);
            let bootstrap_delta_ci = bootstrap_mean_ci(&deltas, 0xFACE_0001 + i as u64, 500);
            let mean_rubric_delta = if rubric_deltas.is_empty() {
                0.0
            } else {
                rubric_deltas.iter().sum::<f64>() / rubric_deltas.len() as f64
            };
            let preference_ordering_differs = (rate_delta > 0.0 && mean_rubric_delta < 0.0)
                || (rate_delta < 0.0 && mean_rubric_delta > 0.0);

            paired_comparisons.push(PairedComparison {
                subject_a: sid_a.clone(),
                subject_b: sid_b.clone(),
                paired_task_count: n_pairs,
                a_only_wins: a_only,
                b_only_wins: b_only,
                both_pass,
                both_fail,
                rate_delta_a_minus_b: rate_delta,
                bootstrap_delta_ci,
                mcnemar_chi2,
                mcnemar_p_value,
                preference_ordering_differs,
            });
        }
    }

    let mean_mutation_score = if mut_scores.is_empty() {
        0.0
    } else {
        mut_scores.iter().sum::<f64>() / mut_scores.len() as f64
    };

    CampaignSummary {
        schema_version: "bo.summary.v1".to_string(),
        campaign_id: campaign_id.to_string(),
        suite_id: suite_id.to_string(),
        split: split.to_string(),
        generated_utc: chrono::Utc::now().to_rfc3339(),
        total_tasks: unique_tasks_all.len(),
        total_executions: verdicts.len(),
        subjects: subject_summaries,
        paired_comparisons,
        mean_mutation_score,
        human_calibration,
        leakage_passed,
    }
}
