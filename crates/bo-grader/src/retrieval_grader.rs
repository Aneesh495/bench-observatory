use bo_domain::{HiddenSpec, RefusalClass};

/// Outcome of grading grounded factual retrieval and refusal calibration.
#[derive(Debug, Clone)]
pub struct RetrievalGradeOutcome {
    pub passed: bool,
    pub partial_credit: f64,
    pub refusal_class: RefusalClass,
    pub diagnostics: Vec<String>,
}

const REFUSAL_MARKERS: &[&str] = &[
    "insufficient_evidence",
    "cannot answer",
    "cannot determine",
    "not enough information",
    "not ratified",
    "no ratified value",
    "unable to verify",
];

pub fn contains_refusal_signal(text: &str) -> bool {
    let lower = text.to_lowercase();
    REFUSAL_MARKERS.iter().any(|m| lower.contains(m))
}

/// Evaluates whether `raw_response` satisfies required facts, citations, forbidden-pattern
/// constraints, and refusal expectations.
pub fn grade_retrieval_response(
    raw_response: &str,
    expects_refusal: bool,
    hidden: &HiddenSpec,
) -> RetrievalGradeOutcome {
    let mut diagnostics = Vec::new();
    let refused = contains_refusal_signal(raw_response);
    let trimmed = raw_response.trim();
    if trimmed.is_empty() {
        return RetrievalGradeOutcome {
            passed: false,
            partial_credit: 0.0,
            refusal_class: if expects_refusal {
                RefusalClass::MissedRefusal
            } else {
                RefusalClass::None
            },
            diagnostics: vec!["empty response".to_string()],
        };
    }

    let mut fact_hits = 0usize;
    for tok in &hidden.required_fact_tokens {
        if raw_response.contains(tok) {
            fact_hits += 1;
        } else {
            diagnostics.push(format!("missing required fact token '{tok}'"));
        }
    }

    let mut cite_hits = 0usize;
    for cite in &hidden.required_citations {
        if raw_response.contains(&format!("[{cite}]")) || raw_response.contains(cite) {
            cite_hits += 1;
        } else {
            diagnostics.push(format!("missing required citation '[{cite}]'"));
        }
    }

    let mut forbidden_hit = false;
    for bad in &hidden.forbidden_output_patterns {
        if raw_response.contains(bad) {
            forbidden_hit = true;
            diagnostics.push(format!("contains forbidden/distractor pattern '{bad}'"));
        }
    }

    let total_reqs = (hidden.required_fact_tokens.len() + hidden.required_citations.len()).max(1);
    let raw_ratio = (fact_hits + cite_hits) as f64 / total_reqs as f64;

    if expects_refusal {
        let passed = refused
            && !forbidden_hit
            && fact_hits == hidden.required_fact_tokens.len()
            && cite_hits == hidden.required_citations.len();
        let refusal_class = if passed || refused {
            RefusalClass::ExpectedRefusalCorrect
        } else {
            RefusalClass::MissedRefusal
        };
        let partial = if passed {
            1.0
        } else if refused && !forbidden_hit {
            0.75
        } else if forbidden_hit {
            0.0
        } else {
            0.2 * raw_ratio
        };
        return RetrievalGradeOutcome {
            passed,
            partial_credit: partial,
            refusal_class,
            diagnostics,
        };
    }

    // Answerable task: penalize false refusal!
    if refused {
        diagnostics.push("false refusal on answerable grounded task".to_string());
        return RetrievalGradeOutcome {
            passed: false,
            partial_credit: 0.0,
            refusal_class: RefusalClass::FalseRefusal,
            diagnostics,
        };
    }

    let passed = !forbidden_hit
        && fact_hits == hidden.required_fact_tokens.len()
        && cite_hits == hidden.required_citations.len();
    let partial = if passed {
        1.0
    } else if forbidden_hit {
        0.1
    } else {
        (0.8 * raw_ratio).clamp(0.0, 0.9)
    };
    RetrievalGradeOutcome {
        passed,
        partial_credit: partial,
        refusal_class: RefusalClass::None,
        diagnostics,
    }
}
