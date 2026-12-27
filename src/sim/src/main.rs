use otto_sim::boot_tests::{build_boot_test_rom, repo_root, run_boot_tests};
use otto_sim::cli::{autorun_command, decode_input};
use otto_sim::console::{Console, RawMode};
use otto_sim::diag::{dump_regs, print_regs};
use otto_sim::machine::Machine;
use otto_sim::pty::Pty;
use otto_sim::rom::{default_cw_dir, default_kernel, Roms};
use otto_sim::serial::SerialPort;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

struct Args {
    kernel: PathBuf,
    cw_dir: PathBuf,
    pty: bool,
    serial_device: Option<String>,
    serial_baud: u32,
    headless: bool,
    autorun: bool,
    quiet: bool,
    input: Option<String>,
    max_cycles: u64,
    diag_every: u64,
    trace_micro: bool,
    dump_regs: Option<String>,
    boot_tests: bool,
    program: Option<PathBuf>,
    address: Option<u32>,
    ch376: bool,
    ch376_dir: Option<PathBuf>,
}

struct AppTrack {
    address: u32,
    enabled: bool,
    wait_for_rx: bool,
    started: bool,
    running: bool,
    sp: u16,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        kernel: default_kernel(),
        cw_dir: default_cw_dir(),
        pty: false,
        serial_device: None,
        serial_baud: 115200,
        headless: false,
        autorun: false,
        quiet: false,
        input: None,
        max_cycles: 0,
        diag_every: 0,
        trace_micro: false,
        dump_regs: None,
        boot_tests: true,
        program: None,
        address: None,
        ch376: false,
        ch376_dir: None,
    };
    let mut it = env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--kernel" => args.kernel = PathBuf::from(it.next().ok_or("--kernel needs a path")?),
            "--cw-dir" => args.cw_dir = PathBuf::from(it.next().ok_or("--cw-dir needs a path")?),
            "--pty" | "--simulate-serial" => args.pty = true,
            "--serial-device" => {
                args.serial_device = Some(it.next().ok_or("--serial-device needs a path")?)
            }
            "--serial-baud" => {
                args.serial_baud = it
                    .next()
                    .ok_or("--serial-baud needs a number")?
                    .parse()
                    .map_err(|_| "bad --serial-baud")?
            }
            "--headless" => args.headless = true,
            "--autorun" => {
                args.autorun = true;
                args.headless = true;
            }
            "--quiet" => args.quiet = true,
            "--input" => args.input = Some(it.next().ok_or("--input needs a string")?),
            "--max-cycles" => {
                args.max_cycles = it
                    .next()
                    .ok_or("--max-cycles needs a number")?
                    .parse()
                    .map_err(|_| "bad --max-cycles")?
            }
            "--diag-every" => {
                args.diag_every = it
                    .next()
                    .ok_or("--diag-every needs a number")?
                    .parse()
                    .map_err(|_| "bad --diag-every")?
            }
            "--trace-micro" => args.trace_micro = true,
            "--dump-regs" => args.dump_regs = Some(it.next().ok_or("--dump-regs needs a path")?),
            "--no-boot-tests" => args.boot_tests = false,
            "--program" => {
                args.program = Some(PathBuf::from(it.next().ok_or("--program needs a path")?))
            }
            "--address" => {
                let raw = it.next().ok_or("--address needs a value")?;
                args.address = Some(parse_addr(&raw)?);
            }
            "--ch376" => args.ch376 = true,
            "--ch376-dir" => {
                args.ch376 = true;
                args.ch376_dir = Some(PathBuf::from(it.next().ok_or("--ch376-dir needs a path")?));
            }
            "--help" | "-h" => {
                eprintln!(
                    "otto-sim [--pty|--simulate-serial] [--serial-device PATH] [--serial-baud N] [--headless] [--autorun] [--quiet] [--input STR] [--kernel PATH] [--cw-dir DIR] [--program FILE] [--address ADDR] [--ch376] [--ch376-dir DIR] [--max-cycles N] [--diag-every N] [--trace-micro] [--dump-regs FILE] [--no-boot-tests]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if args.pty && args.serial_device.is_some() {
        return Err("cannot use both --pty and --serial-device".into());
    }
    if args.autorun && args.program.is_none() {
        return Err("--autorun requires --program".into());
    }
    Ok(args)
}

fn parse_addr(raw: &str) -> Result<u32, String> {
    let parsed = if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16)
    } else {
        raw.parse()
    };
    parsed.map_err(|_| format!("bad address {raw}"))
}

fn default_ch376_dir() -> PathBuf {
    for candidate in ["dist", "../dist", "../../dist"] {
        let path = PathBuf::from(candidate);
        if path.is_dir() {
            return path;
        }
    }
    PathBuf::from("dist")
}

fn resolve_rom_paths(args: &mut Args) {
    if args.kernel.exists() && args.cw_dir.exists() {
        return;
    }
    for prefix in ["..", "../.."] {
        let parent_kernel = PathBuf::from(prefix).join(&args.kernel);
        let parent_cw = PathBuf::from(prefix).join(&args.cw_dir);
        if parent_kernel.exists() && parent_cw.exists() {
            args.kernel = parent_kernel;
            args.cw_dir = parent_cw;
            return;
        }
    }
}

fn file_stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn open_console(args: &Args) -> Result<Console, String> {
    if let Some(path) = args.serial_device.as_deref() {
        let port = SerialPort::open(path, args.serial_baud)
            .map_err(|e| format!("cannot open serial {path}: {e}"))?;
        eprintln!("-> ACIA on serial {} @ {} 8N1", port.path, port.baud);
        return Ok(Console::Serial(port));
    }
    if args.pty {
        let port = Pty::open().map_err(|e| format!("cannot open PTY: {e}"))?;
        eprintln!("-> serial PTY {}", port.slave_path);
        eprintln!("-> minicom -D {} -b 115200", port.slave_path);
        return Ok(Console::Pty(port));
    }
    let stdin = !args.headless;
    let raw = if stdin {
        RawMode::stdin().map_err(|e| format!("cannot set terminal mode: {e}"))?
    } else {
        RawMode::idle()
    };
    Ok(Console::Terminal {
        stdin,
        raw,
        escape: Default::default(),
    })
}

fn queue_bytes(machine: &mut Machine, bytes: &[u8], keyboard: bool) {
    for b in bytes {
        if keyboard {
            machine.push_key(*b);
        } else {
            machine.push_rx(*b);
        }
    }
}

fn maybe_dmp(machine: &mut Machine, last_dmp: &mut u64) {
    if machine.cycles > 0 {
        let delta = machine.cycles.saturating_sub(*last_dmp);
        eprintln!(
            "-> DMP CY:{delta:06X} PC:{:06X} MAR:{:06X} IR:{:02X} A:{:02X} X:{:02X} Y:{:02X} D:{:02X} E:{:02X} OUT:{:02X} SP:{:04X} C:{} Z:{} N:{} O:{}",
            machine.pc,
            machine.mar,
            0xF7,
            machine.a,
            machine.x,
            machine.y,
            machine.d,
            machine.e,
            machine.out,
            machine.sp,
            machine.c as u8,
            machine.z as u8,
            machine.n as u8,
            machine.o as u8,
        );
        *last_dmp = machine.cycles;
    }
}

fn update_track(track: &mut AppTrack, machine: &Machine) {
    if !machine.instruction_boundary() {
        return;
    }
    if track.wait_for_rx && !machine.rx_pending() {
        track.enabled = true;
        track.wait_for_rx = false;
    }
    if track.enabled && !track.running && !track.started && machine.pc >= track.address {
        track.running = true;
        track.started = true;
        track.sp = machine.sp;
    } else if track.running && machine.pc < track.address && machine.sp > track.sp {
        track.running = false;
    }
}

fn main() {
    let mut args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("otto-sim: {e}");
            std::process::exit(2);
        }
    };
    resolve_rom_paths(&mut args);

    if args.boot_tests {
        let root = match repo_root() {
            Ok(root) => root,
            Err(e) => {
                eprintln!("otto-sim: {e}");
                std::process::exit(2);
            }
        };
        eprintln!("-> boot tests");
        let rom = match build_boot_test_rom(&root) {
            Ok(rom) => rom,
            Err(e) => {
                eprintln!("otto-sim: {e}");
                std::process::exit(2);
            }
        };
        match run_boot_tests(&args.cw_dir, &rom) {
            Ok(cycles) => eprintln!("-> boot tests passed ({cycles} cycles)"),
            Err(e) => {
                eprintln!("otto-sim: {e}");
                std::process::exit(1);
            }
        }
    }

    let roms = match Roms::load(&args.cw_dir, &args.kernel) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("otto-sim: {e}");
            std::process::exit(2);
        }
    };
    let mut machine = Machine::new(roms);
    if args.ch376 {
        let dir = args.ch376_dir.clone().unwrap_or_else(default_ch376_dir);
        if let Err(e) = machine.attach_ch376(&dir) {
            eprintln!("otto-sim: {e}");
            std::process::exit(2);
        }
        eprintln!("-> CH376 stick {}", dir.display());
    }
    let mut load_address = args.address.unwrap_or(0x8400);
    if let Some(program) = args.program.as_ref() {
        let data = match fs::read(program) {
            Ok(data) => data,
            Err(e) => {
                eprintln!("otto-sim: {}: {e}", program.display());
                std::process::exit(2);
            }
        };
        match machine.load_binary(&data, args.address) {
            Ok(addr) => {
                load_address = addr;
                eprintln!("-> loaded {} at {addr:#08X}", program.display());
            }
            Err(e) => {
                eprintln!("otto-sim: {e}");
                std::process::exit(2);
            }
        }
    } else if args.address.is_some() {
        eprintln!("otto-sim: --address requires --program");
        std::process::exit(2);
    }

    let mut console = match open_console(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("otto-sim: {e}");
            std::process::exit(2);
        }
    };

    if args.autorun {
        queue_bytes(&mut machine, &autorun_command(load_address), true);
    }
    if let Some(raw) = args.input.as_deref() {
        match decode_input(raw) {
            Ok(bytes) => queue_bytes(&mut machine, &bytes, true),
            Err(e) => {
                eprintln!("otto-sim: {e}");
                std::process::exit(2);
            }
        }
    }

    let mut track = AppTrack {
        address: load_address,
        enabled: !args.autorun,
        wait_for_rx: args.autorun,
        started: false,
        running: false,
        sp: 0,
    };

    if !args.headless {
        eprintln!("-> Otto microcode simulator");
        if console.interactive_hotkeys() {
            eprintln!("-> Ctrl+C to quit");
        }
        print_regs(&machine);
    }

    let watch = args.program.is_some() && !args.headless;
    let mut stamp = args.program.as_ref().and_then(|p| file_stamp(p));
    let mut next_watch = Instant::now() + Duration::from_millis(200);

    let mut exit_code = 0;
    let mut pending_tx: Vec<u8> = Vec::new();
    let mut last_dmp = 0u64;
    let mut dmp_pending = false;
    let reason = loop {
        match console.read_available() {
            Ok(bytes) => {
                queue_bytes(&mut machine, &bytes, console.keyboard());
                if console.quit_requested() {
                    break "quit";
                }
            }
            Err(e) => {
                eprintln!("otto-sim: console read: {e}");
                exit_code = 2;
                break "error";
            }
        }

        // At T=0 the IR still holds the opcode that just finished. Print once,
        // then ignore the same boundary until the next fetch replaces IR.
        if machine.instruction_boundary()
            && machine.ir == 0xF7
            && machine.cycles > 0
            && !dmp_pending
        {
            maybe_dmp(&mut machine, &mut last_dmp);
            dmp_pending = true;
        } else if !machine.instruction_boundary() || machine.ir != 0xF7 {
            dmp_pending = false;
        }
        if args.autorun || args.quiet {
            update_track(&mut track, &machine);
        }

        match machine.microstep() {
            Ok(true) => {}
            Ok(false) => break "halted",
            Err(e) => {
                eprintln!("otto-sim: {e}");
                print_regs(&machine);
                exit_code = 2;
                break "error";
            }
        }

        if !machine.tx.is_empty() {
            let show = !args.quiet || track.running;
            if show {
                pending_tx.extend(machine.tx.drain(..));
            } else {
                machine.tx.clear();
            }
        }
        if !pending_tx.is_empty() {
            match console.write_some(&pending_tx) {
                Ok(n) => {
                    pending_tx.drain(..n);
                }
                Err(e) => {
                    eprintln!("otto-sim: console write: {e}");
                    exit_code = 2;
                    break "error";
                }
            }
        }

        if args.trace_micro {
            print_regs(&machine);
        } else if args.diag_every > 0 && machine.cycles % args.diag_every == 0 {
            print_regs(&machine);
        }

        if args.autorun && track.started && !track.running && machine.instruction_boundary() {
            break "completed";
        }

        if args.max_cycles > 0 && machine.cycles >= args.max_cycles {
            exit_code = 1;
            break "timeout";
        }

        if watch && Instant::now() >= next_watch {
            next_watch = Instant::now() + Duration::from_millis(200);
            if let Some(program) = args.program.as_ref() {
                let now = file_stamp(program);
                if now.is_some() && now != stamp {
                    match fs::read(program).and_then(|data| {
                        machine
                            .load_binary(&data, args.address)
                            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
                    }) {
                        Ok(addr) => {
                            eprintln!(
                                "-> file {} changed, reloaded at {addr:#08X}",
                                program.display()
                            );
                            stamp = now;
                        }
                        Err(e) => eprintln!("otto-sim: reload {}: {e}", program.display()),
                    }
                }
            }
        }

        // Keep an interactive session from spinning a core while the prompt is idle.
        if console.interactive() && !machine.rx_pending() && machine.cycles % 64 == 0 {
            thread::sleep(Duration::from_micros(50));
        }
    };

    // Finish bytes already accepted from the ACIA before reporting the stop.
    while !pending_tx.is_empty() {
        match console.write_some(&pending_tx) {
            Ok(0) => thread::sleep(Duration::from_millis(1)),
            Ok(n) => {
                pending_tx.drain(..n);
            }
            Err(_) => break,
        }
    }
    let _ = io::stdout().flush();
    drop(console);

    if !args.quiet {
        eprintln!("-> stop: {reason}");
        if !args.headless {
            print_regs(&machine);
        }
    }
    if let Some(path) = args.dump_regs.as_deref() {
        if let Err(e) = dump_regs(path, &machine, reason) {
            eprintln!("otto-sim: dump-regs: {e}");
            exit_code = 2;
        } else {
            eprintln!("-> registers dumped to {path}");
        }
    }
    std::process::exit(exit_code);
}
