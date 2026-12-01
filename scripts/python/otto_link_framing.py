"""Otto Link frame codec (draft) — shared by host spike tools and unit tests."""

from __future__ import annotations

SOF0 = 0xA5
SOF1 = 0x5A

CH_LINK = 0x00
CH_DISP = 0x01
CH_INPUT = 0x02
CH_NET = 0x03

LINK_HELLO = 0x01
LINK_EXIT = 0x02
LINK_PING = 0x03
LINK_PONG = 0x04
LINK_ERROR = 0x05

DISP_MODE = 0x01
DISP_CLEAR = 0x02
DISP_FB = 0x03
DISP_XOR_SPRITE = 0x04

NET_STATUS = 0x01
NET_HTTP_REQ = 0x02
NET_HTTP_RESP = 0x03

ENTER_CSI = b"\x1b[?7700h"


def xor8(data: bytes) -> int:
    x = 0
    for b in data:
        x ^= b
    return x & 0xFF


def build_frame(
    ch: int,
    cmd: int,
    seq: int,
    payload: bytes = b"",
    ver_flags: int = 0x10,
) -> bytes:
    if len(payload) > 250:
        raise ValueError("payload too long")
    hdr = bytes(
        [
            ver_flags & 0xFF,
            ch & 0xFF,
            cmd & 0xFF,
            seq & 0xFF,
            len(payload) & 0xFF,
        ]
    )
    body = hdr + payload
    return bytes([SOF0, SOF1]) + body + bytes([xor8(body)])


class FrameParser:
    def __init__(self) -> None:
        self._st = "hunt0"
        self._hdr = bytearray()
        self._payload = bytearray()
        self._len = 0
        self.last: dict | None = None

    def reset(self) -> None:
        self._st = "hunt0"
        self._hdr.clear()
        self._payload.clear()
        self._len = 0

    def feed(self, data: bytes) -> list[dict]:
        out: list[dict] = []
        for c in data:
            fr = self._byte(c)
            if fr:
                out.append(fr)
        return out

    def _byte(self, c: int) -> dict | None:
        if self._st == "hunt0":
            if c == SOF0:
                self._st = "hunt1"
            return None
        if self._st == "hunt1":
            if c == SOF1:
                self._st = "hdr"
                self._hdr.clear()
            elif c != SOF0:
                self._st = "hunt0"
            return None
        if self._st == "hdr":
            self._hdr.append(c)
            if len(self._hdr) >= 5:
                self._len = self._hdr[4]
                self._payload.clear()
                self._st = "pay"
            return None
        # pay + xor
        if len(self._payload) < self._len:
            self._payload.append(c)
            return None
        body = bytes(self._hdr) + bytes(self._payload)
        self.reset()
        if c != xor8(body):
            return None
        fr = {
            "ver_flags": body[0],
            "ch": body[1],
            "cmd": body[2],
            "seq": body[3],
            "payload": body[5:],
        }
        self.last = fr
        return fr
