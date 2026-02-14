# Third-Party Notices

Bench Observatory builds on open-source libraries for serialization, hashing,
HTTP serving, CLI parsing, and web UI rendering. All direct dependencies are
permissively licensed (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, or
Unicode-3.0).

Key Rust crate ecosystems used:
- `serde`, `serde_json` (MIT OR Apache-2.0)
- `tokio`, `axum`, `tower-http` (MIT)
- `clap` (MIT OR Apache-2.0)
- `sha2`, `hmac`, `hex`, `rand`, `rand_chacha` (MIT OR Apache-2.0)
- `regex`, `tempfile`, `thiserror`, `chrono`, `uuid`, `libc`, `ureq` (MIT OR Apache-2.0)

Key Web UI packages used in `web/`:
- `react`, `react-dom` (MIT)
- `vite`, `typescript` (MIT / Apache-2.0)

Primary scientific and specification references:
- Chen et al. (2021), "Evaluating Large Language Models Trained on Code" (arXiv:2107.03374) for the unbiased pass@k estimator formulation.
- BigCodeBench (Apache-2.0) and SWE-bench (MIT) conceptual task design references; all benchmark tasks shipped in `data/` are original rights-cleared tasks authored for Bench Observatory.
- OCI Runtime Specification (Apache-2.0) for container runtime bundle schema layout.
