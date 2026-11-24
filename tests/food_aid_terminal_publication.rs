//! Actual food transfers and owner-scoped proofs must survive terminal publication.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, process::{Command, Output}};
use teros_simulation::{geography, history, scheduler, util::{array, i}};

fn run(args: Vec<String>) -> Output {
    Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap()
}
fn success(args: Vec<String>) -> Output {
    let output = run(args);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    output
}
fn read(path: &Path) -> Value { serde_json::from_slice(&fs::read(path).unwrap()).unwrap() }
fn root(recovery: bool) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("build").join(format!(
        "food-aid-publication-{}-{recovery}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&path).unwrap();
    path
}
fn initial(recovery: bool) -> Value {
    let mut options = json!({
        "seed":42,"scope":"region","width":8,"height":8,"width-km":512,
        "biome":"forest","initialization":"settlers","settler-parties":16,
        "arrival-layout":"clustered","food-support":"catchment",
        "founding-households":"varied_v1","founding-spacing":"local_claims_v1",
        "founding-communities":"cofounding_v4","frontier-farming":"household_v1",
        "household-planning":"food_work_v1","food-aid":"household_food_aid_v1",
        "food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1
    });
    if recovery {
        options["recovery-planning"] = json!("recovery_planning_v1");
        options["recovery-danger-scale"] = json!(16);
    }
    let mut world = geography::generate(&options).unwrap();
    scheduler::initialize(&mut world).unwrap();
    history::sample(&mut world, 0);
    world
}
fn jobs(profile: &Value) -> BTreeMap<String, Value> {
    profile["stages"].as_object().unwrap().iter()
        .map(|(key, value)| (key.clone(), value["jobs"].clone())).collect()
}
fn publication_case(recovery: bool) {
    let dir = root(recovery);
    let opening = dir.join("opening.json");
    fs::write(&opening, serde_json::to_vec(&initial(recovery)).unwrap()).unwrap();
    let opening_bytes = fs::read(&opening).unwrap();
    let partial = dir.join("partial.json");
    success(vec!["step".into(), format!("--input={}", opening.display()),
        format!("--output={}", partial.display()), "--jobs=15".into()]);
    let partial_bytes = fs::read(&partial).unwrap();
    let mut expected = read(&partial);
    assert_eq!(i(&expected["regional_graph"]["simulation_day"]), 0);
    assert!(expected["regional_graph"].get("day_work").is_some());
    teros_simulation::util::canonicalize_in_place(&mut expected);
    // Independent ordinary execution, without native proof ownership or publication.
    for _ in 0..30 { scheduler::process_day(&mut expected).unwrap(); }
    expected["simulated_through_day"] = json!(30);

    let mut profiles = Vec::new();
    let mut outputs = Vec::new();
    for reuse in [false, true] {
        let label = if reuse { "on" } else { "off" };
        let output = dir.join(format!("{label}.json"));
        let profile = dir.join(format!("{label}-profile.json"));
        let checkpoints = dir.join(format!("{label}-checkpoints"));
        let mut args = vec!["advance".into(), format!("--input={}", partial.display()),
            format!("--output={}", output.display()), "--days=30".into(),
            format!("--checkpoint-directory={}", checkpoints.display()),
            "--checkpoint-interval=10".into(), format!("--profile-output={}", profile.display()),
            "--profile-functions".into(), "--profile-callers".into(),
            "--profile-stages".into(), "--profile-validation".into()];
        if reuse { args.push("--reuse-final-checkpoint".into()); }
        success(args);
        assert_eq!(read(&output), expected);
        success(vec!["validate".into(), format!("--input={}", output.display())]);
        for day in [10, 20, 30] {
            let checkpoint = checkpoints.join(format!("day-{day:010}.json"));
            success(vec!["validate".into(), format!("--input={}", checkpoint.display())]);
        }
        let terminal = checkpoints.join("day-0000000030.json");
        assert_eq!(fs::read(&terminal).unwrap(), fs::read(&output).unwrap());
        let measured = read(&profile);
        assert_eq!(measured["checkpoints"], 3);
        assert_eq!(measured["validation"]["phases"]["checkpoint"]["calls"], 3);
        assert_eq!(measured["models"]["food_aid"], expected["generation_settings"]["food_aid"]);
        assert_eq!(measured["native_history_storage"]["retained_prior_rows"], 30);
        assert!(i(&measured["native_history_storage"]["aid_history_proofs"]["event_blocks"]) > 0);
        if reuse {
            assert_eq!(measured["seconds"]["validate_final"], 0.0);
            assert!(measured["validation"]["phases"].get("final").is_none());
            assert_eq!(measured["publication"]["bytes"], fs::metadata(&output).unwrap().len());
            assert_eq!(measured["publication"]["sha256"],
                format!("{:x}", Sha256::digest(fs::read(&output).unwrap())));
        } else {
            assert_eq!(measured["validation"]["phases"]["final"]["calls"], 1);
        }
        profiles.push(measured);
        outputs.push(output);
    }
    assert_eq!(fs::read(&outputs[0]).unwrap(), fs::read(&outputs[1]).unwrap());
    assert_eq!(profiles[0]["models"], profiles[1]["models"]);
    assert_eq!(profiles[0]["functions"]["counters"], profiles[1]["functions"]["counters"]);
    assert_eq!(jobs(&profiles[0]), jobs(&profiles[1]));
    assert_eq!(array(&expected["setting_history"]["snapshots"]).len(), 31);
    if !recovery {
        let rows = teros_simulation::chronicle::rows(&expected["setting_history"]).unwrap();
        assert!(rows.iter().any(|row| row["kind"] == "food_aid_accepted"),
            "Unchanged natural H1 fixture must exercise an actual receipt-backed gift");
    } else {
        assert_eq!(expected["setting_history"]["recovery_model"], "recovery_planning_v1");
        assert_eq!(profiles[0]["models"]["recovery_planning"]["danger_scale"], 16);
    }

    // Match the public JSON load boundary on the independent ordinary path.
    // This normalizes numeric representation; it grants no native history proof.
    expected = serde_json::from_slice(&serde_json::to_vec(&expected).unwrap()).unwrap();
    teros_simulation::util::canonicalize_in_place(&mut expected);
    for _ in 0..2 { scheduler::process_day(&mut expected).unwrap(); }
    expected["simulated_through_day"] = json!(32);
    let mut resumed = Vec::new();
    for (index, input) in outputs.iter().enumerate() {
        let output = dir.join(format!("resumed-{index}.json"));
        success(vec!["advance".into(), format!("--input={}", input.display()),
            format!("--output={}", output.display()), "--days=2".into()]);
        success(vec!["validate".into(), format!("--input={}", output.display())]);
        assert_eq!(read(&output), expected);
        resumed.push(fs::read(output).unwrap());
    }
    assert_eq!(resumed[0], resumed[1]);
    assert_eq!(array(&expected["setting_history"]["snapshots"]).len(), 33);
    assert_eq!(fs::read(&opening).unwrap(), opening_bytes);
    assert_eq!(fs::read(&partial).unwrap(), partial_bytes);

    // A changed saved declaration must fail before a reused output can publish.
    let mut bad = read(&outputs[1]);
    assert_eq!(bad["setting_history"]["food_aid_model"]["policy"]["rules"]["retained_meals"], 2);
    bad["setting_history"]["food_aid_model"]["policy"]["rules"]["retained_meals"] = json!(3);
    let bad_bytes = serde_json::to_vec(&bad).unwrap();
    let errors = scheduler::validate_checkpoint(&mut bad);
    assert!(!errors.is_empty());
    assert_eq!(serde_json::to_vec(&bad).unwrap(), bad_bytes);
    let invalid = dir.join("invalid.json");
    fs::write(&invalid, &bad_bytes).unwrap();
    let refused = dir.join("keep-output.json");
    fs::write(&refused, b"keep existing output").unwrap();
    let refused_cp = dir.join("refused-checkpoints");
    let failure = run(vec!["advance".into(), format!("--input={}", invalid.display()),
        format!("--output={}", refused.display()), "--days=1".into(),
        format!("--checkpoint-directory={}", refused_cp.display()), "--reuse-final-checkpoint".into()]);
    assert!(!failure.status.success());
    assert!(String::from_utf8_lossy(&failure.stderr).contains(&errors[0]));
    assert_eq!(fs::read(&refused).unwrap(), b"keep existing output");
    assert_eq!(fs::read(&invalid).unwrap(), bad_bytes);
    assert!(!refused_cp.exists());
    let capabilities: Value = serde_json::from_slice(&success(vec!["capabilities".into()]).stdout).unwrap();
    assert_eq!(capabilities["protocols"]["food_aid"], 1);
    assert_eq!(capabilities["protocols"]["terminal_checkpoint_publication"], 1);
    assert_eq!(capabilities["food_aid"]["defaults_selected"], false);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn real_food_transfer_partial_resume_and_terminal_publication_match_ordinary() {
    publication_case(false);
}
#[test]
fn recovery_food_aid_publication_reload_and_changed_declaration_refusal() {
    publication_case(true);
}
