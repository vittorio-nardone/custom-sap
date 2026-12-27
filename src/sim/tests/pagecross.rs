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
fn zp_x_carries_into_the_high_byte() {
    // LDA $82FE,X with X=2 reads $8300. Kernel boot test 19 expects this carry.
    let mut m = machine_with(&[0xBD, 0x82, 0xFE]);
    m.mem[0x82FE] = 0xAA;
    m.mem[0x82FF] = 0xBB;
    m.mem[0x8300] = 0xCC;
    m.mem[0x8200] = 0xDD;
    m.x = 2;
    run_one(&mut m);
    assert_eq!(m.a, 0xCC);
    assert!(m.o);
}

#[test]
fn abs_x_carries_into_the_high_byte() {
    // LDA $0082FE,X
    let mut m = machine_with(&[0xBE, 0x00, 0x82, 0xFE]);
    m.mem[0x8300] = 0xCC;
    m.mem[0x8200] = 0xDD;
    m.x = 2;
    run_one(&mut m);
    assert_eq!(m.a, 0xCC);
    assert!(m.o);
}

#[test]
fn de_x_and_yde_x_carry_into_d() {
    // LDA DE,X
    let mut m = machine_with(&[0x94]);
    m.d = 0x82;
    m.e = 0xFE;
    m.x = 2;
    m.mem[0x8300] = 0xC1;
    m.mem[0x8200] = 0xD1;
    run_one(&mut m);
    assert_eq!(m.a, 0xC1);
    assert!(m.o);

    // LDA YDE,X
    let mut m = machine_with(&[0xB2]);
    m.y = 0x01;
    m.d = 0x82;
    m.e = 0xFE;
    m.x = 2;
    m.mem[0x018300] = 0xC2;
    m.mem[0x018200] = 0xD2;
    run_one(&mut m);
    assert_eq!(m.a, 0xC2);
    assert!(m.o);
}

#[test]
fn indirect_x_carries_into_the_pointer_high_byte() {
    // LDA ($8100),X with pointer $82FE
    let mut m = machine_with(&[0xBC, 0x81, 0x00]);
    m.mem[0x8100] = 0xFE;
    m.mem[0x8101] = 0x82;
    m.mem[0x8300] = 0xEE;
    m.mem[0x8200] = 0x11;
    m.x = 2;
    run_one(&mut m);
    assert_eq!(m.a, 0xEE);
    assert!(m.c);
}
