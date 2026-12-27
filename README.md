# Project Otto

<img src="hardware/media/otto-wip.jpg" width="300">

Project Otto, or simply Otto, is an 8-bit TTL homebrew retro computer. I call it "homebrew" because it was designed, simulated, and assembled entirely in my apartment. "Retro" because it was built using integrated circuits typically used during the 70s/80s.

The choice that heavily influenced the development effort was not to use microprocessors from that era. Instead, I opted to create a custom CPU, building its individual components with TTL integrated circuits from the 7400 series, mostly of the LS (Low-power Schottky TTL) type.

Otto is inspired by the SAP (Simple As Possible) computer, described in the book ["Digital Computer Electronics"](https://ia803000.us.archive.org/8/items/367026792DigitalComputerElectronicsAlbertPaulMalvinoAndJeraldABrownPdf1/367026792-Digital-Computer-Electronics-Albert-Paul-Malvino-and-Jerald-A-Brown-pdf%20%281%29.pdf) by Albert Paul Malvino and Jerald A. Brown (ISBN 0-02-800594-5).

This choice allowed me to understand and experience firsthand how a single assembly instruction is executed by hardware components and gave me great freedom in terms of CPU characteristics. I still implemented an instruction set not too different from the MOS 6502, to have the ability to easily port a vast library of open source software available online.

Otto is designed as a laboratory for experimenting and having fun. This is the reason for its multiple-board layout, connected to a main board that acts as a backplane and control unit.

This layout provides the ability to modify or evolve individual parts of the system. In contrast, a single board layout, although more compact, would have forced me to redesign the entire board with every change.

The microcode needed to execute assembly instructions is stored on EEPROM. Each board hosts one or more EEPROMs if necessary.

## Characteristics

* 8-bit TTL CPU (7400 family)
* 1 MHz clock frequency (software reducible to 250 KHz)
* 1 KHz debugging clock frequency (software reducible to 250 Hz)
* 6 user-accessible registers (A, X, Y, D, E, and OUT)
* 24 KB ROM
* 32 KB zero-page RAM (4 KB for stack)
* 128 KB RAM expansion (2x 64 KB pages)
* 8-bit ALU (74181) and shift register
* 8-bit data bus - 24-bit address bus - 13-bit control bus
* 2x serial/USB interface
* 3x maskable interrupt lines and 10 Hz timer interrupt

**Display and I/O (optional):** a [LilyGO TTGO VGA32](src/devices/vga32/README.md) can serve as Otto's VGA/PS/2 console over UART (115200 8N1, level shifter), with optional WiFi app upload via the `OttoTerminal` firmware. Otto Link (VT100 plus a graphics session on the same UART) is in progress. Optional **CH376S** USB mass-storage on serial port 2 (ACIA #2) is supported in the kernel (`mount` / `dir` / `load` / `save` / …); see [src/kernel/storage/README.md](src/kernel/storage/README.md) and [docs/otto-os.md](docs/otto-os.md).

## Repository map

| Path | Role |
|------|------|
| [`hardware/`](hardware/README.md) | EasyEDA projects, Gerbers, Digital simulation, photos |
| [`src/`](src/README.md) | Software sources: kernel, OS, Pascal, examples, simulator, devices |
| `dist/` | Current Otto OS USB stick image (`--ch376` mounts this directory); layout in [`docs/otto-os.md`](docs/otto-os.md) |
| [`roms/`](roms/README.md) | Generated binaries: release ROM, self-test ROM, example apps, ABI snapshots |
| [`scripts/`](scripts/README.md) | Build toolchain |
| [`tests/`](tests/README.md) | Regression suite |
| [`docs/`](docs/otto-os.md) | Otto OS and Otto Link notes |
| `generate-all.sh` | Full release build (or `--self-test` for the hardware self-test ROM) |
| `otto-sim` | Simulator launcher |
| `AGENTS.md` | Agent and developer reference (instruction set, memory map, APIs) |

## Quick start

```bash
source .venv/bin/activate
./generate-all.sh
./otto-sim
```

In an interactive session, press `Ctrl+C` to quit.

Requirements: Python 3.11 venv, Rust, and [CustomASM](https://github.com/hlorenzi/customasm) 0.14.2 (`cargo install customasm --version 0.14.2`). Microcode generation also needs the Python `intelhex` package.

Build apps only, or rebuild them for the kernel currently on Otto hardware:

```bash
./scripts/build-apps.sh --pascal
./scripts/build-apps.sh --abi v1.2.101 --pascal
```

Run the regression suite:

```bash
./tests/run.sh
```

Hardware self-test ROM (CPU, math, and float tests; no P-Machine):

```bash
./generate-all.sh --self-test
```

## Folder READMEs

* [hardware/README.md](hardware/README.md) — boards, Gerbers, simulation
* [src/README.md](src/README.md) — software layout
* [src/kernel/README.md](src/kernel/README.md) — kernel and unified ROM
* [src/os/README.md](src/os/README.md) — Otto OS programs on the stick
* [src/pascal/README.md](src/pascal/README.md) — Tiny Pascal, P-Machine, IDE
* [src/examples/README.md](src/examples/README.md) — example apps for F10 / `roms/apps`
* [src/sim/README.md](src/sim/README.md) — simulator
* [src/asm/README.md](src/asm/README.md) — instruction set definitions
* [src/devices/vga32/README.md](src/devices/vga32/README.md) — VGA32 console firmware
* [src/lib/otto_link/README.md](src/lib/otto_link/README.md) — Otto Link client (in progress)
* [roms/README.md](roms/README.md) — binary outputs
* [roms/abi/README.md](roms/abi/README.md) — kernel ABI snapshots
* [scripts/README.md](scripts/README.md) — build scripts
* [tests/README.md](tests/README.md) — tests
* [src/kernel/storage/README.md](src/kernel/storage/README.md) — CH376 USB storage

Instruction reference CSV: [`src/asm/istructions.csv`](src/asm/istructions.csv).

## Credits

* porting of the ["XMODEM/CRC Receiver for the 65C02" by Daryl Rictor & Ross Archer](https://codebase64.org/doku.php?id=base:xmodem-receive)

## License

Project Otto is released under the [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) license.
You are free to share and adapt but you can not use the material for commercial purposes.
The manufacturing and sale of assembly kits, PCBs, or complete devices based on or derived from this repository is strictly prohibited. This includes, but is not limited to, direct copies, modifications, and derivative works intended for commercial purposes.
For more information please refer to the LICENSE file.
