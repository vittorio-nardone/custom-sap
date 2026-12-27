use otto_sim::machine::Machine;
use otto_sim::rom::Roms;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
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

fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for byte in data {
        crc ^= (*byte as u16) << 8;
        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn run_until(m: &mut Machine, limit: u64, mut done: impl FnMut(&Machine) -> bool) {
    for _ in 0..limit {
        m.microstep().expect("microstep");
        if done(m) {
            return;
        }
    }
    panic!("condition not reached");
}

#[test]
fn keyboard_lf_still_runs_a_shell_command() {
    let mut m = machine();
    run_until(&mut m, 4_000_000, |m| m.tx.contains(&b'>'));
    m.tx.clear();
    for b in b"ver\n" {
        m.push_key(*b);
    }
    run_until(&mut m, 2_000_000, |m| {
        String::from_utf8_lossy(&m.tx).contains("Otto Kernel")
    });
}

#[test]
fn xmodem_block_keeps_lf_and_acks() {
    let mut m = machine();
    run_until(&mut m, 4_000_000, |m| m.tx.contains(&b'>'));
    m.tx.clear();
    m.push_key(b'u');
    m.push_key(0x0D);
    run_until(&mut m, 4_000_000, |m| m.tx.contains(&0x43));

    let mut payload = [0x1Au8; 128];
    payload[..6].copy_from_slice(b"OT\x01\x00\x84\x00");
    payload[20] = 0x0A;
    let crc = crc16(&payload);
    let mut frame = vec![0x01, 0x01, 0xFE];
    frame.extend_from_slice(&payload);
    frame.push((crc >> 8) as u8);
    frame.push(crc as u8);
    assert!(frame.contains(&0x0A));

    m.tx.clear();
    for b in frame {
        m.push_rx(b);
    }
    run_until(&mut m, 4_000_000, |m| {
        m.tx.contains(&0x06) || m.tx.contains(&0x15)
    });
    assert!(
        m.tx.contains(&0x06),
        "expected ACK, got {:?}",
        m.tx.iter()
            .copied()
            .filter(|b| matches!(b, 0x06 | 0x15 | 0x43))
            .collect::<Vec<_>>()
    );
    assert!(!m.tx.contains(&0x15), "kernel NAKed the block");
    // OT header is stripped: payload[20] lands at 0x8400 + 14.
    assert_eq!(m.mem[0x840E], 0x0A);
}

#[test]
fn xmodem_padded_ot_block_acks() {
    let mut m = machine();
    run_until(&mut m, 4_000_000, |m| m.tx.contains(&b'>'));
    m.tx.clear();
    m.push_key(b'u');
    m.push_key(0x0D);
    run_until(&mut m, 4_000_000, |m| m.tx.contains(&0x43));

    let mut payload = [0x1Au8; 128];
    payload[..6].copy_from_slice(b"OT\x01\x00\x84\x00");
    let crc = crc16(&payload);
    let mut frame = vec![0x01, 0x01, 0xFE];
    frame.extend_from_slice(&payload);
    frame.push((crc >> 8) as u8);
    frame.push(crc as u8);

    m.tx.clear();
    for b in frame {
        m.push_rx(b);
    }
    run_until(&mut m, 4_000_000, |m| {
        m.tx.contains(&0x06) || m.tx.contains(&0x15)
    });
    assert!(m.tx.contains(&0x06), "expected ACK for the padded OT block");
    assert!(!m.tx.contains(&0x15), "kernel NAKed the padded OT block");
    assert_eq!(m.mem[0x8400], 0x1A);
}
