//! Actual generated worlds and scheduler boundaries. No new default or CLI
//! option is claimed; callers explicitly request/activate the Rust policy.
use serde_json::{json,Value};
use teros_simulation::{geography,history,scheduler,native_document::NativeDocument,
    residents::food_aid::{policy,choices::Rules},util::{i,array}};
fn rules()->Rules{Rules{offered_meals:1,retained_meals:2,offer_days:1}}
fn options()->Value{json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,
    "biome":"forest","initialization":"settlers","settler-parties":4,"arrival-layout":"clustered",
    "food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1",
    "founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1"})}
fn world()->Value{let mut w=geography::generate(&options()).unwrap();scheduler::initialize(&mut w).unwrap();history::sample(&mut w,0);w}
#[test]fn explicit_completed_activation_preserves_the_entire_generated_world_except_policy_metadata(){
    let mut w=world();let mut expected=w.clone();policy::enable(&mut w,&rules()).unwrap();
    expected["generation_settings"]["food_aid"]=w["generation_settings"]["food_aid"].clone();
    expected["society"]["food_aid"]=w["society"]["food_aid"].clone();expected["setting_history"]["food_aid_model"]=w["setting_history"]["food_aid_model"].clone();
    assert_eq!(w,expected);assert!(scheduler::validate(&w).is_empty(),"{:?}",scheduler::validate(&w));
    let old=w.clone();policy::enable(&mut w,&rules()).unwrap();assert_eq!(w,old);
}
#[test]fn pristine_request_adds_policy_only_and_invalid_generation_never_changes_the_world(){
    let mut pristine=geography::generate(&options()).unwrap();let mut legacy=pristine.clone();scheduler::initialize(&mut legacy).unwrap();
    pristine["generation_settings"]["food_aid"]=json!(policy::Request::new(&rules()).unwrap());scheduler::initialize(&mut pristine).unwrap();
    legacy["generation_settings"]["food_aid"]=pristine["generation_settings"]["food_aid"].clone();
    legacy["society"]["food_aid"]=pristine["society"]["food_aid"].clone();legacy["setting_history"]["food_aid_model"]=pristine["setting_history"]["food_aid_model"].clone();
    assert_eq!(pristine,legacy);assert!(scheduler::validate(&pristine).is_empty(),"{:?}",scheduler::validate(&pristine));
    for kind in ["null","missing_dependency","dirty_society","partial","changed_history"]{
        let mut w=geography::generate(&options()).unwrap();w["generation_settings"]["food_aid"]=json!(policy::Request::new(&rules()).unwrap());
        match kind{
            "null"=>w["generation_settings"]["food_aid"]=Value::Null,
            "missing_dependency"=>{w["generation_settings"].as_object_mut().unwrap().remove("household_planning");}
            "dirty_society"=>w["society"]["something"]=json!(true),
            "partial"=>w["regional_graph"]["day_work"]=json!({"day":1,"stage":0}),
            _=>w["setting_history"]["sequence"]=json!(1),
        }
        let old=w.clone();assert!(scheduler::initialize(&mut w).is_err(),"{kind}");assert_eq!(w,old,"{kind}");
    }
}
#[test]fn actual_scheduler_jobs_match_full_native_partial_reload_with_all_census(){
    let mut ordinary=world();policy::enable(&mut ordinary,&rules()).unwrap();
    let bytes=serde_json::to_vec(&ordinary).unwrap();let mut native=NativeDocument::read(bytes.as_slice()).unwrap();
    teros_simulation::util::canonicalize_in_place(&mut ordinary);
    let mut jobs=0;let mut reloads=0;
    while i(&ordinary["regional_graph"]["simulation_day"])<3{
        scheduler::process_job(&mut ordinary).unwrap();native.with_world(scheduler::process_job).unwrap().unwrap();jobs+=1;assert!(jobs<10000);
        if jobs%5==0{
            assert!(scheduler::validate_checkpoint(&mut ordinary).is_empty(),"{:?}",scheduler::validate_checkpoint(&mut ordinary));
            assert!(native.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
            native=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();
            teros_simulation::util::canonicalize_in_place(&mut ordinary);reloads+=1;
        }
    }
    assert!(reloads>0);assert_eq!(serde_json::to_value(&native).unwrap(),ordinary);
    assert_eq!(array(&ordinary["setting_history"]["snapshots"]).len(),4);
    assert!(scheduler::validate_checkpoint(&mut ordinary).is_empty(),"{:?}",scheduler::validate_checkpoint(&mut ordinary));
    assert!(native.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
    native.with_world(|w|assert_eq!(array(&w["setting_history"]["snapshots"]).len(),1)).unwrap();
    let rows=teros_simulation::chronicle::rows(&ordinary["setting_history"]).unwrap();
    let opened=rows.iter().filter(|r|r["kind"]=="food_aid_opened").count();
    let accepted=rows.iter().filter(|r|r["kind"]=="food_aid_accepted").count();
    let refused=rows.iter().filter(|r|r["data"]["food_aid_attempt"]==teros_simulation::residents::food_aid::MODEL).count();
    eprintln!("FOOD_AID_POLICY_NATIVE jobs={jobs} reloads={reloads} census=4 actual_opens={opened} actual_accepts={accepted} actual_refusals={refused}");
}
