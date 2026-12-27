//! Console sinks for ACIA #1: local terminal, PTY, or a real serial device.

use crate::pty::Pty;
use crate::serial::SerialPort;
use std::io::{self, Write};
use std::os::fd::RawFd;

/// Host keys that quit an interactive session.
pub const QUIT_CTRL_C: u8 = 0x03; // Ctrl+C
pub const QUIT_ESCAPE: u8 = 0x1D; // Ctrl+]

pub enum Console {
    /// Kernel TX on stdout. Stdin is read unless the session is headless.
    Terminal {
        stdin: bool,
        #[allow(dead_code)]
        raw: RawMode,
        escape: HostEscape,
    },
    Pty(Pty),
    Serial(SerialPort),
}

impl Console {
    pub fn read_available(&mut self) -> io::Result<Vec<u8>> {
        match self {
            Self::Terminal { stdin, raw, escape } => {
                if *stdin {
                    let bytes = read_fd(libc::STDIN_FILENO)?;
                    if raw.is_tty() {
                        Ok(escape.feed(&bytes).keys)
                    } else {
                        Ok(bytes)
                    }
                } else {
                    Ok(Vec::new())
                }
            }
            Self::Pty(port) => port.read_available(),
            Self::Serial(port) => port.read_available(),
        }
    }

    pub fn quit_requested(&self) -> bool {
        matches!(
            self,
            Self::Terminal {
                escape,
                ..
            } if escape.quit
        )
    }

    pub fn interactive_hotkeys(&self) -> bool {
        matches!(
            self,
            Self::Terminal {
                stdin: true,
                raw,
                ..
            } if raw.is_tty()
        )
    }

    pub fn write_some(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self {
            Self::Terminal { .. } => {
                let mut out = io::stdout();
                out.write_all(bytes)?;
                out.flush()?;
                Ok(bytes.len())
            }
            Self::Pty(port) => port.write_some(bytes),
            Self::Serial(port) => port.write_some(bytes),
        }
    }

    /// Stdin is a keyboard: LF means Enter. PTY and a real serial port carry raw bytes.
    pub fn keyboard(&self) -> bool {
        matches!(self, Self::Terminal { .. })
    }

    pub fn interactive(&self) -> bool {
        match self {
            Self::Terminal { stdin, .. } => *stdin,
            Self::Pty(_) | Self::Serial(_) => true,
        }
    }
}

/// Interactive quit: `Ctrl+C`, or `Ctrl+]` then `q`. `Ctrl+]` `Ctrl+]` sends `Ctrl+]`.
#[derive(Default)]
pub struct HostEscape {
    pending: bool,
    quit: bool,
}

pub struct HostEscapeOut {
    pub keys: Vec<u8>,
    pub quit: bool,
}

impl HostEscape {
    pub fn feed(&mut self, bytes: &[u8]) -> HostEscapeOut {
        let mut keys = Vec::with_capacity(bytes.len());
        for &byte in bytes {
            if self.quit {
                break;
            }
            if byte == QUIT_CTRL_C {
                self.pending = false;
                self.quit = true;
                break;
            }
            if self.pending {
                self.pending = false;
                match byte {
                    b'q' | b'Q' => {
                        self.quit = true;
                    }
                    QUIT_ESCAPE => keys.push(QUIT_ESCAPE),
                    other => keys.push(other),
                }
            } else if byte == QUIT_ESCAPE {
                self.pending = true;
            } else {
                keys.push(byte);
            }
        }
        HostEscapeOut {
            keys,
            quit: self.quit,
        }
    }
}

pub struct RawMode {
    fd: RawFd,
    saved: Option<libc::termios>,
}

impl RawMode {
    pub fn idle() -> Self {
        Self {
            fd: libc::STDIN_FILENO,
            saved: None,
        }
    }

    pub fn is_tty(&self) -> bool {
        self.saved.is_some()
    }

    pub fn stdin() -> io::Result<Self> {
        let fd = libc::STDIN_FILENO;
        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFL);
            if flags >= 0 {
                libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
            }
            if libc::isatty(fd) != 1 {
                return Ok(Self { fd, saved: None });
            }
            let mut saved: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(fd, &mut saved) != 0 {
                return Err(io::Error::last_os_error());
            }
            let mut raw = saved;
            libc::cfmakeraw(&mut raw);
            raw.c_lflag &= !(libc::ICANON | libc::ECHO);
            raw.c_cc[libc::VMIN] = 0;
            raw.c_cc[libc::VTIME] = 0;
            if libc::tcsetattr(fd, libc::TCSANOW, &raw) != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                fd,
                saved: Some(saved),
            })
        }
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        if let Some(saved) = self.saved.as_ref() {
            unsafe {
                libc::tcsetattr(self.fd, libc::TCSADRAIN, saved);
            }
        }
    }
}

fn read_fd(fd: RawFd) -> io::Result<Vec<u8>> {
    let mut buf = [0u8; 256];
    let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
    if n > 0 {
        return Ok(buf[..n as usize].to_vec());
    }
    if n == 0 {
        return Ok(Vec::new());
    }
    let err = io::Error::last_os_error();
    if err.kind() == io::ErrorKind::WouldBlock || err.kind() == io::ErrorKind::Interrupted {
        Ok(Vec::new())
    } else {
        Err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::{HostEscape, QUIT_CTRL_C, QUIT_ESCAPE};

    #[test]
    fn plain_keys_pass_through() {
        let mut escape = HostEscape::default();
        let out = escape.feed(b"dir\r");
        assert_eq!(out.keys, b"dir\r");
        assert!(!out.quit);
    }

    #[test]
    fn ctrl_bracket_then_q_quits() {
        let mut escape = HostEscape::default();
        let first = escape.feed(&[QUIT_ESCAPE]);
        assert!(first.keys.is_empty());
        assert!(!first.quit);
        let second = escape.feed(b"q");
        assert!(second.keys.is_empty());
        assert!(second.quit);
    }

    #[test]
    fn ctrl_bracket_twice_sends_escape() {
        let mut escape = HostEscape::default();
        let out = escape.feed(&[QUIT_ESCAPE, QUIT_ESCAPE]);
        assert_eq!(out.keys, &[QUIT_ESCAPE]);
        assert!(!out.quit);
    }

    #[test]
    fn ctrl_bracket_then_other_key_cancels() {
        let mut escape = HostEscape::default();
        let out = escape.feed(&[QUIT_ESCAPE, b'x']);
        assert_eq!(out.keys, b"x");
        assert!(!out.quit);
    }

    #[test]
    fn keys_before_quit_are_kept() {
        let mut escape = HostEscape::default();
        let out = escape.feed(&[b'a', QUIT_ESCAPE, b'Q', b'z']);
        assert_eq!(out.keys, b"a");
        assert!(out.quit);
    }

    #[test]
    fn ctrl_c_quits() {
        let mut escape = HostEscape::default();
        let out = escape.feed(&[b'a', QUIT_CTRL_C, b'z']);
        assert_eq!(out.keys, b"a");
        assert!(out.quit);
    }
}
