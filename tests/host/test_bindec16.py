#!/usr/bin/env python3
"""Regression for ACIA_SEND_DECIMAL16S / BINDEC16.

Builds apps/bindec16_test.asm, runs it in otto-sim, and checks stdout against
the golden signed-decimal lines.
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
APP_SRC = ROOT / "apps" / "bindec16_test.asm"
APP_BIN = ROOT / "roms" / "apps" / "current" / "asm" / "bindec16_test.bin"

TEST_VALUES = [
    0, 1, 9, 10, 99, 100, 999, 1000, 9999, 10000, 32767, -32768, -1, -42, 42, 6000,
]


def expected_output() -> str:
    return (
        "bindec16_test\r\n"
        + "".join(f"{value}\r\n" for value in TEST_VALUES)
        + "OK\r\n"
    )


def normalize(text: str) -> str:
    text = text.replace("\r\n", "\n").replace("\n\r", "\n").replace("\r", "\n")
    while "\n\n" in text:
        text = text.replace("\n\n", "\n")
    return text


def main() -> int:
    APP_BIN.parent.mkdir(parents=True, exist_ok=True)
    built = subprocess.run(
        ["customasm", str(APP_SRC), "-f", "binary", "-o", str(APP_BIN)],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    if built.returncode != 0:
        sys.stderr.write(built.stderr or built.stdout or "customasm failed\n")
        return 2

    proc = subprocess.run(
        [
            str(ROOT / "otto-sim"),
            "--no-boot-tests",
            "--autorun",
            "--quiet",
            "--program",
            str(APP_BIN),
            "--max-cycles",
            "5000000",
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    got = normalize(proc.stdout)
    exp = normalize(expected_output())
    if proc.returncode != 0 or got != exp:
        print(proc.stdout)
        print(proc.stderr, file=sys.stderr)
        print("OUTPUT MISMATCH")
        print("expected:", repr(exp))
        print("got:", repr(got))
        return 1
    print("test_bindec16: OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
