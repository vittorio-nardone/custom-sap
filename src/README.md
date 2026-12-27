# Software sources

| Path | Contents |
|------|----------|
| `kernel/` | Unified kernel ROM sources |
| `os/` | Otto OS programs (`bin/`, `games/`, `lib/`) compiled onto `dist/` |
| `pascal/` | P-Machine, on-board compiler/editor, Python cross-compiler |
| `examples/asm/` | Example assembly apps published under `roms/apps/` for F10 |
| `examples/pascal/` | Example Pascal programs published under `roms/apps/` for F10 |
| `asm/` | CustomASM rule definitions and instruction reference |
| `sim/` | Microcode simulator (`otto-sim` builds `src/sim/target/release/otto-sim`) |
| `lib/otto_link/` | Otto Link client sources (in progress) |
| `devices/vga32/` | VGA32 / OttoTerminal firmware |

Build from the repository root with `./generate-all.sh`. See the root `README.md` and `AGENTS.md`.
