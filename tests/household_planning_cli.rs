use serde_json::{json, Value};
use std::{fs, path::{Path,PathBuf}, process::{Command,Output}};
use teros_simulation::{scheduler,residents::household_planning as planning,util::i};

fn run(args: &[String]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap()
}
fn success(args: &[String]) {
    let output=run(args);
    assert!(output.status.success(),"command {:?}: {}",args,String::from_utf8_lossy(&output.stderr));
}
fn root(name: &str) -> PathBuf {
    let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("household-planning-cli-{}-{name}",std::process::id()));
    fs::create_dir_all(&root).unwrap();root
}
fn read(path: &Path) -> Value {serde_json::from_slice(&fs::read(path).unwrap()).unwrap()}
fn generation(output: &Path, active: bool) -> Vec<String> {
    let mut args=vec!["generate".into(),"--seed=42".into(),"--scope=region".into(),"--width=8".into(),
        "--height=8".into(),"--width-km=512".into(),"--biome=forest".into(),"--settler-parties=4".into(),
        "--founding-communities=cofounding_v4".into(),"--frontier-farming=household_v1".into(),format!("--output={}",output.display())];
    if active {args.push(format!("--household-planning={}",planning::MODEL));}args
}
fn compare(actual: &Value, reference: &Value, root: &Path) {
    if actual!=reference {
        fs::write(root.join("expected.json"),serde_json::to_vec(reference).unwrap()).unwrap();
        fs::write(root.join("actual.json"),serde_json::to_vec(actual).unwrap()).unwrap();
        panic!("complete native/ordinary outputs differ; retained in {}",root.display());
    }
}

#[test]
fn generated_policy_survives_real_partial_cli_reload_and_reports_its_profile_model() {
    let dir=root("active");let initial=dir.join("initial.json");let partial=dir.join("partial.json");let final_path=dir.join("day4.json");let profile=dir.join("profile.json");
    success(&generation(&initial,true));let input=fs::read(&initial).unwrap();let opening=read(&initial);
    assert_eq!(opening["society"]["frontier"]["household_planning"]["enabled_day"],0);
    assert_eq!(opening["setting_history"]["snapshots"][0]["day"],0);
    success(&["step".into(),format!("--input={}",initial.display()),"--jobs=15".into(),format!("--output={}",partial.display())]);
    let partial_bytes=fs::read(&partial).unwrap();let mut reference=read(&partial);
    assert!(reference["regional_graph"]["day_work"].is_object());teros_simulation::util::canonicalize_in_place(&mut reference);
    let goal=i(&reference["regional_graph"]["simulation_day"])+4;
    while i(&reference["regional_graph"]["simulation_day"])<goal {scheduler::process_job(&mut reference).unwrap();}
    reference["simulated_through_day"]=json!(goal);
    success(&["advance".into(),format!("--input={}",partial.display()),"--days=4".into(),"--enable-household-planning".into(),"--profile-functions".into(),format!("--profile-output={}",profile.display()),format!("--output={}",final_path.display())]);
    success(&["validate".into(),format!("--input={}",final_path.display())]);
    compare(&read(&final_path),&reference,&dir);
    assert_eq!(read(&profile)["models"]["household_planning"],planning::MODEL);
    assert_eq!(fs::read(initial).unwrap(),input);assert_eq!(fs::read(partial).unwrap(),partial_bytes);
    let caps:Value=serde_json::from_slice(&run(&["capabilities".into()]).stdout).unwrap();
    assert!(caps["optional_features"].as_array().unwrap().contains(&json!("household_planning_v1")));
    assert_eq!(caps["protocols"]["household_planning"],1);
}

#[test]
fn completed_boundary_activation_matches_ordinary_execution_without_touching_input() {
    let dir=root("enable");let initial=dir.join("initial.json");let day1=dir.join("day1.json");let output=dir.join("day2.json");let profile=dir.join("off-profile.json");
    success(&generation(&initial,false));
    success(&["advance".into(),format!("--input={}",initial.display()),"--days=1".into(),format!("--profile-output={}",profile.display()),format!("--output={}",day1.display())]);
    assert!(read(&profile)["models"].get("household_planning").is_none());
    let input=fs::read(&day1).unwrap();let mut reference=read(&day1);
    assert!(reference["society"]["frontier"].get("household_planning").is_none());
    teros_simulation::util::canonicalize_in_place(&mut reference);planning::enable(&mut reference).unwrap();
    while i(&reference["regional_graph"]["simulation_day"])<2 {scheduler::process_job(&mut reference).unwrap();}
    reference["simulated_through_day"]=json!(2);
    success(&["advance".into(),format!("--input={}",day1.display()),"--days=1".into(),"--enable-household-planning=true".into(),format!("--output={}",output.display())]);
    success(&["validate".into(),format!("--input={}",output.display())]);
    let actual=read(&output);compare(&actual,&reference,&dir);
    assert_eq!(actual["society"]["frontier"]["household_planning"]["enabled_day"],1);
    assert_eq!(fs::read(day1).unwrap(),input);
}

#[test]
fn invalid_activation_and_lost_markers_never_write_a_repaired_world() {
    let dir=root("refusals");let active=dir.join("active.json");let inactive=dir.join("inactive.json");let partial=dir.join("partial.json");
    success(&generation(&active,true));success(&generation(&inactive,false));
    success(&["step".into(),format!("--input={}",inactive.display()),"--jobs=15".into(),format!("--output={}",partial.display())]);
    let mut broken=read(&active);broken["society"]["frontier"].as_object_mut().unwrap().remove("household_planning");
    let broken_path=dir.join("missing-policy.json");fs::write(&broken_path,serde_json::to_vec(&broken).unwrap()).unwrap();
    for (n,input,flag) in [(0,&active,"--enable-household-planning=false"),(1,&partial,"--enable-household-planning"),(2,&broken_path,"--enable-household-planning")] {
        let before=fs::read(input).unwrap();let output=dir.join(format!("refused-{n}.json"));
        let result=run(&["advance".into(),format!("--input={}",input.display()),"--days=1".into(),flag.into(),format!("--output={}",output.display())]);
        assert!(!result.status.success(),"invalid activation variant {n}");assert!(!output.exists());assert_eq!(fs::read(input).unwrap(),before);
    }
    let output=dir.join("invalid-generation.json");let mut args=generation(&output,true);
    args.retain(|arg|!arg.starts_with("--frontier-farming="));
    let result=run(&args);assert!(!result.status.success());assert!(!output.exists());
}

#[test]
fn day_zero_activation_uses_the_existing_world_without_regenerating_residents() {
    let dir=root("day-zero");let initial=dir.join("initial.json");let output=dir.join("day1.json");
    success(&generation(&initial,false));let input=fs::read(&initial).unwrap();let mut reference=read(&initial);
    assert!(reference["society"]["frontier"].get("survival").is_none());
    teros_simulation::util::canonicalize_in_place(&mut reference);planning::enable(&mut reference).unwrap();
    while i(&reference["regional_graph"]["simulation_day"])<1 {scheduler::process_job(&mut reference).unwrap();}
    reference["simulated_through_day"]=json!(1);
    success(&["advance".into(),format!("--input={}",initial.display()),"--days=1".into(),"--enable-household-planning".into(),format!("--output={}",output.display())]);
    success(&["validate".into(),format!("--input={}",output.display())]);let actual=read(&output);compare(&actual,&reference,&dir);
    assert_eq!(actual["society"]["frontier"]["household_planning"]["enabled_day"],0);
    assert_eq!(actual["setting_history"]["snapshots"].as_array().unwrap().len(),2);
    assert_eq!(fs::read(initial).unwrap(),input);
}
