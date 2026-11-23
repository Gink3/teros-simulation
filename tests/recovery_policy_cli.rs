use serde_json::{json,Value};
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
fn run(args:&[String])->Output {Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap()}
fn success(args:&[String]) {let o=run(args);assert!(o.status.success(),"{args:?}: {}",String::from_utf8_lossy(&o.stderr));}
fn root(name:&str)->PathBuf {let p=Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("recovery-cli-{}-{name}",std::process::id()));fs::create_dir_all(&p).unwrap();p}
fn read(p:&Path)->Value {serde_json::from_slice(&fs::read(p).unwrap()).unwrap()}
fn generate(p:&Path,active:bool)->Vec<String> {
    let mut a=vec!["generate".into(),"--seed=42".into(),"--scope=region".into(),"--width=8".into(),"--height=8".into(),
        "--width-km=512".into(),"--biome=forest".into(),"--settler-parties=4".into(),"--food-support=catchment".into(),
        "--founding-communities=cofounding_v4".into(),"--frontier-farming=household_v1".into(),"--household-planning=food_work_v1".into(),format!("--output={}",p.display())];
    if active {a.extend(["--recovery-planning=recovery_planning_v1".into(),"--recovery-danger-scale=64".into()]);}a
}
#[test]
fn explicit_cli_activation_reports_saved_model_and_preserves_complete_native_reload() {
    let dir=root("active");let initial=dir.join("initial.json");let partial=dir.join("partial.json");let output=dir.join("day4.json");let profile=dir.join("profile.json");
    success(&generate(&initial,true));let original=fs::read(&initial).unwrap();
    success(&["step".into(),format!("--input={}",initial.display()),"--jobs=15".into(),format!("--output={}",partial.display())]);
    let input=fs::read(&partial).unwrap();let mut expected=read(&partial);
    teros_simulation::util::canonicalize_in_place(&mut expected);
    let goal=teros_simulation::util::i(&expected["regional_graph"]["simulation_day"])+4;
    while teros_simulation::util::i(&expected["regional_graph"]["simulation_day"])<goal {teros_simulation::scheduler::process_job(&mut expected).unwrap();}
    expected["simulated_through_day"]=json!(goal);
    success(&["advance".into(),format!("--input={}",partial.display()),"--days=4".into(),"--profile-functions".into(),format!("--profile-output={}",profile.display()),format!("--output={}",output.display())]);
    success(&["validate".into(),format!("--input={}",output.display())]);assert!(read(&output)==expected);
    assert_eq!(read(&profile)["models"]["recovery_planning"],json!({"model":"recovery_planning_v1","danger_scale":64}));
    assert_eq!(fs::read(initial).unwrap(),original);assert_eq!(fs::read(partial).unwrap(),input);
    let caps:Value=serde_json::from_slice(&run(&["capabilities".into()]).stdout).unwrap();
    assert!(caps["optional_features"].as_array().unwrap().contains(&json!("recovery_planning_v1")));
    assert_eq!(caps["protocols"]["recovery_planning"],1);
}
#[test]
fn day_zero_activation_and_invalid_factors_do_not_regenerate_or_modify_input() {
    let dir=root("enable");let initial=dir.join("initial.json");let output=dir.join("enabled.json");success(&generate(&initial,false));
    let input=fs::read(&initial).unwrap();let mut expected=read(&initial);teros_simulation::util::canonicalize_in_place(&mut expected);
    teros_simulation::residents::recovery_planning::enable(&mut expected,16).unwrap();teros_simulation::scheduler::process_day(&mut expected).unwrap();expected["simulated_through_day"]=json!(1);
    success(&["advance".into(),format!("--input={}",initial.display()),"--days=1".into(),"--enable-recovery-planning=16".into(),format!("--output={}",output.display())]);
    assert!(read(&output)==expected);assert_eq!(fs::read(&initial).unwrap(),input);
    for (n,flag) in ["--enable-recovery-planning","--enable-recovery-planning=32","--enable-recovery-planning=64.5"].iter().enumerate() {
        let output=dir.join(format!("refused-{n}.json"));let result=run(&["advance".into(),format!("--input={}",initial.display()),"--days=1".into(),(*flag).into(),format!("--output={}",output.display())]);
        assert!(!result.status.success());assert!(!output.exists());assert_eq!(fs::read(&initial).unwrap(),input);
    }
}
