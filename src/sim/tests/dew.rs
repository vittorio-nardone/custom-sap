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
    for _ in 0..400 {
        m.microstep().unwrap();
        if m.pc >= end_pc && m.t == 0 && m.cycles > 0 {
            return;
        }
    }
    panic!("program did not finish");
}

#[test]
fn dew_decrements_word_and_sets_borrow() {
    // lda #$10 / sta $8080 / lda #$00 / sta $8081 / dew $8080
    let prog = [
        0xA9, 0x10, 0x8D, 0x80, 0x80, 0xA9, 0x00, 0x8D, 0x80, 0x81, 0xF2, 0x80, 0x80, 0x80, 0x81,
    ];
    let mut m = machine_with(&prog);
    run_bytes(&mut m, 0x840F);
    assert_eq!(m.mem[0x8080], 0x0F);
    assert_eq!(m.mem[0x8081], 0x00);
    assert!(m.c);

    // 0x0400 -> 0x03FF, carry set
    let prog = [
        0xA9, 0x00, 0x8D, 0x80, 0x80, 0xA9, 0x04, 0x8D, 0x80, 0x81, 0xF2, 0x80, 0x80, 0x80, 0x81,
    ];
    let mut m = machine_with(&prog);
    run_bytes(&mut m, 0x840F);
    assert_eq!(m.mem[0x8080], 0xFF);
    assert_eq!(m.mem[0x8081], 0x03);
    assert!(m.c);

    // 0x0000 -> 0xFFFF, carry clear
    let prog = [
        0xA9, 0x00, 0x8D, 0x80, 0x80, 0x8D, 0x80, 0x81, 0xF2, 0x80, 0x80, 0x80, 0x81,
    ];
    let mut m = machine_with(&prog);
    run_bytes(&mut m, 0x840D);
    assert_eq!(m.mem[0x8080], 0xFF);
    assert_eq!(m.mem[0x8081], 0xFF);
    assert!(!m.c);
}
