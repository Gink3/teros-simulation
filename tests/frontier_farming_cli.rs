use serde_json::{json,Value};
use std::{path::Path,process::Command,fs};
use teros_simulation::{scheduler,util::i};
fn command(args:&[String]) {
    let result=Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap();
    assert!(result.status.success(),"command {:?}: {}",args,String::from_utf8_lossy(&result.stderr));
}
fn read(path:&Path)->Value {serde_json::from_slice(&fs::read(path).unwrap()).unwrap()}
#[test]
fn actual_crops_and_partial_jobs_continue_identically_in_the_native_cli() {
    let dir=Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("frontier-farming-cli-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();
    let initial=dir.join("initial.json");let growing=dir.join("day100.json");let partial=dir.join("partial.json");let final_path=dir.join("day200.json");
    command(&["generate".into(),"--seed=42".into(),"--scope=region".into(),"--width=8".into(),"--height=8".into(),"--width-km=512".into(),"--biome=forest".into(),"--settler-parties=4".into(),"--founding-communities=cofounding_v4".into(),"--frontier-farming=household_v1".into(),format!("--output={}",initial.display())]);
    let input=fs::read(&initial).unwrap();
    command(&["advance".into(),format!("--input={}",initial.display()),"--days=100".into(),format!("--output={}",growing.display())]);
    let current=read(&growing);assert!(current["society"]["frontier"]["farming"]["parcels"].as_object().unwrap().values().any(|p|!p["allocations"].as_array().unwrap().is_empty()),"this control must actually create owned fields");
    command(&["step".into(),format!("--input={}",growing.display()),"--jobs=15".into(),format!("--output={}",partial.display())]);
    let mut reference=read(&partial);teros_simulation::util::canonicalize_in_place(&mut reference);assert!(reference["regional_graph"]["day_work"].is_object());let target=i(&reference["regional_graph"]["simulation_day"])+100;
    while i(&reference["regional_graph"]["simulation_day"])<target {scheduler::process_job(&mut reference).unwrap();}
    reference["simulated_through_day"]=json!(target);
    command(&["advance".into(),format!("--input={}",partial.display()),"--days=100".into(),"--enable-cooperative-founding".into(),format!("--output={}",final_path.display())]);
    command(&["validate".into(),format!("--input={}",final_path.display())]);
    let actual=read(&final_path);
    if actual!=reference {fs::write(dir.join("reference.json"),serde_json::to_vec(&reference).unwrap()).unwrap();panic!("complete native/ordinary outputs differ; retained in {}",dir.display());}
    assert_eq!(fs::read(initial).unwrap(),input);
}
