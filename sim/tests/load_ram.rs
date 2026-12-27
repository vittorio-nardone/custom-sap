use otto_sim::machine::Machine;
use otto_sim::rom::Roms;
use std::path::PathBuf;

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

fn tx_text(m: &Machine) -> String {
    String::from_utf8_lossy(&m.tx).into_owned()
}

#[test]
fn program_loaded_in_ram_runs_with_r() {
    let mut m = machine();
    let bin = std::fs::read(root().join("roms/apps/current/asm/helloworld.bin")).unwrap();
    let addr = m.load_binary(&bin, None).unwrap();
    assert_eq!(addr, 0x8400);
    run_until_prompt(&mut m);
    m.tx.clear();
    for b in b"r\r" {
        m.push_rx(*b);
    }
    for _ in 0..4_000_000 {
        m.microstep().expect("microstep");
        if tx_text(&m).contains("Greetings Professor Falken") {
            return;
        }
    }
    panic!("helloworld did not run: {}", tx_text(&m));
}

#[test]
fn ot_header_selects_the_load_address() {
    let mut m = machine();
    let mut image = vec![0x4F, 0x54, 0x01, 0x00, 0x84, 0x00];
    image.extend_from_slice(&[0xEA, 0x60]);
    let addr = m.load_binary(&image, None).unwrap();
    assert_eq!(addr, 0x8400);
    assert_eq!(&m.mem[0x8400..0x8402], &[0xEA, 0x60]);
}
