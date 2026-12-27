#!/usr/bin/env bash
# Full Otto regression suite: build, unit tests, host tests, Pascal, docs.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [ -f .venv/bin/activate ]; then
    # shellcheck source=/dev/null
    source .venv/bin/activate
fi

customasm_version="$(customasm --version | head -n 1)"
case "$customasm_version" in
    *"v0.14.2"*) ;;
    *)
        echo "customasm 0.14.2 is required (found: ${customasm_version})" >&2
        echo "Install with: cargo install customasm --version 0.14.2" >&2
        exit 1
        ;;
esac

echo "== generate-all =="
./generate-all.sh
./generate-all.sh --self-test

echo "== build otto-sim =="
cargo build --release --manifest-path src/sim/Cargo.toml --target-dir src/sim/target

echo "== cargo test =="
cargo test --manifest-path src/sim/Cargo.toml --target-dir src/sim/target

echo "== host tests =="
python3 tests/host/test_shell_mount_dir.py
python3 tests/host/test_otto_os.py
python3 tests/host/test_yde_postinc.py
python3 tests/host/test_bindec16.py
python3 tests/host/test_xmodem_crc_pagealign.py verify
python3 tests/host/test_otto_link_framing.py

echo "== pascal tests =="
python3 tests/pascal/run_tinypascal_suite.py --cross
python3 tests/pascal/compare_pascal_ide_cross.py

echo "== documentation =="
python3 tests/check_docs.py

echo "tests/run.sh: OK"
