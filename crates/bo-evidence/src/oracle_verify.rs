use std::sync::Mutex;

use bo_adapters::execute_subject_on_task;
use bo_domain::{
    BackendKind, BoError, BoResult, ModelSubjectConfig, ReceiptSigner, TaskBundle, VerdictStatus,
};
use bo_grader::grade_submission;
use bo_tasks::TaskCatalog;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OracleSuiteReport {
    pub suite_id: String,
    pub total_tasks: usize,
    pub passed_tasks: usize,
    pub failed_task_ids: Vec<String>,
    pub all_passed: bool,
}

/// Executes every task's reference oracle solution inside a fresh isolated sandbox
/// and verifies that 100% of hidden specifications pass.
pub fn verify_oracle_suite(
    catalog: &TaskCatalog,
    signer: &ReceiptSigner,
) -> BoResult<OracleSuiteReport> {
    let oracle_subject = ModelSubjectConfig {
        subject_id: "oracle-verifier".to_string(),
        display_name: "Oracle Reference Verifier".to_string(),
        model_version: "1.0.0".to_string(),
        backend: BackendKind::OracleReference,
        endpoint_url: None,
        api_key_env: None,
        cli_command: None,
        temperature: 0.0,
        top_p: 1.0,
        max_tokens: 8192,
        max_tool_steps: 4,
        authorized: true,
        pricing: None,
        extra_params: BTreeMap::new(),
    };

    let tasks: &[TaskBundle] = &catalog.tasks;
    let passed = Mutex::new(0usize);
    let failed = Mutex::new(Vec::<String>::new());
    let err_slot = Mutex::new(None::<BoError>);

    let workers = 6usize.min(tasks.len().max(1));
    let chunk_sz = tasks.len().div_ceil(workers).max(1);
    let passed_ref = &passed;
    let failed_ref = &failed;
    let err_ref = &err_slot;
    let subj_ref = &oracle_subject;

    std::thread::scope(|s| {
        for chunk in tasks.chunks(chunk_sz) {
            s.spawn(move || {
                for task in chunk {
                    if err_ref.lock().unwrap().is_some() {
                        return;
                    }
                    match execute_subject_on_task("oracle-verify", task, subj_ref, 1, 0, signer)
                        .and_then(|ex| {
                            grade_submission(
                                "oracle-verify",
                                &ex.execution_id,
                                task,
                                &ex.submission,
                                false,
                                false,
                                "oracle-check",
                                signer,
                            )
                        }) {
                        Ok(v) => {
                            if v.status == VerdictStatus::Pass {
                                *passed_ref.lock().unwrap() += 1;
                            } else {
                                failed_ref.lock().unwrap().push(task.task_id.clone());
                            }
                        }
                        Err(e) => {
                            *err_ref.lock().unwrap() = Some(e);
                            return;
                        }
                    }
                }
            });
        }
    });

    if let Some(e) = err_slot.into_inner().unwrap() {
        return Err(e);
    }
    let failed_ids = failed.into_inner().unwrap();
    let passed_count = passed.into_inner().unwrap();
    Ok(OracleSuiteReport {
        suite_id: catalog.suite_id.clone(),
        total_tasks: tasks.len(),
        passed_tasks: passed_count,
        all_passed: failed_ids.is_empty(),
        failed_task_ids: failed_ids,
    })
}
