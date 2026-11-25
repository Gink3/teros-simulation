//! Real generated worlds, persisted native books and command boundaries.
use serde_json::{json,Value};
use std::{fs,path::{Path,PathBuf},process::{Command,Output}};
use teros_simulation::{geography,history,scheduler,native_document::NativeDocument,residents::food_aid::requests::policy,util::{i,array}};
fn root(name:&str)->PathBuf{let p=Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("food-requests-cli-{}-{name}",std::process::id()));fs::create_dir_all(&p).unwrap();p}
fn run(args:&[String])->Output{Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap()}
fn success(args:&[String]){let out=run(args);assert!(out.status.success(),"{args:?}: {}",String::from_utf8_lossy(&out.stderr));}
fn read(p:&Path)->Value{serde_json::from_slice(&fs::read(p).unwrap()).unwrap()}
fn options()->Value{json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,"biome":"forest","initialization":"settlers","settler-parties":16,"arrival-layout":"clustered","food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1","founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1","food-aid":"household_food_aid_v1","food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1})}
fn generate(p:&Path,active:bool)->Vec<String>{
    let mut args=vec!["generate".into(),format!("--output={}",p.display())];
    for(k,v)in options().as_object().unwrap(){args.push(format!("--{k}={}",v.as_str().map(str::to_owned).unwrap_or_else(||v.to_string())));}
    if active{args.extend([format!("--food-requests={}",policy::MODEL),"--food-request-days=1".into()]);}args
}
#[test]fn generated_cli_policy_resumes_actual_partial_jobs_and_reports_saved_rules(){
    let dir=root("resume");let initial=dir.join("initial.json");let partial=dir.join("partial.json");let output=dir.join("day3.json");let profile=dir.join("profile.json");
    success(&generate(&initial,true));let before=fs::read(&initial).unwrap();
    success(&["step".into(),format!("--input={}",initial.display()),"--jobs=15".into(),format!("--output={}",partial.display())]);let partial_before=fs::read(&partial).unwrap();
    let mut expected=read(&partial);let goal=i(&expected["regional_graph"]["simulation_day"])+3;while i(&expected["regional_graph"]["simulation_day"])<goal{scheduler::process_job(&mut expected).unwrap();}expected["simulated_through_day"]=json!(goal);
    success(&["advance".into(),format!("--input={}",partial.display()),"--days=3".into(),"--profile-functions".into(),format!("--profile-output={}",profile.display()),format!("--output={}",output.display())]);
    success(&["validate".into(),format!("--input={}",output.display())]);assert_eq!(read(&output),expected);
    let request=json!(policy::Request::new(&teros_simulation::residents::food_aid::requests::choices::Rules{request_days:1}).unwrap());assert_eq!(read(&profile)["models"]["food_requests"],request);
    let inspected=run(&["inspect".into(),format!("--input={}",output.display())]);assert!(inspected.status.success());let summary:Value=serde_json::from_slice(&inspected.stdout).unwrap();assert_eq!(summary["food_requests"]["request"],request);assert!(summary["food_requests"]["active_requests"].is_number());
    assert_eq!(fs::read(initial).unwrap(),before);assert_eq!(fs::read(partial).unwrap(),partial_before);
    let caps:Value=serde_json::from_slice(&run(&["capabilities".into()]).stdout).unwrap();assert_eq!(caps["protocols"]["food_requests"],1);assert_eq!(caps["food_requests"]["defaults_selected"],false);
}
#[test]fn explicit_activation_preserves_all_old_census_and_refuses_partial_or_changed_rules(){
    let dir=root("activation");let initial=dir.join("initial.json");let prior=dir.join("prior.json");let output=dir.join("active.json");let partial=dir.join("partial.json");
    success(&generate(&initial,false));success(&["advance".into(),format!("--input={}",initial.display()),"--days=2".into(),format!("--output={}",prior.display())]);let before=fs::read(&prior).unwrap();let previous=read(&prior);
    success(&["advance".into(),format!("--input={}",prior.display()),"--days=1".into(),"--enable-food-requests".into(),"--food-request-days=1".into(),format!("--output={}",output.display())]);
    let active=read(&output);let old_frames=array(&previous["setting_history"]["snapshots"]);assert!(old_frames.len()>=3);assert_eq!(&array(&active["setting_history"]["snapshots"])[..old_frames.len()],old_frames);assert_eq!(fs::read(prior).unwrap(),before);
    success(&["step".into(),format!("--input={}",output.display()),"--jobs=1".into(),format!("--output={}",partial.display())]);
    for(path,days)in [(&partial,"1"),(&output,"2")]{let invalid=dir.join(format!("invalid-{days}.json"));let out=run(&["advance".into(),format!("--input={}",path.display()),"--days=1".into(),"--enable-food-requests".into(),format!("--food-request-days={days}"),format!("--output={}",invalid.display())]);assert!(!out.status.success());assert!(!invalid.exists());}
}
#[test]fn malformed_or_incomplete_selectors_never_write_output(){
    let dir=root("invalid");for(n,(selector,days))in [("future",Some("1")),("legacy",Some("1")),(policy::MODEL,None),(policy::MODEL,Some("0")),(policy::MODEL,Some("1.5"))].iter().enumerate(){
        let output=dir.join(format!("bad-{n}.json"));let mut args=generate(&output,false);args.push(format!("--food-requests={selector}"));if let Some(days)=days{args.push(format!("--food-request-days={days}"));}assert!(!run(&args).status.success());assert!(!output.exists());
    }
}
#[test]fn natural_generated_requests_keep_complete_ninety_day_native_continuation(){
    let mut total_requests=0;
    // Fixed seed battery; preserve day30 observations and continue every world
    // to day90. Asking is optional; no positive count is required at day30.
    for seed in [42,43,44]{
    let mut opts=options();opts["seed"]=json!(seed);opts["food-requests"]=json!(policy::MODEL);opts["food-request-days"]=json!(1);let mut ordinary=geography::generate(&opts).unwrap();scheduler::initialize(&mut ordinary).unwrap();history::sample(&mut ordinary,0);
    let mut native=NativeDocument::read(serde_json::to_vec(&ordinary).unwrap().as_slice()).unwrap();teros_simulation::util::canonicalize_in_place(&mut ordinary);
    let profile=teros_simulation::profiling::Session::start().unwrap();let mut jobs=0;let mut reloads=0;let mut day30=None;
    while i(&ordinary["regional_graph"]["simulation_day"])<90{
        scheduler::process_job(&mut ordinary).unwrap();native.with_world(scheduler::process_job).unwrap().unwrap();jobs+=1;assert!(jobs<100000);
        if day30.is_none()&&i(&ordinary["regional_graph"]["simulation_day"])==30{
            let rows=teros_simulation::chronicle::rows(&ordinary["setting_history"]).unwrap();
            day30=Some(json!({"jobs":jobs,"requests":rows.iter().filter(|r|r["kind"]=="food_requested").count(),"census":array(&ordinary["setting_history"]["snapshots"]).len()}));
        }
        if jobs%37==0{assert!(scheduler::validate_checkpoint(&mut ordinary).is_empty(),"{:?}",scheduler::validate_checkpoint(&mut ordinary));assert!(native.with_world(scheduler::validate_checkpoint).unwrap().is_empty());native=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();teros_simulation::util::canonicalize_in_place(&mut ordinary);reloads+=1;}
    }
    assert!(reloads>0);assert_eq!(serde_json::to_value(&native).unwrap(),ordinary);assert_eq!(array(&ordinary["setting_history"]["snapshots"]).len(),91);
    let rows=teros_simulation::chronicle::rows(&ordinary["setting_history"]).unwrap();let requests=rows.iter().filter(|r|r["kind"]=="food_requested").count();let responses=rows.iter().filter(|r|r["kind"]=="food_aid_opened"&&r["data"]["aid_event"]["change"]["facts"]["evidence"]["decision"]["chosen"]==teros_simulation::residents::food_aid::requests::book::RESPOND).count();
    let measured=profile.finish();let considered=rows.iter().filter(|r|r["domain"]=="decision"&&r["data"]["decision"]["options"].get(teros_simulation::residents::food_aid::requests::ACTION).is_some()).count();
    let mut statuses=std::collections::BTreeMap::<String,usize>::new();for p in ordinary["society"]["frontier"]["parties"].as_object().unwrap().values(){*statuses.entry(p["status"].as_str().unwrap_or("invalid").into()).or_default()+=1;}
    let dir=root(&format!("natural-{seed}"));fs::write(dir.join("complete-world.json"),serde_json::to_vec(&native).unwrap()).unwrap();fs::write(dir.join("counts.json"),serde_json::to_vec_pretty(&json!({"seed":seed,"jobs":jobs,"reloads":reloads,"days":90,"day30":day30,"requests":requests,"responses":responses,"retained_request_option_rows":considered,"ending_party_statuses":statuses,"profile_both_paths":measured})).unwrap()).unwrap();
    eprintln!("FOOD_REQUEST_POLICY_NATIVE seed={seed} jobs={jobs} reloads={reloads} census=91 actual_requests={requests} actual_responses={responses} retained_option_rows={considered} artifacts={}",dir.display());total_requests+=requests;
    }
    assert!(total_requests>0,"No natural request observed in the complete fixed seed battery");
}

#[test]fn explicitly_weighted_withdrawals_survive_real_scheduler_partial_reload_and_cli(){
    use teros_simulation::residents::food_aid::requests::{self,retraction};
    // A new configured scenario. Preferences are declared before the first turn;
    // the original natural seed battery and annual controls are unchanged.
    let mut opts=options();opts["food-requests"]=json!(policy::MODEL);opts["food-request-days"]=json!(1);
    let mut ordinary=geography::generate(&opts).unwrap();scheduler::initialize(&mut ordinary).unwrap();
    for person in ordinary["society"]["people"].as_object_mut().unwrap().values_mut(){
        let weights=person["weights"].as_object_mut().unwrap();for value in weights.values_mut(){*value=json!(0);}
        weights.insert(requests::ACTION.into(),json!(1));weights.insert(retraction::ACTION.into(),json!(1));
    }
    history::sample(&mut ordinary,0);teros_simulation::util::canonicalize_in_place(&mut ordinary);
    let dir=root("weighted-withdrawals");let initial=dir.join("initial.json");let partial=dir.join("partial.json");let complete=dir.join("day18.json");
    let mut native=NativeDocument::read(serde_json::to_vec(&ordinary).unwrap().as_slice()).unwrap();fs::write(&initial,serde_json::to_vec(&native).unwrap()).unwrap();let saved_initial=fs::read(&initial).unwrap();
    let mut jobs=0;let mut reloads=0;
    while i(&ordinary["regional_graph"]["simulation_day"])<18{
        scheduler::process_job(&mut ordinary).unwrap();native.with_world(scheduler::process_job).unwrap().unwrap();jobs+=1;assert!(jobs<10000);
        if jobs%17==0{
            assert!(scheduler::validate_checkpoint(&mut ordinary).is_empty());assert!(native.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
            native=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();teros_simulation::util::canonicalize_in_place(&mut ordinary);reloads+=1;
        }
        if i(&ordinary["regional_graph"]["simulation_day"])==8&&!dir.join("day8-native.json").exists(){fs::write(dir.join("day8-native.json"),serde_json::to_vec(&native).unwrap()).unwrap();}
    }
    assert!(reloads>0);assert_eq!(serde_json::to_value(&native).unwrap(),ordinary);assert_eq!(array(&ordinary["setting_history"]["snapshots"]).len(),19);
    let rows=teros_simulation::chronicle::rows(&ordinary["setting_history"]).unwrap();let withdrawals=rows.iter().filter(|r|r["kind"]=="food_request_revoked").count();
    fs::write(dir.join("complete-native.json"),serde_json::to_vec(&native).unwrap()).unwrap();
    fs::write(dir.join("counts.json"),serde_json::to_vec_pretty(&json!({"jobs":jobs,"reloads":reloads,"days":18,"census":19,"weighted_withdrawals":withdrawals,"requests":rows.iter().filter(|r|r["kind"]=="food_requested").count(),"withdrawal_attempts":rows.iter().filter(|r|r["kind"]=="food_request_retraction_unavailable").count()})).unwrap()).unwrap();
    assert!(withdrawals>0,"Configured whole world produced no actual weighted withdrawal; saved complete world and counts");
    success(&["step".into(),format!("--input={}",initial.display()),"--jobs=17".into(),format!("--output={}",partial.display())]);let saved_partial=fs::read(&partial).unwrap();
    success(&["advance".into(),format!("--input={}",partial.display()),"--days=18".into(),format!("--output={}",complete.display())]);
    success(&["validate".into(),format!("--input={}",complete.display())]);ordinary["simulated_through_day"]=json!(18);assert!(teros_simulation::util::canonical(&read(&complete))==teros_simulation::util::canonical(&ordinary),"Complete CLI world differs from ordinary execution");
    assert_eq!(fs::read(initial).unwrap(),saved_initial);assert_eq!(fs::read(partial).unwrap(),saved_partial);
    eprintln!("FOOD_REQUEST_WITHDRAWAL_NATIVE jobs={jobs} reloads={reloads} census=19 withdrawals={withdrawals} artifacts={}",dir.display());
}
