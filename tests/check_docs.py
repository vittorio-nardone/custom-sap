#!/usr/bin/env python3
"""Fail if operational docs still point at the removed Python simulator."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

DOC_GLOBS = [
    "README.md",
    "AGENTS.md",
    "TODO.md",
    "docs/**/*.md",
    "hardware/README.md",
    "src/README.md",
    "src/kernel/README.md",
    "src/os/README.md",
    "src/pascal/README.md",
    "src/pascal/LANGUAGE.md",
    "src/examples/README.md",
    "src/sim/README.md",
    "src/asm/README.md",
    "scripts/README.md",
    "roms/README.md",
    "roms/abi/README.md",
    "src/kernel/storage/README.md",
    "dist/README.md",
    "src/devices/vga32/README.md",
    "src/devices/vga32/spikes/README.md",
    "src/lib/otto_link/README.md",
    ".cursor/rules/*.mdc",
    "tests/README.md",
]

FORBIDDEN = [
    "simulate.py",
    "OttoCPU",
    "python simulate.py",
    "scripts/python/test_",
    "pascal/tools/run_tinypascal_suite.py",
    "pascal/tools/compare_pascal_ide_cross.py",
    "instruction.csv",
    "roms/sim/ch376",
    "virtualserialports",
    "ch376_sim",
]


def doc_files() -> list[Path]:
    files: list[Path] = []
    for pattern in DOC_GLOBS:
        files.extend(ROOT.glob(pattern))
    return sorted({path for path in files if path.is_file()})


def main() -> int:
    problems: list[str] = []
    for path in doc_files():
        text = path.read_text(encoding="utf-8")
        rel = path.relative_to(ROOT)
        for needle in FORBIDDEN:
            if needle in text:
                problems.append(f"{rel}: still mentions {needle}")

    for required in ("src/sim/", "tests/", "otto-sim"):
        for name in ("README.md", "AGENTS.md"):
            text = (ROOT / name).read_text(encoding="utf-8")
            if required not in text:
                problems.append(f"{name}: missing {required}")

    if problems:
        print("documentation coherence failed:")
        for item in problems:
            print(f"  {item}")
        return 1
    print("documentation coherence: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
