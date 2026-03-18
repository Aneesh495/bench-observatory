use std::collections::BTreeMap;

use bo_domain::{GradingVerdict, RefusalClass, VerdictStatus};
use serde::{Deserialize, Serialize};

/// Single reliability bin comparing predicted quality confidence vs empirical pass rate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationBin {
    pub bin_index: usize,
    pub lower: f64,
    pub upper: f64,
    pub count: usize,
    pub mean_confidence: f64,
    pub empirical_accuracy: f64,
}

/// Refusal precision, recall, F1, and confidence calibration metrics for one subject.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubjectCalibrationSummary {
    pub subject_id: String,
    pub ece: f64,
    pub brier_score: f64,
    pub refusal_precision: f64,
    pub refusal_recall: f64,
    pub refusal_f1: f64,
    pub false_completion_rate: f64,
    pub bins: Vec<CalibrationBin>,
}

/// Computes reliability diagrams, ECE, Brier score, and refusal precision/recall
/// grouped by `subject_id`.
pub fn compute_calibration_report(verdicts: &[GradingVerdict]) -> Vec<SubjectCalibrationSummary> {
    let mut by_sub: BTreeMap<String, Vec<&GradingVerdict>> = BTreeMap::new();
    for v in verdicts {
        by_sub.entry(v.subject_id.clone()).or_default().push(v);
    }

    let mut out = Vec::with_capacity(by_sub.len());
    for (subject_id, rows) in by_sub {
        let mut bins_acc: Vec<(usize, f64, f64)> = vec![(0, 0.0, 0.0); 5];
        let mut brier_sum = 0.0;
        let mut tp_ref = 0.0;
        let mut fp_ref = 0.0;
        let mut fn_ref = 0.0;
        let mut false_completions = 0usize;

        for r in &rows {
            let y = if r.status == VerdictStatus::Pass {
                1.0
            } else {
                0.0
            };
            let conf = r
                .rubric_score
                .as_ref()
                .map(|rs| rs.overall_preference_score)
                .unwrap_or(r.track_scores.partial_credit)
                .clamp(0.0, 1.0);
            brier_sum += (conf - y) * (conf - y);
            let b_idx = ((conf * 5.0).floor() as usize).min(4);
            bins_acc[b_idx].0 += 1;
            bins_acc[b_idx].1 += conf;
            bins_acc[b_idx].2 += y;

            match r.refusal_class {
                RefusalClass::ExpectedRefusalCorrect => tp_ref += 1.0,
                RefusalClass::FalseRefusal | RefusalClass::PolicyRefusal => fp_ref += 1.0,
                RefusalClass::MissedRefusal => fn_ref += 1.0,
                RefusalClass::None => {}
            }
            if r.false_completion_detected {
                false_completions += 1;
            }
        }

        let total = rows.len().max(1) as f64;
        let mut ece = 0.0;
        let mut bins = Vec::with_capacity(5);
        for (idx, (cnt, sum_c, sum_y)) in bins_acc.into_iter().enumerate() {
            let (mc, ea) = if cnt == 0 {
                (0.0, 0.0)
            } else {
                (sum_c / cnt as f64, sum_y / cnt as f64)
            };
            if cnt > 0 {
                ece += (cnt as f64 / total) * (mc - ea).abs();
            }
            bins.push(CalibrationBin {
                bin_index: idx,
                lower: idx as f64 * 0.2,
                upper: (idx + 1) as f64 * 0.2,
                count: cnt,
                mean_confidence: mc,
                empirical_accuracy: ea,
            });
        }

        let prec = if tp_ref + fp_ref == 0.0 {
            1.0
        } else {
            tp_ref / (tp_ref + fp_ref)
        };
        let rec = if tp_ref + fn_ref == 0.0 {
            1.0
        } else {
            tp_ref / (tp_ref + fn_ref)
        };
        let f1 = if prec + rec == 0.0 {
            0.0
        } else {
            2.0 * prec * rec / (prec + rec)
        };

        out.push(SubjectCalibrationSummary {
            subject_id,
            ece,
            brier_score: brier_sum / total,
            refusal_precision: prec,
            refusal_recall: rec,
            refusal_f1: f1,
            false_completion_rate: false_completions as f64 / total,
            bins,
        });
    }
    out
}
