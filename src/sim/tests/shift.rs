use otto_sim::machine::Machine;
use otto_sim::rom::Roms;
use std::path::PathBuf;

fn machine_with(program: &[u8]) -> Machine {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let roms = Roms::load(
        &root.join("roms/system"),
        &root.join("roms/system/kernel-rom.bin"),
    )
    .unwrap();
    let mut m = Machine::new(roms);
    m.mem[0x8400..0x8400 + program.len()].copy_from_slice(program);
    m.pc = 0x8400;
    m.ir = program[0];
    m.next_ir = program[0];
    m.t = 0;
    m
}

fn run_bytes(m: &mut Machine, end_pc: u32) {
    for _ in 0..80 {
        m.microstep().unwrap();
        if m.pc >= end_pc && m.t == 0 && m.cycles > 0 {
            return;
        }
    }
    panic!("program did not finish");
}

#[test]
fn lsr_writes_the_shifted_byte_back() {
    // LDA #0x78 ; LSR A
    let mut m = machine_with(&[0xA9, 0x78, 0xA8, 0x01]);
    run_bytes(&mut m, 0x8404);
    assert_eq!(m.a, 0x3C);
    assert!(!m.c);
}

#[test]
fn asl_writes_the_shifted_byte_back() {
    // LDA #0x81 ; ASL A
    let mut m = machine_with(&[0xA9, 0x81, 0xAF]);
    run_bytes(&mut m, 0x8403);
    assert_eq!(m.a, 0x02);
    assert!(m.c);
}
