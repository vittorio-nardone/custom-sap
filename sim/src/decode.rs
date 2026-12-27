//! Control-word decode. Bit map and polarity match `scripts/python/microcode.py`.

#[derive(Clone, Copy, Debug, Default)]
pub struct Control {
    pub raw: [u8; 6],
    // Memory
    pub lmarl: bool,
    pub lmarh: bool,
    pub lmarpage: bool,
    pub memaddrvalid: bool,
    pub lmarpagezero: bool,
    pub emar: bool,
    pub wram: bool,
    pub eram: bool,
    // ALU
    pub lralu_in: bool,
    pub lralu_out: bool,
    pub alus: u8,
    pub alu_e: u8,
    // Flags
    pub clc: bool,
    pub lo: bool,
    pub lzn: bool,
    pub lc: bool,
    pub eralu_out: bool,
    pub aluf_e: u8,
    // Registers
    pub load_sel: u8,
    pub out_sel: u8,
    pub tmp_s: u8,
    // Instructions
    pub lir: bool,
    pub chki: bool,
    pub hlt: bool,
    pub enai: bool,
    pub lint_mask: bool,
    pub eint_out: bool,
    pub disi: bool,
    pub nop_end: bool,
    // PC/SP
    pub esp: bool,
    pub epcaddr: bool,
    pub cpc: bool,
    pub csp: bool,
    pub spd: bool,
    pub pc_e: u8,
}

fn bit(byte: u8, n: u8) -> bool {
    byte & (1 << n) != 0
}

impl Control {
    pub fn decode(raw: [u8; 6]) -> Self {
        let m = raw[0];
        let a = raw[1];
        let f = raw[2];
        let r = raw[3];
        let i = raw[4];
        let p = raw[5];
        Self {
            raw,
            lmarl: bit(m, 0),
            lmarh: bit(m, 1),
            lmarpage: bit(m, 2),
            memaddrvalid: bit(m, 3),
            lmarpagezero: bit(m, 4),
            emar: bit(m, 5),
            wram: bit(m, 6),
            eram: bit(m, 7),
            lralu_in: bit(a, 0),
            lralu_out: bit(a, 1),
            alus: (a >> 2) & 0x0F,
            alu_e: (a >> 6) & 0x03,
            // Active-low pins are asserted when the ROM bit is 0.
            clc: !bit(f, 0),
            lo: bit(f, 1),
            lzn: bit(f, 2),
            lc: bit(f, 3),
            eralu_out: bit(f, 4),
            aluf_e: (f >> 5) & 0x07,
            load_sel: r & 0x07,
            out_sel: (r >> 3) & 0x07,
            tmp_s: (r >> 6) & 0x03,
            lir: bit(i, 0),
            chki: bit(i, 1),
            hlt: !bit(i, 2),
            enai: !bit(i, 3),
            lint_mask: bit(i, 4),
            eint_out: bit(i, 5),
            disi: !bit(i, 6),
            nop_end: !bit(i, 7),
            esp: bit(p, 0),
            epcaddr: bit(p, 1),
            cpc: bit(p, 2),
            csp: !bit(p, 3),
            spd: bit(p, 4),
            // ROM bit5=pcE2, bit6=pcE1, bit7=pcE0. Pack as pcE0:pcE1:pcE2.
            pc_e: ((p >> 5) & 1) | (((p >> 6) & 1) << 1) | (((p >> 7) & 1) << 2),
        }
    }

    pub fn chk_kind(self) -> Option<Chk> {
        match self.aluf_e {
            0b001 => Some(Chk::C),
            0b010 => Some(Chk::Z),
            0b011 => Some(Chk::N),
            0b100 => Some(Chk::O),
            _ => None,
        }
    }

    pub fn flags_to_bus(self) -> bool {
        self.aluf_e == 0b110
    }

    pub fn flags_from_bus(self) -> bool {
        self.aluf_e == 0b101
    }

    pub fn sec(self) -> bool {
        self.aluf_e == 0b111
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chk {
    C,
    Z,
    N,
    O,
}

pub fn eeprom_addr(ir: u8, t: u8) -> usize {
    ((ir as usize) << 5) | (t as usize & 0x1F)
}
