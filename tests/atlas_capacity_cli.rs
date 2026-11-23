use serde_json::Value;
use std::{fs, process::Command};
#[test]
fn cli_defaults_explicit_legacy_and_completed_day_upgrades_preserve_sources() {
    let root =
        std::env::temp_dir().join(format!("teros-atlas-capacity-cli-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let binary = env!("CARGO_BIN_EXE_teros-simulation");
    let generate = |name: &str, flags: &[&str]| {
        let path = root.join(name);
        let r = Command::new(binary)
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
                &format!("--output={}", path.display()),
            ])
            .args(flags)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        path
    };
    let modern = generate("modern.json", &[]);
    let m: Value = serde_json::from_slice(&fs::read(modern).unwrap()).unwrap();
    assert_eq!(m["regional_graph"]["version"], 19);
    assert_eq!(m["generation_settings"]["world_capacity"], "atlas_v1");
    let old = generate("legacy.json", &["--world-capacity=legacy"]);
    let original = fs::read(&old).unwrap();
    let v: Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(v["regional_graph"]["version"], 18);
    assert!(v["regional_graph"].get("entity_capacity").is_none());
    let advanced = root.join("advanced.json");
    let r = Command::new(binary)
        .args([
            "advance",
            &format!("--input={}", old.display()),
            "--days=1",
            "--enable-atlas-capacity",
            &format!("--output={}", advanced.display()),
        ])
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let mut v: Value = serde_json::from_slice(&fs::read(advanced).unwrap()).unwrap();
    assert_eq!(v["regional_graph"]["entity_capacity"]["started_day"], 0);
    assert_eq!(fs::read(&old).unwrap(), original);
    let plain = root.join("plain.json");
    let r = Command::new(binary)
        .args([
            "advance",
            &format!("--input={}", old.display()),
            "--days=1",
            &format!("--output={}", plain.display()),
        ])
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    v["regional_graph"].as_object_mut().unwrap().remove("entity_capacity");
    v["regional_graph"]["version"] = 18.into();
    let plain: Value = serde_json::from_slice(&fs::read(plain).unwrap()).unwrap();
    assert_eq!(v, plain, "Capacity metadata must not alter resident execution");
    let partial = root.join("partial.json");
    assert!(Command::new(binary)
        .args([
            "step",
            &format!("--input={}", old.display()),
            "--jobs=1",
            &format!("--output={}", partial.display())
        ])
        .output()
        .unwrap()
        .status
        .success());
    for (source, flag) in [
        (&old, "--enable-atlas-capacity=false"),
        (&partial, "--enable-atlas-capacity"),
    ] {
        let output = root.join("rejected.json");
        let before = fs::read(source).unwrap();
        let r = Command::new(binary)
            .args([
                "advance",
                &format!("--input={}", source.display()),
                "--days=1",
                flag,
                &format!("--output={}", output.display()),
            ])
            .output()
            .unwrap();
        assert!(!r.status.success());
        assert!(!output.exists());
        assert_eq!(fs::read(source).unwrap(), before);
    }
    let output = root.join("invalid.json");
    let r = Command::new(binary)
        .args([
            "generate",
            "--world-capacity=infinite",
            &format!("--output={}", output.display()),
        ])
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(!output.exists());
    fs::remove_dir_all(root).unwrap();
}
