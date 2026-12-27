# Otto test suite

Run the full suite from the repository root:

```bash
source .venv/bin/activate
./tests/run.sh
```

The suite needs `customasm` 0.14.2 (`cargo install customasm --version 0.14.2`).

The script rebuilds the ROM and apps, builds `otto-sim`, then runs:

1. `cargo test` in `src/sim/` — microcode, boot tests, addressing, CH376, XMODEM
2. host tests in `tests/host/` — shell, USB apps, YDE post-increment, BINDEC16, CRC table alignment, Otto Link framing
3. Pascal tests in `tests/pascal/` — TinyPascal IDE suite and cross-compiler comparison
4. `tests/check_docs.py` — documentation still describes `./otto-sim` and the current test paths

Host and Pascal tests launch `./otto-sim --no-boot-tests`. `--max-cycles` counts microsteps.

Hardware checks stay manual: VGA32 console, real serial upload, and `--serial-device`.
