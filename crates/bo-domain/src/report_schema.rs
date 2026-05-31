use serde::{Deserialize, Serialize};

/// Verification status for one formal acceptance gate (G01..G06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateCheckItem {
    pub gate_id: String,
    pub title: String,
    pub passed: bool,
    pub observed_metric: String,
    pub threshold_requirement: String,
    pub detail: String,
}

/// Machine-verifiable summary across all six Bench Observatory acceptance gates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceptanceGateReport {
    pub schema_version: String,
    pub campaign_id: String,
    pub suite_id: String,
    pub evaluated_utc: String,
    pub all_gates_passed: bool,
    pub gates_passed: usize,
    pub gates_total: usize,
    pub gates: Vec<GateCheckItem>,
}
