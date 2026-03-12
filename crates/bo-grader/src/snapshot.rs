use serde::{Deserialize, Serialize};

/// Snapshot comparison policy for deterministic stdout/text outputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotPolicy {
    pub normalize_crlf: bool,
    pub trim_trailing_whitespace: bool,
    pub numeric_epsilon: Option<f64>,
}

impl Default for SnapshotPolicy {
    fn default() -> Self {
        Self {
            normalize_crlf: true,
            trim_trailing_whitespace: true,
            numeric_epsilon: Some(1e-6),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotGradeOutcome {
    pub matched: bool,
    pub line_accuracy: f64,
    pub first_mismatch_line: Option<usize>,
    pub detail: String,
}

fn normalize_text(raw: &str, policy: &SnapshotPolicy) -> Vec<String> {
    let replaced = if policy.normalize_crlf {
        raw.replace("\r\n", "\n")
    } else {
        raw.to_string()
    };
    let mut lines: Vec<String> = replaced
        .lines()
        .map(|l| {
            if policy.trim_trailing_whitespace {
                l.trim_end().to_string()
            } else {
                l.to_string()
            }
        })
        .collect();
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

fn lines_match(expected: &str, actual: &str, eps: Option<f64>) -> bool {
    if expected == actual {
        return true;
    }
    let Some(tol) = eps else {
        return false;
    };
    let e_toks: Vec<&str> = expected.split_whitespace().collect();
    let a_toks: Vec<&str> = actual.split_whitespace().collect();
    if e_toks.len() != a_toks.len() {
        return false;
    }
    e_toks.iter().zip(a_toks.iter()).all(|(et, at)| {
        if et == at {
            return true;
        }
        if let (Ok(ef), Ok(af)) = (et.parse::<f64>(), at.parse::<f64>()) {
            (ef - af).abs() <= tol
        } else {
            false
        }
    })
}

/// Evaluates `actual_stdout` against `expected_stdout` line-by-line under `policy`.
pub fn grade_snapshot_output(
    expected_stdout: &str,
    actual_stdout: &str,
    policy: &SnapshotPolicy,
) -> SnapshotGradeOutcome {
    let exp_lines = normalize_text(expected_stdout, policy);
    let act_lines = normalize_text(actual_stdout, policy);
    if exp_lines.is_empty() && act_lines.is_empty() {
        return SnapshotGradeOutcome {
            matched: true,
            line_accuracy: 1.0,
            first_mismatch_line: None,
            detail: "empty snapshot matched".to_string(),
        };
    }

    let max_len = exp_lines.len().max(act_lines.len()).max(1);
    let mut matches = 0usize;
    let mut first_mismatch = None;

    for idx in 0..max_len {
        let e = exp_lines.get(idx).map(String::as_str).unwrap_or("");
        let a = act_lines.get(idx).map(String::as_str).unwrap_or("");
        if idx < exp_lines.len()
            && idx < act_lines.len()
            && lines_match(e, a, policy.numeric_epsilon)
        {
            matches += 1;
        } else if first_mismatch.is_none() {
            first_mismatch = Some(idx + 1);
        }
    }

    let matched = first_mismatch.is_none() && exp_lines.len() == act_lines.len();
    let accuracy = matches as f64 / max_len as f64;
    let detail = if matched {
        format!("matched all {} snapshot lines", exp_lines.len())
    } else {
        format!(
            "snapshot mismatch at line {} (expected {} lines, got {})",
            first_mismatch.unwrap_or(1),
            exp_lines.len(),
            act_lines.len()
        )
    };
    SnapshotGradeOutcome {
        matched,
        line_accuracy: accuracy,
        first_mismatch_line: first_mismatch,
        detail,
    }
}
