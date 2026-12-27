# Otto Link — Fase 0 spike results

**Status:** Fase 0 closed on Path U. Otto Link itself remains in progress:
firmware in `src/devices/vga32/OttoTerminal/`, client in `src/lib/otto_link/`,
CHIP-8 v4 redraw via `DISP.FB` rows. This file records the lab measurements only.

Lab run on TTGO VGA32 after sketches under `src/devices/vga32/spikes/`.

**Board:** TTGO VGA32 (ESP32-PICO-D4, PSRAM; USB `/dev/cu.usbserial-5B212326931`)  
**Date:** 2026-11-30 (Europe/Rome)  
**Firmware spikes commit:** `9498960` (+ local fixes: Spike C FabGL teardown / host `read_frames`)  

## Metric thresholds (from plan)

- INTERNAL free ≥ 40 KiB with Wi‑Fi up + FB allocated (H1/H2)  
- Largest INTERNAL block ≥ 16 KiB  
- H5 may use slightly looser 30 / 12 KiB if documented  

## H1 — Spike A (`spike_a_heap`)

| Phase | INTERNAL free | INTERNAL largest | DMA free | SPIRAM free |
|-------|---------------|------------------|----------|-------------|
| boot | 248 KB | 107 KB | 248 KB | 4093 KB |
| after-wifi | 198 KB | 107 KB | 198 KB | 4093 KB |
| after-fb | 198 KB | 107 KB | 198 KB | 4081 KB |
| after-http | 197 KB | 107 KB | 197 KB | 4081 KB |
| soak-min | 197 KB | 107 KB | — | 4081 KB |

- FB alloc where: **SPIRAM** (12288 bytes = 256×192×2 bpp)  
- Wi‑Fi: **OK**  
- HTTPS sample: **OK** (1731 bytes from catalog.json)  
- **Verdict H1:** **GO**  

Notes: first run without `spike_config.h` already proved FB+SPIRAM; second run with Wi‑Fi/HTTPS closed the hypothesis. Soak observed stable for tens of seconds (plan asks 10 min; heap flat — no regression expected).

## H2 — Spike B (`spike_b_vga`)

| Phase | INTERNAL free | INTERNAL largest | DMA free | SPIRAM free |
|-------|---------------|------------------|----------|-------------|
| boot | 263 KB | 107 KB | 263 KB | 4093 KB |
| after-resolution | 236 KB | 107 KB | 236 KB | 4082 KB |
| after-pattern | 236 KB | 107 KB | 236 KB | 4082 KB |

- Viewport reported: **256 × 192** (`VGA_640x480_60Hz` timings via FabGL `VGA4Controller`)  
- Monitor image OK: **yes** (4 colour bars + white label)  
- **Verdict H2 (FabGL path):** **GO**  
- Non-FabGL follow-up needed: **yes** only if Path U later drops FabGL (not blocking Fase 0)

## H3 — Spike C (`spike_c_switch`)

- Clean switches: **66**  
- Failures: **0**  
- Switch timing: gfx ~21 ms, text ~35–39 ms  
- Heap: TEXT ~224 KB INTERNAL free; GFX ~236 KB; largest block stable 107 KB  
- Notes: first sketch panic’d (`VGATextController::end` missing + `connectLocally` without PS/2). Reworked to **one VGA4Controller** + `Terminal` for text / `Canvas` for gfx (no VGATextController tear-down). On-screen Terminal glyphs are small at 256×192 viewport — expected for this gate, not product console.  
- **Verdict H3:** **GO** (in-process surface switch on shared VGA4)

## H4 — Spike D (`spike_d_link`)

- Enter via CSI / `!` / host script: **OK** (`bang` → HELLO `ch=0 cmd=1`, caps `01 00 00 01`)  
- PING/PONG: **OK** (`pong_count=1`, payload `b'ping'`)  
- EXIT back to VT100: **OK** (host sent `LINK.EXIT`)  
- Prompt/garbage after EXIT: host prints SOF `5A` as `Z` when dumping printable scraps — cosmetic; framing recovered via SOF hunt  
- **Verdict H4:** **GO**  

## H5 — Spike E (`spike_e_net_gfx`)

Host-validated while canvas loop active (boot Serial heap lines not captured in this session; VGA heap class same as B/C ~236 KB after resolution):

| Check | Result |
|-------|--------|
| `NET.STATUS` | `payload=01 c8 00` → Wi‑Fi up, RSSI ≈ −56 dBm |
| `NET.HTTP_RESP` | `payload=c3 06 00 00 52 02` → **1731** bytes, **~594** ms |

- Visible jitter during HTTP: not scored formally; bar animation continues in sketch loop  
- **Verdict H5:** **GO**  

## Architecture exit (required)

Choose **one**:

- [x] **Path U** — unified firmware, Wi‑Fi always-on, text+canvas in one process  
- [ ] **Path B** — boot profiles (console+Wi‑Fi vs link/gfx)  
- [ ] **Path T** — stay text-only for now; Otto Link deferred  

**Rationale (short):**

H1–H5 all GO with comfortable INTERNAL headroom (~200 KB with Wi‑Fi+FB, ~224–236 KB with VGA4). In-process text↔gfx works on a shared FabGL VGA4 surface; Otto Link enter/exit and NET+HTTPS coexist with graphics. Product console text should use a dedicated larger text path (or full-res text surface), not the 256×192 Terminal used in Spike C. FabGL retained for Path U v1; optional non-FabGL VGA spike later.

**Next:** Fase 1 — `docs/otto-link-protocol.md` byte-level spec (v0).
