use otto_sim::machine::Machine;
use otto_sim::rom::Roms;
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn machine() -> Machine {
    let root = root();
    let roms = Roms::load(
        &root.join("roms/system"),
        &root.join("roms/system/kernel-rom.bin"),
    )
    .unwrap();
    Machine::new(roms)
}

fn run_until_prompt(m: &mut Machine) {
    for _ in 0..4_000_000 {
        m.microstep().expect("microstep");
        if m.tx.contains(&b'>') {
            return;
        }
    }
    panic!("prompt not reached");
}

#[test]
fn random_ports_return_changing_bytes() {
    let mut m = machine();
    // LDA $6010 / STA $8500, repeated, then HLT.
    let mut code = Vec::new();
    for i in 0..8u8 {
        // customasm stores 16-bit addresses high byte first.
        code.extend_from_slice(&[0xAD, 0x60, 0x10, 0x8D, 0x85, i]);
    }
    code.push(0xFF);
    m.load_binary(&code, Some(0x8400)).unwrap();
    run_until_prompt(&mut m);
    for b in b"r\r" {
        m.push_rx(*b);
    }
    for _ in 0..2_000_000 {
        match m.microstep() {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => panic!("{e}"),
        }
    }
    let samples = &m.mem[0x8500..0x8508];
    assert!(
        samples.iter().any(|b| *b != samples[0]),
        "random port stayed constant: {samples:?}"
    );
}

#[test]
fn autorun_helloworld_quiet() {
    let root = root();
    let output = Command::new(env!("CARGO_BIN_EXE_otto-sim"))
        .current_dir(&root)
        .args([
            "--autorun",
            "--quiet",
            "--no-boot-tests",
            "--program",
            "roms/apps/current/asm/helloworld.bin",
            "--max-cycles",
            "8000000",
            "--dump-regs",
            "/tmp/otto-sim-autorun-regs.json",
        ])
        .output()
        .expect("run otto-sim");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "status {:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
        output.status.code()
    );
    assert!(
        stdout.contains("Greetings Professor Falken"),
        "missing app output:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        !stdout.contains("Otto Kernel"),
        "quiet mode leaked kernel output:\n{stdout}"
    );
    let regs = std::fs::read_to_string("/tmp/otto-sim-autorun-regs.json").unwrap();
    assert!(regs.contains("\"stop_reason\": \"completed\""), "{regs}");
}

#[test]
fn dmp_prints_registers() {
    let root = root();
    let output = Command::new(env!("CARGO_BIN_EXE_otto-sim"))
        .current_dir(&root)
        .args([
            "--autorun",
            "--quiet",
            "--no-boot-tests",
            "--program",
            "roms/apps/current/asm/wait_dmp_test.bin",
            "--max-cycles",
            "8000000",
        ])
        .output()
        .expect("run otto-sim");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "status {:?}\nstderr:\n{stderr}",
        output.status.code()
    );
    let dumps = stderr.matches("-> DMP ").count();
    assert!(dumps >= 2, "expected two DMP lines, got {dumps}:\n{stderr}");
}
