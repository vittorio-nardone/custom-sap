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

#[test]
fn timer_interrupt_advances_kernel_counter_and_shell_reaches_prompt() {
    let mut m = machine();
    let mut entered_handler = false;
    let mut prompt = false;
    for _ in 0..4_000_000 {
        m.microstep().expect("microstep");
        if m.cycles > 50_000 && (0x00FF..=0x0170).contains(&m.pc) {
            entered_handler = true;
        }
        if m.tx.contains(&b'>') {
            prompt = true;
        }
        if prompt && entered_handler && m.mem[0x83F7] != 0 && !m.i_disable {
            break;
        }
    }
    assert!(entered_handler, "timer IRQ should enter the handler at 0x00FF");
    assert!(prompt, "shell prompt should still appear with the timer running");
    assert_ne!(m.mem[0x83F7], 0, "INTERRUPT_TIMER_HANDLER should increment 0x83F7");
    assert!(!m.i_disable, "kernel leaves interrupts enabled at the prompt");
}

#[test]
fn serial_irq_is_buffered_by_the_kernel_handler() {
    let mut m = machine();
    for _ in 0..4_000_000 {
        m.microstep().expect("microstep");
        if m.tx.contains(&b'>') && !m.i_disable {
            break;
        }
    }
    assert!(m.tx.contains(&b'>'));
    let push_before = m.mem[0x83F3];
    m.int_mask |= 0x02;
    m.acia.write_control(0x95);
    m.push_rx(b'Z');
    let mut entered_handler = false;
    for _ in 0..200_000 {
        m.microstep().expect("microstep");
        if (0x00FF..=0x0170).contains(&m.pc) {
            entered_handler = true;
        }
        if m.mem[0x83F3] != push_before {
            break;
        }
    }
    assert!(entered_handler, "serial IRQ should enter the handler");
    assert_ne!(m.mem[0x83F3], push_before, "serial handler should store the byte in the RX buffer");
}
