# Otto OS v0.1

CP/M-inspired split: a **light kernel shell** (monitor + USB navigate + PATH/exec)
and **transient apps** on the USB stick under `/BIN`.

## Kernel builtins (ROM)

- System: `help`, `ver`, `cls`, `path`
- Memory monitor: `addr`, `dump`, `peek`, `poke`, `fill`, `copy`, `call`
- Ingress: `upload`, `load`, `save`
- USB: `mount`, `umount`, `dir`, `cd`
- Run: `exec` / bare `name` → `NAME.BIN` in CWD, then each `PATH` dir

Default after boot: `PATH=/BIN`.

Memory-facing commands stay in ROM so they do not overwrite App RAM (`0x8400`)
by loading a tool over the subject.

## Stick layout

```
/BIN      EDIT MORE FCOPY REN FIND DEL MKDIR RMDIR DISASM TINYPASCAL
/DOCS     README.TXT GUIDE.TXT
/GAMES    HELLO HANGMAN TETRIS
/TMP      scratch
```

Current stick image: `dist/`. Simulator `--ch376` mounts that directory.

Apps load at **`0x8400`** (TPA), except `DISASM` / TinyPascal IDE (`0x020000` via OT).

## Tests

```bash
source .venv/bin/activate
./tests/run.sh
```

The Otto OS checks themselves are `tests/host/test_shell_mount_dir.py` and `tests/host/test_otto_os.py`.
