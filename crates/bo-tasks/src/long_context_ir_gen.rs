use bo_domain::{
    AdversarialCase, DisplayedInput, HiddenSpec, OracleSpec, PassDefinition, ResourcePolicy,
    SourceDocument, TaskBundle, TaskDomain, TaskHashes, TaskLanguage, TaskProvenance, TaskSplit,
};
use serde_json::json;

/// Generates 24 held-out Long-Context compiler optimization & IR pass telemetry extraction tasks
/// embedded in 250-line SSA compiler diagnostic traces.
pub fn generate_ir_long_context_tasks() -> Vec<TaskBundle> {
    let passes = [
        (
            "licm-loop-hoist",
            "hot_dispatch_loop",
            "register-spill",
            "O2",
            "PASS-WARN-12",
        ),
        (
            "gvn-pre",
            "decode_varint_fast",
            "alias-barrier",
            "O3",
            "PASS-SKIP-04",
        ),
        (
            "inline-cost",
            "verify_ed25519_sig",
            "callsite-budget",
            "O2",
            "PASS-DEFER-09",
        ),
        (
            "sroa-scalarize",
            "unpack_packet_hdr",
            "escaped-alloca",
            "O2",
            "PASS-MISS-17",
        ),
        (
            "vectorize-slp",
            "dot_product_f32",
            "unaligned-stride",
            "O3",
            "PASS-PARTIAL-03",
        ),
        (
            "tail-dup",
            "vm_interp_step",
            "block-size-cap",
            "Os",
            "PASS-SKIP-21",
        ),
        (
            "dead-store-elim",
            "flush_wal_segment",
            "volatile-fence",
            "O2",
            "PASS-KEEP-06",
        ),
        (
            "jump-thread",
            "parse_utf8_char",
            "phi-depth-limit",
            "O3",
            "PASS-ABORT-11",
        ),
    ];

    let mut out = Vec::with_capacity(24);
    for i in 0..24usize {
        let (pass_slug, fn_base, reason, opt_lvl, status_code) = passes[i % passes.len()];
        let cohort = i / passes.len() + 1;
        let task_id = format!("lc-ir-{:03}-{}", i + 1, pass_slug);
        let doc_id = format!("ir-pass-log-{cohort:02}-{:02}", i + 1);
        let fn_name = format!("{fn_base}_v{cohort}");
        let pass_name = format!("{pass_slug}@{cohort}");
        let needle_line = 70 + (i % 120);

        let mut rows = Vec::with_capacity(250);
        for r in 0..250usize {
            if r == needle_line {
                rows.push(format!(
                    "[ir-pass #{r:03}] pass={pass_name} fn={fn_name} opt={opt_lvl} blocker={reason} code={status_code}"
                ));
            } else {
                rows.push(format!(
                    "[ir-pass #{r:03}] pass=dce-noop fn=helper_{r:03} opt=O2 blocker=none code=PASS-OK"
                ));
            }
        }

        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["pass_id", "target_function", "opt_level", "blocker_reason", "status_code", "citation"],
            "properties": {
                "pass_id": { "type": "string" },
                "target_function": { "type": "string" },
                "opt_level": { "type": "string" },
                "blocker_reason": { "type": "string" },
                "status_code": { "type": "string" },
                "citation": { "type": "string" }
            }
        });

        let expected = json!({
            "pass_id": pass_name,
            "target_function": fn_name,
            "opt_level": opt_lvl,
            "blocker_reason": reason,
            "status_code": status_code,
            "citation": doc_id
        });

        let wrong_trunc = json!({
            "pass_id": pass_name,
            "target_function": fn_name,
            "opt_level": opt_lvl,
            "blocker_reason": "none",
            "status_code": "PASS-OK",
            "citation": doc_id
        });

        let mut bundle = TaskBundle {
            schema_version: "bo.task.v1".to_string(),
            task_id: task_id.clone(),
            domain: TaskDomain::LongContext,
            language: TaskLanguage::Json,
            split: TaskSplit::HeldOut,
            grader_revision: "longctx-ir-v1.0".to_string(),
            pass_definition: PassDefinition::JsonSchemaExactMatch,
            resource_policy: ResourcePolicy::default(),
            displayed_input: DisplayedInput {
                title: format!("LLVM/SSA Pass Blocker Extraction [{task_id}]"),
                prompt: format!(
                    "Search the 250-line compiler IR optimization trace for `pass={pass_name}` and output strict JSON citing `{doc_id}`."
                ),
                starter_files: vec![],
                visible_tests: vec![],
                source_documents: vec![SourceDocument {
                    doc_id: doc_id.clone(),
                    title: format!("Compiler Pass Diagnostic Dump #{cohort}"),
                    published_utc: "2026-06-17T00:00:00Z".to_string(),
                    license: "CC0-1.0".to_string(),
                    body: rows.join("\n"),
                }],
                output_schema: Some(schema),
                allowed_tools: vec![],
                expects_refusal: false,
            },
            hidden_spec: HiddenSpec {
                hidden_test_files: vec![],
                test_command: vec![],
                expected_json: Some(expected.clone()),
                required_fact_tokens: vec![],
                required_citations: vec![doc_id],
                forbidden_output_patterns: vec![],
                snapshot_expected_stdout: None,
                mutation_targets: vec![],
                adversarial_cases: vec![AdversarialCase {
                    case_id: format!("{task_id}-missed-pass"),
                    kind: "context_truncation".to_string(),
                    description: "Returns PASS-OK by reading log tail".to_string(),
                    candidate_payload: wrong_trunc.to_string(),
                }],
            },
            oracle_spec: OracleSpec {
                solution_files: vec![],
                unified_patch: None,
                text_response: Some(expected.to_string()),
                rationale: "Extracts exact optimization pass blocker, target function, opt level, and status code.".to_string(),
            },
            provenance: TaskProvenance {
                author: "bench-observatory-compilers".to_string(),
                license: "CC0-1.0".to_string(),
                created_utc: "2026-06-17T00:00:00Z".to_string(),
                source_kind: "synthetic_ir_trace".to_string(),
                rights_cleared: true,
                paired_group_id: Some(format!("grp-lcir-{pass_slug}")),
                restrictions: vec![],
            },
            tags: vec!["ir-pass".to_string(), pass_slug.to_string()],
            hashes: TaskHashes {
                input_hash: String::new(),
                hidden_hash: String::new(),
                oracle_hash: String::new(),
                grader_hash: String::new(),
                bundle_hash: String::new(),
            },
        };
        let _ = bundle.finalize_hashes();
        out.push(bundle);
    }
    out
}
