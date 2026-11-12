mod common;
use flate2::read::GzDecoder;
use serde_json::{json, Value};
use std::{fs, io::Read, path::Path, process::Command};
fn run(args: &[String]) -> std::process::Output {
    let output = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{:?}: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    output
}
fn load(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}
#[test]
fn independent_and_combined_validation_profiles_preserve_full_partial_and_checkpoint_worlds() {
    let dir = std::env::temp_dir().join(format!("teros-validation-profile-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut raw = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/world-forest-16-30.json.gz").as_slice())
        .read_to_end(&mut raw)
        .unwrap();
    let fixture: Value = serde_json::from_slice(&raw).unwrap();
    let source = dir.join("source.json");
    fs::write(&source, serde_json::to_vec(&fixture["after"]).unwrap()).unwrap();
    let input = dir.join("full.json");
    // Publish two real days so every tested validation phase has sealed history.
    run(&[
        "advance".into(),
        format!("--input={}", source.display()),
        format!("--output={}", input.display()),
        "--days=2".into(),
    ]);
    let partial = dir.join("partial.json");
    run(&[
        "step".into(),
        format!("--input={}", input.display()),
        format!("--output={}", partial.display()),
        "--jobs=1".into(),
    ]);
    assert!(load(&partial)["regional_graph"].get("day_work").is_some());
    for (name, source) in [("full", &input), ("partial", &partial)] {
        let original = fs::read(source).unwrap();
        let mut outputs = Vec::new();
        let mut profiles = Vec::new();
        for (mode, flags) in [
            ("plain", vec![]),
            ("functions", vec!["--profile-functions", "--profile-stages"]),
            ("validation", vec!["--profile-validation=true"]),
            (
                "combined",
                vec![
                    "--profile-validation",
                    "--profile-functions",
                    "--profile-stages",
                ],
            ),
        ] {
            let output = dir.join(format!("{name}-{mode}.json"));
            let profile = dir.join(format!("{name}-{mode}-profile.json"));
            let checkpoints = dir.join(format!("{name}-{mode}-checkpoints"));
            let mut args = vec![
                "advance".into(),
                format!("--input={}", source.display()),
                format!("--output={}", output.display()),
                "--days=2".into(),
                format!("--profile-output={}", profile.display()),
                format!("--checkpoint-directory={}", checkpoints.display()),
                "--checkpoint-interval=1".into(),
            ];
            args.extend(flags.into_iter().map(str::to_owned));
            run(&args);
            let p = load(&profile);
            for entry in fs::read_dir(&checkpoints).unwrap() {
                let checkpoint = entry.unwrap().path();
                run(&[
                    "validate".into(),
                    format!("--input={}", checkpoint.display()),
                ]);
                common::semantic_blocks(&load(&checkpoint));
            }
            outputs.push(fs::read(&output).unwrap());
            profiles.push(p);
        }
        for actual in &outputs[1..] {
            assert_eq!(
                actual, &outputs[0],
                "{name}: diagnostics changed saved bytes"
            );
            assert!(teros_simulation::util::same(
                &common::semantic_blocks(&serde_json::from_slice(actual).unwrap()),
                &common::semantic_blocks(&serde_json::from_slice(&outputs[0]).unwrap())
            ));
        }
        assert_eq!(
            profiles[0]["validation"],
            json!({"enabled":false,"phases":{}})
        );
        assert_eq!(profiles[1]["validation"]["enabled"], false);
        assert_eq!(profiles[2]["functions"]["enabled"], false);
        assert_eq!(profiles[2]["features"]["validation"], true);
        for p in [&profiles[2], &profiles[3]] {
            let phases = &p["validation"]["phases"];
            assert_eq!(phases["initial"]["calls"], 1);
            assert_eq!(phases["checkpoint"]["calls"], 2);
            assert_eq!(phases["final"]["calls"], 1);
            for phase in ["initial", "checkpoint", "final"] {
                assert!(
                    phases[phase]["components"]["residents.validate"]["calls"]
                        .as_u64()
                        .unwrap()
                        > 0
                );
                assert!(
                    phases[phase]["counters"]["residents.records_examined"]
                        .as_u64()
                        .unwrap()
                        > 0
                );
                let counters = &phases[phase]["counters"];
                let decoded = counters["archive.decoded_blocks"].as_u64().unwrap_or(0);
                let reused = counters["archive.reused_blocks"].as_u64().unwrap_or(0);
                assert!(decoded + reused > 0, "{phase}: no sealed blocks checked");
                assert_eq!(
                    counters["archive.decode_attempts"].as_u64().unwrap_or(0),
                    decoded
                );
                if phase == "initial" {
                    assert!(decoded > 0);
                    assert_eq!(reused, 0);
                } else {
                    assert!(
                        reused > 0,
                        "{phase}: previously verified blocks were not reused"
                    );
                    assert!(counters["archive.reused_header_rows"].as_u64().unwrap() >= reused);
                }
                assert!(phases[phase]["seconds"].as_f64().unwrap() >= 0.0);
            }
            if name == "partial" {
                assert_eq!(
                    phases["initial"]["components"]["scheduler.cursor_errors"]["calls"],
                    1
                );
            }
        }
        assert_eq!(
            profiles[1]["functions"]["counters"],
            profiles[3]["functions"]["counters"]
        );
        for (component, row) in profiles[1]["functions"]["components"].as_object().unwrap() {
            assert_eq!(
                row["calls"],
                profiles[3]["functions"]["components"][component]["calls"]
            );
        }
        for (phase, row) in profiles[2]["validation"]["phases"].as_object().unwrap() {
            assert_eq!(
                row["counters"],
                profiles[3]["validation"]["phases"][phase]["counters"]
            );
        }
        assert_eq!(original, fs::read(source).unwrap());
    }
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn invalid_flags_fail_before_reading_or_overwriting_files() {
    let dir = std::env::temp_dir().join(format!("teros-validation-flags-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("input.json");
    let output = dir.join("output.json");
    let profile = dir.join("profile.json");
    fs::write(&input, "{}").unwrap();
    fs::write(&output, "preserved world").unwrap();
    fs::write(&profile, "preserved profile").unwrap();
    for (flag, with_profile) in [
        ("--profile-validation", false),
        ("--profile-validation=false", true),
        ("--profile-validation=yes", true),
    ] {
        let mut args = vec![
            "advance".into(),
            format!("--input={}", input.display()),
            format!("--output={}", output.display()),
            "--days=1".into(),
            flag.into(),
        ];
        if with_profile {
            args.push(format!("--profile-output={}", profile.display()));
        }
        let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(args)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("Use --profile-validation"));
        assert_eq!(fs::read_to_string(&output).unwrap(), "preserved world");
        assert_eq!(fs::read_to_string(&profile).unwrap(), "preserved profile");
    }
    let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args([
            "validate",
            &format!("--input={}", input.display()),
            "--profile-validation",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert_eq!(fs::read_to_string(input).unwrap(), "{}");
    fs::remove_dir_all(dir).unwrap();
}
