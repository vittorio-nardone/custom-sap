//! Boot-suite preflight. The release ROM does not contain the tests, so this
//! loads or builds the hardware self-test ROM, runs it, and reports the result.

use crate::diag::print_regs;
use crate::machine::Machine;
use crate::rom::Roms;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

const PREFLIGHT_CYCLES: u64 = 5_000_000;
const TESTS_STARTED: u8 = 0x7E;
const TESTS_PASSED: u8 = 0x0E;

struct RestoreConfig {
    path: PathBuf,
    text: String,
}

impl Drop for RestoreConfig {
    fn drop(&mut self) {
        let _ = fs::write(&self.path, &self.text);
    }
}

pub fn repo_root() -> Result<PathBuf, String> {
    for candidate in [PathBuf::from("."), PathBuf::from(".."), PathBuf::from("../..")] {
        if candidate.join("src/kernel/kernel.asm").is_file() {
            return Ok(candidate);
        }
    }
    Err("src/kernel/kernel.asm not found; run otto-sim from the repository".into())
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn selftest_rom_is_current(root: &Path, rom: &Path) -> bool {
    let Some(rom_time) = file_mtime(rom) else {
        return false;
    };
    let sources = [
        "src/kernel/kernel.asm",
        "src/kernel/build_config.asm",
        "src/kernel/tests.asm",
        "src/kernel/math.asm",
        "src/kernel/float.asm",
        "src/pascal/pmachine.asm",
    ];
    sources.iter().all(|rel| {
        file_mtime(&root.join(rel))
            .map(|src_time| rom_time >= src_time)
            .unwrap_or(false)
    })
}

pub fn build_boot_test_rom(root: &Path) -> Result<PathBuf, String> {
    let official = root.join("roms/selftest/kernel-rom.bin");
    if selftest_rom_is_current(root, &official) {
        return Ok(official);
    }

    let config = root.join("src/kernel/build_config.asm");
    let config_text = fs::read_to_string(&config).map_err(|e| format!("{}: {e}", config.display()))?;
    let selftest_config = if config_text.contains("#const BUILD_SELFTEST = 0") {
        config_text.replacen("#const BUILD_SELFTEST = 0", "#const BUILD_SELFTEST = 1", 1)
    } else if config_text.contains("#const BUILD_SELFTEST = 1") {
        config_text.clone()
    } else {
        return Err(format!("{}: BUILD_SELFTEST setting not found", config.display()));
    };

    let _restore = RestoreConfig {
        path: config.clone(),
        text: config_text,
    };
    fs::write(&config, selftest_config).map_err(|e| format!("{}: {e}", config.display()))?;

    let kernel = root.join("src/kernel/kernel.asm");
    let out = std::env::temp_dir().join("otto-sim-boot-tests.bin");
    let output = Command::new("customasm")
        .arg(&kernel)
        .args(["-f", "binary", "-o"])
        .arg(&out)
        .current_dir(root)
        .output()
        .map_err(|e| format!("customasm: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!("self-test ROM assembly failed:\n{stdout}{stderr}"));
    }
    let len = fs::metadata(&out)
        .map_err(|e| format!("{}: {e}", out.display()))?
        .len();
    if len == 0 || len > 0x6000 {
        return Err(format!("self-test ROM length {len} is outside 1..=24576"));
    }
    Ok(out)
}

pub fn run_boot_tests(cw_dir: &Path, rom_path: &Path) -> Result<u64, String> {
    let roms = Roms::load(cw_dir, rom_path)?;
    let mut machine = Machine::new(roms);
    let mut saw_start = false;
    let mut saw_pass = false;
    let mut saw_prompt = false;

    while machine.cycles < PREFLIGHT_CYCLES {
        match machine.microstep() {
            Ok(true) => {}
            Ok(false) => {
                print_regs(&machine);
                return Err(fail_reason(machine.out));
            }
            Err(e) => {
                print_regs(&machine);
                return Err(e);
            }
        }
        if machine.out == TESTS_STARTED {
            saw_start = true;
        }
        if machine.out == TESTS_PASSED {
            saw_pass = true;
        }
        if machine.tx.contains(&b'>') {
            saw_prompt = true;
        }
        machine.tx.clear();
        if saw_prompt && !saw_start {
            return Err("boot-test ROM did not start MICROCODE_test".into());
        }
        if saw_start && saw_pass && saw_prompt {
            return Ok(machine.cycles);
        }
    }

    print_regs(&machine);
    if !saw_start {
        Err("boot-test ROM did not start MICROCODE_test".into())
    } else if !saw_pass {
        Err("boot tests did not finish MICROCODE_test".into())
    } else {
        Err("boot tests passed but the kernel did not reach the prompt".into())
    }
}

fn fail_reason(out: u8) -> String {
    match out {
        0xFA => "boot tests failed: MATH_test (OUT=0xFA)".into(),
        0xFB => "boot tests failed: FLOAT_test (OUT=0xFB)".into(),
        n => format!("boot tests failed: MICROCODE_test #{n} (OUT=0x{n:02X})"),
    }
}
