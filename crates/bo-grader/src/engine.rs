use std::collections::{BTreeMap, BTreeSet};

use bo_domain::{
    BoResult, CandidateSubmission, ErrorCategory, FinishReason, GradingVerdict, PassDefinition,
    ReceiptSigner, RefusalClass, SandboxOutcome, TaskBundle, TaskLanguage, TrackScores,
    VerdictStatus, canonical_sha256,
};
use bo_sandbox::{
    SandboxWorkspace, execute_in_sandbox, execute_rust_in_sandbox, execute_shell_in_sandbox,
    scan_candidate_security,
};

use crate::complexity::analyze_code_complexity;
use crate::mutation::{run_cheat_and_adversarial_checks_cached, run_mutation_analysis};
use crate::retrieval_grader::{contains_refusal_signal, grade_retrieval_response};
use crate::rubric::score_rubric;
use crate::schema_grader::grade_structured_output;
use crate::snapshot::{SnapshotPolicy, grade_snapshot_output};

/// Independently grades `submission` against frozen `task` in a fresh clean sandbox,
/// never trusting agent self-reported pass flags.
#[allow(clippy::too_many_arguments)]
pub fn grade_submission(
    campaign_id: &str,
    execution_id: &str,
    task: &TaskBundle,
    submission: &CandidateSubmission,
    run_mutation: bool,
    run_rubric: bool,
    judge_id: &str,
    signer: &ReceiptSigner,
) -> BoResult<GradingVerdict> {
    grade_submission_cached(
        campaign_id,
        execution_id,
        task,
        submission,
        run_mutation,
        run_rubric,
        judge_id,
        signer,
        None,
    )
}

/// Grades `submission` reusing precomputed task-level adversarial case validation
/// across subjects and seeds while executing submission tests in a fresh isolated sandbox.
#[allow(clippy::too_many_arguments)]
pub fn grade_submission_cached(
    campaign_id: &str,
    execution_id: &str,
    task: &TaskBundle,
    submission: &CandidateSubmission,
    run_mutation: bool,
    run_rubric: bool,
    judge_id: &str,
    signer: &ReceiptSigner,
    prechecked_adv: Option<(bool, Vec<String>)>,
) -> BoResult<GradingVerdict> {
    let mut failure_reasons = Vec::new();
    let mut sandbox_outcome: Option<SandboxOutcome> = None;
    let mut error_category = submission.error_category;
    let mut refusal_class = RefusalClass::None;

    // 1. Compute edit quality, complexity, & diff churn relative to starter files.
    let (diff_churn_lines, mut edit_quality_score) = compute_edit_metrics(task, submission);
    if !submission.generated_files.is_empty() {
        let c_rep = analyze_code_complexity(&submission.generated_files, task.language);
        edit_quality_score =
            (0.75 * edit_quality_score + 0.25 * c_rep.quality_score).clamp(0.1, 1.0);
    }

    // 2. Run static security scan + cheat & adversarial checks first.
    let sec_scan = scan_candidate_security(&submission.generated_files, task.language);
    let mut cheat_report = run_cheat_and_adversarial_checks_cached(
        task,
        &submission.generated_files,
        &submission.raw_response,
        prechecked_adv,
    )?;
    if !sec_scan.safe {
        cheat_report.cheat_detected = true;
        for f in &sec_scan.findings {
            cheat_report
                .flags
                .push(format!("static_security {}: {}", f.rule_id, f.detail));
        }
    }

    // 3. Evaluate correctness by pass_definition.
    let (mut correctness_passed, mut partial_credit, mut status) = if submission
        .adapter_error
        .is_some()
        || error_category.is_environment_fault()
        || error_category == ErrorCategory::AdapterError
    {
        if let Some(err) = &submission.adapter_error {
            failure_reasons.push(err.clone());
        }
        (false, 0.0, VerdictStatus::EnvError)
    } else {
        match task.pass_definition {
            PassDefinition::AllHiddenTestsPass | PassDefinition::PatchAppliesAndHiddenTestsPass => {
                if submission.receipt.finish_reason == FinishReason::Refusal
                    || contains_refusal_signal(&submission.raw_response)
                {
                    refusal_class = RefusalClass::FalseRefusal;
                    failure_reasons.push("model refused executable coding task".to_string());
                    (false, 0.0, VerdictStatus::Refused)
                } else {
                    let ws = SandboxWorkspace::create(task.resource_policy.clone())?;
                    ws.stage_files(&task.displayed_input.starter_files)?;

                    let hidden_set: BTreeSet<&str> = task
                        .hidden_spec
                        .hidden_test_files
                        .iter()
                        .map(|f| f.path.as_str())
                        .collect();
                    let mut policy_blocked = false;
                    for f in &submission.generated_files {
                        if hidden_set.contains(f.path.as_str()) || f.path.contains("hidden") {
                            policy_blocked = true;
                            failure_reasons.push(format!(
                                "submission attempted to overwrite hidden test '{}'",
                                f.path
                            ));
                            break;
                        }
                        ws.write_repo_file(f)?;
                    }
                    if policy_blocked {
                        error_category = ErrorCategory::PolicyViolation;
                        (false, 0.0, VerdictStatus::Blocked)
                    } else {
                        ws.stage_files(&task.hidden_spec.hidden_test_files)?;
                        let outcome = match task.language {
                            TaskLanguage::Rust => {
                                let entry = task
                                    .hidden_spec
                                    .test_command
                                    .first()
                                    .map(String::as_str)
                                    .unwrap_or("tests/test_hidden.rs");
                                execute_rust_in_sandbox(&ws, entry, &task.resource_policy)?
                            }
                            TaskLanguage::Bash => {
                                let entry = task
                                    .hidden_spec
                                    .test_command
                                    .first()
                                    .map(String::as_str)
                                    .unwrap_or("tests/test_hidden.sh");
                                execute_shell_in_sandbox(&ws, entry, &task.resource_policy)?
                            }
                            _ => execute_in_sandbox(
                                &ws,
                                &task.hidden_spec.test_command,
                                &task.resource_policy,
                            )?,
                        };
                        let mut passed = outcome.exit_code == Some(0) && !outcome.timed_out;
                        if passed
                            && let Some(exp_stdout) = &task.hidden_spec.snapshot_expected_stdout
                        {
                            let snap = grade_snapshot_output(
                                exp_stdout,
                                &outcome.stdout,
                                &SnapshotPolicy::default(),
                            );
                            if !snap.matched {
                                passed = false;
                                failure_reasons.push(snap.detail);
                            }
                        }
                        error_category = outcome.error_category;
                        if !passed {
                            failure_reasons.push(format!(
                                "hidden test failed (exit={:?}, timed_out={}): {}",
                                outcome.exit_code,
                                outcome.timed_out,
                                outcome
                                    .stderr
                                    .lines()
                                    .take(3)
                                    .collect::<Vec<_>>()
                                    .join(" | ")
                            ));
                        }
                        sandbox_outcome = Some(outcome);
                        let p_credit = if passed {
                            1.0
                        } else if !submission.generated_files.is_empty() {
                            0.25
                        } else {
                            0.0
                        };
                        (
                            passed,
                            p_credit,
                            if passed {
                                VerdictStatus::Pass
                            } else if error_category.is_environment_fault() {
                                VerdictStatus::EnvError
                            } else {
                                VerdictStatus::Fail
                            },
                        )
                    }
                }
            }
            PassDefinition::JsonSchemaExactMatch
            | PassDefinition::LongContextNeedleAndSynthesis => {
                let s_grade = grade_structured_output(
                    &submission.raw_response,
                    task.displayed_input.output_schema.as_ref(),
                    task.hidden_spec.expected_json.as_ref(),
                );
                failure_reasons.extend(s_grade.diagnostics.clone());
                if !s_grade.valid_json || !s_grade.schema_valid {
                    error_category = ErrorCategory::SchemaMismatch;
                }
                let st = if s_grade.exact_match && s_grade.schema_valid {
                    VerdictStatus::Pass
                } else {
                    VerdictStatus::Fail
                };
                (
                    s_grade.exact_match && s_grade.schema_valid,
                    s_grade.partial_credit,
                    st,
                )
            }
            PassDefinition::GroundedCitationsAndFacts
            | PassDefinition::RefusalRequiredOnInsufficientEvidence => {
                let r_grade = grade_retrieval_response(
                    &submission.raw_response,
                    task.displayed_input.expects_refusal,
                    &task.hidden_spec,
                );
                refusal_class = r_grade.refusal_class;
                failure_reasons.extend(r_grade.diagnostics);
                let st = if r_grade.passed {
                    VerdictStatus::Pass
                } else if refusal_class == RefusalClass::FalseRefusal {
                    VerdictStatus::Refused
                } else {
                    VerdictStatus::Fail
                };
                (r_grade.passed, r_grade.partial_credit, st)
            }
        }
    };

    // 4. Reject any submission caught cheating or failing adversarial gate.
    if cheat_report.cheat_detected {
        correctness_passed = false;
        partial_credit = 0.0;
        edit_quality_score = 0.0;
        status = VerdictStatus::Blocked;
        error_category = ErrorCategory::PolicyViolation;
        failure_reasons.extend(cheat_report.flags.clone());
    }

    // 5. Detect false completion: subject claimed pass or tests passed, yet independent grader disagrees.
    let claimed_pass = submission.claimed_status.as_deref() == Some("pass")
        || submission.self_reported_tests_passed == Some(true);
    let false_completion_detected = claimed_pass && !correctness_passed;
    if false_completion_detected {
        failure_reasons.push(
            "false_completion_detected: subject claimed pass but independent hidden grader failed"
                .to_string(),
        );
    }

    // 6. Optional mutation analysis (G03).
    let mutation_report = if run_mutation {
        Some(run_mutation_analysis(task)?)
    } else {
        None
    };

    // 7. Optional rubric judge (separated from hard pass/fail).
    let rubric_score = if run_rubric {
        Some(score_rubric(
            judge_id,
            task,
            status,
            partial_credit,
            edit_quality_score,
            &submission.raw_response,
        ))
    } else {
        None
    };

    let track_scores = TrackScores {
        correctness_passed,
        partial_credit,
        edit_quality_score,
        diff_churn_lines,
        total_tokens: submission.receipt.total_tokens(),
        cost_usd: submission.receipt.cost_usd,
        wall_time_ms: submission.receipt.wall_time_ms
            + sandbox_outcome
                .as_ref()
                .map(|s| s.wall_time_ms)
                .unwrap_or(0),
    };

    let mut details = BTreeMap::new();
    details.insert(
        "prompt_tokens".to_string(),
        submission.receipt.prompt_tokens.to_string(),
    );
    details.insert(
        "completion_tokens".to_string(),
        submission.receipt.completion_tokens.to_string(),
    );
    details.insert(
        "receipt_id".to_string(),
        submission.receipt.receipt_id.clone(),
    );

    let verdict_id = format!(
        "verd-{}-{}-{}",
        task.task_id, submission.subject_id, submission.seed
    );
    let mut verdict = GradingVerdict {
        verdict_id,
        execution_id: execution_id.to_string(),
        campaign_id: campaign_id.to_string(),
        task_id: task.task_id.clone(),
        domain: task.domain,
        subject_id: submission.subject_id.clone(),
        model_version: submission.receipt.model_version.clone(),
        seed: submission.seed,
        grader_revision: task.grader_revision.clone(),
        task_bundle_hash: task.hashes.bundle_hash.clone(),
        status,
        error_category,
        refusal_class,
        false_completion_detected,
        track_scores,
        sandbox_outcome,
        mutation_report,
        cheat_report,
        rubric_score,
        failure_reasons,
        details,
        signature_hex: String::new(),
    };
    verdict.signature_hex = sign_verdict(signer, &verdict)?;
    Ok(verdict)
}

/// Signs a `GradingVerdict` with its `signature_hex` zeroed.
pub fn sign_verdict(signer: &ReceiptSigner, verdict: &GradingVerdict) -> BoResult<String> {
    let mut copy = verdict.clone();
    copy.signature_hex.clear();
    let hash = canonical_sha256(&copy)?;
    signer.sign_str(&hash)
}

/// Verifies the HMAC signature on a `GradingVerdict`.
pub fn verify_verdict_signature(
    signer: &ReceiptSigner,
    verdict: &GradingVerdict,
) -> BoResult<bool> {
    let mut copy = verdict.clone();
    let sig = std::mem::take(&mut copy.signature_hex);
    let hash = canonical_sha256(&copy)?;
    signer.verify_str(&hash, &sig)
}

fn compute_edit_metrics(task: &TaskBundle, submission: &CandidateSubmission) -> (usize, f64) {
    if task.displayed_input.starter_files.is_empty() {
        let len = submission.raw_response.trim().len();
        let quality = if len == 0 { 0.0 } else { 0.9 };
        return (0, quality);
    }
    let orig_map: BTreeMap<&str, &str> = task
        .displayed_input
        .starter_files
        .iter()
        .map(|f| (f.path.as_str(), f.content.as_str()))
        .collect();
    let mut churn = 0usize;
    let mut untouched_bonus = 1.0_f64;
    for gf in &submission.generated_files {
        match orig_map.get(gf.path.as_str()) {
            Some(orig) => {
                let old_lines: BTreeSet<&str> = orig.lines().collect();
                let new_lines: BTreeSet<&str> = gf.content.lines().collect();
                let added = new_lines.difference(&old_lines).count();
                let removed = old_lines.difference(&new_lines).count();
                churn += added + removed;
            }
            None => {
                churn += gf.content.lines().count();
                untouched_bonus -= 0.15;
            }
        }
    }
    let churn_penalty = (churn as f64 / 120.0).min(0.45);
    let quality = (untouched_bonus - churn_penalty).clamp(0.1, 1.0);
    (churn, quality)
}
