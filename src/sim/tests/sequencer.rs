use otto_sim::machine::Machine;
use otto_sim::rom::Roms;
use std::path::PathBuf;

fn machine() -> Machine {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let roms = Roms::load(
        &root.join("roms/system"),
        &root.join("roms/system/kernel-rom.bin"),
    )
    .unwrap();
    Machine::new(roms)
}

fn run_until_t0(m: &mut Machine, limit: usize) {
    for _ in 0..limit {
        m.microstep().unwrap();
        if m.t == 0 && m.cycles > 0 {
            return;
        }
    }
    panic!("instruction did not return T to 0");
}

#[test]
fn nop_end_resets_t_after_sei() {
    let mut m = machine();
    // Reset fetch uses IR=0 T=0, then SEI at 0x0000.
    run_until_t0(&mut m, 8);
    assert_eq!(m.t, 0);
    assert_eq!(m.ir, 0x78);
    assert!(m.i_disable);
    assert_eq!(m.pc, 1);
}

#[test]
fn taken_branch_enters_true_half() {
    let mut m = machine();
    // LDA #0 sets Z, then BEQ +0. The true half lives at T=16.
    m.mem[0x8400] = 0xA9;
    m.mem[0x8401] = 0x00;
    m.mem[0x8402] = 0xF0;
    m.mem[0x8403] = 0x84;
    m.mem[0x8404] = 0x10;
    m.pc = 0x8400;
    m.ir = 0xA9;
    m.next_ir = 0xA9;
    m.t = 1;
    let mut saw_true = false;
    for _ in 0..40 {
        m.microstep().unwrap();
        if m.ir == 0xF0 && m.t >= 0x10 {
            saw_true = true;
            break;
        }
    }
    assert!(saw_true, "BEQ with Z set should preset T to the true half");
}
