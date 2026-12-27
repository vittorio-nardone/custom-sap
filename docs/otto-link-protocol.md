# Otto Link protocol — v0

Byte-level specification after Fase 0 exit (**Path U**).  
Normative for firmware VGA32 + Otto clients. Spike framing in
`scripts/python/otto_link_framing.py` and `src/devices/vga32/spikes/common/spike_common.h`
matches this document unless noted.

**Status:** in progress. v0 spec frozen after Path U; firmware and Otto clients are still being completed.  
Firmware lives in `src/devices/vga32/OttoTerminal/`. Otto client sources live in `src/lib/otto_link/`.  
**Transport:** Otto ACIA #1 ↔ VGA32 UART, **115200 8N1**.  
**Default mode:** VT100 console (unchanged shell / XMODEM behaviour).  
**Link mode:** binary frames only on the same wire after negotiated enter.

---

## 1. Mode switching

### 1.1 Enter Link (from VT100)

Otto (or host) sends private-mode CSI:

```text
ESC [ ? 7700 h
```

Bytes: `1B 5B 3F 37 37 30 30 68`

VGA32:

1. Stops treating the stream as VT100 (bridge may pause echo of raw binary).
2. Sends `LINK.HELLO` (see §3).
3. Accepts only Otto Link frames until exit.

Lab shortcut (spikes only, **not** normative): USB byte `!` may enter Link.

### 1.2 Exit Link

Otto sends frame `LINK.EXIT` (`CH=LINK`, `CMD=0x02`, empty payload).  
VGA32 returns to VT100 bridging and should not leave residual Link bytes in the
text stream. Recovery if desync: SOF hunt (`A5 5A`) while in Link; after EXIT,
VT100 parser resumes.

There is **no** CSI exit; EXIT is Link-only.

---

## 2. Frame format

All multi-byte integers in payloads are **little-endian** unless stated.

```text
Offset  Size  Field
0       1     SOF0 = 0xA5
1       1     SOF1 = 0x5A
2       1     VER/FLAGS
3       1     CH      (channel)
4       1     CMD     (command within channel)
5       1     SEQ     (sequence, free-running per peer)
6       1     LEN     (payload length, 0..250)
7       LEN   PAYLOAD
7+LEN   1     XOR     (checksum)
```

**XOR** covers bytes from `VER/FLAGS` through the last payload byte
(i.e. `5 + LEN` bytes starting at offset 2). SOF bytes are **not** included.

### 2.1 VER/FLAGS

| Bits | Meaning |
|------|---------|
| 7:4 | Protocol major version. v0 uses `0x1` → high nibble `1` |
| 3:0 | Flags (v0: all 0) |

v0 wire value: **`0x10`**.

Receivers SHOULD ignore unknown flag bits if major version matches.  
Major ≠ 1 → reply `LINK.ERROR` (or drop) and do not execute CMD.

### 2.2 Channels (`CH`)

| Value | Name | Role |
|-------|------|------|
| `0x00` | LINK | Session, caps, ping, errors |
| `0x01` | DISP | Display / framebuffer |
| `0x02` | INPUT | Keys (and future mouse) |
| `0x03` | NET | Wi‑Fi / HTTP proxy |

### 2.3 Sequence (`SEQ`)

8-bit counter. Each peer increments on every frame it **sends**.  
Not used for retransmission in v0; useful for logs and matching PING/PONG.

### 2.4 Maximum size

`LEN ≤ 250` → frame ≤ 2 + 5 + 250 + 1 = **258** bytes.

---

## 3. Channel LINK (`0x00`)

| CMD | Name | Dir | Payload |
|-----|------|-----|---------|
| `0x01` | HELLO | VGA32 → Otto | caps (see below) |
| `0x02` | EXIT | Otto → VGA32 | empty |
| `0x03` | PING | either | opaque 0..250 echo |
| `0x04` | PONG | reply | same payload as PING |
| `0x05` | ERROR | either | `code:u8` + optional ASCII |

### 3.1 HELLO caps (4 bytes, v0)

| Offset | Field |
|--------|-------|
| 0 | `caps0` bitmask |
| 1 | `caps1` (reserved 0) |
| 2 | `fb_w_div8` — logical width / 8 (v0: `256/8 = 32` → **not** in spike HELLO; see note) |
| 3 | `fb_h_div8` — logical height / 8 (v0: `192/8 = 24`) |

**Spike HELLO used:** `01 00 00 01` (minimal “alive” / NET bit).  
**Normative v0 HELLO** (implement in Fase 2):

```text
caps0:
  bit0 = DISP canvas
  bit1 = INPUT keys
  bit2 = NET
  bit3 = XOR_SPRITE
  bits4–7 = 0

byte1 = 0x00
byte2 = 32   # 256/8
byte3 = 24   # 192/8
```

Example HELLO payload: `0D 00 20 18` (DISP|INPUT|NET|XOR_SPRITE + 256×192).

### 3.2 ERROR codes (v0)

| Code | Meaning |
|------|---------|
| `0x01` | Bad XOR / truncated |
| `0x02` | Unknown CH/CMD |
| `0x03` | LEN / payload invalid |
| `0x04` | Busy / not in expected mode |
| `0x05` | Unsupported version |

---

## 4. Channel DISP (`0x01`)

Logical canvas **256×192**, **2 bpp** (4 colours), palette index 0..3.  
Physical scanout may scale to VGA 640×480 (as in spikes).

| CMD | Name | Dir | Payload |
|-----|------|-----|---------|
| `0x01` | MODE | Otto → VGA32 | `mode:u8` |
| `0x02` | CLEAR | Otto → VGA32 | `color:u8` (0..3) |
| `0x03` | FB | Otto → VGA32 | dirty rectangle chunk (below) |
| `0x04` | XOR_SPRITE | Otto → VGA32 | CHIP-8 sprite (below) |
| `0x05` | PALETTE | Otto → VGA32 | optional 4× RGB222 (v0 optional) |
| `0x80` | ACK | VGA32 → Otto | `cmd:u8` `status:u8` (optional in v0) |

### 4.1 MODE

| Value | Meaning |
|-------|---------|
| `0` | Return emphasis to text surface (Link may stay up; product may EXIT instead) |
| `1` | Show graphics canvas full screen |

Path U: MODE 1 shows canvas; shell UX returns via `LINK.EXIT` or MODE 0 per firmware policy (document in Fase 2).

### 4.2 CLEAR

Fill entire logical FB with `color` (low 2 bits).

### 4.3 FB (framebuffer chunk)

```text
x:u8  y:u8  w:u8  h:u8  pixels...
```

- `x`, `y`, `w`, `h` in **pixels**; `x+w ≤ 256`, `y+h ≤ 192`.  
- `w` must be a multiple of **4** (2 bpp packing).  
- `pixels`: row-major, each byte = 4 pixels (2 bits each, MSB = leftmost).  
- Max payload 250 → max `4 + floor((250-4))` pixel bytes; sender splits large rects.

### 4.4 XOR_SPRITE (CHIP-8)

```text
x:u8  y:u8  n:u8  rows[n]
```

- `n` = number of sprite rows (1..15 typical CHIP-8; allow 1..32).  
- Each `rows[i]` is 8 horizontal pixels (MSB left), XOR’d into the 2 bpp FB
  (collision / wrap policy: CHIP-8 classic wrap optional — v0: **clip** at edges).  
- VGA32 MAY report collision in optional ACK status bit0 = collision.

---

## 5. Channel INPUT (`0x02`)

| CMD | Name | Dir | Payload |
|-----|------|-----|---------|
| `0x01` | KEY | VGA32 → Otto | `vkey:u8` `down:u8` |
| `0x02` | KEY_ASCII | VGA32 → Otto | `ascii:u8` `down:u8` (optional) |

- `down`: `1` = press, `0` = release.  
- `vkey`: FabGL / PS/2 virtual key code low byte, or a small Otto-defined map
  (CHIP-8 hex keypad remap is app-side).  
- While in Link+gfx, PS/2 should prefer INPUT frames over injecting VT100.

---

## 6. Channel NET (`0x03`)

Validated in Spike E (H5 GO). Available in text and graphics when Wi‑Fi up.

| CMD | Name | Dir | Payload |
|-----|------|-----|---------|
| `0x01` | STATUS | either | request empty; response below |
| `0x02` | HTTP_REQ | Otto → VGA32 | request (below) |
| `0x03` | HTTP_RESP | VGA32 → Otto | response chunk / summary |

### 6.1 STATUS response (3 bytes, as spike)

```text
up:u8       # 0/1
rssi:u8     # WiFi.RSSI() truncated to u8 (signed interpretation)
flags:u8    # bit0 reserved
```

### 6.2 HTTP_REQ (v0 minimal)

Spike accepted empty payload = use firmware default URL.  
Normative v0:

```text
flags:u8    # bit0 = HTTPS insecure OK (lab)
url: ASCII  # remainder, no NUL required if LEN marks end; max 249 after flags
```

If `LEN==0`, VGA32 MAY use configured catalog URL (OttoTerminal-compatible).

### 6.3 HTTP_RESP (v0 summary + optional chunks)

**Summary (spike / v0 required):**

```text
bytes:u32   # total bytes read (capped by firmware)
ms:u16      # elapsed
```

**Future chunked body** (optional, CMD still `0x03` with flags):

```text
flags:u8    # bit0 = more follows
seq:u8
data...
```

v0 clients may ignore chunks and use summary only.

---

## 7. Handshake examples (hex)

### 7.1 Enter + HELLO (spike-shaped)

Otto → VGA32 (VT100):

```text
1B 5B 3F 37 37 30 30 68
```

VGA32 → Otto HELLO (`VER=0x10`, `CH=0`, `CMD=1`, `SEQ=1`, caps `01 00 00 01`):

```text
Body: 10 00 01 01 04 01 00 00 01
XOR:  10^00^01^01^04^01^00^00^01 = 0x14
Frame:
A5 5A 10 00 01 01 04 01 00 00 01 14
```

### 7.2 PING / PONG

PING payload `70 69 6E 67` (`"ping"`), `SEQ=1`:

```text
Body: 10 00 03 01 04 70 69 6E 67
XOR:  10^00^03^01^04^70^69^6E^67 = 0x06
A5 5A 10 00 03 01 04 70 69 6E 67 06
```

PONG: same CH/CMD=`0x04`, same payload, VGA32’s next SEQ.

### 7.3 EXIT

```text
Body: 10 00 02 02 00
XOR:  10^00^02^02^00 = 0x10
A5 5A 10 00 02 02 00 10
```

### 7.4 XOR_SPRITE (CHIP-8 example)

Draw 1-row sprite `0xF0` at (10, 20), `SEQ=5`:

```text
Payload: 0A 14 01 F0
Body: 10 01 04 05 04 0A 14 01 F0
```

(Compute XOR when implementing; include in tests.)

---

## 8. State machine (VGA32)

```text
          CSI ?7700h / (lab !)
   VT100 ----------------------> LINK
     ^                             |
     |         LINK.EXIT           |
     +-----------------------------+
```

In LINK:

- Parse frames with SOF hunt; bad XOR → discard, stay in hunt (optional ERROR).  
- DISP/INPUT/NET handled per tables.  
- Unknown CMD → ERROR `0x02`.

In VT100:

- Binary `A5` alone is not enter; only CSI (or product-defined UI).  
- Link frames must not be injected without enter.

---

## 9. Otto side

Client helpers live in `src/lib/otto_link/` and are included by apps:

1. `otto_link_enter` — send CSI, wait HELLO (timeout).  
2. `otto_link_tx` / `otto_link_poll` — build frame / SOF parser.  
3. `otto_link_exit` — EXIT + drain.  
4. CHIP-8 v4 replaces VT100 redraw with `DISP.CLEAR` plus one `DISP.FB` row per CHIP-8 line. `XOR_SPRITE` remains in this spec for firmware compatibility.

---

## 10. Out of scope for v0

- Audio, mouse, raw TCP sockets.  
- 640×480 multi-bpp framebuffer over the wire.  
- Full xterm VT100 in Link mode.  
- Guaranteed delivery / sliding window (use SEQ for debug only).

---

## 11. Change control

| Version | Date | Notes |
|---------|------|-------|
| v0 | 2026-11-30 | Frozen after Path U Fase 0 exit |

Incompatible wire changes bump VER major nibble and require HELLO renegotiation.
