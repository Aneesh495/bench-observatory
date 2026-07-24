import React from "react";
import type { HumanReviewCalibration } from "../types/observatory";

interface Props {
  calibration: HumanReviewCalibration | null;
}

export const RubricCalibrationPanel: React.FC<Props> = ({ calibration }) => {
  if (!calibration) {
    return (
      <div className="panel">
        <div className="panel-head">
          <h3 className="panel-title">Blinded Human Review Calibration</h3>
        </div>
        <div className="kpi-sub">
          No human calibration metrics attached to the active campaign summary.
        </div>
      </div>
    );
  }

  return (
    <div className="panel">
      <div className="panel-head">
        <div>
          <h3 className="panel-title">Blinded Human Review Calibration</h3>
          <div className="kpi-sub">Calibration cohort: {calibration.calibration_set_id}</div>
        </div>
        <span className={`pill ${calibration.cohens_kappa > 0.2 ? "ok" : "warn"}`}>
          kappa = {calibration.cohens_kappa.toFixed(3)}
        </span>
      </div>
      <div className="grid-4">
        <div className="kpi">
          <div className="kpi-label">Pairs Evaluated</div>
          <div className="kpi-val mono">{calibration.pairs_evaluated}</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Pairwise Agreement</div>
          <div className="kpi-val mono">{(calibration.pairwise_agreement_rate * 100).toFixed(1)}%</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Spearman Rank Rho</div>
          <div className="kpi-val mono">{calibration.spearman_rho.toFixed(3)}</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Mean Absolute Error</div>
          <div className="kpi-val mono">{calibration.mean_absolute_error.toFixed(4)}</div>
        </div>
      </div>
    </div>
  );
};
