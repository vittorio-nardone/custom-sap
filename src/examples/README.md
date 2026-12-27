# Examples

Assembly examples live in `asm/`. Pascal examples live in `pascal/`. They are **not** Otto OS stick programs.

`./scripts/build-apps.sh` compiles assembly examples to `roms/apps/current/asm/`. `./scripts/build-apps.sh --pascal` also compiles `pascal/*.pas` to `roms/apps/current/pascal/`. OttoTerminal F10 reads only `roms/apps/catalog.json` and those example trees.

CHIP-8, Brainfuck, Queens, and Prime stay examples. CHIP-8 is not promoted to the OS stick in this layout.
