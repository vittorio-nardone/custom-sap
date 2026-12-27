# Tiny Pascal

* `pmachine.asm` — P-Machine interpreter, compiled into the release ROM
* `editor.asm` / `compiler.asm` — on-board editor and compiler, linked into the TinyPascal IDE
* `pascal_compiler.py` — host cross-compiler
* examples: `src/examples/pascal/`, built into `roms/apps/*/pascal/`
* `LANGUAGE.md` — language reference

Cross-compile and run:

```bash
source .venv/bin/activate
python src/pascal/pascal_compiler.py src/examples/pascal/hello.pas -o roms/apps/current/pascal/hello.bin
./otto-sim --no-boot-tests --autorun --program roms/apps/current/pascal/hello.bin --max-cycles 5000000 --quiet
```

The IDE is an OS program: `src/os/bin/tinypascal_ide.asm` → `dist/BIN/TINYPASCAL.BIN`. Load at `0x020000` (`u020000` / `r020000`).

Regression:

```bash
python tests/pascal/run_tinypascal_suite.py --cross
python tests/pascal/compare_pascal_ide_cross.py
```
