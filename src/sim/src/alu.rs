//! Two 74181s, active-high data. A comes from RALU-IN, B from the data bus.

#[derive(Clone, Copy, Debug)]
pub struct AluOut {
    pub value: u8,
    pub carry: bool,
}

fn logic(s: u8, a: u8, b: u8) -> u8 {
    match s & 0x0F {
        0x0 => !a,
        0x1 => !(a | b),
        0x2 => !a & b,
        0x3 => 0,
        0x4 => !(a & b),
        0x5 => !b,
        0x6 => a ^ b,
        0x7 => a & !b,
        0x8 => !a | b,
        0x9 => !(a ^ b),
        0xA => b,
        0xB => a & b,
        0xC => 0xFF,
        0xD => a | !b,
        0xE => a | b,
        _ => a,
    }
}

fn arith_base(s: u8, a: u16, b: u16) -> u16 {
    match s & 0x0F {
        0x0 => a,
        0x1 => a | b,
        0x2 => a | (!b & 0xFF),
        0x3 => 0x1FF, // minus 1, low 8 bits
        0x4 => a + (a & (!b & 0xFF)),
        0x5 => (a | b) + (a & (!b & 0xFF)),
        0x6 => a.wrapping_add(!b & 0xFF), // A - B - 1
        // Minus one is A + 0xFF. The low 8 bits match A-1, and bit 8 is the
        // carry: set when the operand was nonzero, clear on a borrow from 0.
        0x7 => (a & (!b & 0xFF)) + 0xFF,
        0x8 => a + (a & b),
        0x9 => a + b,
        0xA => (a | (!b & 0xFF)) + (a & b),
        0xB => (a & b) + 0xFF,
        0xC => a + a,
        0xD => (a | b) + a,
        0xE => (a | (!b & 0xFF)) + a,
        _ => a + 0xFF,
    }
}

/// `cn` is the 74181 CN pin. CN=0 means carry-in asserted, which adds 1 in arithmetic mode.
pub fn eval(s: u8, m_logic: bool, cn: bool, a: u8, b: u8) -> AluOut {
    if m_logic {
        return AluOut {
            value: logic(s, a, b),
            carry: false,
        };
    }
    let mut wide = arith_base(s, a as u16, b as u16);
    if !cn {
        wide = wide.wrapping_add(1);
    }
    AluOut {
        value: wide as u8,
        carry: wide > 0xFF,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adc_sum_and_carry() {
        // S=1001, CN from inverted carry flag. C=0 → CN=1, no extra 1.
        let r = eval(0b1001, false, true, 0x10, 0x22);
        assert_eq!(r.value, 0x32);
        assert!(!r.carry);
        let r = eval(0b1001, false, true, 0xFF, 0x01);
        assert_eq!(r.value, 0x00);
        assert!(r.carry);
        // C=1 → CN=0
        let r = eval(0b1001, false, false, 0x10, 0x22);
        assert_eq!(r.value, 0x33);
    }

    #[test]
    fn sbc_and_cmp() {
        // SBC uses ALUCARRY. C=1 → CN=0 → A-B.
        let r = eval(0b0110, false, false, 0x50, 0x10);
        assert_eq!(r.value, 0x40);
        assert!(r.carry);
        // C=0 → CN=1 → A-B-1.
        let r = eval(0b0110, false, true, 0x50, 0x10);
        assert_eq!(r.value, 0x3F);
        // CMP leaves CN at the increment default 0, so A-B. A>=B → carry.
        let r = eval(0b0110, false, false, 0x40, 0x40);
        assert_eq!(r.value, 0);
        assert!(r.carry);
        let r = eval(0b0110, false, false, 0x10, 0x20);
        assert!(!r.carry);
    }

    #[test]
    fn logic_and_and_increment() {
        let r = eval(0b1011, true, true, 0xF0, 0x3C);
        assert_eq!(r.value, 0x30);
        // INX: S=0000, M=0, CN=0 → A+1. B is ignored.
        let r = eval(0b0000, false, false, 0x7F, 0x7F);
        assert_eq!(r.value, 0x80);
        assert!(!r.carry);
        let r = eval(0b0000, false, false, 0xFF, 0x00);
        assert_eq!(r.value, 0x00);
        assert!(r.carry);
    }

    #[test]
    fn decrement_carry() {
        // DEC/DEW: S=1111, CN=1 → A-1. Carry stays set unless A was 0.
        let r = eval(0b1111, false, true, 0x10, 0x00);
        assert_eq!(r.value, 0x0F);
        assert!(r.carry);
        let r = eval(0b1111, false, true, 0x00, 0x00);
        assert_eq!(r.value, 0xFF);
        assert!(!r.carry);
        let r = eval(0b1111, false, true, 0x01, 0x00);
        assert_eq!(r.value, 0x00);
        assert!(r.carry);
    }
}
