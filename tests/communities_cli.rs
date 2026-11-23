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

#[test]
fn guest_construction_survives_native_save_partial_jobs_and_full_reload() {
    let dir = std::env::temp_dir().join(format!("teros-guest-continuation-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let binary = env!("CARGO_BIN_EXE_teros-simulation");
    let run = |args: Vec<String>| {
        let result = Command::new(binary).args(&args).output().unwrap();
        assert!(
            result.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    };
    let file = |name: &str| dir.join(name).display().to_string();
    run(vec![
        "generate".into(),
        "--seed=42".into(),
        "--scope=region".into(),
        "--width=8".into(),
        "--height=8".into(),
        "--width-km=512".into(),
        "--biome=forest".into(),
        "--settler-parties=16".into(),
        "--founding-households=fixed_four".into(),
        "--founding-spacing=legacy".into(),
        "--founding-communities=cooperative_v1".into(),
        format!("--output={}", file("day0.json")),
    ]);
    let initial = fs::read(file("day0.json")).unwrap();
    run(vec![
        "advance".into(),
        format!("--input={}", file("day0.json")),
        "--days=120".into(),
        format!("--output={}", file("full.json")),
    ]);
    run(vec![
        "advance".into(),
        format!("--input={}", file("day0.json")),
        "--days=65".into(),
        format!("--output={}", file("day65.json")),
    ]);
    run(vec![
        "step".into(),
        format!("--input={}", file("day65.json")),
        "--jobs=7".into(),
        format!("--output={}", file("partial.json")),
    ]);
    let partial: Value = serde_json::from_slice(&fs::read(file("partial.json")).unwrap()).unwrap();
    assert_eq!(partial["simulated_through_day"], 65);
    assert!(partial["regional_graph"]["day_work"].is_object());
    run(vec![
        "advance".into(),
        format!("--input={}", file("partial.json")),
        "--days=55".into(),
        format!("--output={}", file("resumed.json")),
    ]);
    run(vec![
        "validate".into(),
        format!("--input={}", file("resumed.json")),
    ]);
    let mut full: Value = serde_json::from_slice(&fs::read(file("full.json")).unwrap()).unwrap();
    let mut resumed: Value =
        serde_json::from_slice(&fs::read(file("resumed.json")).unwrap()).unwrap();
    let count: usize = full["society"]["admissions"]["records"]
        .as_object()
        .unwrap()
        .values()
        .map(|r| r["housing_work"].as_array().map_or(0, Vec::len))
        .sum();
    assert!(
        count > 0,
        "continuation must exercise actual guest construction"
    );
    // Native/Godot input normalization already converts whole floats such as
    // old wildlife weights12.0 into integers. Compare the established boundary
    // meaning, preserving all nonintegral values, residents, receipts and jobs.
    teros_simulation::util::canonicalize_in_place(&mut full);
    teros_simulation::util::canonicalize_in_place(&mut resumed);
    assert!(
        full == resumed,
        "guest-work save/partial-job continuation changed world meaning"
    );
    assert_eq!(initial, fs::read(file("day0.json")).unwrap());
    fs::remove_dir_all(dir).unwrap();
}
