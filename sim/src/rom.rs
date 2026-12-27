use std::fs;
use std::path::{Path, PathBuf};

pub struct Roms {
    pub control: [Vec<u8>; 6],
    pub kernel: Vec<u8>,
}

impl Roms {
    pub fn load(cw_dir: &Path, kernel: &Path) -> Result<Self, String> {
        let mut control: [Vec<u8>; 6] = Default::default();
        for i in 0..6 {
            let path = cw_dir.join(format!("cw{}-rom.bin", i + 1));
            let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if bytes.len() < 8192 {
                return Err(format!("{}: expected 8192 bytes, got {}", path.display(), bytes.len()));
            }
            control[i] = bytes;
        }
        let kernel_bytes = fs::read(kernel).map_err(|e| format!("{}: {e}", kernel.display()))?;
        if kernel_bytes.is_empty() || kernel_bytes.len() > 0x6000 {
            return Err(format!(
                "{}: kernel ROM length {} is outside 1..=24576",
                kernel.display(),
                kernel_bytes.len()
            ));
        }
        Ok(Self {
            control,
            kernel: kernel_bytes,
        })
    }

    pub fn control_word(&self, addr: usize) -> [u8; 6] {
        let mut raw = [0u8; 6];
        for i in 0..6 {
            raw[i] = self.control[i][addr];
        }
        raw
    }
}

pub fn default_cw_dir() -> PathBuf {
    PathBuf::from("roms/system")
}

pub fn default_kernel() -> PathBuf {
    PathBuf::from("roms/system/kernel-rom.bin")
}
