use crate::machine::Machine;
use std::fs::File;
use std::io::Write;

pub fn format_regs(m: &Machine) -> String {
    format!(
        "CY:{:08} PC:{:06X} MAR:{:06X} IR:{:02X} T:{:02} A:{:02X} X:{:02X} Y:{:02X} D:{:02X} E:{:02X} OUT:{:02X} SP:{:04X} TMP:{:02X} Z:{} N:{} C:{} O:{} I:{} CW:{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        m.cycles,
        m.pc,
        m.mar,
        m.ir,
        m.t,
        m.a,
        m.x,
        m.y,
        m.d,
        m.e,
        m.out,
        m.sp,
        m.tmp,
        m.z as u8,
        m.n as u8,
        m.c as u8,
        m.o as u8,
        m.i_disable as u8,
        m.last_cw[0],
        m.last_cw[1],
        m.last_cw[2],
        m.last_cw[3],
        m.last_cw[4],
        m.last_cw[5],
    )
}

pub fn print_regs(m: &Machine) {
    eprintln!("{}", format_regs(m));
}

pub fn dump_regs(path: &str, m: &Machine, reason: &str) -> std::io::Result<()> {
    let mut f = File::create(path)?;
    write!(
        f,
        "{{\n  \"A\": {},\n  \"X\": {},\n  \"Y\": {},\n  \"D\": {},\n  \"E\": {},\n  \"OUT\": {},\n  \"PC\": {},\n  \"SP\": {},\n  \"IR\": {},\n  \"T\": {},\n  \"MAR\": {},\n  \"flags\": {{\"Z\": {}, \"N\": {}, \"C\": {}, \"I\": {}, \"O\": {}}},\n  \"cycles\": {},\n  \"stop_reason\": \"{}\"\n}}\n",
        m.a,
        m.x,
        m.y,
        m.d,
        m.e,
        m.out,
        m.pc,
        m.sp,
        m.ir,
        m.t,
        m.mar,
        m.z,
        m.n,
        m.c,
        m.i_disable,
        m.o,
        m.cycles,
        reason
    )
}
