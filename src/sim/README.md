# Simulator

`otto-sim` is a microcode-level model of the Otto CPU. Launch it from the repository root:

```bash
./otto-sim
```

The launcher builds `src/sim/target/release/otto-sim` when needed. By default the kernel boot-test suite runs first, using `roms/selftest/kernel-rom.bin` when that image is current. Automated tests pass `--no-boot-tests`. `--max-cycles` counts microsteps.

Interactive stdin/stdout sessions quit with `Ctrl+C`. `Ctrl+]` then `q` also quits. The hotkey applies to the local terminal; `--pty` and `--serial-device` keep using minicom or the UART as the console.

## Headless

```bash
./otto-sim --no-boot-tests --autorun --program roms/apps/current/asm/prime.bin --max-cycles 5000000 --quiet
```

## USB stick

```bash
./otto-sim --no-boot-tests --ch376 --headless --input $'mount\rdir\r' --max-cycles 10000000
```

`--ch376` mounts `dist/` unless `--ch376-dir` is set.

## Serial

* `--simulate-serial` / `--pty` — virtual serial port for minicom
* `--serial-device PATH` — real UART (VGA32). Mutually exclusive with `--simulate-serial`

Full flags and memory map: `AGENTS.md`. Tests: `./tests/run.sh`.
