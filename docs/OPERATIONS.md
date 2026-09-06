# Operations, HTTP API, and Observability

## HTTP Server Endpoints (`bo-server`)

The Axum server (`bo-cli serve --port 8792`) exposes REST endpoints and serves the built React Web UI (`web/dist`) with fallback routing:

- `GET /api/health`: Suite seal status, task count, source revision SHA.
- `GET /api/metrics`: Prometheus text metrics exporting campaign execution totals, pass rates, latency histograms, and gate status.
- `GET /api/suite` and `GET /api/suite/tasks/{task_id}` and `GET /api/suite/tasks/{task_id}/oci`: Catalog filtering, full task bundle detail, and OCI runtime export.
- `POST /api/suite/author` and `POST /api/suite/seal` and `GET /api/suite/leakage`: Interactive authoring, Merkle sealing, and MinHash/cutoff leakage auditing.
- `GET /api/sandbox/probes`: Runs inert sandbox security probes on demand.
- `GET /api/campaigns`, `POST /api/campaigns/run`, `POST /api/campaigns/demo`: Campaign listing, sealed split execution, and hard-patch demo triggering.
- `GET /api/campaigns/{id}/bundle`, `verdicts`, `diagnostics`, `matrix`, `power`, `audit-chain`, `similarity`, `gates`, `stability`, `variance`, `profiles`, `report.html`, `export`, `export.csv`: Full observability, statistical contrast, and export views.
- `GET /api/campaigns/matrix-summary` and `POST /api/campaigns/{id}/recover`: Cross-campaign trend comparison and JSONL crash recovery.
- `POST /api/campaigns/{id}/verify`, `neg-controls`, `rejudge`, `replay`: Independent verification, semantic negative controls, judge-only re-scoring, and single-task snapshot replay.

## Storage & Workspace Footprint

Evidence bundles should remain bounded cleanly under project budgets. Large test/CI runs support deterministic cleanup (`make clean`), while final acceptance artifacts retain full signed JSONL evidence plus standalone `report.html` and `BUNDLE_SHA256SUMS.txt` manifests.
