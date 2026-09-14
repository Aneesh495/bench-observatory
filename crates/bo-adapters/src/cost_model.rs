use std::collections::BTreeMap;

use bo_domain::{ExecutionRecord, ModelSubjectConfig, TaskDomain};
use serde::{Deserialize, Serialize};

/// Per-subject granular token & pricing accounting ledger, explicitly separating known
/// vs unknown cost pricing when a local or unpriced endpoint is evaluated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectCostLedger {
    pub subject_id: String,
    pub model_version: String,
    pub pricing_known: bool,
    pub uncached_prompt_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub completion_tokens: u64,
    pub known_cost_usd: Option<f64>,
    pub cache_hit_rate: f64,
    pub domain_token_totals: BTreeMap<TaskDomain, u64>,
}

/// Computes an itemized `SubjectCostLedger` across all recorded executions of a subject.
pub fn compute_subject_cost_ledger(
    subject: &ModelSubjectConfig,
    records: &[ExecutionRecord],
    task_domains: &BTreeMap<String, TaskDomain>,
) -> SubjectCostLedger {
    let mut uncached = 0u64;
    let mut cached = 0u64;
    let mut completion = 0u64;
    let mut hits = 0usize;
    let mut total = 0usize;
    let mut dom_tokens: BTreeMap<TaskDomain, u64> = BTreeMap::new();

    for r in records {
        if r.submission.receipt.subject_id != subject.subject_id {
            continue;
        }
        total += 1;
        if r.submission.receipt.cache_hit {
            hits += 1;
        }
        let rec = &r.submission.receipt;
        let rec_cached = rec.cached_tokens.min(rec.prompt_tokens);
        let rec_uncached = rec.prompt_tokens.saturating_sub(rec_cached);
        cached += rec_cached;
        uncached += rec_uncached;
        completion += rec.completion_tokens;

        if let Some(dom) = task_domains.get(&r.submission.task_id) {
            *dom_tokens.entry(*dom).or_insert(0) += rec.prompt_tokens + rec.completion_tokens;
        }
    }

    let known_cost_usd = subject.pricing.as_ref().map(|p| {
        let in_cost = (uncached as f64 / 1_000_000.0) * p.input_per_million_usd;
        let c_cost = (cached as f64 / 1_000_000.0) * p.cached_input_per_million_usd;
        let out_cost = (completion as f64 / 1_000_000.0) * p.output_per_million_usd;
        in_cost + c_cost + out_cost
    });

    SubjectCostLedger {
        subject_id: subject.subject_id.clone(),
        model_version: subject.model_version.clone(),
        pricing_known: subject.pricing.is_some(),
        uncached_prompt_tokens: uncached,
        cached_prompt_tokens: cached,
        completion_tokens: completion,
        known_cost_usd,
        cache_hit_rate: if total == 0 {
            0.0
        } else {
            hits as f64 / total as f64
        },
        domain_token_totals: dom_tokens,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bo_domain::{
        BackendKind, CandidateSubmission, ErrorCategory, FinishReason, PricingSchedule,
        SamplingReceipt,
    };

    #[test]
    fn computes_exact_cost_and_preserves_none_when_pricing_absent() {
        let priced = ModelSubjectConfig {
            subject_id: "s1".into(),
            display_name: "S1".into(),
            model_version: "1".into(),
            backend: BackendKind::LocalSynthBeam,
            endpoint_url: None,
            api_key_env: None,
            cli_command: None,
            temperature: 0.2,
            top_p: 0.95,
            max_tokens: 1024,
            max_tool_steps: 4,
            authorized: true,
            pricing: Some(PricingSchedule {
                input_per_million_usd: 2.0,
                output_per_million_usd: 8.0,
                cached_input_per_million_usd: 0.5,
            }),
            extra_params: BTreeMap::new(),
        };
        let mut unpriced = priced.clone();
        unpriced.subject_id = "s2".into();
        unpriced.pricing = None;

        let exec = ExecutionRecord {
            execution_id: "e1".into(),
            campaign_id: "c1".into(),
            task_id: "t1".into(),
            input_hash: "ih1".into(),
            visible_sandbox_check: None,
            submission: CandidateSubmission {
                task_id: "t1".into(),
                subject_id: "s1".into(),
                seed: 1,
                sample_index: 0,
                raw_response: "ok".into(),
                generated_files: vec![],
                unified_patch: None,
                claimed_status: None,
                self_reported_tests_passed: None,
                tool_trace: vec![],
                adapter_error: None,
                error_category: ErrorCategory::None,
                metadata: BTreeMap::new(),
                receipt: SamplingReceipt {
                    receipt_id: "r1".into(),
                    subject_id: "s1".into(),
                    model_version: "1".into(),
                    backend: BackendKind::LocalSynthBeam,
                    seed: 1,
                    temperature: 0.2,
                    top_p: 0.95,
                    max_tokens: 1024,
                    prompt_tokens: 500_000,
                    completion_tokens: 250_000,
                    cached_tokens: 100_000,
                    wall_time_ms: 10,
                    cost_usd: None,
                    finish_reason: FinishReason::Stop,
                    retry_count: 0,
                    cache_hit: true,
                    request_hash: "rq".into(),
                    response_hash: "rs".into(),
                    timestamp_utc: "2026-06-01T00:00:01Z".into(),
                    signing_key_id: "k".into(),
                    signature_hex: "sig".into(),
                },
            },
        };
        let mut doms = BTreeMap::new();
        doms.insert("t1".into(), TaskDomain::CodeCreation);

        let l1 = compute_subject_cost_ledger(&priced, std::slice::from_ref(&exec), &doms);
        // 400k uncached * $2/M = 0.80, 100k cached * $0.5/M = 0.05, 250k out * $8/M = 2.00 => 2.85
        assert!((l1.known_cost_usd.unwrap() - 2.85).abs() < 1e-9);
        assert_eq!(l1.domain_token_totals[&TaskDomain::CodeCreation], 750_000);

        let l2 = compute_subject_cost_ledger(&unpriced, &[exec], &doms);
        assert!(l2.known_cost_usd.is_none());
    }
}
