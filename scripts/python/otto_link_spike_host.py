#!/usr/bin/env python3
"""Host helper for VGA32 spike D/E (Otto Link framing over USB serial)."""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))

from otto_link_framing import (  # noqa: E402
    CH_LINK,
    CH_NET,
    ENTER_CSI,
    LINK_EXIT,
    LINK_PING,
    NET_HTTP_REQ,
    NET_STATUS,
    FrameParser,
    build_frame,
)


def open_serial(port: str, baud: int):
    try:
        import serial
    except ImportError as e:
        raise SystemExit("pyserial required: pip install pyserial") from e
    return serial.Serial(port, baud, timeout=0.05)


def read_frames(ser, parser: FrameParser, seconds: float) -> list[dict]:
    deadline = time.time() + seconds
    found: list[dict] = []
    while time.time() < deadline:
        chunk = ser.read(256)
        if chunk:
            # Also print printable VT100 scraps
            text = "".join(
                chr(b) if 32 <= b < 127 or b in (10, 13) else "" for b in chunk
            )
            if text:
                sys.stdout.write(text)
                sys.stdout.flush()
            found.extend(parser.feed(chunk))
        else:
            time.sleep(0.01)
    return found


def cmd_enter(ser, parser: FrameParser) -> int:
    ser.write(ENTER_CSI)
    ser.flush()
    frames = read_frames(ser, parser, 1.5)
    hellos = [f for f in frames if f["ch"] == CH_LINK and f["cmd"] == 0x01]
    print(f"\nenter: got {len(hellos)} HELLO frame(s)")
    return 0 if hellos else 1


def cmd_bang(ser, parser: FrameParser) -> int:
    """Spike D USB shortcut into Link mode."""
    ser.write(b"!")
    ser.flush()
    frames = read_frames(ser, parser, 1.0)
    print(f"\nbang: frames={frames}")
    return 0


def cmd_ping(ser, parser: FrameParser, payload: bytes) -> int:
    ser.write(build_frame(CH_LINK, LINK_PING, seq=1, payload=payload))
    ser.flush()
    frames = read_frames(ser, parser, 1.0)
    pongs = [f for f in frames if f["ch"] == CH_LINK and f["cmd"] == 0x04]
    print(f"\nping: pong_count={len(pongs)} payload={pongs[0]['payload']!r}" if pongs else "\nping: no PONG")
    return 0 if pongs else 1


def cmd_exit(ser, parser: FrameParser) -> int:
    ser.write(build_frame(CH_LINK, LINK_EXIT, seq=2, payload=b""))
    ser.flush()
    time.sleep(0.3)
    print("exit: sent LINK.EXIT")
    return 0


def cmd_net_status(ser, parser: FrameParser) -> int:
    ser.write(b"!")  # spike E enters link
    time.sleep(0.2)
    ser.reset_input_buffer()
    parser.reset()
    ser.write(build_frame(CH_NET, NET_STATUS, seq=1, payload=b""))
    ser.flush()
    frames = read_frames(ser, parser, 1.0)
    print(f"\nnet_status frames={frames}")
    return 0 if frames else 1


def cmd_net_http(ser, parser: FrameParser) -> int:
    ser.write(b"!")
    time.sleep(0.2)
    ser.reset_input_buffer()
    parser.reset()
    ser.write(build_frame(CH_NET, NET_HTTP_REQ, seq=1, payload=b""))
    ser.flush()
    frames = read_frames(ser, parser, 15.0)
    print(f"\nnet_http frames={frames}")
    return 0 if frames else 1


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--port", required=True, help="USB serial of VGA32 (spike D/E)")
    p.add_argument("--baud", type=int, default=115200)
    p.add_argument(
        "command",
        choices=["enter", "bang", "ping", "exit", "net-status", "net-http", "listen"],
    )
    p.add_argument("--payload", default="ping", help="PING payload string")
    args = p.parse_args()

    ser = open_serial(args.port, args.baud)
    time.sleep(0.3)
    parser = FrameParser()

    if args.command == "enter":
        return cmd_enter(ser, parser)
    if args.command == "bang":
        return cmd_bang(ser, parser)
    if args.command == "ping":
        return cmd_ping(ser, parser, args.payload.encode())
    if args.command == "exit":
        return cmd_exit(ser, parser)
    if args.command == "net-status":
        return cmd_net_status(ser, parser)
    if args.command == "net-http":
        return cmd_net_http(ser, parser)
    if args.command == "listen":
        print("listening 10s...")
        frames = read_frames(ser, parser, 10.0)
        print(f"\nframes={frames}")
        return 0
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
