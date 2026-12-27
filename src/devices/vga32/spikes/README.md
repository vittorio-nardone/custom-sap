# Otto Link — Fase 0 spikes (VGA32)

Hardware / lab sketches to validate hypotheses in [`docs/otto-link-plan.md`](../../../docs/otto-link-plan.md)
**before** rewriting OttoTerminal.

Board: LilyGO TTGO VGA32 (ESP32-WROVER + PSRAM), same FQBN as OttoTerminal.

## Spikes

| Sketch | Hypothesis | Needs |
|--------|------------|--------|
| `spike_a_heap` | H1 Wi‑Fi + FB 256×192×2 bpp | USB Serial; optional `spike_config.h` |
| `spike_b_vga` | H2 VGA at target res | FabGL; VGA monitor |
| `spike_c_switch` | H3 text↔gfx without reboot | FabGL VGA4+Terminal (not VGATextController tear-down); USB `g`/`t`/`s` |
| `spike_d_link` | H4 VT100↔Otto Link framing | USB (+ optional Otto on UART2) |
| `spike_e_net_gfx` | H5 NET + gfx | FabGL + Wi‑Fi config |

Shared headers: `common/spike_common.h` (heap helpers, draft frame codec, CSI enter).

## Build / flash

Same toolchain as OttoTerminal (`arduino-cli`, ESP32 core **2.0.17**, FabGL for B/C/E).

```bash
./src/devices/vga32/spikes/build-spike.sh list
./src/devices/vga32/spikes/build-spike.sh spike_a_heap compile
PORT=/dev/cu.usbserial-XXXX ./src/devices/vga32/spikes/build-spike.sh spike_a_heap upload
```

Wi‑Fi (A/E):

```bash
cp src/devices/vga32/spikes/spike_config.h.example \
   src/devices/vga32/spikes/spike_a_heap/spike_config.h
# edit SSID/password
```

Open USB Serial monitor at **115200**; copy heap lines into
[`docs/otto-link-spike-results.md`](../../../docs/otto-link-spike-results.md).

## Host helpers (no board required for framing unit tests)

The USB host helper `scripts/python/otto_link_spike_host.py` needs `pyserial` (`pip install pyserial`). The simulator itself does not.

```bash
source .venv/bin/activate
python tests/host/test_otto_link_framing.py

# Against spike_d_link USB port:
python scripts/python/otto_link_spike_host.py --port /dev/cu.usbserial-XXXX bang
python scripts/python/otto_link_spike_host.py --port /dev/cu.usbserial-XXXX ping
python scripts/python/otto_link_spike_host.py --port /dev/cu.usbserial-XXXX exit
```

## Suggested order on hardware

1. **A** — numbers only (go/no-go RAM)  
2. **B** — picture + heap with VGA4 viewport  
3. **C** — ≥20 clean switches (`s` prints verdict)  
4. **D** — framing + enter/exit (host script or Otto)  
5. **E** — only if A–D look good  

## Note on FabGL vs “no FabGL”

Spike **B/C/E** use FabGL as a **pragmatic** scanout stack already known on this board.
They do **not** prove a clean-room VGA driver. If H1–H3 pass on FabGL but Path U still
wants to leave FabGL, add a follow-up spike with bitluni/I2S VGA under `spike_b_vga_nofabgl/`
after the FabGL gate.
