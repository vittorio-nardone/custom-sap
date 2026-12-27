use otto_sim::ch376::Ch376;
use otto_sim::machine::Machine;
use otto_sim::rom::Roms;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn send(dev: &mut Ch376, bytes: &[u8]) {
    for b in bytes {
        dev.write_data(*b);
    }
}

fn drain(dev: &mut Ch376) -> Vec<u8> {
    let mut out = Vec::new();
    while dev.read_status() & 0x01 != 0 {
        out.push(dev.read_data());
    }
    out
}

fn cmd(dev: &mut Ch376, op: u8) {
    send(dev, &[0x57, 0xAB, op]);
}

#[test]
fn ch376_mounts_and_reads_hello() {
    let mut dev = Ch376::open(&root().join("roms/sim/ch376")).unwrap();
    cmd(&mut dev, 0x31);
    assert_eq!(drain(&mut dev), vec![0x14]);

    cmd(&mut dev, 0x2F);
    send(&mut dev, b"/HELLO.TXT\0");
    cmd(&mut dev, 0x32);
    assert_eq!(drain(&mut dev), vec![0x51, 0x14]);

    cmd(&mut dev, 0x3A);
    send(&mut dev, &[16, 0]);
    assert_eq!(drain(&mut dev), vec![0x1D]);
    cmd(&mut dev, 0x27);
    let payload = drain(&mut dev);
    assert_eq!(payload[0] as usize, payload.len() - 1);
    assert_eq!(&payload[1..], b"Hello from Otto!");
}

fn boot_with_stick() -> Machine {
    let root = root();
    let roms = Roms::load(
        &root.join("roms/system"),
        &root.join("roms/system/kernel-rom.bin"),
    )
    .unwrap();
    let mut m = Machine::new(roms);
    m.attach_ch376(&root.join("roms/sim/ch376")).unwrap();
    m
}

fn wait_prompt(m: &mut Machine) {
    for _ in 0..4_000_000 {
        m.microstep().expect("microstep");
        if m.tx.contains(&b'>') {
            return;
        }
    }
    panic!("prompt not reached");
}

fn type_line(m: &mut Machine, line: &str) {
    for b in line.bytes().chain(std::iter::once(b'\r')) {
        m.push_rx(b);
    }
}

fn wait_for(m: &mut Machine, needle: &str) -> String {
    for _ in 0..8_000_000 {
        m.microstep().expect("microstep");
        let text = String::from_utf8_lossy(&m.tx);
        if text.contains(needle) {
            return text.into_owned();
        }
    }
    panic!(
        "did not see {needle:?}: {}",
        String::from_utf8_lossy(&m.tx)
    );
}

#[test]
fn shell_mount_and_dir_lists_the_stick() {
    let mut m = boot_with_stick();
    wait_prompt(&mut m);
    m.tx.clear();
    type_line(&mut m, "mount");
    wait_for(&mut m, ">");
    m.tx.clear();
    type_line(&mut m, "dir");
    let text = wait_for(&mut m, "HELLO.TXT");
    assert!(text.contains("BIN"), "dir output: {text}");
}

#[test]
fn shell_loads_a_program_from_the_stick() {
    let mut m = boot_with_stick();
    wait_prompt(&mut m);
    m.tx.clear();
    type_line(&mut m, "mount");
    wait_for(&mut m, ">");
    m.tx.clear();
    type_line(&mut m, "cd GAMES");
    wait_for(&mut m, ">");
    m.tx.clear();
    type_line(&mut m, "load HELLO.BIN");
    let loaded = wait_for(&mut m, ">");
    assert!(
        !loaded.contains("?usb") && !loaded.to_ascii_lowercase().contains("fail"),
        "load failed: {loaded}"
    );
    m.tx.clear();
    type_line(&mut m, "r");
    let text = wait_for(&mut m, "Greetings Professor Falken");
    assert!(text.contains("Greetings Professor Falken"));
}
