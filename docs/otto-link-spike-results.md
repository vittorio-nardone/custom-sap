# Otto Link — Fase 0 spike results

Fill this in after running sketches under `devices/vga32/spikes/`.  
Template only — replace placeholders with real numbers from USB Serial logs.

**Board:** TTGO VGA32 (rev ___ )  
**Date:** ___ (Europe/Rome)  
**Firmware spikes commit:** ___  

## Metric thresholds (from plan)

- INTERNAL free ≥ 40 KiB with Wi‑Fi up + FB allocated (H1/H2)  
- Largest INTERNAL block ≥ 16 KiB  
- H5 may use slightly looser 30 / 12 KiB if documented  

## H1 — Spike A (`spike_a_heap`)

| Phase | INTERNAL free | INTERNAL largest | DMA free | SPIRAM free |
|-------|---------------|------------------|----------|-------------|
| boot | | | | |
| after-wifi | | | | |
| after-fb | | | | |
| after-http | | | | |
| soak-min | | | | |

- FB alloc where: SPIRAM / INTERNAL / FAIL  
- Wi‑Fi: OK / FAIL  
- HTTPS sample: OK / FAIL / skipped  
- **Verdict H1:** GO / NO-GO  

## H2 — Spike B (`spike_b_vga`)

| Phase | INTERNAL free | INTERNAL largest | DMA free | SPIRAM free |
|-------|---------------|------------------|----------|-------------|
| boot | | | | |
| after-resolution | | | | |
| after-pattern | | | | |

- Viewport reported: ___ × ___  
- Monitor image OK: yes / no  
- **Verdict H2 (FabGL path):** GO / NO-GO  
- Non-FabGL follow-up needed: yes / no  

## H3 — Spike C (`spike_c_switch`)

- Clean switches: ___  
- Failures: ___  
- Notes (PS/2, freeze, heap collapse): ___  
- **Verdict H3:** GO / NO-GO → if NO-GO prefer Path B (reboot profiles)

## H4 — Spike D (`spike_d_link`)

- Enter via CSI / `!` / host script: OK / FAIL  
- PING/PONG: OK / FAIL  
- EXIT back to VT100: OK / FAIL  
- Prompt/garbage after EXIT: clean / dirty  
- **Verdict H4:** GO / NO-GO  

## H5 — Spike E (`spike_e_net_gfx`)

| Phase | INTERNAL free | largest | HTTP bytes | HTTP ms |
|-------|---------------|---------|------------|---------|
| after-vga | | | — | — |
| after-wifi | | | — | — |
| after-http | | | | |

- Visible jitter during HTTP: none / mild / bad  
- **Verdict H5:** GO / NO-GO  

## Architecture exit (required)

Choose **one**:

- [ ] **Path U** — unified firmware, Wi‑Fi always-on, text+canvas in one process  
- [ ] **Path B** — boot profiles (console+Wi‑Fi vs link/gfx)  
- [ ] **Path T** — stay text-only for now; Otto Link deferred  

**Rationale (short):**

___

**Next:** only after this exit — Fase 1 `docs/otto-link-protocol.md` byte-level spec.
