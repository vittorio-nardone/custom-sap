use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};

pub struct Pty {
    master: File,
    // Held open so the raw termios set at creation is not reset when a client attaches.
    _slave: File,
    pub slave_path: String,
}

impl Pty {
    pub fn open() -> io::Result<Self> {
        let mut master: RawFd = 0;
        let mut slave: RawFd = 0;
        let rc = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        let slave_path = unsafe {
            let ptr = libc::ttyname(slave);
            if ptr.is_null() {
                libc::close(master);
                libc::close(slave);
                return Err(io::Error::last_os_error());
            }
            std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
        };
        unsafe {
            // Raw slave: no echo. Otherwise kernel TX is fed straight back as RX.
            let mut term: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(slave, &mut term) == 0 {
                libc::cfmakeraw(&mut term);
                libc::tcsetattr(slave, libc::TCSANOW, &term);
            }
            if libc::tcgetattr(master, &mut term) == 0 {
                libc::cfmakeraw(&mut term);
                libc::tcsetattr(master, libc::TCSANOW, &term);
            }
            let flags = libc::fcntl(master, libc::F_GETFL);
            libc::fcntl(master, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
        let master = unsafe { File::from_raw_fd(master) };
        let slave = unsafe { File::from_raw_fd(slave) };
        Ok(Self {
            master,
            _slave: slave,
            slave_path,
        })
    }

    pub fn read_available(&mut self) -> io::Result<Vec<u8>> {
        let mut buf = [0u8; 256];
        match self.master.read(&mut buf) {
            Ok(0) => Ok(Vec::new()),
            Ok(n) => Ok(buf[..n].to_vec()),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    /// Write as much as the PTY will accept. `Ok(0)` means the terminal buffer is
    /// full and the caller should retry later instead of treating it as a failure.
    pub fn write_some(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self.master.write(bytes) {
            Ok(n) => Ok(n),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(0),
            Err(e) => Err(e),
        }
    }

    pub fn raw_fd(&self) -> RawFd {
        self.master.as_raw_fd()
    }
}
