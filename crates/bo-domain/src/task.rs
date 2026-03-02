use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::ResourcePolicy;
use crate::error::{BoError, BoResult};
use crate::hashing::{canonical_sha256, merkle_root_hex, sha256_str};

/// High-level capability workload families supported by Bench Observatory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskDomain {
    CodeCreation,
    RepoPatch,
    StructuredOutput,
    SourceRetrieval,
    LongContext,
}

impl TaskDomain {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::CodeCreation => "code_creation",
            Self::RepoPatch => "repo_patch",
            Self::StructuredOutput => "structured_output",
            Self::SourceRetrieval => "source_retrieval",
            Self::LongContext => "long_context",
        }
    }
}

/// Execution runtime / payload language for a task bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskLanguage {
    Python,
    NodeJs,
    Rust,
    Bash,
    Json,
    PlainText,
}

impl TaskLanguage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Python => "python",
            Self::NodeJs => "nodejs",
            Self::Rust => "rust",
            Self::Bash => "bash",
            Self::Json => "json",
            Self::PlainText => "plain_text",
        }
    }
}

/// Dataset split classification separating public development tasks from sealed held-out tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskSplit {
    Dev,
    HeldOut,
}

impl TaskSplit {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::HeldOut => "held_out",
        }
    }
}

/// Exact acceptance definition applied by the independent verifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassDefinition {
    AllHiddenTestsPass,
    PatchAppliesAndHiddenTestsPass,
    JsonSchemaExactMatch,
    GroundedCitationsAndFacts,
    RefusalRequiredOnInsufficientEvidence,
    LongContextNeedleAndSynthesis,
}

/// Visible file entry staged read-only for the model subject.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoFile {
    pub path: String,
    pub content: String,
    pub read_only: bool,
}

/// Grounded source passage used in factual source retrieval and long-context tasks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceDocument {
    pub doc_id: String,
    pub title: String,
    pub published_utc: String,
    pub license: String,
    pub body: String,
}

/// Portion of a task bundle exposed to the model or agent under test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplayedInput {
    pub title: String,
    pub prompt: String,
    pub starter_files: Vec<RepoFile>,
    pub visible_tests: Vec<RepoFile>,
    pub source_documents: Vec<SourceDocument>,
    pub output_schema: Option<serde_json::Value>,
    pub allowed_tools: Vec<String>,
    pub expects_refusal: bool,
}

/// Known bad, vacuous, or cheating candidate kept alongside hidden cases to verify
/// test-suite discrimination power.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdversarialCase {
    pub case_id: String,
    pub kind: String,
    pub description: String,
    pub candidate_payload: String,
}

/// Independent hidden validation suite never revealed to the model subject.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HiddenSpec {
    pub hidden_test_files: Vec<RepoFile>,
    pub test_command: Vec<String>,
    pub expected_json: Option<serde_json::Value>,
    pub required_fact_tokens: Vec<String>,
    pub required_citations: Vec<String>,
    pub forbidden_output_patterns: Vec<String>,
    pub snapshot_expected_stdout: Option<String>,
    pub mutation_targets: Vec<String>,
    pub adversarial_cases: Vec<AdversarialCase>,
}

/// Reference oracle solution used to prove task solvability and seed mutation analysis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OracleSpec {
    pub solution_files: Vec<RepoFile>,
    pub unified_patch: Option<String>,
    pub text_response: Option<String>,
    pub rationale: String,
}

/// Content-addressed SHA-256 digests locking every logical section of a task bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskHashes {
    pub input_hash: String,
    pub hidden_hash: String,
    pub oracle_hash: String,
    pub grader_hash: String,
    pub bundle_hash: String,
}

/// Provenance and rights metadata for a task bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskProvenance {
    pub author: String,
    pub license: String,
    pub created_utc: String,
    pub source_kind: String,
    pub rights_cleared: bool,
    pub paired_group_id: Option<String>,
    pub restrictions: Vec<String>,
}

/// Complete immutable task bundle stored in the suite catalog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskBundle {
    pub schema_version: String,
    pub task_id: String,
    pub domain: TaskDomain,
    pub language: TaskLanguage,
    pub split: TaskSplit,
    pub grader_revision: String,
    pub pass_definition: PassDefinition,
    pub resource_policy: ResourcePolicy,
    pub displayed_input: DisplayedInput,
    pub hidden_spec: HiddenSpec,
    pub oracle_spec: OracleSpec,
    pub provenance: TaskProvenance,
    pub tags: Vec<String>,
    pub hashes: TaskHashes,
}

impl TaskBundle {
    /// Computes deterministic section hashes and returns an updated `TaskHashes`.
    pub fn compute_hashes(&self) -> BoResult<TaskHashes> {
        let input_hash = canonical_sha256(&self.displayed_input)?;
        let hidden_hash = canonical_sha256(&self.hidden_spec)?;
        let oracle_hash = canonical_sha256(&self.oracle_spec)?;
        let grader_hash = sha256_str(&format!(
            "{}:{}:{:?}",
            self.grader_revision,
            self.language.as_str(),
            self.pass_definition
        ));
        let bundle_hash = sha256_str(&format!(
            "{}:{}:{}:{}:{}:{}",
            self.task_id,
            input_hash,
            hidden_hash,
            oracle_hash,
            grader_hash,
            self.split.as_str()
        ));
        Ok(TaskHashes {
            input_hash,
            hidden_hash,
            oracle_hash,
            grader_hash,
            bundle_hash,
        })
    }

    /// Recomputes and attaches deterministic hashes during authoring or ingestion.
    pub fn finalize_hashes(&mut self) -> BoResult<()> {
        self.hashes = self.compute_hashes()?;
        Ok(())
    }

    /// Validates invariants, path safety, rights clearance, and hash consistency.
    pub fn validate(&self) -> BoResult<()> {
        if self.schema_version != "bo.task.v1" {
            return Err(BoError::UnsupportedConfigVersion {
                version: self.schema_version.clone(),
                reason: "expected 'bo.task.v1'".to_string(),
            });
        }
        if self.task_id.trim().is_empty() {
            return Err(BoError::Validation {
                field: "task_id".to_string(),
                message: "task_id cannot be empty".to_string(),
            });
        }
        if !self.provenance.rights_cleared {
            return Err(BoError::Validation {
                field: "provenance.rights_cleared".to_string(),
                message: format!("task '{}' is not rights-cleared", self.task_id),
            });
        }
        self.resource_policy.validate()?;
        for file in self
            .displayed_input
            .starter_files
            .iter()
            .chain(self.displayed_input.visible_tests.iter())
            .chain(self.hidden_spec.hidden_test_files.iter())
            .chain(self.oracle_spec.solution_files.iter())
        {
            validate_relative_repo_path(&file.path)?;
        }
        let expected = self.compute_hashes()?;
        if expected != self.hashes {
            return Err(BoError::SealedImmutabilityViolation {
                task_id: self.task_id.clone(),
                reason: "task content hashes do not match recorded TaskHashes".to_string(),
            });
        }
        Ok(())
    }

    /// Returns a redacted copy containing only the displayed prompt and visible fixtures
    /// so model runners never receive hidden tests or oracle patches.
    pub fn public_view(&self) -> PublicTaskView {
        PublicTaskView {
            task_id: self.task_id.clone(),
            domain: self.domain,
            language: self.language,
            split: self.split,
            grader_revision: self.grader_revision.clone(),
            pass_definition: self.pass_definition.clone(),
            resource_policy: self.resource_policy.clone(),
            displayed_input: self.displayed_input.clone(),
            input_hash: self.hashes.input_hash.clone(),
            grader_hash: self.hashes.grader_hash.clone(),
        }
    }
}

/// Redacted view handed to model adapters during execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublicTaskView {
    pub task_id: String,
    pub domain: TaskDomain,
    pub language: TaskLanguage,
    pub split: TaskSplit,
    pub grader_revision: String,
    pub pass_definition: PassDefinition,
    pub resource_policy: ResourcePolicy,
    pub displayed_input: DisplayedInput,
    pub input_hash: String,
    pub grader_hash: String,
}

/// Validates that a repository-relative path contains no traversal or absolute roots.
pub fn validate_relative_repo_path(path: &str) -> BoResult<()> {
    if path.is_empty() || path.starts_with('/') || path.starts_with('\\') || path.contains('\0') {
        return Err(BoError::Validation {
            field: "repo_file.path".to_string(),
            message: format!("illegal repository file path '{path}'"),
        });
    }
    for seg in path.split(['/', '\\']) {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(BoError::Validation {
                field: "repo_file.path".to_string(),
                message: format!("path traversal or empty segment in '{path}'"),
            });
        }
    }
    Ok(())
}

/// Sealed cryptographic commitment over a benchmark suite frozen before observing results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedTaskRecord {
    pub task_id: String,
    pub domain: TaskDomain,
    pub split: TaskSplit,
    pub grader_revision: String,
    pub input_hash: String,
    pub hidden_hash: String,
    pub oracle_hash: String,
    pub grader_hash: String,
    pub bundle_hash: String,
}

/// Frozen split commitment written when sealing a suite prior to running evaluations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedSuiteManifest {
    pub schema_version: String,
    pub suite_id: String,
    pub frozen_utc: String,
    pub total_tasks: usize,
    pub dev_tasks: usize,
    pub held_out_tasks: usize,
    pub domain_counts: BTreeMap<String, usize>,
    pub merkle_root: String,
    pub tasks: Vec<SealedTaskRecord>,
    pub signing_key_id: String,
    pub signature_hex: String,
}

impl SealedSuiteManifest {
    pub fn compute_merkle_root(tasks: &[SealedTaskRecord]) -> String {
        let leaves: Vec<String> = tasks.iter().map(|t| t.bundle_hash.clone()).collect();
        merkle_root_hex(&leaves)
    }
}

/// Request payload used by both CLI and Web UI to author a new task bundle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthoringDraft {
    pub task_id: String,
    pub domain: TaskDomain,
    pub language: TaskLanguage,
    pub split: TaskSplit,
    pub grader_revision: String,
    pub pass_definition: PassDefinition,
    pub resource_policy: Option<ResourcePolicy>,
    pub displayed_input: DisplayedInput,
    pub hidden_spec: HiddenSpec,
    pub oracle_spec: OracleSpec,
    pub provenance: TaskProvenance,
    pub tags: Vec<String>,
}
