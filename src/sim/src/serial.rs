//! Real serial port for ACIA #1, used with the VGA32 / FTDI cable.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;

pub struct SerialPort {
    file: File,
    pub path: String,
    pub baud: u32,
}

impl SerialPort {
    pub fn open(path: &str, baud: u32) -> io::Result<Self> {
        let speed = baud_speed(baud).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unsupported baud {baud}"),
            )
        })?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK)
            .open(path)?;
        configure(file.as_raw_fd(), speed)?;
        Ok(Self {
            file,
            path: path.to_string(),
            baud,
        })
    }

    pub fn read_available(&mut self) -> io::Result<Vec<u8>> {
        let mut buf = [0u8; 256];
        match self.file.read(&mut buf) {
            Ok(0) => Ok(Vec::new()),
            Ok(n) => Ok(buf[..n].to_vec()),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    /// Write as much as the port will accept. `Ok(0)` means retry later.
    pub fn write_some(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self.file.write(bytes) {
            Ok(n) => Ok(n),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(0),
            Err(e) => Err(e),
        }
    }
}

fn baud_speed(baud: u32) -> Option<libc::speed_t> {
    Some(match baud {
        9600 => libc::B9600,
        19200 => libc::B19200,
        38400 => libc::B38400,
        57600 => libc::B57600,
        115200 => libc::B115200,
        230400 => libc::B230400,
        _ => return None,
    })
}

fn configure(fd: RawFd, speed: libc::speed_t) -> io::Result<()> {
    unsafe {
        let mut term: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(fd, &mut term) != 0 {
            return Err(io::Error::last_os_error());
        }
        libc::cfmakeraw(&mut term);
        libc::cfsetispeed(&mut term, speed);
        libc::cfsetospeed(&mut term, speed);
        term.c_cflag |= libc::CLOCAL | libc::CREAD | libc::CS8;
        term.c_cflag &= !(libc::PARENB | libc::CSTOPB | libc::CRTSCTS | libc::HUPCL);
        term.c_cc[libc::VMIN] = 0;
        term.c_cc[libc::VTIME] = 0;
        if libc::tcsetattr(fd, libc::TCSANOW, &term) != 0 {
            return Err(io::Error::last_os_error());
        }
        // Drop DTR/RTS so opening the port does not reset the ESP32 / VGA32.
        let bits: libc::c_int = libc::TIOCM_DTR | libc::TIOCM_RTS;
        let _ = libc::ioctl(fd, libc::TIOCMBIC, &bits);
        libc::tcflush(fd, libc::TCIOFLUSH);
    }
    Ok(())
}
