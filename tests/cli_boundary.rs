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
#[test]
fn benchmark_trials_are_isolated_and_report_boundary_costs() {
    let dir = directory();
    let input = dir.join("opening.json");
    let report = dir.join("benchmark.json");
    let generated = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args([
            "generate",
            "--seed=42",
            "--profile=quiet_valley:level2",
            "--scope=region",
            "--width=8",
            "--height=8",
            "--biome=forest",
            "--settler-parties=1",
            "--output",
            input.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let original = fs::read(&input).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args([
            "benchmark",
            "--input",
            input.to_str().unwrap(),
            "--output",
            report.to_str().unwrap(),
            "--days=2",
            "--trials=2",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(&input).unwrap(), original);
    let report: serde_json::Value = serde_json::from_slice(&fs::read(report).unwrap()).unwrap();
    assert_eq!(report["opening_residents"], 4);
    assert_eq!(
        report["input_sha256"],
        teros_simulation::codec::digest(&original)
    );
    assert_eq!(report["input_bytes"], original.len());
    assert_eq!(
        report["build_identity"],
        teros_simulation::capabilities::report()["build"]
    );
    for phase in [
        "read",
        "parse_normalize",
        "input_digest",
        "input_buffer_teardown",
        "initial_validate",
        "source_teardown",
    ] {
        assert!(report["seconds"][phase].as_f64().unwrap() >= 0.0);
    }
    let measured_sum = report["seconds"]["read"].as_f64().unwrap()
        + report["seconds"]["parse_normalize"].as_f64().unwrap();
    assert!((report["read_parse_seconds"].as_f64().unwrap() - measured_sum).abs() < 1e-9);
    assert_eq!(
        report["trials"][0]["state_sha256"],
        report["trials"][1]["state_sha256"]
    );
    for trial in report["trials"].as_array().unwrap() {
        for phase in [
            "setup",
            "simulate",
            "validate",
            "serialize",
            "digest",
            "metadata",
            "population",
            "teardown",
        ] {
            assert!(trial["seconds"][phase].as_f64().is_some());
        }
    }
    let direct = dir.join("direct.json");
    let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args([
            "advance",
            "--input",
            input.to_str().unwrap(),
            "--output",
            direct.to_str().unwrap(),
            "--days=2",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let direct: serde_json::Value = serde_json::from_slice(&fs::read(direct).unwrap()).unwrap();
    assert_eq!(
        report["trials"][0]["state_sha256"],
        teros_simulation::codec::digest(&serde_json::to_vec(&direct).unwrap())
    );
    assert_eq!(report["trials"][0]["stages"]["finish"]["jobs"], 2);
    assert!(
        report["trials"][0]["stages"]["frontier"]["seconds"]
            .as_f64()
            .unwrap()
            >= 0.0
    );
    let living = direct["society"]["people"]
        .as_object()
        .unwrap()
        .values()
        .filter(|p| p["alive"] == true)
        .count();
    for trial in report["trials"].as_array().unwrap() {
        assert_eq!(
            trial["functions"],
            serde_json::json!({"enabled":false,"components":{}})
        );
        assert_eq!(trial["workload"], serde_json::json!({"enabled":false}));
        assert_eq!(trial["seconds"]["workload_opening"], 0.0);
        assert_eq!(trial["seconds"]["workload_closing"], 0.0);
        assert_eq!(trial["start_day"], 0);
        assert_eq!(trial["end_day"], 2);
        assert_eq!(trial["population"]["opening_records"], 4);
        assert_eq!(trial["population"]["opening_living"], 4);
        assert_eq!(trial["population"]["closing_living"], living);
        assert_eq!(
            trial["population"]["closing_records"],
            direct["society"]["people"].as_object().unwrap().len()
        );
    }
    let mut observed_counters = None;
    for flag in ["--profile-functions", "--profile-functions=true"] {
        let measured = dir.join("measured.json");
        let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args([
                "benchmark",
                "--input",
                input.to_str().unwrap(),
                "--output",
                measured.to_str().unwrap(),
                "--days=2",
                "--trials=2",
                flag,
            ])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let measured: serde_json::Value =
            serde_json::from_slice(&fs::read(measured).unwrap()).unwrap();
        for trial in measured["trials"].as_array().unwrap() {
            assert_eq!(trial["state_sha256"], report["trials"][0]["state_sha256"]);
            assert_eq!(trial["population"], report["trials"][0]["population"]);
            assert_eq!(trial["functions"]["enabled"], true);
            assert_eq!(trial["functions"]["counters_saturated"], false);
            let counters = &trial["functions"]["counters"];
            assert!(counters["frontier_choice.evaluations"].as_u64().unwrap() > 0);
            if let Some(previous) = &observed_counters {
                assert_eq!(counters, previous);
            }
            observed_counters = Some(counters.clone());
        }
    }
    let mut snapshots = None;
    for flag in ["--profile-workload", "--profile-workload=true"] {
        let measured = dir.join("workload.json");
        let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args([
                "benchmark",
                "--input",
                input.to_str().unwrap(),
                "--output",
                measured.to_str().unwrap(),
                "--days=2",
                "--trials=2",
                "--profile-functions",
                flag,
            ])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let measured: serde_json::Value =
            serde_json::from_slice(&fs::read(measured).unwrap()).unwrap();
        for trial in measured["trials"].as_array().unwrap() {
            assert_eq!(trial["state_sha256"], report["trials"][0]["state_sha256"]);
            assert_eq!(
                &trial["functions"]["counters"],
                observed_counters.as_ref().unwrap()
            );
            assert_eq!(trial["workload"]["enabled"], true);
            assert_eq!(trial["workload"]["opening"]["completed_day"], 0);
            assert_eq!(trial["workload"]["closing"]["completed_day"], 2);
            for phase in ["workload_opening", "workload_closing"] {
                assert!(trial["seconds"][phase].as_f64().unwrap() > 0.0);
            }
            if let Some(previous) = &snapshots {
                assert_eq!(&trial["workload"], previous);
            }
            snapshots = Some(trial["workload"].clone());
        }
    }
    for flag in ["--workload", "--workload=true"] {
        let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(["inspect", "--input", input.to_str().unwrap(), flag])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let observation: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(observation, snapshots.as_ref().unwrap()["opening"]);
    }
    assert_eq!(fs::read(input).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn a_saved_job_checkpoint_resumes_to_the_same_day_without_replaying_work() {
    let dir = directory();
    let input = dir.join("opening.json");
    let checkpoint = dir.join("checkpoint.json");
    let resumed = dir.join("resumed.json");
    let direct = dir.join("direct.json");
    let binary = env!("CARGO_BIN_EXE_teros-simulation");
    let run = |args: &[&str]| {
        let output = Command::new(binary).args(args).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run(&[
        "generate",
        "--seed=42",
        "--profile=quiet_valley:level2",
        "--scope=region",
        "--width=8",
        "--height=8",
        "--biome=forest",
        "--settler-parties=1",
        "--output",
        input.to_str().unwrap(),
    ]);
    run(&[
        "step",
        "--input",
        input.to_str().unwrap(),
        "--output",
        checkpoint.to_str().unwrap(),
        "--jobs=1",
    ]);
    let paused: serde_json::Value =
        serde_json::from_slice(&fs::read(&checkpoint).unwrap()).unwrap();
    assert_eq!(paused["regional_graph"]["simulation_day"], 0);
    assert_eq!(paused["regional_graph"]["day_work"]["stage"], 1);
    let old = fs::read(&checkpoint).unwrap();
    run(&[
        "advance",
        "--input",
        checkpoint.to_str().unwrap(),
        "--output",
        resumed.to_str().unwrap(),
        "--days=1",
    ]);
    run(&[
        "advance",
        "--input",
        input.to_str().unwrap(),
        "--output",
        direct.to_str().unwrap(),
        "--days=1",
    ]);
    let resumed: serde_json::Value = serde_json::from_slice(&fs::read(resumed).unwrap()).unwrap();
    let direct: serde_json::Value = serde_json::from_slice(&fs::read(direct).unwrap()).unwrap();
    assert_eq!(resumed, direct);
    assert_eq!(fs::read(checkpoint).unwrap(), old);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn live_dashboard_receives_the_recorded_opening_census_before_advancing() {
    let dir = directory();
    let input = dir.join("opening.json");
    let output = dir.join("advanced.json");
    let binary = env!("CARGO_BIN_EXE_teros-simulation");
    let generated = Command::new(binary)
        .args([
            "generate",
            "--seed=42",
            "--scope=region",
            "--width=8",
            "--height=8",
            "--biome=forest",
            "--settler-parties=1",
            "--output",
            input.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(generated.status.success());
    let result = Command::new(binary)
        .args([
            "advance",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
            "--days=2",
            "--live",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = String::from_utf8(result.stdout).unwrap();
    let samples: Vec<serde_json::Value> = text
        .lines()
        .filter_map(|line| line.strip_prefix("SETTING_ADVANCE_SAMPLE "))
        .map(|row| serde_json::from_str(row).unwrap())
        .collect();
    assert_eq!(samples.first().unwrap()["day"], 0);
    assert_eq!(samples.first().unwrap()["population"], 4);
    assert_eq!(samples.last().unwrap()["day"], 2);
    assert!(samples
        .windows(2)
        .all(|pair| pair[0]["day"].as_i64().unwrap() < pair[1]["day"].as_i64().unwrap()));
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    assert_eq!(saved["simulated_through_day"], 2);
    assert_eq!(saved["regional_wildlife_version"], 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn learned_values_cli_is_explicit_persistent_and_cannot_upgrade_partial_days() {
    let dir = directory();
    let opening = dir.join("opening.json");
    let advanced = dir.join("advanced.json");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(args)
            .output()
            .unwrap()
    };
    let generated = run(&[
        "generate",
        "--seed=42",
        "--scope=region",
        "--width=8",
        "--height=8",
        "--biome=forest",
        "--settler-parties=1",
        "--output",
        opening.to_str().unwrap(),
    ]);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let bytes = fs::read(&opening).unwrap();
    let old: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(old["society"]["politics"].get("learning").is_none());
    let out = run(&[
        "advance",
        "--input",
        opening.to_str().unwrap(),
        "--output",
        advanced.to_str().unwrap(),
        "--days=2",
        "--enable-learned-values",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(fs::read(&opening).unwrap(), bytes);
    let upgraded: serde_json::Value =
        serde_json::from_slice(&fs::read(&advanced).unwrap()).unwrap();
    assert_eq!(upgraded["society"]["politics"]["learning"]["version"], 2);
    assert!(run(&["validate", "--input", advanced.to_str().unwrap()])
        .status
        .success());
    let partial = dir.join("partial.json");
    let rejected = dir.join("rejected.json");
    assert!(run(&[
        "step",
        "--input",
        opening.to_str().unwrap(),
        "--output",
        partial.to_str().unwrap(),
        "--jobs=1"
    ])
    .status
    .success());
    let out = run(&[
        "advance",
        "--input",
        partial.to_str().unwrap(),
        "--output",
        rejected.to_str().unwrap(),
        "--days=1",
        "--enable-learned-values",
    ]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("completed-day boundary"));
    assert!(!rejected.exists());
    let out = run(&[
        "advance",
        "--input",
        opening.to_str().unwrap(),
        "--output",
        rejected.to_str().unwrap(),
        "--days=1",
        "--enable-learned-values=false",
    ]);
    assert!(!out.status.success());
    assert!(!rejected.exists());
    let learned = dir.join("learned.json");
    assert!(run(&[
        "generate",
        "--seed=42",
        "--scope=region",
        "--width=8",
        "--height=8",
        "--biome=forest",
        "--settler-parties=1",
        "--values-model=learned_v2",
        "--output",
        learned.to_str().unwrap()
    ])
    .status
    .success());
    assert!(run(&["validate", "--input", learned.to_str().unwrap()])
        .status
        .success());
    let out = run(&[
        "generate",
        "--values-model=unknown",
        "--output",
        rejected.to_str().unwrap(),
    ]);
    assert!(!out.status.success());
    assert!(!rejected.exists());
    fs::remove_dir_all(dir).unwrap();
}

fn check_value_extension_cli(field: &str, flag: &str) {
    let dir = directory();
    let opening = dir.join("opening.json");
    let output = dir.join("social.json");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(args)
            .output()
            .unwrap()
    };
    let args = [
        "generate",
        "--seed=42",
        "--scope=region",
        "--width=8",
        "--height=8",
        "--biome=forest",
        "--settler-parties=1",
        "--output",
        opening.to_str().unwrap(),
    ];
    assert!(run(&args).status.success());
    let before = fs::read(&opening).unwrap();
    let bad = run(&[
        "advance",
        "--input",
        opening.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
        "--days=1",
        flag,
    ]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("Enable learned values"));
    assert!(!output.exists());
    assert_eq!(fs::read(&opening).unwrap(), before);
    let ok = run(&[
        "advance",
        "--input",
        opening.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
        "--days=14",
        "--enable-learned-values",
        flag,
    ]);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_eq!(fs::read(&opening).unwrap(), before);
    let world: serde_json::Value = serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
    assert_eq!(world["society"]["politics"][field]["version"], 1);
    assert!(run(&["validate", "--input", output.to_str().unwrap()])
        .status
        .success());
    let checkpoint = dir.join("partial.json");
    let rejected = dir.join("rejected.json");
    assert!(run(&[
        "step",
        "--input",
        opening.to_str().unwrap(),
        "--output",
        checkpoint.to_str().unwrap(),
        "--jobs=1"
    ])
    .status
    .success());
    let bad = run(&[
        "advance",
        "--input",
        checkpoint.to_str().unwrap(),
        "--output",
        rejected.to_str().unwrap(),
        "--days=1",
        "--enable-learned-values",
        flag,
    ]);
    assert!(!bad.status.success());
    assert!(!rejected.exists());
    let false_flag = format!("{flag}=false");
    for extra in [false_flag.as_str(), flag] {
        let mut args = args.to_vec();
        args.push(extra);
        let bad = run(&args);
        assert!(!bad.status.success());
        assert_eq!(fs::read(&opening).unwrap(), before);
    }
    let generated = dir.join("generated-social.json");
    let mut args = args.to_vec();
    *args.last_mut().unwrap() = generated.to_str().unwrap();
    args.extend(["--values-model=learned_v2", flag]);
    let ok = run(&args);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(run(&["validate", "--input", generated.to_str().unwrap()])
        .status
        .success());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn social_learning_cli_requires_explicit_values_and_preserves_input_on_upgrade_errors() {
    check_value_extension_cli("social_learning", "--enable-social-learning");
}

#[test]
fn value_salience_cli_requires_explicit_values_and_preserves_input_on_upgrade_errors() {
    check_value_extension_cli("value_salience", "--enable-value-salience");
}

#[test]
fn upbringing_cli_requires_explicit_values_and_preserves_input_on_upgrade_errors() {
    check_value_extension_cli("upbringing", "--enable-upbringing");
}

#[test]
fn culture_generation_freezes_authored_data_and_rejects_invalid_or_retroactive_options() {
    let dir = directory();
    let output = dir.join("world.json");
    let custom = dir.join("custom.json");
    let catalog = dir.join("catalog.json");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(args)
            .output()
            .unwrap()
    };
    let base = [
        "generate",
        "--seed=42",
        "--scope=region",
        "--width=8",
        "--height=8",
        "--biome=forest",
        "--settler-parties=1",
        "--output",
        output.to_str().unwrap(),
    ];
    assert!(run(&base).status.success());
    let original = fs::read(&output).unwrap();
    for extra in [
        vec!["--cultures=unknown"],
        vec!["--cultures=frontier_v1"],
        vec![
            "--values-model=learned_v2",
            "--cultures=frontier_v1",
            "--culture-definitions=unused",
        ],
        vec![
            "--values-model=learned_v2",
            "--culture-definitions=missing.json",
        ],
    ] {
        let mut args = base.to_vec();
        args.extend(extra);
        assert!(!run(&args).status.success());
        assert_eq!(fs::read(&output).unwrap(), original);
    }
    let mut definitions = teros_simulation::residents::cultures::builtin();
    definitions["id"] = serde_json::json!("authored_v1");
    definitions["defaults"]["position"]["center"] = serde_json::json!(10001);
    fs::write(&catalog, definitions.to_string()).unwrap();
    let mut args = base.to_vec();
    args.extend([
        "--values-model=learned_v2",
        "--culture-definitions",
        catalog.to_str().unwrap(),
    ]);
    assert!(!run(&args).status.success());
    assert_eq!(fs::read(&output).unwrap(), original);
    definitions["defaults"]["position"]["center"] = serde_json::json!(6000);
    fs::write(&catalog, definitions.to_string()).unwrap();
    args[8] = custom.to_str().unwrap();
    let generated = run(&args);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let world: serde_json::Value = serde_json::from_slice(&fs::read(&custom).unwrap()).unwrap();
    assert_eq!(
        world["society"]["politics"]["cultures"]["definitions"]["id"],
        "authored_v1"
    );
    assert_eq!(world["society"]["politics"]["upbringing"]["version"], 1);
    assert_eq!(
        world["society"]["politics"]["social_learning"]["version"],
        1
    );
    fs::remove_file(&catalog).unwrap();
    assert!(run(&["validate", "--input", custom.to_str().unwrap()])
        .status
        .success());
    let before = fs::read(&custom).unwrap();
    let rejected = dir.join("rejected.json");
    assert!(!run(&[
        "advance",
        "--input",
        custom.to_str().unwrap(),
        "--output",
        rejected.to_str().unwrap(),
        "--days=1",
        "--cultures=frontier_v1"
    ])
    .status
    .success());
    assert!(!rejected.exists());
    assert_eq!(fs::read(&custom).unwrap(), before);
    let mut args = base.to_vec();
    args.extend(["--values-model=learned_v2", "--cultures=frontier_v1"]);
    let generated = run(&args);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    assert!(run(&["validate", "--input", output.to_str().unwrap()])
        .status
        .success());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn magic_generation_is_optional_independent_and_freezes_file_rules_without_import_rerolls() {
    let dir = directory();
    let output = dir.join("world.json");
    let custom = dir.join("custom.json");
    let catalog = dir.join("magic.json");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(args)
            .output()
            .unwrap()
    };
    let base = [
        "generate",
        "--seed=42",
        "--scope=region",
        "--width=8",
        "--height=8",
        "--biome=forest",
        "--settler-parties=1",
        "--output",
        output.to_str().unwrap(),
    ];
    assert!(run(&base).status.success());
    let before = fs::read(&output).unwrap();
    let old: serde_json::Value = serde_json::from_slice(&before).unwrap();
    assert!(old["society"].get("magic").is_none());
    for extra in [
        vec!["--magic=unknown"],
        vec!["--magic=false"],
        vec!["--magic=low_magic", "--magic-rules=unused"],
        vec!["--magic-rules=missing.json"],
    ] {
        let mut args = base.to_vec();
        args.extend(extra);
        assert!(!run(&args).status.success());
        assert_eq!(fs::read(&output).unwrap(), before);
    }
    let mut rules = teros_simulation::residents::magic::builtin();
    rules["id"] = serde_json::json!("authored_magic_v1");
    rules["mutation_bps"] = serde_json::json!(10001);
    fs::write(&catalog, rules.to_string()).unwrap();
    let mut args = base.to_vec();
    args.extend(["--magic-rules", catalog.to_str().unwrap()]);
    assert!(!run(&args).status.success());
    assert_eq!(fs::read(&output).unwrap(), before);
    rules["mutation_bps"] = serde_json::json!(100);
    fs::write(&catalog, rules.to_string()).unwrap();
    args[8] = custom.to_str().unwrap();
    let result = run(&args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let world: serde_json::Value = serde_json::from_slice(&fs::read(&custom).unwrap()).unwrap();
    assert_eq!(
        world["society"]["magic"]["rules"]["id"],
        "authored_magic_v1"
    );
    assert!(world["society"]["politics"].get("learning").is_none());
    fs::remove_file(&catalog).unwrap();
    assert!(run(&["validate", "--input", custom.to_str().unwrap()])
        .status
        .success());
    let source = fs::read(&custom).unwrap();
    let rejected = dir.join("rejected.json");
    assert!(!run(&[
        "advance",
        "--input",
        custom.to_str().unwrap(),
        "--output",
        rejected.to_str().unwrap(),
        "--days=1",
        "--magic=low_magic"
    ])
    .status
    .success());
    assert_eq!(fs::read(&custom).unwrap(), source);
    assert!(!rejected.exists());
    let mut args = base.to_vec();
    args.push("--magic=low_magic");
    let result = run(&args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(run(&["validate", "--input", output.to_str().unwrap()])
        .status
        .success());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn established_cli_defaults_to_habitat_and_upgrades_only_explicit_complete_day_copies() {
    let dir = directory();
    let opening = dir.join("modern.json");
    let legacy = dir.join("legacy.json");
    let upgraded = dir.join("upgraded.json");
    let partial = dir.join("partial.json");
    let rejected = dir.join("rejected.json");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(args)
            .output()
            .unwrap()
    };
    let base = [
        "generate",
        "--seed=42",
        "--scope=region",
        "--width=8",
        "--height=8",
        "--width-km=512",
        "--biome=forest",
        "--initialization=established",
        "--output",
        opening.to_str().unwrap(),
    ];
    let result = run(&base);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let modern: serde_json::Value = serde_json::from_slice(&fs::read(&opening).unwrap()).unwrap();
    assert_eq!(
        modern["generation_settings"]["established_catchments"],
        "habitat_v1"
    );
    assert_eq!(
        modern["regional_graph"]["established_catchments"]["origin"],
        "new_world"
    );
    assert!(run(&["validate", "--input", opening.to_str().unwrap()])
        .status
        .success());
    let original = fs::read(&opening).unwrap();
    let mut bad = base.to_vec();
    bad.extend([
        "--food-support=legacy",
        "--established-catchments=habitat_v1",
    ]);
    assert!(!run(&bad).status.success());
    assert_eq!(fs::read(&opening).unwrap(), original);
    let mut args = base.to_vec();
    *args.last_mut().unwrap() = legacy.to_str().unwrap();
    args.push("--established-catchments=legacy");
    let result = run(&args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let before = fs::read(&legacy).unwrap();
    let old: serde_json::Value = serde_json::from_slice(&before).unwrap();
    assert!(old["regional_graph"]
        .get("established_catchments")
        .is_none());
    let result = run(&[
        "advance",
        "--input",
        legacy.to_str().unwrap(),
        "--output",
        upgraded.to_str().unwrap(),
        "--days=1",
        "--enable-food-support",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(&legacy).unwrap(), before);
    let new: serde_json::Value = serde_json::from_slice(&fs::read(&upgraded).unwrap()).unwrap();
    assert_eq!(
        new["regional_graph"]["established_catchments"]["origin"],
        "explicit_upgrade"
    );
    assert!(run(&["validate", "--input", upgraded.to_str().unwrap()])
        .status
        .success());
    assert!(!run(&[
        "advance",
        "--input",
        legacy.to_str().unwrap(),
        "--output",
        rejected.to_str().unwrap(),
        "--days=1",
        "--enable-food-support=false"
    ])
    .status
    .success());
    assert!(!rejected.exists());
    assert_eq!(fs::read(&legacy).unwrap(), before);
    assert!(run(&[
        "step",
        "--input",
        legacy.to_str().unwrap(),
        "--output",
        partial.to_str().unwrap(),
        "--jobs=1"
    ])
    .status
    .success());
    let result = run(&[
        "advance",
        "--input",
        partial.to_str().unwrap(),
        "--output",
        rejected.to_str().unwrap(),
        "--days=1",
        "--enable-food-support",
    ]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("completed-day boundary"));
    assert!(!rejected.exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn periodic_checkpoints_and_opt_in_profiles_preserve_the_same_world() {
    let dir = directory();
    let binary = env!("CARGO_BIN_EXE_teros-simulation");
    let input = dir.join("opening.json");
    let plain = dir.join("plain.json");
    let measured = dir.join("measured.json");
    let profile = dir.join("timings.json");
    let checkpoints = dir.join("checkpoints");
    let run = |args: Vec<String>| {
        let result = Command::new(binary).args(args).output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        result
    };
    run(vec![
        "generate".into(),
        "--seed=42".into(),
        "--scope=region".into(),
        "--width=8".into(),
        "--height=8".into(),
        "--biome=forest".into(),
        "--settler-parties=1".into(),
        format!("--output={}", input.display()),
    ]);
    let source = fs::read(&input).unwrap();
    run(vec![
        "advance".into(),
        format!("--input={}", input.display()),
        format!("--output={}", plain.display()),
        "--days=3".into(),
    ]);
    let output = run(vec![
        "advance".into(),
        format!("--input={}", input.display()),
        format!("--output={}", measured.display()),
        "--days=3".into(),
        "--live".into(),
        format!("--profile-output={}", profile.display()),
        "--profile-stages".into(),
        format!("--checkpoint-directory={}", checkpoints.display()),
        "--checkpoint-interval=2".into(),
    ]);
    assert_eq!(fs::read(&plain).unwrap(), fs::read(&measured).unwrap());
    assert_eq!(source, fs::read(&input).unwrap());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let messages: Vec<serde_json::Value> = stdout
        .lines()
        .filter_map(|l| l.strip_prefix("SETTING_ADVANCE_CHECKPOINT "))
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        messages
            .iter()
            .map(|v| v["day"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        vec![2, 3]
    );
    assert_eq!(
        stdout
            .lines()
            .filter(|l| l.starts_with("SETTING_ADVANCE_SAMPLE "))
            .count(),
        4
    );
    for message in &messages {
        run(vec![
            "validate".into(),
            format!("--input={}", message["path"].as_str().unwrap()),
        ]);
    }
    let resumed = dir.join("resumed.json");
    run(vec![
        "advance".into(),
        format!("--input={}", messages[0]["path"].as_str().unwrap()),
        format!("--output={}", resumed.display()),
        "--days=1".into(),
    ]);
    let expected: serde_json::Value = serde_json::from_slice(&fs::read(&plain).unwrap()).unwrap();
    let actual: serde_json::Value = serde_json::from_slice(&fs::read(resumed).unwrap()).unwrap();
    assert!(
        teros_simulation::util::same(&expected, &actual),
        "Checkpoint resume changed the saved world"
    );
    let report: serde_json::Value = serde_json::from_slice(&fs::read(profile).unwrap()).unwrap();
    assert_eq!(report["features"]["stages"], true);
    assert_eq!(report["checkpoints"], 2);
    assert!(!report["stages"].as_object().unwrap().is_empty());
    for stage in report["stages"].as_object().unwrap().values() {
        assert!(stage["jobs"].as_u64().unwrap() > 0);
        assert!(stage["seconds"].as_f64().unwrap() >= 0.0);
    }
    for key in [
        "read_parse",
        "validate_initial",
        "initialize_upgrade",
        "simulate",
        "checkpoint_validate",
        "checkpoint_write",
        "validate_final",
        "serialize_write",
        "teardown",
    ] {
        assert!(report["seconds"][key].as_f64().unwrap() >= 0.0, "{key}");
    }
    assert_eq!(report["reused_final_checkpoint"], false);
    let copied = dir.join("copied.json");
    let copy_profile = dir.join("copy-timings.json");
    let copied_checkpoints = dir.join("copied-checkpoints");
    run(vec![
        "advance".into(),
        format!("--input={}", input.display()),
        format!("--output={}", copied.display()),
        "--days=3".into(),
        format!("--profile-output={}", copy_profile.display()),
        format!("--checkpoint-directory={}", copied_checkpoints.display()),
        "--checkpoint-interval=2".into(),
        "--reuse-final-checkpoint".into(),
    ]);
    let copied_bytes = fs::read(&copied).unwrap();
    assert_eq!(copied_bytes, fs::read(&plain).unwrap());
    assert_eq!(copied_bytes, fs::read(copied_checkpoints.join("day-0000000003.json")).unwrap());
    run(vec!["validate".into(), format!("--input={}", copied.display())]);
    let report: serde_json::Value = serde_json::from_slice(&fs::read(copy_profile).unwrap()).unwrap();
    assert_eq!(report["reused_final_checkpoint"], true);
    assert_eq!(report["seconds"]["validate_final"], 0.0);
    for extra in [
        "--reuse-final-checkpoint",
        "--profile-stages",
        "--profile-stages=false",
        "--checkpoint-interval=0",
        "--checkpoint-interval=2",
    ] {
        let out = dir.join("rejected.json");
        let result = Command::new(binary)
            .args([
                "advance",
                &format!("--input={}", input.display()),
                &format!("--output={}", out.display()),
                "--days=1",
                extra,
            ])
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(!out.exists());
    }
    let result = Command::new(binary)
        .args([
            "advance",
            &format!("--input={}", input.display()),
            &format!("--output={}", dir.join("rejected.json").display()),
            "--days=1",
            &format!("--checkpoint-directory={}", checkpoints.display()),
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_benchmark_profile_flags_fail_before_reading_or_writing() {
    let dir = directory();
    let output = dir.join("report.json");
    fs::write(&output, "keep existing report").unwrap();
    for flag in [
        "--profile-functions=false",
        "--profile-functions=yes",
        "--profile-functions=",
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args([
                "benchmark",
                "--input=does-not-exist.json",
                "--output",
                output.to_str().unwrap(),
                "--days=1",
                flag,
            ])
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("Use --profile-functions"));
        assert_eq!(fs::read_to_string(&output).unwrap(), "keep existing report");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn workload_flags_reject_values_before_any_input_or_output_io() {
    let dir = directory();
    let destination = dir.join("sentinel.json");
    fs::write(&destination, "preserve me").unwrap();
    for (command, name) in [("inspect", "workload"), ("benchmark", "profile-workload")] {
        for value in ["false", "yes", ""] {
            let mut process = Command::new(env!("CARGO_BIN_EXE_teros-simulation"));
            process.args([
                command,
                "--input=missing-input.json",
                &format!("--{name}={value}"),
            ]);
            if command == "benchmark" {
                process.args(["--output", destination.to_str().unwrap()]);
            }
            let result = process.output().unwrap();
            assert!(!result.status.success());
            assert!(String::from_utf8_lossy(&result.stderr).contains(&format!("Use --{name}")));
            assert!(!String::from_utf8_lossy(&result.stderr).contains("Read missing"));
        }
    }
    assert_eq!(fs::read_to_string(destination).unwrap(), "preserve me");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn inspect_decision_uses_explicit_ids_and_rejects_conflicting_modes_before_io() {
    let dir = directory();
    let input = dir.join("world.json");
    let mut world=teros_simulation::geography::generate(&serde_json::json!({"seed":42,"scope":"region","width":8,"height":8,"biome":"forest","initialization":"established"})).unwrap();
    teros_simulation::scheduler::initialize(&mut world).unwrap();
    teros_simulation::scheduler::process_day(&mut world).unwrap();
    let (id, decision) = world["society"]["decisions"]
        .as_object()
        .unwrap()
        .iter()
        .next()
        .unwrap();
    let bytes = serde_json::to_vec(&world).unwrap();
    fs::write(&input, &bytes).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args([
            "inspect",
            "--input",
            input.to_str().unwrap(),
            "--decision",
            id,
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["kind"], "teros_decision_report");
    assert_eq!(report["status"], "found");
    assert_eq!(
        report["variants"][0]["record"],
        teros_simulation::util::canonical(decision)
    );
    assert_eq!(fs::read(&input).unwrap(), bytes);
    for flags in [vec!["--decision=a", "--workload"], vec!["--decision="]] {
        let output = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(["inspect", "--input=missing-input.json"])
            .args(flags)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("Choose --workload or --decision")
                || error.contains("nonempty decision ID")
        );
        assert!(!error.contains("Read missing"));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn event_inspection_modes_reject_bad_ids_before_io_and_preserve_the_source() {
    let dir = directory();
    let input = dir.join("history.json");
    let world = serde_json::json!({"kind":"teros_setting_export","regional_graph":{"simulation_day":0},"setting_history":{"sequence":2,"events":[
        {"id":1,"at":0,"domain":"action","kind":"receipt","subject":"town","cause":"decision/choice","location":[],"data":{"actor_name":"Ada"}},
        {"id":2,"at":0,"domain":"action","kind":"receipt","subject":"town","cause":"history/1","location":[],"data":{"effects":{"wood":-1}}}]}});
    let bytes = serde_json::to_vec(&world).unwrap();
    fs::write(&input, &bytes).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args(["inspect", "--input", input.to_str().unwrap(), "--event=2"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["kind"], "teros_event_report");
    assert_eq!(
        report["nodes"][1]["capture"]["event"]["data"]["actor_name"],
        "Ada"
    );
    assert_eq!(report["nodes"][2]["decision_id"], "choice");
    assert_eq!(fs::read(&input).unwrap(), bytes);
    for id in ["0", "-1", "true", "", "1.5", "9223372036854775808"] {
        let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args([
                "inspect",
                "--input=missing-input.json",
                &format!("--event={id}"),
            ])
            .output()
            .unwrap();
        assert!(!result.status.success());
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains("positive integer event ID"));
        assert!(!error.contains("Read missing"));
    }
    for mode in ["--decision=a", "--workload"] {
        let result = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
            .args(["inspect", "--input=missing-input.json", "--event=1", mode])
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr)
            .contains("Choose --workload or --decision or --event"));
    }
    fs::remove_dir_all(dir).unwrap();
}
