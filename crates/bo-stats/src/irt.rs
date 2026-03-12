use std::collections::{BTreeMap, BTreeSet};

use bo_domain::{GradingVerdict, VerdictStatus};
use serde::{Deserialize, Serialize};

/// Per-subject latent ability estimate from Item Response Theory fitting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubjectAbilityEstimate {
    pub subject_id: String,
    pub theta: f64,
    pub raw_accuracy: f64,
    pub items_answered: usize,
}

/// Per-task difficulty and discrimination estimate from IRT fitting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskItemParameters {
    pub task_id: String,
    pub difficulty_b: f64,
    pub discrimination_a: f64,
    pub mean_pass_rate: f64,
    pub point_biserial: f64,
    pub degenerate_item: bool,
}

/// Combined IRT diagnostic report across a benchmark campaign.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrtDiagnosticReport {
    pub subjects: Vec<SubjectAbilityEstimate>,
    pub items: Vec<TaskItemParameters>,
    pub log_likelihood: f64,
    pub iterations_run: usize,
    pub non_discriminating_items: usize,
}

fn sigmoid(x: f64) -> f64 {
    if x >= 0.0 {
        let z = (-x).exp();
        1.0 / (1.0 + z)
    } else {
        let z = x.exp();
        z / (1.0 + z)
    }
}

/// Fits a regularized 1PL/2PL joint maximum-likelihood IRT model over `(subject, task)`
/// pass outcomes using deterministic gradient ascent.
pub fn fit_irt_diagnostics(verdicts: &[GradingVerdict]) -> IrtDiagnosticReport {
    let mut subject_ids: BTreeSet<String> = BTreeSet::new();
    let mut task_ids: BTreeSet<String> = BTreeSet::new();
    let mut cell_outcomes: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();

    for v in verdicts {
        subject_ids.insert(v.subject_id.clone());
        task_ids.insert(v.task_id.clone());
        let y = if v.status == VerdictStatus::Pass {
            1.0
        } else {
            0.0
        };
        cell_outcomes
            .entry((v.subject_id.clone(), v.task_id.clone()))
            .or_default()
            .push(y);
    }

    let subjects_vec: Vec<String> = subject_ids.into_iter().collect();
    let tasks_vec: Vec<String> = task_ids.into_iter().collect();
    if subjects_vec.is_empty() || tasks_vec.is_empty() {
        return IrtDiagnosticReport {
            subjects: vec![],
            items: vec![],
            log_likelihood: 0.0,
            iterations_run: 0,
            non_discriminating_items: 0,
        };
    }

    let s_idx: BTreeMap<&str, usize> = subjects_vec
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let t_idx: BTreeMap<&str, usize> = tasks_vec
        .iter()
        .enumerate()
        .map(|(i, t)| (t.as_str(), i))
        .collect();

    let mut obs: Vec<(usize, usize, f64)> = Vec::with_capacity(cell_outcomes.len());
    for ((sid, tid), ys) in &cell_outcomes {
        let mean_y = ys.iter().sum::<f64>() / ys.len() as f64;
        obs.push((s_idx[sid.as_str()], t_idx[tid.as_str()], mean_y));
    }

    let mut theta = vec![0.0_f64; subjects_vec.len()];
    let mut diff_b = vec![0.0_f64; tasks_vec.len()];
    let mut disc_a = vec![1.0_f64; tasks_vec.len()];

    let lr_theta = 0.05;
    let lr_b = 0.05;
    let lr_a = 0.02;
    let l2_reg = 0.02;
    let iters = 140usize;

    for _ in 0..iters {
        let mut g_theta = vec![0.0_f64; subjects_vec.len()];
        let mut g_b = vec![0.0_f64; tasks_vec.len()];
        let mut g_a = vec![0.0_f64; tasks_vec.len()];

        for &(si, ti, y) in &obs {
            let a = disc_a[ti];
            let p = sigmoid(a * (theta[si] - diff_b[ti]));
            let err = y - p;
            g_theta[si] += a * err;
            g_b[ti] -= a * err;
            g_a[ti] += (theta[si] - diff_b[ti]) * err;
        }

        for (si, th) in theta.iter_mut().enumerate() {
            *th = (*th + lr_theta * (g_theta[si] - l2_reg * *th)).clamp(-4.0, 4.0);
        }
        // Center theta to keep latent scale identifiable.
        let mean_th = theta.iter().sum::<f64>() / theta.len() as f64;
        for th in &mut theta {
            *th -= mean_th;
        }
        for (ti, b) in diff_b.iter_mut().enumerate() {
            *b = (*b + lr_b * (g_b[ti] - l2_reg * *b)).clamp(-4.0, 4.0);
        }
        for (ti, a) in disc_a.iter_mut().enumerate() {
            *a = (*a + lr_a * (g_a[ti] - l2_reg * (*a - 1.0))).clamp(0.1, 3.0);
        }
    }

    let mut ll = 0.0_f64;
    for &(si, ti, y) in &obs {
        let p = sigmoid(disc_a[ti] * (theta[si] - diff_b[ti])).clamp(1e-7, 1.0 - 1e-7);
        ll += y * p.ln() + (1.0 - y) * (1.0 - p).ln();
    }

    let mut subject_stats = Vec::with_capacity(subjects_vec.len());
    for (si, sid) in subjects_vec.iter().enumerate() {
        let rows: Vec<f64> = obs
            .iter()
            .filter(|(s, _, _)| *s == si)
            .map(|(_, _, y)| *y)
            .collect();
        let acc = if rows.is_empty() {
            0.0
        } else {
            rows.iter().sum::<f64>() / rows.len() as f64
        };
        subject_stats.push(SubjectAbilityEstimate {
            subject_id: sid.clone(),
            theta: theta[si],
            raw_accuracy: acc,
            items_answered: rows.len(),
        });
    }
    subject_stats.sort_by(|a, b| b.theta.total_cmp(&a.theta));

    let mut item_stats = Vec::with_capacity(tasks_vec.len());
    let mut non_discriminating_items = 0usize;
    for (ti, tid) in tasks_vec.iter().enumerate() {
        let task_obs: Vec<(f64, f64)> = obs
            .iter()
            .filter(|(_, t, _)| *t == ti)
            .map(|(s, _, y)| (theta[*s], *y))
            .collect();
        let mean_p = if task_obs.is_empty() {
            0.0
        } else {
            task_obs.iter().map(|(_, y)| *y).sum::<f64>() / task_obs.len() as f64
        };
        let pb = pearson_corr(
            &task_obs.iter().map(|(x, _)| *x).collect::<Vec<_>>(),
            &task_obs.iter().map(|(_, y)| *y).collect::<Vec<_>>(),
        );
        let degenerate = mean_p == 0.0 || mean_p == 1.0 || pb < 0.0;
        if degenerate {
            non_discriminating_items += 1;
        }
        item_stats.push(TaskItemParameters {
            task_id: tid.clone(),
            difficulty_b: diff_b[ti],
            discrimination_a: disc_a[ti],
            mean_pass_rate: mean_p,
            point_biserial: pb,
            degenerate_item: degenerate,
        });
    }

    IrtDiagnosticReport {
        subjects: subject_stats,
        items: item_stats,
        log_likelihood: ll,
        iterations_run: iters,
        non_discriminating_items,
    }
}

fn pearson_corr(xs: &[f64], ys: &[f64]) -> f64 {
    if xs.len() != ys.len() || xs.len() < 2 {
        return 0.0;
    }
    let n = xs.len() as f64;
    let mx = xs.iter().sum::<f64>() / n;
    let my = ys.iter().sum::<f64>() / n;
    let mut num = 0.0;
    let mut dx2 = 0.0;
    let mut dy2 = 0.0;
    for (x, y) in xs.iter().zip(ys.iter()) {
        let dx = x - mx;
        let dy = y - my;
        num += dx * dy;
        dx2 += dx * dx;
        dy2 += dy * dy;
    }
    let den = (dx2 * dy2).sqrt();
    if den < 1e-12 { 0.0 } else { num / den }
}
