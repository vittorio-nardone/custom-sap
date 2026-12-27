#!/usr/bin/env python3
"""Verify XMODEM CRC tables stay page-aligned.

UpdCrc uses LDA table,X. The current kernel keeps both 256-byte tables on a
page boundary so every index stays inside the table.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def symbols(path: Path) -> dict[str, int]:
    text = path.read_text()
    out: dict[str, int] = {}
    for match in re.finditer(r"#const (\w+) = (0x[0-9a-fA-F]+)", text):
        out[match.group(1)] = int(match.group(2), 16)
    return out


def main() -> None:
    mode = sys.argv[1] if len(sys.argv) > 1 else "verify"
    if mode != "verify":
        raise SystemExit("usage: test_xmodem_crc_pagealign.py verify")

    rom = (ROOT / "roms/system/kernel-rom.bin").read_bytes()
    sym = symbols(ROOT / "src/kernel/symbols.asm")
    lo = sym["XMODEM_CRC_LO_TABLE"]
    hi = sym["XMODEM_CRC_HI_TABLE"]
    print(f"  ROM kernel-rom.bin LO={lo:#06x} HI={hi:#06x}")

    if (lo & 0xFF) != 0 or (hi & 0xFF) != 0:
        raise SystemExit(
            f"alignment: got page_off lo={lo & 0xFF:#x} hi={hi & 0xFF:#x}"
        )
    if hi != lo + 0x100:
        raise SystemExit(f"HI table should follow LO at +0x100 (got {hi - lo:#x})")
    if lo + 0x200 > len(rom):
        raise SystemExit("CRC tables extend past the kernel ROM")
    print("test_xmodem_crc_pagealign verify: OK")


if __name__ == "__main__":
    main()
