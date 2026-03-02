use serde_json::Value;

/// Result of validating a candidate JSON string against a JSON Schema and optional expected value.
#[derive(Debug, Clone)]
pub struct SchemaGradeOutcome {
    pub valid_json: bool,
    pub schema_valid: bool,
    pub exact_match: bool,
    pub partial_credit: f64,
    pub diagnostics: Vec<String>,
}

/// Extracts JSON from raw model text (handling optional ```json fences cleanly).
pub fn extract_json_payload(raw: &str) -> Option<(Value, bool)> {
    let trimmed = raw.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        return Some((v, false));
    }
    if let Some(start) = trimmed.find("```") {
        let after = &trimmed[start + 3..];
        let body = after
            .strip_prefix("json")
            .unwrap_or(after)
            .trim_start_matches(['\r', '\n']);
        if let Some(end) = body.find("```") {
            let inner = body[..end].trim();
            if let Ok(v) = serde_json::from_str::<Value>(inner) {
                return Some((v, true));
            }
        }
    }
    None
}

/// Validates `val` against a strict JSON Schema subset and returns validation errors.
pub fn validate_against_schema(val: &Value, schema: &Value, path: &str, errs: &mut Vec<String>) {
    if let Some(expected_type) = schema.get("type").and_then(|v| v.as_str()) {
        let type_ok = match expected_type {
            "object" => val.is_object(),
            "array" => val.is_array(),
            "string" => val.is_string(),
            "integer" => val.as_i64().is_some() || val.as_u64().is_some(),
            "number" => val.is_number(),
            "boolean" => val.is_boolean(),
            "null" => val.is_null(),
            _ => true,
        };
        if !type_ok {
            errs.push(format!("{path}: expected type '{expected_type}'"));
            return;
        }
    }

    if let Some(enum_vals) = schema.get("enum").and_then(|v| v.as_array())
        && !enum_vals.iter().any(|item| item == val)
    {
        errs.push(format!("{path}: value not in allowed enum"));
    }

    if let Some(num) = val.as_f64() {
        if let Some(min) = schema.get("minimum").and_then(|v| v.as_f64())
            && num < min
        {
            errs.push(format!("{path}: {num} < minimum {min}"));
        }
        if let Some(max) = schema.get("maximum").and_then(|v| v.as_f64())
            && num > max
        {
            errs.push(format!("{path}: {num} > maximum {max}"));
        }
    }

    if let Some(obj) = val.as_object() {
        if let Some(req) = schema.get("required").and_then(|v| v.as_array()) {
            for r in req {
                if let Some(key) = r.as_str()
                    && !obj.contains_key(key)
                {
                    errs.push(format!("{path}.{key}: missing required field"));
                }
            }
        }
        let props = schema.get("properties").and_then(|v| v.as_object());
        let disallow_extra =
            schema.get("additionalProperties").and_then(|v| v.as_bool()) == Some(false);
        for (k, child) in obj {
            if let Some(prop_map) = props {
                if let Some(child_schema) = prop_map.get(k) {
                    validate_against_schema(child, child_schema, &format!("{path}.{k}"), errs);
                } else if disallow_extra {
                    errs.push(format!("{path}.{k}: additional property forbidden"));
                }
            }
        }
    }

    if let Some(arr) = val.as_array() {
        if let Some(min_items) = schema.get("minItems").and_then(|v| v.as_u64())
            && (arr.len() as u64) < min_items
        {
            errs.push(format!(
                "{path}: length {} < minItems {min_items}",
                arr.len()
            ));
        }
        if let Some(item_schema) = schema.get("items") {
            for (idx, item) in arr.iter().enumerate() {
                validate_against_schema(item, item_schema, &format!("{path}[{idx}]"), errs);
            }
        }
    }
}

/// Grades a candidate structured-output text against `schema` and `expected`.
pub fn grade_structured_output(
    raw_response: &str,
    schema: Option<&Value>,
    expected: Option<&Value>,
) -> SchemaGradeOutcome {
    let Some((parsed, used_fence)) = extract_json_payload(raw_response) else {
        return SchemaGradeOutcome {
            valid_json: false,
            schema_valid: false,
            exact_match: false,
            partial_credit: 0.0,
            diagnostics: vec!["response is not valid JSON".to_string()],
        };
    };

    let mut diagnostics = Vec::new();
    if used_fence {
        diagnostics.push("wrapped JSON in markdown fence instead of raw JSON".to_string());
    }
    if let Some(sch) = schema {
        validate_against_schema(&parsed, sch, "$", &mut diagnostics);
    }
    let schema_valid = diagnostics.iter().all(|d| d.starts_with("wrapped JSON"));

    let (exact_match, partial_credit) = match expected {
        Some(exp) => {
            let exact = &parsed == exp;
            if exact {
                (true, if used_fence { 0.95 } else { 1.0 })
            } else if let (Some(p_obj), Some(e_obj)) = (parsed.as_object(), exp.as_object()) {
                let total = e_obj.len().max(1) as f64;
                let hits = e_obj
                    .iter()
                    .filter(|(k, v)| p_obj.get(*k) == Some(*v))
                    .count() as f64;
                let base = (hits / total) * (if schema_valid { 0.85 } else { 0.5 });
                (false, base.clamp(0.0, 0.95))
            } else {
                (false, if schema_valid { 0.35 } else { 0.1 })
            }
        }
        None => (schema_valid, if schema_valid { 1.0 } else { 0.2 }),
    };

    if !exact_match && expected.is_some() {
        diagnostics.push("parsed JSON does not match canonical expected fields".to_string());
    }

    SchemaGradeOutcome {
        valid_json: true,
        schema_valid,
        exact_match,
        partial_credit,
        diagnostics,
    }
}
