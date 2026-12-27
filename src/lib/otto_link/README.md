# Otto Link — shared app library (approach A)

**Status:** in progress. Path U. Firmware lives in OttoTerminal; this directory is the Otto client.

Single source of truth for the Otto-side Otto Link v0 client.  
Apps `#include` these sources; nothing is baked into the kernel ROM (avoids ABI churn).
CHIP-8 v4 (`src/examples/asm/chip8-v4.asm`) draws with `DISP.FB` rows.

**Spec:** [`docs/otto-link-protocol.md`](../../../docs/otto-link-protocol.md)

## Files

| File | Role |
|------|------|
| `otto_link_consts.asm` | Wire constants + workspace at `OL_BASE` (0xEC00) |
| `otto_link.asm` | Framing, enter/exit, poll, ping, DISP helpers, selftest |

## Usage

```assembly
#include "../../asm/ruledef.asm"
#include "../../kernel/symbols.asm"
#include "../../lib/otto_link/otto_link_consts.asm"

#bankdef ram { #addr 0x8400, #size 0x6C00, #outp 0 }
#bank ram
    ; ... app code using otto_link_* and OL_* ...
#include "../../lib/otto_link/otto_link.asm"
```

Include **consts at the top**, **code at the end** of `#bank ram` (same pattern as `src/os/lib/os_lib.asm`). The example paths above are for sources in `src/examples/asm/`.

## API (Carry = success unless noted)

| Routine | Purpose |
|---------|---------|
| `otto_link_init` | Reset SEQ/parser/flags |
| `otto_link_enter` | Send `CSI ?7700h`, wait `LINK.HELLO` |
| `otto_link_exit` | Send `LINK.EXIT`, clear session |
| `otto_link_tx` | Send frame from `OL_CH` / `OL_CMD` / `OL_LEN` / `OL_PAYLOAD` |
| `otto_link_poll` | Drain ACIA RX into parser; C=1 if frame ready |
| `otto_link_ping` | `LINK.PING` + wait `PONG` |
| `otto_link_disp_mode` | A = mode → `DISP.MODE` |
| `otto_link_disp_clear` | A = color → `DISP.CLEAR` |
| `otto_link_selftest` | Offline XOR check vs protocol example (`"ping"` → XOR `0x26`) |

Workspace occupies roughly `0xEC00`–`0xEE22` (payload + TX buffer). Change `OL_BASE` in `otto_link_consts.asm` if needed.

## Smoke test

```bash
source .venv/bin/activate
./scripts/build-apps.sh src/examples/asm/otto_link_smoke.asm
./otto-sim --no-boot-tests --autorun --program roms/apps/current/asm/otto_link_smoke.bin \
  --max-cycles 5000000 --quiet
```

Without a VGA32 Link peer: expects `selftest XOR: PASS` and `PASS (offline selftest)`.  
With OttoTerminal Link on ACIA #1: also HELLO / PONG / EXIT live path.

## Versioning

Protocol version is the VER nibble in frames (`0x10` = v0) and `docs/otto-link-protocol.md`.  
All Link apps must rebuild against this tree after protocol changes — do not fork framing inside an app.
