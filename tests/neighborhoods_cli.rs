use serde_json::Value;
use std::{fs, process::Command};
#[test]
fn new_world_defaults_and_explicit_legacy_upgrade_are_unambiguous() {
    let dir = std::env::temp_dir().join(format!("teros-neighbors-cli-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let binary = env!("CARGO_BIN_EXE_teros-simulation");
    let generate = |name: &str, extra: &[&str]| {
        let output = dir.join(name);
        let result = Command::new(binary)
            .args([
                "generate",
                "--seed=42",
                "--scope=region",
                "--width=8",
                "--height=8",
                "--biome=forest",
                "--settler-parties=4",
                "--founding-households=fixed_four",
                "--founding-spacing=legacy",
            ])
            .args(extra)
            .arg(format!("--output={}", output.display()))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        output
    };
    let modern = generate("modern.json", &[]);
    let w: Value = serde_json::from_slice(&fs::read(modern).unwrap()).unwrap();
    assert_eq!(w["generation_settings"]["social_friction"], "neighbors_v1");
    assert_eq!(w["society"]["neighborhoods"]["enabled_day"], 0);
    let legacy = generate("legacy.json", &["--social-friction=legacy"]);
    let bytes = fs::read(&legacy).unwrap();
    let w: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(w["society"].get("neighborhoods").is_none());
    let output = dir.join("continued.json");
    let profile = dir.join("profile.json");
    let result = Command::new(binary)
        .args([
            "advance",
            &format!("--input={}", legacy.display()),
            &format!("--output={}", output.display()),
            "--days=1",
            "--enable-social-friction",
            &format!("--profile-output={}", profile.display()),
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(bytes, fs::read(&legacy).unwrap());
    let w: Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    assert_eq!(w["society"]["neighborhoods"]["enabled_day"], 0);
    let p: Value = serde_json::from_slice(&fs::read(profile).unwrap()).unwrap();
    assert_eq!(p["models"]["neighborhood_friction"], true);
    let partial = dir.join("partial.json");
    assert!(Command::new(binary)
        .args([
            "step",
            &format!("--input={}", legacy.display()),
            &format!("--output={}", partial.display()),
            "--jobs=1"
        ])
        .output()
        .unwrap()
        .status
        .success());
    for (source, flag) in [
        (&legacy, "--enable-social-friction=false"),
        (&partial, "--enable-social-friction"),
    ] {
        let output = dir.join("rejected.json");
        let old = fs::read(source).unwrap();
        let result = Command::new(binary)
            .args([
                "advance",
                &format!("--input={}", source.display()),
                &format!("--output={}", output.display()),
                "--days=1",
                flag,
            ])
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(!output.exists());
        assert_eq!(old, fs::read(source).unwrap());
    }
    fs::remove_dir_all(dir).unwrap();
}
