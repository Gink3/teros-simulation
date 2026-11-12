mod common;
use serde_json::Value;
use std::{collections::BTreeMap, fs, io::Read, path::Path, process::Command};
fn load(p: &Path) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}
fn run(args: &[String]) {
    let out = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
fn accounting(functions: &Value) {
    let trace = &functions["callers"];
    assert_eq!(trace["enabled"], true);
    assert_eq!(trace["dropped_edge_observations"], 0);
    assert_eq!(trace["untracked_frames"], 0);
    assert_eq!(trace["unfinished_scopes"], 0);
    assert_eq!(trace["counters_saturated"], false);
    let edges = trace["edges"].as_array().unwrap();
    assert!(!edges.is_empty());
    assert!(edges.len() <= 1024);
    assert!(trace["max_active_scopes"].as_u64().unwrap() <= 64);
    let mut totals: BTreeMap<&str, (u64, f64)> = BTreeMap::new();
    for edge in edges {
        assert!(["root", "scope"].contains(&edge["caller_kind"].as_str().unwrap()));
        if edge["caller_kind"] == "scope" {
            assert!(functions["components"]
                .get(edge["caller"].as_str().unwrap())
                .is_some());
        }
        let row = totals.entry(edge["callee"].as_str().unwrap()).or_default();
        row.0 += edge["calls"].as_u64().unwrap();
        row.1 += edge["seconds"].as_f64().unwrap();
    }
    assert_eq!(
        totals.len(),
        functions["components"].as_object().unwrap().len()
    );
    for (name, row) in functions["components"].as_object().unwrap() {
        assert_eq!(totals[name.as_str()].0, row["calls"].as_u64().unwrap());
        assert!((totals[name.as_str()].1 - row["seconds"].as_f64().unwrap()).abs() < 1e-8);
    }
}
#[test]
fn callers_preserve_full_partial_checkpoint_and_benchmark_execution() {
    let dir = std::env::temp_dir().join(format!("teros-callers-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(include_bytes!("fixtures/world-forest-16-30.json.gz").as_slice())
        .read_to_end(&mut raw)
        .unwrap();
    let fixture: Value = serde_json::from_slice(&raw).unwrap();
    let full = dir.join("full.json");
    fs::write(&full, serde_json::to_vec(&fixture["after"]).unwrap()).unwrap();
    let partial = dir.join("partial.json");
    run(&[
        "step".into(),
        format!("--input={}", full.display()),
        format!("--output={}", partial.display()),
        "--jobs=1".into(),
    ]);
    assert!(load(&partial)["regional_graph"].get("day_work").is_some());
    for (name, input) in [("full", &full), ("partial", &partial)] {
        let original = fs::read(input).unwrap();
        let mut worlds = Vec::new();
        let mut profiles = Vec::new();
        let mut checkpoints = Vec::new();
        for traced in [false, true] {
            let label = format!("{name}-{traced}");
            let out = dir.join(format!("{label}.json"));
            let profile = dir.join(format!("{label}-profile.json"));
            let cp = dir.join(format!("{label}-checkpoints"));
            let mut args = vec![
                "advance".into(),
                format!("--input={}", input.display()),
                format!("--output={}", out.display()),
                "--days=2".into(),
                format!("--profile-output={}", profile.display()),
                "--profile-functions".into(),
                "--profile-stages".into(),
                "--profile-validation".into(),
                format!("--checkpoint-directory={}", cp.display()),
                "--checkpoint-interval=1".into(),
            ];
            if traced {
                args.push("--profile-callers".into());
            }
            run(&args);
            let p = load(&profile);
            if traced {
                accounting(&p["functions"]);
            } else {
                assert!(p["functions"].get("callers").is_none());
            }
            let mut checked = BTreeMap::new();
            for f in fs::read_dir(cp).unwrap() {
                let f = f.unwrap().path();
                run(&["validate".into(), format!("--input={}", f.display())]);
                common::semantic_blocks(&load(&f));
                checked.insert(f.file_name().unwrap().to_owned(), fs::read(f).unwrap());
            }
            checkpoints.push(checked);
            worlds.push(fs::read(&out).unwrap());
            profiles.push(p);
        }
        assert_eq!(worlds[0], worlds[1]);
        assert_eq!(checkpoints[0], checkpoints[1]);
        assert_eq!(
            profiles[0]["functions"]["counters"],
            profiles[1]["functions"]["counters"]
        );
        for (key, row) in profiles[0]["functions"]["components"].as_object().unwrap() {
            assert_eq!(
                row["calls"],
                profiles[1]["functions"]["components"][key]["calls"]
            );
        }
        for (key, row) in profiles[0]["stages"].as_object().unwrap() {
            assert_eq!(row["jobs"], profiles[1]["stages"][key]["jobs"]);
        }
        assert_eq!(original, fs::read(input).unwrap());
    }
    let mut benches = Vec::new();
    for traced in [false, true] {
        let out = dir.join(format!("bench-{traced}.json"));
        let mut args = vec![
            "benchmark".into(),
            format!("--input={}", full.display()),
            format!("--output={}", out.display()),
            "--days=2".into(),
            "--trials=2".into(),
            "--profile-functions".into(),
            "--profile-workload".into(),
        ];
        if traced {
            args.push("--profile-callers=true".into());
        }
        run(&args);
        benches.push(load(&out));
    }
    for n in 0..2 {
        let a = &benches[0]["trials"][n];
        let b = &benches[1]["trials"][n];
        accounting(&b["functions"]);
        assert_eq!(a["state_sha256"], b["state_sha256"]);
        assert_eq!(a["workload"], b["workload"]);
        assert_eq!(a["functions"]["counters"], b["functions"]["counters"]);
    }
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn invalid_caller_flags_fail_before_reading_input_or_overwriting_outputs() {
    let dir = std::env::temp_dir().join(format!("teros-callers-invalid-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let output = dir.join("keep.json");
    fs::write(&output, b"preserve").unwrap();
    let profile = dir.join("profile.json");
    fs::write(&profile, b"profile sentinel").unwrap();
    for command in ["advance", "benchmark"] {
        for flags in [
            vec!["--profile-callers"],
            vec!["--profile-functions", "--profile-callers=false"],
            vec!["--profile-functions", "--profile-callers=invalid"],
        ] {
            let out = Command::new(env!("CARGO_BIN_EXE_teros-simulation"))
                .args([
                    command,
                    "--input=/nonexistent/caller-input.json",
                    "--days=1",
                    &format!("--output={}", output.display()),
                ])
                .args(if command == "advance" {
                    vec![format!("--profile-output={}", profile.display())]
                } else {
                    vec![]
                })
                .args(flags)
                .output()
                .unwrap();
            assert!(!out.status.success());
            let error = String::from_utf8_lossy(&out.stderr);
            assert!(error.contains("profile-callers"), "{error}");
            assert!(!error.contains("Read "));
            assert_eq!(fs::read(&output).unwrap(), b"preserve");
            assert_eq!(fs::read(&profile).unwrap(), b"profile sentinel");
        }
    }
    fs::remove_dir_all(dir).unwrap();
}
