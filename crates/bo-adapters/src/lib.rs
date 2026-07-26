pub mod agent_loop;
pub mod cache;
pub mod cost_model;
pub mod http_adapters;
pub mod local_solver;
pub mod local_solver_compiler;
pub mod local_solver_concurrency;
pub mod local_solver_ext;
pub mod local_solver_extra_domains;
pub mod local_solver_systems;
pub mod rate_limiter;
pub mod receipt;
pub mod runner;
pub mod streaming;
pub mod tokenizer;
pub mod tool_protocol;
pub mod trajectory;

pub use agent_loop::{TracebackDiagnostic, parse_test_diagnostic};
pub use cache::{CachedSampleEntry, SamplingCache, SamplingCacheKey, cache_path_for};
pub use cost_model::{SubjectCostLedger, compute_subject_cost_ledger};
pub use http_adapters::{AdapterCallOutput, call_external_backend};
pub use rate_limiter::AdapterRateLimiter;
pub use receipt::{
    ReceiptParams, build_signed_receipt, estimate_tokens, sign_sampling_receipt,
    verify_sampling_receipt,
};
pub use runner::execute_subject_on_task;
pub use streaming::{
    SseStreamAccumulator, StreamAssemblyResult, StreamDialect, parse_sse_transcript,
};
pub use tokenizer::{TokenBreakdown, profile_text_tokens, reference_model_presets};
pub use tool_protocol::{
    NormalizedToolCall, ProviderToolDialect, dispatch_tool_call, export_tool_schemas,
    parse_openai_tool_calls,
};
pub use trajectory::{AgentTrajectory, AgentTurnRecord, openai_repo_tool_definitions};

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{BackendKind, ModelSubjectConfig, PricingSchedule, ReceiptSigner, TaskDomain};
    use bo_tasks::bootstrap_observatory_suite;
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn make_subject(
        id: &str,
        backend: BackendKind,
        endpoint: Option<String>,
    ) -> ModelSubjectConfig {
        ModelSubjectConfig {
            subject_id: id.into(),
            display_name: id.into(),
            model_version: "v1".into(),
            backend,
            endpoint_url: endpoint,
            api_key_env: None,
            cli_command: None,
            temperature: 0.2,
            top_p: 0.95,
            max_tokens: 2048,
            max_tool_steps: 12,
            authorized: true,
            pricing: Some(PricingSchedule {
                input_per_million_usd: 1.0,
                output_per_million_usd: 3.0,
                cached_input_per_million_usd: 0.25,
            }),
            extra_params: BTreeMap::new(),
        }
    }

    #[test]
    fn offline_subjects_produce_signed_receipts_and_tool_traces() {
        let signer = ReceiptSigner::offline_reproducible_default();
        let (catalog, _) = bootstrap_observatory_suite("s1", &signer).unwrap();
        let patch_task = catalog
            .tasks
            .iter()
            .find(|t| t.task_id == "hard-patch-scheduler-001")
            .unwrap();
        let beam = make_subject("beam", BackendKind::LocalSynthBeam, None);
        let exec = execute_subject_on_task("c1", patch_task, &beam, 11, 0, &signer).unwrap();
        assert!(!exec.submission.tool_trace.is_empty());
        assert!(verify_sampling_receipt(&signer, &exec.submission.receipt).unwrap());
    }

    #[test]
    fn openai_compat_adapter_talks_to_local_loopback_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let body = r#"{"choices":[{"message":{"content":"{\"ok\":true}"},"finish_reason":"stop"}],"usage":{"prompt_tokens":42,"completion_tokens":7}}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });

        let signer = ReceiptSigner::offline_reproducible_default();
        let (catalog, _) = bootstrap_observatory_suite("s1", &signer).unwrap();
        let struct_task = catalog
            .tasks
            .iter()
            .find(|t| t.domain == TaskDomain::StructuredOutput)
            .unwrap();
        let subj = make_subject(
            "local-openai",
            BackendKind::OpenAiCompat,
            Some(format!("http://{addr}/v1/chat/completions")),
        );
        let exec = execute_subject_on_task("c1", struct_task, &subj, 5, 0, &signer).unwrap();
        assert_eq!(exec.submission.raw_response, r#"{"ok":true}"#);
        assert_eq!(exec.submission.receipt.prompt_tokens, 42);
        assert_eq!(exec.submission.receipt.completion_tokens, 7);
        handle.join().unwrap();
    }

    #[test]
    fn cache_key_separates_model_versions_and_seeds() {
        let mut s1 = make_subject("m", BackendKind::LocalSynthFast, None);
        let k1 = SamplingCacheKey::build(&s1, "abc", 101).unwrap();
        let k2 = SamplingCacheKey::build(&s1, "abc", 202).unwrap();
        s1.model_version = "v2".into();
        let k3 = SamplingCacheKey::build(&s1, "abc", 101).unwrap();
        assert_ne!(k1.digest(), k2.digest());
        assert_ne!(k1.digest(), k3.digest());
    }
}
