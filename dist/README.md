# Virtual USB stick (CH376 simulator) — Otto OS layout

When `./otto-sim` is run with `--ch376`, this directory is the FAT root.

```
dist/          ← root (/)
  BIN/                   ← PATH default (/BIN)
    EDIT.BIN MORE.BIN FCOPY.BIN REN.BIN FIND.BIN
    DEL.BIN MKDIR.BIN RMDIR.BIN DISASM.BIN TINYPASCAL.BIN
  DOCS/                  ← README.TXT GUIDE.TXT
  GAMES/                 ← HELLO.BIN HANGMAN.BIN TETRIS.BIN
  TMP/                   ← scratch
  HELLO.TXT NOTES.TXT …
```

`scripts/build-apps.sh` (current kernel) refreshes `/BIN` and `/GAMES`
from compiled apps (`CH376_COPIES`).

Override with `--ch376-dir /path/to/stick`.
