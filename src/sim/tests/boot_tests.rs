use otto_sim::boot_tests::{build_boot_test_rom, run_boot_tests};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn boot_suite_passes_on_the_selftest_rom() {
    let root = root();
    let rom = build_boot_test_rom(&root).expect("assemble self-test ROM");
    let cycles = run_boot_tests(&root.join("roms/system"), &rom).expect("boot suite");
    assert!(cycles > 0);
    let config = std::fs::read_to_string(root.join("src/kernel/build_config.asm")).unwrap();
    let kernel = std::fs::read_to_string(root.join("src/kernel/kernel.asm")).unwrap();
    assert!(config.contains("#const BUILD_SELFTEST = 0"));
    assert!(kernel.contains("#include \"../pascal/pmachine.asm\""));
}

#[test]
fn release_rom_is_not_accepted_as_the_boot_suite() {
    let root = root();
    let err = run_boot_tests(
        &root.join("roms/system"),
        &root.join("roms/system/kernel-rom.bin"),
    )
    .expect_err("release ROM has no boot suite");
    assert!(
        err.contains("did not start MICROCODE_test"),
        "unexpected error: {err}"
    );
}
