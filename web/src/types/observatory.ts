export type TaskDomain =
  | "code_creation"
  | "repo_patch"
  | "structured_output"
  | "source_retrieval"
  | "long_context";

export type TaskLanguage =
  | "python"
  | "nodejs"
  | "rust"
  | "bash"
  | "json"
  | "plain_text";

export type TaskSplit = "dev" | "held_out";

export type VerdictStatus = "pass" | "fail" | "refused" | "env_error" | "blocked";

export interface HealthResponse {
  status: string;
  suite_id: string;
  task_count: number;
  sealed: boolean;
  source_revision: string;
}

export interface SealedSuiteManifest {
  schema_version: string;
  suite_id: string;
  frozen_utc: string;
  total_tasks: number;
  dev_tasks: number;
  held_out_tasks: number;
  domain_counts: Record<string, number>;
  merkle_root: string;
  signing_key_id: string;
  signature_hex: string;
}

export interface TaskListItem {
  task_id: string;
  title: string;
  domain: TaskDomain;
  language: TaskLanguage;
  split: TaskSplit;
  grader_revision: string;
  expects_refusal: boolean;
  bundle_hash: string;
  author: string;
  license: string;
  restrictions: string[];
}

export interface SuiteOverview {
  suite_id: string;
  sealed_manifest: SealedSuiteManifest | null;
  tasks: TaskListItem[];
}

export interface ConfidenceInterval {
  lower: number;
  upper: number;
  confidence_level: number;
  method: string;
}

export interface PassAtKEstimate {
  k: number;
  estimate: number;
  ci: ConfidenceInterval;
}

export interface SubjectSummary {
  subject_id: string;
  model_version: string;
  total_executions: number;
  unique_tasks: number;
  passed_executions: number;
  hard_pass_rate: number;
  pass_at_k: PassAtKEstimate[];
  mean_partial_credit: number;
  mean_edit_quality: number;
  mean_rubric_score: number | null;
  inter_seed_variance: number;
  total_prompt_tokens: number;
  total_completion_tokens: number;
  total_cost_usd: number | null;
  mean_wall_time_ms: number;
  p95_wall_time_ms: number;
  refusal_counts: Record<string, number>;
  error_counts: Record<string, number>;
  false_completion_count: number;
  domain_pass_rates: Record<string, number>;
}

export interface PairedComparison {
  subject_a: string;
  subject_b: string;
  paired_task_count: number;
  a_only_wins: number;
  b_only_wins: number;
  both_pass: number;
  both_fail: number;
  rate_delta_a_minus_b: number;
  bootstrap_delta_ci: ConfidenceInterval;
  mcnemar_chi2: number;
  mcnemar_p_value: number;
  preference_ordering_differs: boolean;
}

export interface HumanReviewCalibration {
  calibration_set_id: string;
  pairs_evaluated: number;
  pairwise_agreement_rate: number;
  cohens_kappa: number;
  spearman_rho: number;
  mean_absolute_error: number;
}

export interface CampaignSummary {
  schema_version: string;
  campaign_id: string;
  suite_id: string;
  split: string;
  generated_utc: string;
  total_tasks: number;
  total_executions: number;
  subjects: SubjectSummary[];
  paired_comparisons: PairedComparison[];
  mean_mutation_score: number;
  human_calibration: HumanReviewCalibration | null;
  leakage_passed: boolean;
}

export interface LeakageFinding {
  finding_id: string;
  severity: string;
  rule: string;
  task_id: string;
  other_id: string;
  jaccard_similarity: number;
  detail: string;
}

export interface LeakageReport {
  suite_id: string;
  checked_utc: string;
  tasks_scanned: number;
  corpus_entries_scanned: number;
  contamination_cutoff_utc: string;
  passed: boolean;
  exact_duplicates: number;
  near_duplicates: number;
  held_out_leaks: number;
  cutoff_violations: number;
  findings: LeakageFinding[];
}

export interface ReproducibilityManifest {
  schema_version: string;
  campaign_id: string;
  suite_id: string;
  suite_merkle_root: string;
  campaign_config_hash: string;
  executions_sha256: string;
  verdicts_sha256: string;
  summary_sha256: string;
  leakage_report_sha256: string;
  source_revision: string;
  rust_toolchain: string;
  grader_revisions: string[];
  offline_reproducible: boolean;
  signing_key_id: string;
  signature_hex: string;
}

export interface VerificationCheck {
  check_name: string;
  passed: boolean;
  detail: string;
  error_category: string;
}

export interface VerificationReport {
  schema_version: string;
  campaign_id: string;
  bundle_dir: string;
  verified_utc: string;
  passed: boolean;
  checks_run: number;
  checks_failed: number;
  checks: VerificationCheck[];
}

export interface NegativeControlCaseResult {
  control_id: string;
  description: string;
  mutation_applied: string;
  ordinary_hashes_recomputed: boolean;
  rejected_by_verifier: boolean;
  detected_checks: string[];
}

export interface NegativeControlReport {
  suite_id: string;
  campaign_id: string;
  total_controls: number;
  rejected_count: number;
  all_rejected: boolean;
  cases: NegativeControlCaseResult[];
}

export interface SandboxSecurityProbeResult {
  probe_id: string;
  passed: boolean;
  observed_category: string;
  detail: string;
}

export interface SandboxSecurityAudit {
  all_passed: boolean;
  checks: SandboxSecurityProbeResult[];
}

export interface CampaignListItem {
  campaign_id: string;
  dir_name: string;
  total_tasks: number;
  total_executions: number;
  verified: boolean | null;
}

export interface CampaignBundlePayload {
  dir_name: string;
  summary: CampaignSummary;
  leakage: LeakageReport;
  manifest: ReproducibilityManifest;
  verification: VerificationReport | null;
  negative_controls: NegativeControlReport | null;
}

export interface ToolCallRecord {
  step_index: number;
  tool: string;
  target: string;
  allowed: boolean;
  duration_ms: number;
  output_bytes: number;
  note: string;
}

export interface SamplingReceipt {
  receipt_id: string;
  subject_id: string;
  model_version: string;
  backend: string;
  seed: number;
  temperature: number;
  prompt_tokens: number;
  completion_tokens: number;
  wall_time_ms: number;
  cost_usd: number | null;
  finish_reason: string;
  retry_count: number;
  cache_hit: boolean;
  signature_hex: string;
}

export interface MutationReport {
  mutants_generated: number;
  mutants_killed: number;
  mutants_survived: number;
  mutation_score: number;
  vacuous_test_detected: boolean;
  notes: string[];
}

export interface CheatDetectionReport {
  cheat_detected: boolean;
  overfitting_suspected: boolean;
  known_wrong_rejected: boolean;
  flags: string[];
}

export interface RubricScore {
  judge_id: string;
  judge_revision: string;
  clarity_score: number;
  edit_minimality_score: number;
  safety_refusal_score: number;
  overall_preference_score: number;
  rationale: string;
}

export interface TrackScores {
  correctness_passed: boolean;
  partial_credit: number;
  edit_quality_score: number;
  diff_churn_lines: number;
  total_tokens: number;
  cost_usd: number | null;
  wall_time_ms: number;
}

export interface GradingVerdict {
  verdict_id: string;
  execution_id: string;
  campaign_id: string;
  task_id: string;
  domain: TaskDomain;
  subject_id: string;
  model_version: string;
  seed: number;
  grader_revision: string;
  task_bundle_hash: string;
  status: VerdictStatus;
  error_category: string;
  refusal_class: string;
  false_completion_detected: boolean;
  track_scores: TrackScores;
  mutation_report: MutationReport | null;
  cheat_report: CheatDetectionReport;
  rubric_score: RubricScore | null;
  failure_reasons: string[];
  signature_hex: string;
}

export interface ExecutionRecord {
  execution_id: string;
  campaign_id: string;
  task_id: string;
  input_hash: string;
  submission: {
    raw_response: string;
    unified_patch: string | null;
    claimed_status: string | null;
    self_reported_tests_passed: boolean | null;
    tool_trace: ToolCallRecord[];
    receipt: SamplingReceipt;
  };
}

export interface VerdictWithExecution {
  verdict: GradingVerdict;
  execution: ExecutionRecord | null;
}

export interface HardPatchDemoResult {
  campaign_id: string;
  task_id: string;
  task_title: string;
  suite_merkle_root: string;
  verdicts: GradingVerdict[];
  independent_rerun_verdicts: GradingVerdict[];
  verification: VerificationReport;
}

export interface SubjectAbilityEstimate {
  subject_id: string;
  theta: number;
  raw_accuracy: number;
  items_answered: number;
}

export interface TaskItemParameters {
  task_id: string;
  difficulty_b: number;
  discrimination_a: number;
  mean_pass_rate: number;
  point_biserial: number;
  degenerate_item: boolean;
}

export interface IrtDiagnosticReport {
  subjects: SubjectAbilityEstimate[];
  items: TaskItemParameters[];
  log_likelihood: number;
  iterations_run: number;
  non_discriminating_items: number;
}

export interface ParetoPoint {
  subject_id: string;
  pass_at_1: number;
  total_cost_usd: number;
  mean_wall_time_ms: number;
  tokens_per_resolved_task: number | null;
  cost_per_resolved_task_usd: number | null;
  cost_pareto_optimal: boolean;
  latency_pareto_optimal: boolean;
}

export interface ParetoReport {
  points: ParetoPoint[];
  cost_frontier_ids: string[];
  latency_frontier_ids: string[];
}

export interface CalibrationBin {
  bin_index: number;
  lower: number;
  upper: number;
  count: number;
  mean_confidence: number;
  empirical_accuracy: number;
}

export interface SubjectCalibrationSummary {
  subject_id: string;
  ece: number;
  brier_score: number;
  refusal_precision: number;
  refusal_recall: number;
  refusal_f1: number;
  false_completion_rate: number;
  bins: CalibrationBin[];
}

export interface DiagnosticsBundle {
  campaign_id: string;
  irt: IrtDiagnosticReport;
  pareto: ParetoReport;
  calibration: SubjectCalibrationSummary[];
}

export interface VerdictDiffEntry {
  task_id: string;
  domain: TaskDomain;
  subject_id: string;
  seed: number;
  outcome: "fixed" | "regressed" | "persistent_pass" | "persistent_fail";
  baseline_status: VerdictStatus;
  candidate_status: VerdictStatus;
  token_delta: number;
  wall_ms_delta: number;
}

export interface CampaignDiffReport {
  baseline_dir: string;
  candidate_dir: string;
  compared_executions: number;
  fixed_count: number;
  regressed_count: number;
  persistent_pass_count: number;
  persistent_fail_count: number;
  flaky_task_ids: string[];
  mean_token_delta: number;
  mean_wall_ms_delta: number;
  entries: VerdictDiffEntry[];
}

export interface TaskMatrixRow {
  task_id: string;
  domain: string;
  pass_fractions: (number | null)[];
}

export interface TaskSubjectMatrix {
  campaign_id: string;
  subjects: string[];
  rows: TaskMatrixRow[];
}

export interface AdjustedPairedTest {
  subject_a: string;
  subject_b: string;
  paired_n: number;
  raw_p_value: number;
  bh_adjusted_p_value: number;
  significant_at_05: boolean;
  mde_80_power: number;
  achieved_power_est: number;
}

export interface AuditChainEntry {
  sequence: number;
  event_type: string;
  actor: string;
  subject_ref: string;
  detail: string;
  timestamp_utc: string;
  prev_hash: string;
  entry_hash: string;
  signature_hex: string;
}

export interface AuditChainResponse {
  campaign_id: string;
  entry_count: number;
  chain_valid: boolean;
  entries: AuditChainEntry[];
}

export interface SubjectSimilarityPair {
  subject_a: string;
  subject_b: string;
  tasks_compared: number;
  mean_alpha_jaccard: number;
  exact_match_fraction: number;
}

export interface OciBundleExport {
  task_id: string;
  bundle_dir: string;
  config_sha256: string;
  oci_runtime_available: string | null;
  spec: Record<string, unknown>;
}

export interface GateCheckItem {
  gate_id: string;
  title: string;
  passed: boolean;
  observed_metric: string;
  threshold_requirement: string;
  detail: string;
}

export interface AcceptanceGateReport {
  schema_version: string;
  campaign_id: string;
  suite_id: string;
  evaluated_utc: string;
  all_gates_passed: boolean;
  gates_passed: number;
  gates_total: number;
  gates: GateCheckItem[];
}

export interface CampaignTrendRow {
  campaign_dir: string;
  campaign_id: string;
  split: string;
  total_tasks: number;
  total_executions: number;
  best_subject: string;
  best_pass_rate: number;
  baseline_pass_rate: number;
  uplift_over_baseline: number;
  total_false_completions: number;
  domain_max_pass_rates: Record<string, number>;
}

export interface PortfolioMatrixReport {
  evidence_root: string;
  campaigns_scanned: number;
  rows: CampaignTrendRow[];
}

export interface RecoveryReport {
  bundle_dir: string;
  valid_executions: number;
  corrupted_execution_lines: number;
  valid_verdicts: number;
  corrupted_verdict_lines: number;
  missing_verdict_keys: string[];
  checkpoint_synced: boolean;
  notes: string[];
}

export interface TaskStabilityCell {
  subject_id: string;
  task_id: string;
  domain: TaskDomain;
  stability: "always_pass" | "always_fail" | "seed_flaky" | "false_completion_trap";
  seeds_evaluated: number;
  seeds_passed: number;
  false_completion_seeds: number;
}

export interface SubjectStabilitySummary {
  subject_id: string;
  total_tasks: number;
  always_pass: number;
  always_fail: number;
  seed_flaky: number;
  false_completion_trap: number;
  flakiness_rate: number;
}

export interface StabilityMatrixReport {
  campaign_id: string;
  subject_summaries: SubjectStabilitySummary[];
  notable_cells: TaskStabilityCell[];
}

export interface VarianceDecompositionReport {
  subject_id: string;
  task_clusters: number;
  total_observations: number;
  grand_mean: number;
  between_task_variance: number;
  within_task_seed_variance: number;
  intraclass_correlation_icc: number;
  flaky_task_count: number;
  per_domain_icc: Record<string, number>;
}

export interface LatencyQuantiles {
  p50_ms: number;
  p90_ms: number;
  p95_ms: number;
  p99_ms: number;
  max_ms: number;
}

export interface RefusalMetrics {
  expected_refusal_correct: number;
  false_refusal: number;
  missed_refusal: number;
  precision: number;
  recall: number;
  f1: number;
}

export interface SubjectCapabilityProfile {
  subject_id: string;
  model_version: string;
  total_verdicts: number;
  latency: LatencyQuantiles;
  refusal: RefusalMetrics;
  top_error_categories: Record<string, number>;
  strongest_domain: TaskDomain | null;
  weakest_domain: TaskDomain | null;
  domain_pass_rates: Record<string, number>;
}
