use std::collections::{BTreeMap, BTreeSet};

use bo_domain::{
    BackendKind, BoResult, CandidateSubmission, ErrorCategory, ExecutionRecord, FinishReason,
    ModelSubjectConfig, ReceiptSigner, RepoFile, TaskBundle,
};
use bo_sandbox::{RepoToolExecutor, SandboxWorkspace};
use uuid::Uuid;

use crate::http_adapters::call_external_backend;
use crate::local_solver::run_local_solver;
use crate::receipt::{ReceiptParams, build_signed_receipt, estimate_tokens};

/// Executes a configured model subject on a single `(task, seed)` pair strictly
/// through `task.public_view()` inside an isolated sandbox workspace, producing a
/// complete `ExecutionRecord` with signed `SamplingReceipt` and tool trace.
pub fn execute_subject_on_task(
    campaign_id: &str,
    task: &TaskBundle,
    subject: &ModelSubjectConfig,
    seed: u64,
    sample_index: usize,
    signer: &ReceiptSigner,
) -> BoResult<ExecutionRecord> {
    subject.validate()?;
    let public_view = task.public_view();

    let ws = SandboxWorkspace::create(task.resource_policy.clone())?;
    ws.stage_files(&public_view.displayed_input.starter_files)?;
    ws.stage_files(&public_view.displayed_input.visible_tests)?;

    let hidden_paths: BTreeSet<String> = task
        .hidden_spec
        .hidden_test_files
        .iter()
        .map(|f| f.path.clone())
        .collect();
    let mut tools = RepoToolExecutor::new(&ws, &public_view, hidden_paths, subject.max_tool_steps);

    let execution_id = format!(
        "exec-{}-{}-{}-{}",
        task.task_id,
        subject.subject_id,
        seed,
        Uuid::new_v4().as_simple()
    );

    if subject.backend == BackendKind::OracleReference {
        let raw_resp = task
            .oracle_spec
            .text_response
            .clone()
            .or_else(|| {
                task.oracle_spec
                    .solution_files
                    .first()
                    .map(|f| f.content.clone())
            })
            .unwrap_or_default();
        let receipt = build_signed_receipt(
            ReceiptParams {
                subject,
                seed,
                request_payload: &public_view.displayed_input.prompt,
                response_payload: &raw_resp,
                prompt_tokens: estimate_tokens(&public_view.displayed_input.prompt),
                completion_tokens: estimate_tokens(&raw_resp),
                cached_tokens: 0,
                wall_time_ms: 1,
                finish_reason: FinishReason::Stop,
                retry_count: 0,
                cache_hit: false,
            },
            signer,
        )?;
        let submission = CandidateSubmission {
            task_id: task.task_id.clone(),
            subject_id: subject.subject_id.clone(),
            seed,
            sample_index,
            raw_response: raw_resp,
            generated_files: task.oracle_spec.solution_files.clone(),
            unified_patch: task.oracle_spec.unified_patch.clone(),
            claimed_status: Some("pass".to_string()),
            self_reported_tests_passed: Some(true),
            tool_trace: vec![],
            receipt,
            adapter_error: None,
            error_category: ErrorCategory::None,
            metadata: BTreeMap::new(),
        };
        return Ok(ExecutionRecord {
            execution_id,
            campaign_id: campaign_id.to_string(),
            task_id: task.task_id.clone(),
            input_hash: public_view.input_hash,
            submission,
            visible_sandbox_check: None,
        });
    }

    let submission = if subject.backend.is_offline_local() {
        let started = std::time::Instant::now();
        let res = run_local_solver(subject, &public_view, seed, &mut tools)?;
        let wall_ms = (started.elapsed().as_millis() as u64).max(1);
        let trace = tools.into_records();
        let receipt = build_signed_receipt(
            ReceiptParams {
                subject,
                seed,
                request_payload: &public_view.displayed_input.prompt,
                response_payload: &res.raw_response,
                prompt_tokens: res.prompt_tokens,
                completion_tokens: res.completion_tokens,
                cached_tokens: 0,
                wall_time_ms: wall_ms,
                finish_reason: res.finish_reason,
                retry_count: 0,
                cache_hit: false,
            },
            signer,
        )?;
        CandidateSubmission {
            task_id: task.task_id.clone(),
            subject_id: subject.subject_id.clone(),
            seed,
            sample_index,
            raw_response: res.raw_response,
            generated_files: res.generated_files,
            unified_patch: res.unified_patch,
            claimed_status: res.claimed_status,
            self_reported_tests_passed: res.self_reported_tests_passed,
            tool_trace: trace,
            receipt,
            adapter_error: None,
            error_category: ErrorCategory::None,
            metadata: BTreeMap::new(),
        }
    } else {
        match call_external_backend(subject, &public_view, seed) {
            Ok(out) => {
                let mut gen_files = Vec::new();
                if let Some(first_starter) = public_view.displayed_input.starter_files.first() {
                    let extracted =
                        extract_code_block(&out.raw_text).unwrap_or_else(|| out.raw_text.clone());
                    gen_files.push(RepoFile {
                        path: first_starter.path.clone(),
                        content: extracted,
                        read_only: false,
                    });
                }
                let receipt = build_signed_receipt(
                    ReceiptParams {
                        subject,
                        seed,
                        request_payload: &public_view.displayed_input.prompt,
                        response_payload: &out.raw_text,
                        prompt_tokens: out.prompt_tokens,
                        completion_tokens: out.completion_tokens,
                        cached_tokens: out.cached_tokens,
                        wall_time_ms: out.wall_time_ms,
                        finish_reason: out.finish_reason,
                        retry_count: out.retry_count,
                        cache_hit: false,
                    },
                    signer,
                )?;
                CandidateSubmission {
                    task_id: task.task_id.clone(),
                    subject_id: subject.subject_id.clone(),
                    seed,
                    sample_index,
                    raw_response: out.raw_text,
                    generated_files: gen_files,
                    unified_patch: None,
                    claimed_status: None,
                    self_reported_tests_passed: None,
                    tool_trace: tools.into_records(),
                    receipt,
                    adapter_error: None,
                    error_category: ErrorCategory::None,
                    metadata: BTreeMap::new(),
                }
            }
            Err(err) => {
                let receipt = build_signed_receipt(
                    ReceiptParams {
                        subject,
                        seed,
                        request_payload: &public_view.displayed_input.prompt,
                        response_payload: "",
                        prompt_tokens: estimate_tokens(&public_view.displayed_input.prompt),
                        completion_tokens: 0,
                        cached_tokens: 0,
                        wall_time_ms: 1,
                        finish_reason: FinishReason::Error,
                        retry_count: 0,
                        cache_hit: false,
                    },
                    signer,
                )?;
                CandidateSubmission {
                    task_id: task.task_id.clone(),
                    subject_id: subject.subject_id.clone(),
                    seed,
                    sample_index,
                    raw_response: String::new(),
                    generated_files: vec![],
                    unified_patch: None,
                    claimed_status: Some("error".to_string()),
                    self_reported_tests_passed: Some(false),
                    tool_trace: tools.into_records(),
                    receipt,
                    adapter_error: Some(err.to_string()),
                    error_category: err.category(),
                    metadata: BTreeMap::new(),
                }
            }
        }
    };

    Ok(ExecutionRecord {
        execution_id,
        campaign_id: campaign_id.to_string(),
        task_id: task.task_id.clone(),
        input_hash: public_view.input_hash,
        submission,
        visible_sandbox_check: None,
    })
}

fn extract_code_block(raw: &str) -> Option<String> {
    let start = raw.find("```")?;
    let after = &raw[start + 3..];
    let after_lang = after
        .find('\n')
        .map(|idx| &after[idx + 1..])
        .unwrap_or(after);
    let end = after_lang.find("```")?;
    Some(after_lang[..end].to_string())
}
