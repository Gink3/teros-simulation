//! Actual opt-in CLI generation, persisted native jobs and complete export parity.
use serde_json::{json,Value};
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
use teros_simulation::{scheduler,util::i};
fn root()->PathBuf{let p=Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("civic-food-contacts-{}",std::process::id()));fs::create_dir_all(&p).unwrap();p}
fn run(args:&[String])->Output{Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap()}
fn success(args:&[String]){let out=run(args);assert!(out.status.success(),"{args:?}: {}",String::from_utf8_lossy(&out.stderr));}
fn read(p:&Path)->Value{serde_json::from_slice(&fs::read(p).unwrap()).unwrap()}
fn generate(path:&Path)->Vec<String>{
 let opts=json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,"biome":"forest","initialization":"settlers","settler-parties":16,"arrival-layout":"clustered","food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1","founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1","food-aid":"household_food_aid_v1","food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1,"food-requests":"household_food_requests_v1","food-request-days":1,"food-request-contacts":"settlement_residents_v1"});
 let mut args=vec!["generate".into(),format!("--output={}",path.display())];
 for(k,v)in opts.as_object().unwrap(){args.push(format!("--{k}={}",v.as_str().map(str::to_owned).unwrap_or_else(||v.to_string())));}args
}
#[test]fn civic_contacts_resume_real_partial_cli_world_and_match_complete_ordinary_state(){
 let dir=root();let initial=dir.join("initial.json");let partial=dir.join("partial.json");let output=dir.join("day3.json");
 success(&generate(&initial));let initial_bytes=fs::read(&initial).unwrap();
 success(&["step".into(),format!("--input={}",initial.display()),"--jobs=15".into(),format!("--output={}",partial.display())]);
 let partial_bytes=fs::read(&partial).unwrap();let mut expected=read(&partial);let end=i(&expected["regional_graph"]["simulation_day"])+3;
 while i(&expected["regional_graph"]["simulation_day"])<end{scheduler::process_job(&mut expected).unwrap();}
 expected["simulated_through_day"]=json!(end);
 success(&["advance".into(),format!("--input={}",partial.display()),"--days=3".into(),format!("--output={}",output.display())]);
 success(&["validate".into(),format!("--input={}",output.display())]);assert_eq!(read(&output),expected);
 assert_eq!(fs::read(&initial).unwrap(),initial_bytes);assert_eq!(fs::read(&partial).unwrap(),partial_bytes);
 // The immediately preceding reader must refuse the unknown saved rule before
 // a simulation job; its binary is separately verified by the artifact probe.
 for (n,extra) in [vec!["--food-request-contacts=future".to_owned()],vec!["--food-requests=legacy".into()],vec!["--food-request-contacts=true".into()]].iter().enumerate(){
  let invalid=dir.join(format!("invalid-{n}.json"));let mut args=generate(&invalid);for flag in extra{let prefix=flag.split_once('=').unwrap().0;args.retain(|old|!old.starts_with(&format!("{prefix}=")));}args.extend(extra.clone());assert!(!run(&args).status.success());assert!(!invalid.exists());
 }
}

#[test]
fn automatic_store_responses_survive_first_founding_and_restart() {
    let dir = root().join("founding");
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("initial.json");
    let mut args = generate(&input);
    args.push("--store-food-responses=settlement_food_responses_v1".into());
    success(&args);
    let run_days = |source: &Path, days: usize, name: &str| {
        let out = dir.join(name);
        success(&["advance".into(),format!("--input={}",source.display()),format!("--days={days}"),format!("--output={}",out.display())]);
        success(&["validate".into(),format!("--input={}",out.display())]);
        out
    };
    let first = run_days(&input, 11, "before.json");
    let next = run_days(&first, 1, "after.json");
    assert!(read(&next)["regional_graph"]["sites"].as_array().unwrap().iter().any(|s| s["founding_day"] == 12));
    let mut resumed = read(&next);
    let mut continuous = read(&run_days(&input,12,"continuous.json"));
    teros_simulation::util::canonicalize_in_place(&mut resumed);
    teros_simulation::util::canonicalize_in_place(&mut continuous);
    assert!(resumed == continuous);
}
