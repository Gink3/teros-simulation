use std::{fs,path::Path,process::Command};
use serde_json::{json,Value};
use teros_simulation::{scheduler,util::i};
fn command(args:&[String]) {
    let output=Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap();
    assert!(output.status.success(),"command {:?}: {}",args,String::from_utf8_lossy(&output.stderr));
}
fn load(path:&Path)->Value {serde_json::from_slice(&fs::read(path).unwrap()).unwrap()}
#[test]
fn explicit_native_cli_generation_partial_save_and_advance_match_ordinary_reference() {
    let dir=Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("cofounding-policy-cli-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();
    let initial=dir.join("initial.json");let partial=dir.join("partial.json");let final_path=dir.join("final.json");
    command(&["generate".into(),"--seed=42".into(),"--scope=region".into(),"--width=8".into(),"--height=8".into(),"--width-km=512".into(),"--biome=forest".into(),"--settler-parties=4".into(),"--founding-communities=cofounding_v4".into(),format!("--output={}",initial.display())]);
    let before=fs::read(&initial).unwrap();let initial_world=load(&initial);assert_eq!(initial_world["society"]["frontier"]["cofounding_policy"]["version"],4);
    command(&["step".into(),format!("--input={}",initial.display()),"--jobs=15".into(),format!("--output={}",partial.display())]);
    let mut reference=load(&partial);assert!(reference["regional_graph"]["day_work"].is_object());
    teros_simulation::util::canonicalize_in_place(&mut reference);
    let goal=i(&reference["regional_graph"]["simulation_day"])+30;
    while i(&reference["regional_graph"]["simulation_day"])<goal {scheduler::process_job(&mut reference).unwrap();}
    command(&["advance".into(),format!("--input={}",partial.display()),"--days=30".into(),format!("--output={}",final_path.display())]);
    command(&["validate".into(),format!("--input={}",final_path.display())]);
    // Mirror advance's export-envelope bookkeeping in the ordinary reference.
    // No simulation fields or resulting values are normalized or excluded.
    reference["simulated_through_day"]=json!(goal);
    let actual=load(&final_path);
    if reference!=actual {
        fs::write(dir.join("reference.json"),serde_json::to_vec(&reference).unwrap()).unwrap();
        panic!("native CLI differs from ordinary reference; retained complete outputs in {}",dir.display());
    }
    assert_eq!(fs::read(initial).unwrap(),before);
}
