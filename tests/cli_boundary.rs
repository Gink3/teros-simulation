use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
fn directory() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "teros-cli-{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&p).unwrap();
    p
}
#[test]
fn alias_paths_cannot_overwrite_the_source() {
    let dir = directory();
    let input = dir.join("world.json");
    fs::write(&input, "source sentinel").unwrap();
    let alias = dir.join("new/../world.json");
    let output = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args([
            "advance",
            "--input",
            input.to_str().unwrap(),
            "--output",
            alias.to_str().unwrap(),
            "--days",
            "1",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Input and output paths must differ"));
    assert_eq!(fs::read_to_string(&input).unwrap(), "source sentinel");
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn invalid_generation_values_are_not_silently_replaced_by_defaults() {
    let dir = directory();
    let destination = dir.join("out.json");
    let output = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args([
            "generate",
            "--seed=42",
            "--scope=region",
            "--width=8",
            "--height=8",
            "--food-support=false",
            "--output",
            destination.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!destination.exists());
    assert!(String::from_utf8_lossy(&output.stderr).contains("catchment|legacy"));
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn unknown_commands_and_options_fail() {
    let output = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args(["advance", "--unknown=true"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Unknown option"));
}
