import React from "react";
import type { ReproducibilityManifest } from "../types/observatory";

interface Props {
  manifest: ReproducibilityManifest | null;
}

export const ProvenanceProofDrawer: React.FC<Props> = ({ manifest }) => {
  if (!manifest) {
    return (
      <div className="panel">
        <h3 className="panel-title">Reproducibility & Cryptographic Manifest</h3>
        <div className="kpi-sub">No signed reproducibility manifest loaded.</div>
      </div>
    );
  }

  return (
    <div className="panel">
      <div className="panel-head">
        <div>
          <h3 className="panel-title">Reproducibility & Cryptographic Manifest</h3>
          <div className="kpi-sub">
            Signed provenance anchors tying artifacts to immutable task Merkle root and code revision
          </div>
        </div>
        <span className={`pill ${manifest.offline_reproducible ? "ok" : "warn"}`}>
          {manifest.offline_reproducible ? "OFFLINE REPRODUCIBLE" : "EXTERNAL BACKEND"}
        </span>
      </div>
      <table className="data-table">
        <tbody>
          <tr>
            <th>Suite ID</th>
            <td className="mono">{manifest.suite_id}</td>
            <th>Signing Key ID</th>
            <td className="mono">{manifest.signing_key_id}</td>
          </tr>
          <tr>
            <th>Suite Merkle Root</th>
            <td className="mono" colSpan={3}>{manifest.suite_merkle_root}</td>
          </tr>
          <tr>
            <th>Source Revision</th>
            <td className="mono">{manifest.source_revision}</td>
            <th>Toolchain</th>
            <td className="mono">{manifest.rust_toolchain}</td>
          </tr>
          <tr>
            <th>Executions SHA-256</th>
            <td className="mono" colSpan={3}>{manifest.executions_sha256}</td>
          </tr>
          <tr>
            <th>Verdicts SHA-256</th>
            <td className="mono" colSpan={3}>{manifest.verdicts_sha256}</td>
          </tr>
          <tr>
            <th>Summary SHA-256</th>
            <td className="mono" colSpan={3}>{manifest.summary_sha256}</td>
          </tr>
          <tr>
            <th>Manifest Signature</th>
            <td className="mono" colSpan={3}>{manifest.signature_hex}</td>
          </tr>
        </tbody>
      </table>
    </div>
  );
};
