use otto_sim::decode::{eeprom_addr, Control};
use otto_sim::rom::Roms;
use std::path::PathBuf;

fn roms() -> Roms {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    Roms::load(&root.join("roms/system"), &root.join("roms/system/kernel-rom.bin")).unwrap()
}

#[test]
fn sei_fetch_and_body_match_rom_polarity() {
    let roms = roms();
    let fetch = Control::decode(roms.control_word(eeprom_addr(0x78, 0)));
    assert!(fetch.lir && fetch.eram && fetch.epcaddr && fetch.memaddrvalid && fetch.chki);
    assert!(!fetch.nop_end && !fetch.hlt && !fetch.disi);

    let body = Control::decode(roms.control_word(eeprom_addr(0x78, 2)));
    assert!(body.disi && body.nop_end);
    assert!(!body.enai);
}

#[test]
fn lda_immediate_loads_accumulator_from_memory() {
    let roms = roms();
    let step = Control::decode(roms.control_word(eeprom_addr(0xA9, 2)));
    assert!(step.eram && step.lzn && step.epcaddr && step.memaddrvalid && step.cpc);
    assert_eq!(step.load_sel, 0b001);
}
