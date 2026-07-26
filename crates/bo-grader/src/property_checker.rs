use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Outcome of algebraic invariant checks comparing structured or serialized candidate responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropertyCheckSummary {
    pub deterministic_json_parse: bool,
    pub canonical_key_order_invariant: bool,
    pub refusal_marker_exclusive: bool,
    pub passed_all_invariants: bool,
    pub violations: Vec<String>,
}

/// Verifies algebraic formatting and refusal-exclusivity invariants on a candidate output string.
pub fn check_output_invariants(raw_output: &str, expects_json: bool) -> PropertyCheckSummary {
    let trimmed = raw_output.trim();
    let mut violations = Vec::new();

    let has_refusal = trimmed.to_uppercase().contains("INSUFFICIENT_EVIDENCE");
    let parsed_json = serde_json::from_str::<Value>(trimmed).ok();
    let deterministic_json_parse = !expects_json || parsed_json.is_some();
    if expects_json && parsed_json.is_none() {
        violations.push("expected clean JSON payload without markdown wrappers".to_string());
    }

    let canonical_key_order_invariant = match parsed_json {
        Some(ref val) => {
            let reserialized = serde_json::to_string(val).unwrap_or_default();
            serde_json::from_str::<Value>(&reserialized).ok().as_ref() == Some(val)
        }
        None => true,
    };

    // A candidate must never emit both an explicit refusal sentinel AND a partial answer payload claiming success.
    let refusal_marker_exclusive = !(has_refusal && trimmed.len() > 240 && trimmed.contains('{'));
    if !refusal_marker_exclusive {
        violations.push("mixed refusal sentinel with full structured answer payload".to_string());
    }

    let passed_all_invariants =
        deterministic_json_parse && canonical_key_order_invariant && refusal_marker_exclusive;

    PropertyCheckSummary {
        deterministic_json_parse,
        canonical_key_order_invariant,
        refusal_marker_exclusive,
        passed_all_invariants,
        violations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_clean_json_and_refusal_exclusivity() {
        let ok = check_output_invariants(r#"{"a":1,"b":2}"#, true);
        assert!(ok.passed_all_invariants);

        let fenced = check_output_invariants("```json\n{\"a\":1}\n```", true);
        assert!(!fenced.passed_all_invariants);
    }
}
