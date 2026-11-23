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
    command(&["generate".into(),"--seed=42".into(),"--scope=region".into(),"--width=8".into(),"--height=8".into(),"--width-km=512".into(),"--biome=forest".into(),"--settler-parties=16".into(),"--founding-households=varied_v1".into(),"--founding-spacing=local_claims_v1".into(),"--arrival-layout=clustered".into(),"--food-support=catchment".into(),"--founding-communities=cofounding_v4".into(),format!("--output={}",initial.display())]);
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
    let private:Vec<_>=actual["regional_graph"]["sites"].as_array().unwrap().iter()
        .filter(|site|actual["society"]["sites"][site["id"].as_str().unwrap()].get("cofounding_charter").is_none()).collect();
    assert!(!private.is_empty(),"CLI must execute actual private founding");
    for site in &private {
        let first=site["founder_ids"][0].as_str().unwrap();
        assert_eq!(site["owner_household"],actual["society"]["people"][first]["household_id"]);
    }
    assert!(actual["society"]["frontier"].get("cooperation").is_none());
    // Older imports have no recorded owner. Neither initialization nor a real
    // CLI continuation may infer a historical deed from today's residents.
    let old_site=private[0]["id"].as_str().unwrap().to_owned();
    let mut imported=actual.clone();
    imported["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut()
        .find(|site|site["id"]==old_site).unwrap().as_object_mut().unwrap().remove("owner_household");
    let old_input=dir.join("old-unknown-owner.json");let old_output=dir.join("old-continued.json");
    fs::write(&old_input,serde_json::to_vec(&imported).unwrap()).unwrap();
    command(&["advance".into(),format!("--input={}",old_input.display()),"--days=1".into(),format!("--output={}",old_output.display())]);
    command(&["validate".into(),format!("--input={}",old_output.display())]);
    let continued=load(&old_output);
    let original_site=continued["regional_graph"]["sites"].as_array().unwrap().iter()
        .find(|site|site["id"]==old_site).unwrap();
    assert!(original_site.get("owner_household").is_none());
    assert_eq!(fs::read(initial).unwrap(),before);
}
