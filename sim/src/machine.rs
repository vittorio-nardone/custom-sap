use crate::acia::Acia;
use crate::alu::{self, AluOut};
use crate::ch376::Ch376;
use crate::decode::{eeprom_addr, Chk, Control};
use crate::rom::Roms;
use std::collections::VecDeque;
use std::path::Path;

#[derive(Debug)]
pub enum Stop {
    Halt,
    BusConflict(String),
    CycleLimit,
}

pub struct Machine {
    pub roms: Roms,
    pub mem: Vec<u8>,
    pub acia: Acia,
    pub ch376: Option<Ch376>,
    pub tx: Vec<u8>,
    // Bytes from the console stay here across the ACIA master reset at boot,
    // so --input and --autorun survive kernel initialisation.
    host_rx: VecDeque<u8>,

    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub d: u8,
    pub e: u8,
    pub tmp: u8,
    pub out: u8,

    pub pc: u32,
    pub sp: u16,
    pub mar: u32,

    pub ir: u8,
    pub next_ir: u8,
    pub t: u8,

    pub z: bool,
    pub n: bool,
    pub c: bool,
    pub o: bool,
    pub i_disable: bool,
    pub int_mask: u8,
    pub irq_lines: u8,
    irq_latch: u8,
    timer_div: u32,
    serial_irq_prev: bool,

    pub alu_in: u8,
    pub alu_out: u8,
    pub halted: bool,
    pub cycles: u64,
    pub last_cw: [u8; 6],
    pub last_bus: u8,
    pub last_addr: u32,
    rng: u32,
}

impl Machine {
    pub fn new(roms: Roms) -> Self {
        let mut mem = vec![0u8; 0x030000];
        let n = roms.kernel.len().min(0x6000);
        mem[..n].copy_from_slice(&roms.kernel[..n]);
        Self {
            roms,
            mem,
            acia: Acia::new(),
            ch376: None,
            tx: Vec::new(),
            host_rx: VecDeque::new(),
            a: 0,
            x: 0,
            y: 0,
            d: 0,
            e: 0,
            tmp: 0,
            out: 0,
            pc: 0,
            sp: 0xFFFF,
            mar: 0,
            ir: 0,
            next_ir: 0,
            t: 0,
            z: false,
            n: false,
            c: false,
            o: false,
            i_disable: true,
            int_mask: 0,
            irq_lines: 0,
            irq_latch: 0,
            timer_div: 0,
            serial_irq_prev: false,
            alu_in: 0,
            alu_out: 0,
            halted: false,
            cycles: 0,
            last_cw: [0; 6],
            last_bus: 0xFF,
            last_addr: 0,
            rng: seed_rng(),
        }
    }

    pub fn attach_ch376(&mut self, root: &Path) -> Result<(), String> {
        self.ch376 = Some(Ch376::open(root)?);
        Ok(())
    }

    /// Load a binary into RAM. An OT header (`OT` + version + 24-bit address)
    /// is stripped. The header address is used only when `address` is None.
    pub fn load_binary(&mut self, data: &[u8], address: Option<u32>) -> Result<u32, String> {
        let mut payload = data;
        let mut dest = address.unwrap_or(0x8400);
        if data.len() >= 6 && data[0] == 0x4F && data[1] == 0x54 {
            let header = ((data[3] as u32) << 16) | ((data[4] as u32) << 8) | data[5] as u32;
            payload = &data[6..];
            if address.is_none() {
                dest = header;
            }
        }
        if payload.is_empty() {
            return Err("program is empty".into());
        }
        let end = dest
            .checked_add(payload.len() as u32 - 1)
            .ok_or_else(|| "program does not fit in the address space".to_string())?;
        if !Self::ram_range(dest, end) {
            return Err(format!(
                "program range {dest:#08X}..={end:#08X} is outside RAM"
            ));
        }
        let start = dest as usize;
        self.mem[start..start + payload.len()].copy_from_slice(payload);
        Ok(dest)
    }

    /// Raw ACIA RX. Serial, PTY, and XMODEM bytes keep `0x0A` unchanged.
    pub fn push_rx(&mut self, byte: u8) {
        self.host_rx.push_back(byte);
        self.pump_host_rx();
        self.sample_serial_irq();
    }

    /// Keyboard byte. `simulate.py` turns a terminal LF into the CR the kernel expects.
    pub fn push_key(&mut self, byte: u8) {
        let byte = if byte == 0x0A { 0x0D } else { byte };
        self.push_rx(byte);
    }

    pub fn rx_pending(&self) -> bool {
        !self.host_rx.is_empty() || !self.acia.rx.is_empty()
    }

    fn pump_host_rx(&mut self) {
        // Control 0 is the master-reset state. Hold host bytes until the kernel
        // programs the ACIA, otherwise boot init would discard --autorun.
        if self.acia.control == 0 {
            return;
        }
        while let Some(byte) = self.host_rx.pop_front() {
            self.acia.push_rx(byte);
        }
    }

    /// 10 Hz at the 1 MHz clock: one timer edge every 100_000 microsteps.
    const CYCLES_PER_TIMER_TICK: u32 = 100_000;

    fn clock_latch(&mut self, bit: u8) {
        // 7474: D is the matching mask bit, Q is the pending line read by TIA.
        if self.int_mask & bit != 0 {
            self.irq_latch |= bit;
        } else {
            self.irq_latch &= !bit;
        }
        self.irq_lines = self.irq_latch;
    }

    fn sample_serial_irq(&mut self) {
        let level = self.acia.irq();
        if level && !self.serial_irq_prev {
            self.clock_latch(0x02);
        }
        self.serial_irq_prev = level;
    }

    fn tick_sources(&mut self) {
        self.timer_div += 1;
        if self.timer_div >= Self::CYCLES_PER_TIMER_TICK {
            self.timer_div = 0;
            self.clock_latch(0x04);
        }
        self.sample_serial_irq();
    }

    fn read_mem(&mut self, addr: u32) -> u8 {
        let addr = addr & 0x00FF_FFFF;
        match addr {
            0x0000..=0x5FFF | 0x8000..=0xFFFF | 0x010000..=0x02FFFF => self.mem[addr as usize],
            0x6010 | 0x6011 => self.random_byte(),
            0x6012 => 0x00,
            0x6020 => {
                self.pump_host_rx();
                self.acia.status()
            }
            0x6021 => {
                self.pump_host_rx();
                let value = self.acia.read_data();
                self.sample_serial_irq();
                value
            }
            0x6022 => self
                .ch376
                .as_ref()
                .map(|c| c.read_status())
                .unwrap_or(0x02),
            0x6023 => self
                .ch376
                .as_mut()
                .map(|c| c.read_data())
                .unwrap_or(0x00),
            0x6000..=0x67FF | 0x6800..=0x7FFF => 0xFF,
            _ => 0xFF,
        }
    }

    fn write_mem(&mut self, addr: u32, value: u8) {
        let addr = addr & 0x00FF_FFFF;
        match addr {
            0x8000..=0xFFFF | 0x010000..=0x02FFFF => self.mem[addr as usize] = value,
            0x6012 => {
                if value == 0xFD {
                    self.host_rx.clear();
                    self.acia.flush_rx();
                    self.sample_serial_irq();
                }
            }
            0x6021 => self.tx.push(value),
            0x6020 => {
                self.acia.write_control(value);
                self.pump_host_rx();
                self.sample_serial_irq();
            }
            0x6022 => {}
            0x6023 => {
                if let Some(ch376) = self.ch376.as_mut() {
                    ch376.write_data(value);
                }
            }
            _ => {}
        }
    }

    fn reg_out(&self, sel: u8) -> Option<u8> {
        match sel {
            0b001 => Some(self.a),
            0b010 => Some(self.x),
            0b011 => Some(self.y),
            0b100 => Some(self.tmp),
            0b101 => Some(self.d),
            0b110 => Some(self.e),
            _ => None, // 000 idle, 111 low-speed select
        }
    }

    fn pc_byte(&self, sel: u8) -> Option<u8> {
        // Enable only when pcE2 is clear: pcE0=PCL, pcE1=PCH, both=page.
        match sel {
            0b100 => Some(self.pc as u8),
            0b010 => Some((self.pc >> 8) as u8),
            0b110 => Some((self.pc >> 16) as u8),
            _ => None,
        }
    }

    fn flags_byte(&self) -> u8 {
        let mut v = 0u8;
        if self.n {
            v |= 0x80;
        }
        if self.z {
            v |= 0x08;
        }
        if self.c {
            v |= 0x04;
        }
        if self.o {
            v |= 0x01;
        }
        v
    }

    fn load_flags_byte(&mut self, v: u8) {
        self.n = v & 0x80 != 0;
        self.z = v & 0x08 != 0;
        self.c = v & 0x04 != 0;
        self.o = v & 0x01 != 0;
    }

    fn address(&self, c: Control) -> Result<u32, String> {
        let n = c.emar as u8 + c.esp as u8 + c.epcaddr as u8;
        if n > 1 {
            return Err("multiple address-bus drivers".into());
        }
        if c.emar {
            Ok(self.mar & 0x00FF_FFFF)
        } else if c.esp {
            Ok(self.sp as u32)
        } else if c.epcaddr {
            Ok(self.pc & 0x00FF_FFFF)
        } else {
            Ok(self.last_addr)
        }
    }

    fn alu_cn(&self, c: Control) -> bool {
        // aluE: 00 CN=0, 01 CN=1, 10 CN=!C, 11 logic mode (CN unused)
        match c.alu_e {
            0b01 => true,
            0b10 => !self.c,
            _ => false,
        }
    }

    fn eval_alu(&self, c: Control, bus: u8) -> AluOut {
        let a_in = if c.lralu_in { bus } else { self.alu_in };
        alu::eval(c.alus, c.alu_e == 0b11, self.alu_cn(c), a_in, bus)
    }

    pub fn microstep(&mut self) -> Result<bool, String> {
        if self.halted {
            return Ok(false);
        }
        self.pump_host_rx();
        self.tick_sources();
        let addr = eeprom_addr(self.ir, self.t);
        let raw = self.roms.control_word(addr);
        let ctl = Control::decode(raw);
        self.last_cw = raw;

        if ctl.lmarpagezero {
            self.mar &= 0x0000_FFFF;
        }

        let mem_addr = self.address(ctl)?;
        self.last_addr = mem_addr;

        // The shift step also enables TMP onto the bus and loads the destination.
        // The rotated value has to be on the bus before that load samples it.
        // tmp_s bit0 = tmpS1, bit1 = tmpS0. Carry fills the bit that enters.
        match ctl.tmp_s {
            0b01 => self.tmp = (self.tmp << 1) | (self.c as u8),
            0b10 => self.tmp = (self.tmp >> 1) | ((self.c as u8) << 7),
            _ => {}
        }

        let mut drivers: Vec<(&str, u8)> = Vec::new();
        // Stack pushes and pulls assert ERAM/WRAM with ESP and omit MEMADDRVALID.
        let mem_selected = ctl.emar || ctl.esp || ctl.epcaddr;
        if ctl.eram && mem_selected {
            drivers.push(("ERAM", self.read_mem(mem_addr)));
        }
        if let Some(v) = self.reg_out(ctl.out_sel) {
            drivers.push(("REG", v));
        }
        if ctl.eralu_out {
            drivers.push(("ERALU-OUT", self.alu_out));
        }
        if let Some(v) = self.pc_byte(ctl.pc_e) {
            drivers.push(("PC", v));
        }
        if ctl.eint_out {
            drivers.push(("EINT-OUT", self.irq_lines));
        }
        if ctl.flags_to_bus() {
            drivers.push(("EFROUT", self.flags_byte()));
        }
        if drivers.len() > 1 {
            let names: Vec<&str> = drivers.iter().map(|(n, _)| *n).collect();
            return Err(format!(
                "bus conflict at IR={:02X} T={} PC={:06X}: {}",
                self.ir,
                self.t,
                self.pc,
                names.join("+")
            ));
        }
        let bus = drivers.first().map(|(_, v)| *v).unwrap_or(0xFF);
        self.last_bus = bus;

        let alu = self.eval_alu(ctl, bus);

        if ctl.wram && mem_selected {
            self.write_mem(mem_addr, bus);
        }

        // Rising-edge loads. RALU-IN is transparent while LRALU-IN is asserted,
        // so the ALU result above already saw the new input.
        if ctl.lralu_in {
            self.alu_in = bus;
        }
        if ctl.lralu_out {
            self.alu_out = alu.value;
        }
        if ctl.lmarl {
            self.mar = (self.mar & !0xFF) | bus as u32;
        }
        if ctl.lmarh {
            self.mar = (self.mar & !0xFF00) | ((bus as u32) << 8);
        }
        if ctl.lmarpage {
            self.mar = (self.mar & !0xFF0000) | ((bus as u32) << 16);
        }
        match ctl.load_sel {
            0b001 => self.a = bus,
            0b010 => self.x = bus,
            0b011 => self.y = bus,
            0b101 => self.d = bus,
            0b110 => self.e = bus,
            0b111 => self.out = bus,
            _ => {}
        }
        if ctl.tmp_s == 0b11 {
            self.tmp = bus;
        }
        // pc_e bit0=pcE2, bit1=pcE1, bit2=pcE0.
        match ctl.pc_e {
            0b001 => self.pc = (self.pc & !0xFF) | bus as u32,          // load PCL
            0b101 => self.pc = (self.pc & !0xFF00) | ((bus as u32) << 8), // load PCH
            0b011 => self.pc = (self.pc & !0xFF0000) | ((bus as u32) << 16), // load page
            // Load PCH and clear page; PCL was loaded on the previous step.
            0b111 => self.pc = (self.pc & 0xFF) | ((bus as u32) << 8),
            _ => {}
        }
        if ctl.lir {
            self.next_ir = bus;
        }
        if ctl.lint_mask {
            self.int_mask = bus;
        }
        if ctl.csp {
            // SPD=1 is the PHA direction. Stack grows down from 0xFFFF.
            if ctl.spd {
                self.sp = self.sp.wrapping_sub(1);
            } else {
                self.sp = self.sp.wrapping_add(1);
            }
        }
        if ctl.lzn {
            self.z = bus == 0;
            self.n = bus & 0x80 != 0;
        }
        if ctl.lc {
            self.c = alu.carry;
        }
        if ctl.lo {
            self.o = alu.carry;
        }
        if ctl.clc {
            self.c = false;
        }
        if ctl.sec() {
            self.c = true;
        }
        if ctl.flags_from_bus() {
            self.load_flags_byte(bus);
        }
        if ctl.enai {
            self.i_disable = false;
            // notENA I is tied to the active-low clear of the four IRQ latches.
            self.irq_latch = 0;
            self.irq_lines = 0;
        }
        if ctl.disi {
            self.i_disable = true;
        }
        if ctl.hlt {
            self.halted = true;
        }

        let take_true = match ctl.chk_kind() {
            Some(Chk::C) => self.c,
            Some(Chk::Z) => self.z,
            Some(Chk::N) => self.n,
            Some(Chk::O) => self.o,
            None => false,
        };

        // Mask bits are the D inputs of the latches, already applied when the source edge arrived.
        let take_irq = ctl.chki && !self.i_disable && self.irq_latch != 0;

        // Falling edge: PC count, IR transfer, T update.
        if ctl.cpc {
            self.pc = (self.pc + 1) & 0x00FF_FFFF;
        }
        self.ir = self.next_ir;
        if take_irq {
            // Fetch T0 loaded the opcode, then CHKI replaces both IRs with 0x00.
            // T still advances to 1, so the next step is the BRK body, not a second fetch.
            self.ir = 0;
            self.next_ir = 0;
        }
        if ctl.nop_end {
            self.t = 0;
        } else if take_true {
            self.t = 0x10;
        } else {
            self.t = self.t.wrapping_add(1) & 0x1F;
        }

        self.cycles += 1;
        Ok(!self.halted)
    }

    fn ram_range(start: u32, end: u32) -> bool {
        let ram = |a: u32| {
            (0x8000..=0xFFFF).contains(&a) || (0x010000..=0x02FFFF).contains(&a)
        };
        ram(start) && ram(end) && start <= end
    }

    pub fn instruction_boundary(&self) -> bool {
        self.t == 0
    }

    fn random_byte(&mut self) -> u8 {
        // xorshift32. Hardware reads of 0x6010/0x6011 return a fresh byte.
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x as u8
    }
}

fn seed_rng() -> u32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u32)
        .unwrap_or(0xA5A5_1234);
    let mixed = nanos ^ 0x9E37_79B9;
    if mixed == 0 {
        0xA5A5_1234
    } else {
        mixed
    }
}
