#!/usr/bin/env python3
"""Unit tests for draft Otto Link framing (no hardware)."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "python"))

from otto_link_framing import (
    CH_LINK,
    ENTER_CSI,
    LINK_PING,
    LINK_PONG,
    FrameParser,
    build_frame,
    xor8,
)


class TestFraming(unittest.TestCase):
    def test_xor(self):
        self.assertEqual(xor8(b"\x00\x00"), 0)
        self.assertEqual(xor8(b"\x01\x02\x03"), 0)

    def test_roundtrip(self):
        raw = build_frame(CH_LINK, LINK_PING, seq=7, payload=b"hi")
        self.assertEqual(raw[0], 0xA5)
        self.assertEqual(raw[1], 0x5A)
        p = FrameParser()
        frames = p.feed(raw)
        self.assertEqual(len(frames), 1)
        self.assertEqual(frames[0]["cmd"], LINK_PING)
        self.assertEqual(frames[0]["seq"], 7)
        self.assertEqual(frames[0]["payload"], b"hi")

    def test_noise_then_frame(self):
        raw = b"VT100 junk\x1b[0m" + build_frame(CH_LINK, LINK_PONG, seq=1, payload=b"")
        p = FrameParser()
        frames = p.feed(raw)
        self.assertEqual(len(frames), 1)
        self.assertEqual(frames[0]["cmd"], LINK_PONG)

    def test_bad_checksum_dropped(self):
        raw = bytearray(build_frame(CH_LINK, LINK_PING, seq=1, payload=b"x"))
        raw[-1] ^= 0xFF
        p = FrameParser()
        self.assertEqual(p.feed(bytes(raw)), [])

    def test_enter_csi_bytes(self):
        self.assertEqual(ENTER_CSI, b"\x1b[?7700h")


if __name__ == "__main__":
    unittest.main()
