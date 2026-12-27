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

fn run_one(m: &mut Machine) {
    m.microstep().unwrap();
    for _ in 0..400 {
        if m.t == 0 {
            return;
        }
        m.microstep().unwrap();
    }
    panic!("instruction did not finish");
}

#[test]
fn postinc_preserves_carry_and_sets_overflow_on_wrap() {
    let mut m = machine_with(&[0xF4]); // LDA (DE)+
    m.mem[0x9000] = 0x11;
    m.d = 0x90;
    m.e = 0x00;
    m.c = true;
    run_one(&mut m);
    assert_eq!((m.a, m.d, m.e, m.y, m.c, m.o), (0x11, 0x90, 0x01, 0, true, false));

    let mut m = machine_with(&[0xF4]);
    m.mem[0x90FF] = 0xAA;
    m.d = 0x90;
    m.e = 0xFF;
    m.c = false;
    run_one(&mut m);
    assert_eq!((m.a, m.d, m.e, m.c, m.o), (0xAA, 0x91, 0x00, false, true));

    let mut m = machine_with(&[0xF5]); // STA (DE)+
    m.a = 0xCC;
    m.d = 0x92;
    m.e = 0xFF;
    m.c = true;
    run_one(&mut m);
    assert_eq!(m.mem[0x92FF], 0xCC);
    assert_eq!((m.d, m.e, m.c, m.o), (0x93, 0x00, true, true));

    let mut m = machine_with(&[0xF6]); // LDA (YDE)+
    m.mem[0x0109FF] = 0xDD;
    m.y = 1;
    m.d = 0x09;
    m.e = 0xFF;
    m.c = true;
    run_one(&mut m);
    assert_eq!((m.a, m.d, m.e, m.y, m.c, m.o), (0xDD, 0x0A, 0x00, 1, true, true));

    let mut m = machine_with(&[0xF8]); // STA (YDE)+
    m.a = 0xEE;
    m.y = 1;
    m.d = 0x0A;
    m.e = 0x00;
    m.c = false;
    run_one(&mut m);
    assert_eq!(m.mem[0x010A00], 0xEE);
    assert_eq!((m.d, m.e, m.y, m.c, m.o), (0x0A, 0x01, 1, false, false));
}

#[test]
fn jmp_indexed_carries_into_the_table_high_byte() {
    // JMP ($90FE,X) with X=2 reads the word at $9100. Table words are MSB first.
    let mut m = machine_with(&[0xF3, 0x90, 0xFE]);
    m.mem[0x9100] = 0x33;
    m.mem[0x9101] = 0x44;
    m.x = 2;
    m.c = true;
    m.a = 0xA5;
    run_one(&mut m);
    assert_eq!(m.pc, 0x3344);
    assert!(m.c);
    assert!(m.o);
    assert_eq!(m.a, 0xA5);
}
