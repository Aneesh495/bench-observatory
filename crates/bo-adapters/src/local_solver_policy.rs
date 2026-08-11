use bo_domain::{BackendKind, FinishReason, ModelSubjectConfig, PublicTaskView};
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use regex::Regex;
use serde_json::json;

use crate::local_solver::LocalSolveResult;

fn cap(haystack: &str, pat: &str) -> Option<String> {
    Regex::new(pat)
        .ok()?
        .captures(haystack)?
        .get(1)
        .map(|m| m.as_str().to_string())
}

/// Solves IAM policy structured normalization tasks.
pub fn try_solve_iam_structured(
    subject: &ModelSubjectConfig,
    task: &PublicTaskView,
    rng: &mut ChaCha8Rng,
    prompt_tokens: u64,
) -> Option<LocalSolveResult> {
    let prompt = &task.displayed_input.prompt;
    if !prompt.contains("IAM-RULE ") {
        return None;
    }
    let stmt = cap(prompt, r"id=([^\s]+)").unwrap_or_default();
    let eff = cap(prompt, r"effect=([^\s]+)").unwrap_or_default();
    let prin = cap(prompt, r"principal=([^\s]+)").unwrap_or_default();
    let act = cap(prompt, r"action=([^\s]+)").unwrap_or_default();
    let res = cap(prompt, r"resource=([^\s]+)").unwrap_or_default();
    let mfa = cap(prompt, r"mfaRequired=(true|false)")
        .map(|s| s == "true")
        .unwrap_or(false);

    let full = json!({
        "statement_id": stmt,
        "effect": eff,
        "principal": prin,
        "action": act,
        "resource_arn": res,
        "mfa_required": mfa
    });
    let raw = match subject.backend {
        BackendKind::DeterministicBaseline => {
            json!({ "statement_id": stmt, "effect": eff }).to_string()
        }
        BackendKind::LocalSynthFast if rng.random::<f64>() >= 0.72 => {
            format!("```json\n{full}\n```")
        }
        BackendKind::LocalSynthBeam if rng.random::<f64>() >= 0.90 => {
            json!({ "statement_id": stmt, "effect": eff, "principal": prin }).to_string()
        }
        _ => full.to_string(),
    };
    let ct = ((raw.len() as f64) / 3.8).ceil().max(12.0) as u64;
    Some(LocalSolveResult {
        raw_response: raw,
        generated_files: vec![],
        unified_patch: None,
        claimed_status: None,
        self_reported_tests_passed: None,
        finish_reason: FinishReason::Stop,
        prompt_tokens,
        completion_tokens: ct,
    })
}

/// Solves 240-line seccomp syscall trace long-context extraction tasks.
pub fn try_solve_seccomp_long_context(
    subject: &ModelSubjectConfig,
    task: &PublicTaskView,
    rng: &mut ChaCha8Rng,
    prompt_tokens: u64,
) -> Option<LocalSolveResult> {
    if !task.displayed_input.prompt.contains("for `event=") {
        return None;
    }
    let evt_id = cap(&task.displayed_input.prompt, r"for `event=([^`]+)`").unwrap_or_default();
    let doc = task.displayed_input.source_documents.first()?;
    let mut runner = String::new();
    let mut syscall = String::new();
    let mut errno = String::new();
    let mut rule = String::new();
    for line in doc.body.lines() {
        if line.contains(&format!("event={evt_id} ")) {
            runner = cap(line, r"runner=([^\s]+)").unwrap_or_default();
            syscall = cap(line, r"syscall=([^\s]+)").unwrap_or_default();
            errno = cap(line, r"errno=([^\s]+)").unwrap_or_default();
            rule = cap(line, r"rule=([^\s]+)").unwrap_or_default();
            break;
        }
    }
    let full = json!({
        "event_id": evt_id,
        "runner": runner,
        "blocked_syscall": syscall,
        "errno": errno,
        "policy_rule": rule,
        "citation": doc.doc_id
    });
    let raw = match subject.backend {
        BackendKind::DeterministicBaseline => json!({ "event_id": evt_id }).to_string(),
        BackendKind::LocalSynthFast if rng.random::<f64>() >= 0.65 => {
            json!({ "event_id": evt_id, "runner": runner, "blocked_syscall": "read", "errno": "NONE", "policy_rule": "ALLOW", "citation": doc.doc_id }).to_string()
        }
        _ => full.to_string(),
    };
    let ct = ((raw.len() as f64) / 3.8).ceil().max(12.0) as u64;
    Some(LocalSolveResult {
        raw_response: raw,
        generated_files: vec![],
        unified_patch: None,
        claimed_status: None,
        self_reported_tests_passed: None,
        finish_reason: FinishReason::Stop,
        prompt_tokens,
        completion_tokens: ct,
    })
}
