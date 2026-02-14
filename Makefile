.PHONY: build test bootstrap demo acceptance verify neg-controls serve gui diagrams lint web-build clean

RUN_ID ?= first-demo
EVIDENCE ?= evidence/$(RUN_ID)
PORT ?= 8792

build:
	cargo build --workspace --release

test:
	cargo test --workspace

bootstrap:
	cargo run --release -p bo-cli -- bootstrap --out-dir data/observatory-suite

demo:
	cargo run --release -p bo-cli -- demo --suite data/observatory-suite --out-dir $(EVIDENCE)

acceptance:
	cargo run --release -p bo-cli -- acceptance --suite data/observatory-suite --out-dir evidence/acceptance

verify:
	cargo run --release -p bo-cli -- verify --bundle $(EVIDENCE) --out $(EVIDENCE)/verification_report.json

neg-controls:
	cargo run --release -p bo-cli -- neg-controls --bundle evidence/acceptance --out evidence/acceptance/negative_controls.json

gui: serve

serve:
	cargo run --release -p bo-cli -- serve --suite data/observatory-suite --evidence evidence --port $(PORT)

web-build:
	cd web && npm ci && npm run typecheck && npm run build

diagrams:
	python3 scripts/render_diagrams.py

lint:
	python3 scripts/lint_docs.py
	cargo clippy --workspace --all-targets -- -D warnings

clean:
	cargo clean
	rm -rf evidence data dist_pkg upload_assets release_assets
