# ROM and binary outputs

| Path | Contents |
|------|----------|
| `system/` | Release microcode ROMs, unified kernel+P-Machine image, `symbols.txt` |
| `selftest/` | Hardware self-test ROM from `./generate-all.sh --self-test` |
| `apps/` | Example binaries and `catalog.json` for OttoTerminal F10 |
| `apps/current/` | Examples built for the current kernel |
| `apps/v1.2.101/`, `apps/v1.3.17/` | Historical example trees for saved kernels |
| `abi/` | Kernel ABI snapshots. New snapshots also copy `dist/` |

Otto OS stick binaries live in `dist/`, not in `roms/apps/current/`.
