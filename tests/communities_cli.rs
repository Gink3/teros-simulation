use serde_json::Value;
use std::{fs, process::Command};
#[test]
fn cli_defaults_and_explicit_completed_day_conversion_preserve_imports() {
    let dir = std::env::temp_dir().join(format!("teros-cooperation-cli-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let binary = env!("CARGO_BIN_EXE_teros-simulation");
    let gen = |name: &str, extra: &[&str]| {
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
    let modern = gen("modern.json", &[]);
    let w: Value = serde_json::from_slice(&fs::read(modern).unwrap()).unwrap();
    assert_eq!(
        w["generation_settings"]["founding_communities"],
        "cooperative_v1"
    );
    assert_eq!(
        w["society"]["frontier"]["cooperation"]["cohorts"]["arrival/0"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(w["generation_settings"]["founding_households"], "varied_v1");
    assert_eq!(w["generation_settings"]["founding_spacing"], "local_claims_v1");
    assert_eq!(w["society"]["frontier"]["founding_spacing"], "local_claims_v1");
    let parties = w["society"]["frontier"]["parties"].as_object().unwrap();
    let mut total = 0;
    for party in parties.values() {
        let roster = party["household_members"].as_array().unwrap();
        assert!((3..=8).contains(&roster.len()));
        total += roster.len();
        assert_eq!(party["food"], 14 * roster.len());
        assert_eq!(party["ledger"]["initial_food"], party["food"]);
        for member in &roster[2..] {
            let child = &w["society"]["people"][member.as_str().unwrap()];
            assert_eq!(child["parent_ids"], serde_json::json!(&roster[..2]));
        }
    }
    assert_eq!(w["generation_settings"]["initial_residents"], total);
    assert_eq!(w["society"]["people"].as_object().unwrap().len(), total);
    let legacy = gen("legacy.json", &[
        "--founding-communities=legacy",
        "--founding-households=fixed_four",
        "--founding-spacing=legacy",
    ]);
    let before = fs::read(&legacy).unwrap();
    let legacy_world: Value = serde_json::from_slice(&before).unwrap();
    assert!(legacy_world["generation_settings"].get("founding_spacing").is_none());
    assert!(legacy_world["society"]["frontier"].get("founding_spacing").is_none());
    let output = dir.join("upgraded.json");
    let result = Command::new(binary)
        .args([
            "advance",
            &format!("--input={}", legacy.display()),
            &format!("--output={}", output.display()),
            "--days=1",
            "--enable-cooperative-founding",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(before, fs::read(&legacy).unwrap());
    let w: Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    assert_eq!(w["society"]["frontier"]["cooperation"]["enabled_day"], 0);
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
        (&legacy, "--enable-cooperative-founding=false"),
        (&partial, "--enable-cooperative-founding"),
    ] {
        let output = dir.join("rejected.json");
        let bytes = fs::read(source).unwrap();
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
        assert_eq!(bytes, fs::read(source).unwrap());
    }
    fs::remove_dir_all(dir).unwrap();
}
