pub mod api;
pub mod metrics;
pub mod routes_ext;

use std::net::SocketAddr;
use std::path::PathBuf;

use bo_domain::{BoError, BoResult};

pub use api::{ObservatoryState, build_router};

/// Starts the Bench Observatory HTTP server on `0.0.0.0:<port>`.
pub async fn serve_observatory(
    suite_dir: PathBuf,
    evidence_root: PathBuf,
    web_dist_dir: Option<PathBuf>,
    port: u16,
    source_revision: String,
) -> BoResult<()> {
    let state = ObservatoryState::load(suite_dir, evidence_root, web_dist_dir, source_revision)?;
    let app = build_router(state);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|source| BoError::Io {
            context: format!("bind {addr}"),
            source,
        })?;
    tracing::info!("Bench Observatory server listening at http://{addr}");
    axum::serve(listener, app)
        .await
        .map_err(|source| BoError::Io {
            context: "axum serve".to_string(),
            source,
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use bo_domain::ReceiptSigner;
    use bo_tasks::bootstrap_observatory_suite;
    use tempfile::TempDir;
    use tower::ServiceExt;

    #[tokio::test]
    async fn api_health_suite_and_probes_work() {
        let tmp = TempDir::new().unwrap();
        let suite_dir = tmp.path().join("suite");
        let ev_dir = tmp.path().join("evidence");
        let signer = ReceiptSigner::offline_reproducible_default();
        let (catalog, _) = bootstrap_observatory_suite("obs-test", &signer).unwrap();
        catalog.save_to_dir(&suite_dir).unwrap();

        let state = ObservatoryState::load(suite_dir, ev_dir, None, "test-rev".into()).unwrap();
        let app = build_router(state);

        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let probes = app
            .oneshot(
                Request::builder()
                    .uri("/api/sandbox/probes")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(probes.status(), StatusCode::OK);
    }
}
