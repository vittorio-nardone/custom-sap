# Kernel

The kernel and TinyPascal P-Machine share one 24 KB ROM (`0x0000`–`0x5FFF`).

* Entry / boot: `kernel.asm`
* RAM map: `memmap.asm` (`0x8000`–`0x83FF`)
* Build flags: `build_config.asm` (`BUILD_SELFTEST`)
* Word shell: `shell.asm`
* USB storage: `storage/` — see `storage/README.md`
* Generated symbols: `symbols.asm` (do not edit by hand)

Release build:

```bash
source .venv/bin/activate
./generate-all.sh
```

Hardware self-test ROM (tests included, P-Machine omitted, output in `roms/selftest/`):

```bash
./generate-all.sh --self-test
```

After flashing EEPROMs, save an ABI snapshot with `./scripts/save-kernel-abi.sh`. Snapshots live in `roms/abi/`.
