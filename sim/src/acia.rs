use std::collections::VecDeque;

/// MC6850-style status used by the kernel: bit0 RDRF, bit1 TDRE, bit7 IRQ.
pub struct Acia {
    pub rx: VecDeque<u8>,
    pub control: u8,
}

impl Acia {
    pub fn new() -> Self {
        Self {
            rx: VecDeque::new(),
            control: 0,
        }
    }

    pub fn write_control(&mut self, value: u8) {
        if value & 0x03 == 0x03 {
            self.control = 0;
            self.rx.clear();
            return;
        }
        self.control = value;
    }

    pub fn irq(&self) -> bool {
        // Receive interrupt enable, and a byte waiting. TX IRQ stays off: TDRE is always set
        // and the kernel does not enable the transmit interrupt at boot.
        self.control & 0x80 != 0 && !self.rx.is_empty()
    }

    pub fn status(&self) -> u8 {
        let mut s = 0x02; // TDRE: transmitter always ready in this MVP
        if !self.rx.is_empty() {
            s |= 0x01;
        }
        if self.irq() {
            s |= 0x80;
        }
        s
    }

    pub fn read_data(&mut self) -> u8 {
        self.rx.pop_front().unwrap_or(0)
    }

    pub fn push_rx(&mut self, byte: u8) {
        self.rx.push_back(byte);
    }

    pub fn flush_rx(&mut self) {
        self.rx.clear();
    }
}
