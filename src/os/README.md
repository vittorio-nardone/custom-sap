# Otto OS

Sources for the programs that ship on the USB stick.

* `bin/` — `/BIN` tools: EDIT, MORE, FCOPY, REN, FIND, DEL, MKDIR, RMDIR, DISASM, TINYPASCAL
* `games/` — `/GAMES`: HELLO, HANGMAN, TETRIS
* `lib/os_lib.asm` — shared helpers included by `/BIN` apps

`./scripts/build-apps.sh` writes uppercase OT-headered binaries into `dist/BIN` and `dist/GAMES`. The simulator mounts `dist/` when started with `--ch376`.

Kernel shell commands and stick layout: [`docs/otto-os.md`](../../docs/otto-os.md).
