use otto_sim::decode::{eeprom_addr, Control};
use otto_sim::rom::Roms;
use std::path::PathBuf;

fn roms() -> Roms {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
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
    // Body is two microsteps: load the immediate, then increment PC.
    let load = Control::decode(roms.control_word(eeprom_addr(0xA9, 2)));
    assert!(load.eram && load.lzn && load.epcaddr && load.memaddrvalid);
    assert!(!load.cpc);
    assert_eq!(load.load_sel, 0b001);

    let inc = Control::decode(roms.control_word(eeprom_addr(0xA9, 3)));
    assert!(inc.cpc && inc.nop_end);
    assert!(!inc.eram && !inc.epcaddr);
}
