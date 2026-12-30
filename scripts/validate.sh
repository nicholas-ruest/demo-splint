#!/usr/bin/env bash
# The fixed validation command. Without flags it ends with the release gate and fails while
# any delivery requirement is unmet. CI passes --engineering-only and runs the gate as its own job.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo build --locked --workspace --release
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
cargo audit
cargo package --locked --workspace --no-verify --allow-dirty
cargo run --locked --release -p splint-bench
! grep -rnE '\bunsafe[[:space:]]*(\{|fn|impl)' crates --include='*.rs'
for f in docs/assets/*.svg; do python3 -I -c 'import sys,xml.dom.minidom as m; m.parse(sys.argv[1])' "$f"; done
cd web
npm ci
npm audit --omit=dev
npm run wasm
npm run lint
npm test
npm run build
npx playwright test
cd ..
if [ "${1:-}" != "--engineering-only" ]; then ./scripts/publication-gate.sh; fi
