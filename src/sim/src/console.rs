//! Console sinks for ACIA #1: local terminal, PTY, or a real serial device.

use crate::pty::Pty;
use crate::serial::SerialPort;
use std::io::{self, Write};
use std::os::fd::RawFd;

pub enum Console {
    /// Kernel TX on stdout. Stdin is read unless the session is headless.
    Terminal {
        stdin: bool,
        #[allow(dead_code)]
        raw: RawMode,
    },
    Pty(Pty),
    Serial(SerialPort),
}

impl Console {
    pub fn read_available(&mut self) -> io::Result<Vec<u8>> {
        match self {
            Self::Terminal { stdin, .. } => {
                if *stdin {
                    read_fd(libc::STDIN_FILENO)
                } else {
                    Ok(Vec::new())
                }
            }
            Self::Pty(port) => port.read_available(),
            Self::Serial(port) => port.read_available(),
        }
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
