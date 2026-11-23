use serde_json::{json,Value};
use teros_simulation::{geography,history,scheduler,native_document::NativeDocument,
    residents::{recovery_planning as policy,recovery_intention::journal::Journal,recovery_review::Review},util::{array,i,s}};

fn options()->Value {json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,
    "biome":"forest","initialization":"settlers","settler-parties":4,"arrival-layout":"clustered",
    "food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1",
    "founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1"})}
fn world(active:bool)->Value {
    let mut opts=options();if active {opts["recovery-planning"]=json!(policy::MODEL);opts["recovery-danger-scale"]=json!(64);}
    let mut w=geography::generate(&opts).unwrap();scheduler::initialize(&mut w).unwrap();history::sample(&mut w,0);w
}
#[test]
fn explicit_activation_changes_only_declared_metadata_and_keeps_its_saved_scale() {
    let mut w=world(false);let mut expected=w.clone();
    policy::enable(&mut w,64).unwrap();
    expected["generation_settings"]["recovery_planning"]=policy::requested(64).unwrap();
    expected["society"]["frontier"]["recovery_planning"]=json!({"version":1,"enabled_day":0,"danger_scale":64,
        "journal":Journal::new(s(&w["society"]["world"]))});
    expected["setting_history"]["recovery_model"]=json!(policy::MODEL);
    assert!(w==expected);assert!(w==world(true));
    let before=w.clone();policy::enable(&mut w,64).unwrap();assert!(w==before);
    assert!(policy::enable(&mut w,16).is_err());assert!(w==before);
    scheduler::process_job(&mut w).unwrap();let before=w.clone();
    assert!(policy::enable(&mut w,64).is_err());assert!(w==before);
}
#[test]
fn malformed_lost_or_foreign_policy_cannot_run_or_be_repaired() {
    let base=world(true);
    for variant in 0..10 {let mut w=base.clone();match variant {
        0=>{w["society"]["frontier"].as_object_mut().unwrap().remove("recovery_planning");},
        1=>w["generation_settings"]["recovery_planning"]=Value::Null,
        2=>w["society"]["frontier"]["recovery_planning"]["danger_scale"]=json!(32),
        3=>w["society"]["frontier"]["recovery_planning"]["enabled_day"]=json!(99),
        4=>{w["setting_history"].as_object_mut().unwrap().remove("recovery_model");},
        5=>w["society"]["frontier"]["recovery_planning"]["journal"]["book"]["world"]=json!("foreign"),
        6=>w["society"]["frontier"]["recovery_planning"]["journal"]["heads"]=json!([]),
        7=>{w["society"]["frontier"].as_object_mut().unwrap().remove("household_planning");},
        8=>{w["society"]["frontier"].as_object_mut().unwrap().remove("recovery_planning");w["generation_settings"].as_object_mut().unwrap().remove("recovery_planning");},
        _=>w["society"]["frontier"]["recovery_planning"]["version"]=json!(99),
    }let before=w.clone();assert!(scheduler::process_job(&mut w).is_err(),"variant{variant}");assert!(w==before);
        assert!(scheduler::initialize(&mut w).is_err());assert!(w==before);assert!(policy::enable(&mut w,64).is_err());assert!(w==before);}
}
#[test]
fn explicit_disabled_generation_and_unknown_models_or_dependencies_are_unambiguous() {
    let a=geography::generate(&options()).unwrap();let mut o=options();o["recovery-planning"]=json!("legacy");
    assert!(a==geography::generate(&o).unwrap());
    for variant in 0..6 {let mut o=options();o["recovery-planning"]=json!(policy::MODEL);o["recovery-danger-scale"]=json!(64);
        match variant {0=>o["recovery-planning"]=json!("future_v9"),1=>{o.as_object_mut().unwrap().remove("recovery-danger-scale");},
            2=>o["recovery-danger-scale"]=json!(64.5),3=>o["recovery-danger-scale"]=json!(32),
            4=>{o.as_object_mut().unwrap().remove("household-planning");},_=>o["recovery-planning"]=json!("legacy"),}
        assert!(geography::generate(&o).is_err(),"variant{variant}");}
    for factor in [16,64,256] {let mut o=options();o["recovery-planning"]=json!(policy::MODEL);o["recovery-danger-scale"]=json!(factor);
        let mut w=geography::generate(&o).unwrap();scheduler::initialize(&mut w).unwrap();assert!(policy::capability_errors(&w).is_empty());}
}
#[test]
fn generation_preflight_rejects_lost_people_or_nonpristine_envelopes_before_mutation() {
    let mut o=options();o["recovery-planning"]=json!(policy::MODEL);o["recovery-danger-scale"]=json!(64);
    let pristine=geography::generate(&o).unwrap();
    for variant in 0..3 {let mut w=pristine.clone();match variant {
        0=>w["setting_history"]["sequence"]=json!(10),1=>w["society"]=json!({"lost":"people"}),
        _=>w["regional_graph"]["day_work"]=json!({"day":1,"stage":0,"version":17}),}
        let before=w.clone();assert!(scheduler::initialize(&mut w).is_err());assert!(w==before);}
    let mut w=world(true);w["society"].as_object_mut().unwrap().remove("people");let before=w.clone();
    assert!(scheduler::initialize(&mut w).is_err());assert!(w==before);
}
#[test]
fn natural_four_household_month_runs_named_reconsideration_and_validates_cold() {
    let mut w=world(true);
    for _ in 0..30 {if let Err(e)=scheduler::process_day(&mut w) {
        std::fs::create_dir_all("build/recovery-policy-tests").unwrap();
        std::fs::write("build/recovery-policy-tests/natural-failure.json",serde_json::to_vec(&w).unwrap()).unwrap();
        panic!("{e}; complete ordinary diagnostic retained, not accepted checkpoint");
    }}
    let errors=scheduler::validate_checkpoint(&mut w);assert!(errors.is_empty(),"{errors:?}");
    let rows=teros_simulation::chronicle::rows(&w["setting_history"]).unwrap();
    let decisions:Vec<_>=rows.iter().filter(|r|r["domain"]=="decision"&&r["data"]["decision"].get("recovery_review").is_some()).collect();
    assert!(!decisions.is_empty());
    for row in decisions {
        let d=&row["data"]["decision"];let review:Review=serde_json::from_value(d["recovery_review"].clone()).unwrap();
        review.check_in_world(&w["society"],d).unwrap();assert_eq!(d["recovery_policy"]["danger_scale"],64);
        assert_eq!(row["data"]["recovery_choice"],policy::MODEL);
    }
    let j:Journal=serde_json::from_value(w["society"]["frontier"]["recovery_planning"]["journal"].clone()).unwrap();
    j.check_against_history(&w).unwrap();
    eprintln!("RECOVERY_MONTH {}",json!({"day":30,"living":w["society"]["people"].as_object().unwrap().values().filter(|p|p["alive"]==true).count(),
        "ever_planned_households":j.book.last_opened.len(),"active_intentions":j.book.active.len(),"events":rows.len()}));
}
#[test]
fn real_partial_frontier_job_matches_ordinary_execution_with_complete_native_owner() {
    let mut ordinary=world(true);for _ in 0..3 {scheduler::process_day(&mut ordinary).unwrap();}
    let mut jobs=0;while ordinary["regional_graph"]["day_work"]["stage"]!=20 {
        scheduler::process_job(&mut ordinary).unwrap();jobs+=1;assert!(jobs<10000);}
    let input=serde_json::to_vec(&ordinary).unwrap();teros_simulation::util::canonicalize_in_place(&mut ordinary);
    let mut native=NativeDocument::read(input.as_slice()).unwrap();
    scheduler::process_job(&mut ordinary).unwrap();native.with_world(scheduler::process_job).unwrap().unwrap();
    let input=serde_json::to_vec(&native).unwrap();native=NativeDocument::read(input.as_slice()).unwrap();
    teros_simulation::util::canonicalize_in_place(&mut ordinary);
    while i(&ordinary["regional_graph"]["simulation_day"])<5 {scheduler::process_job(&mut ordinary).unwrap();}
    native.with_world(|w|{while i(&w["regional_graph"]["simulation_day"])<5 {scheduler::process_job(w).unwrap();}}).unwrap();
    assert!(serde_json::to_value(&native).unwrap()==ordinary);
    assert_eq!(array(&ordinary["setting_history"]["snapshots"]).len(),6);
    let errors=native.with_world(scheduler::validate_checkpoint).unwrap();
    if !errors.is_empty(){std::fs::write("build/recovery-policy-tests/native-failure.json",serde_json::to_vec(&native).unwrap()).unwrap();}
    assert!(errors.is_empty(),"{errors:?}");
}

#[test]
fn cold_and_warm_checks_reject_erased_policy_and_corrupt_retained_choices() {
    let mut base=world(true);for _ in 0..30 {scheduler::process_day(&mut base).unwrap();}
    let mut validator=teros_simulation::validation_reuse::Validator::default();
    assert!(validator.initial(&mut base).unwrap().is_empty());
    let j:Journal=serde_json::from_value(base["society"]["frontier"]["recovery_planning"]["journal"].clone()).unwrap();
    assert!(!j.book.last_opened.is_empty(),"natural run must exercise actual intentions");
    assert!(!array(&base["setting_history"]["chronicle"]["blocks"]).is_empty());
    for variant in 0..5 {let mut bad=base.clone();match variant {
        0=>{bad["society"]["frontier"].as_object_mut().unwrap().remove("recovery_planning");
            bad["generation_settings"].as_object_mut().unwrap().remove("recovery_planning");
            bad["setting_history"].as_object_mut().unwrap().remove("recovery_model");
            bad["society"]["decisions"]=json!({});},
        1=>bad["society"]["frontier"]["recovery_planning"]["journal"]=serde_json::to_value(Journal::new(s(&base["society"]["world"]))).unwrap(),
        _=>{let d=bad["society"]["decisions"].as_object_mut().unwrap().values_mut().find(|d|d.get("recovery_review").is_some()).unwrap();
            match variant {2=>d["recovery_policy"]["danger_scale"]=json!(16),
                3=>d["actor_name"]=json!("Substituted name"),_=>{d.as_object_mut().unwrap().remove("recovery_policy");}}
        },
    }
        let before=bad.clone();assert!(!scheduler::validate_checkpoint(&mut bad).is_empty(),"cold variant{variant}");
        assert!(bad==before);
    }
    // Same world object and immutable blocks: changing only the declaration
    // must invalidate the cached event interpretation as well.
    base["setting_history"].as_object_mut().unwrap().remove("recovery_model");
    assert!(!validator.checkpoint(&mut base).unwrap().is_empty());
    assert!(!teros_simulation::chronicle::validate(&base["setting_history"],30).is_empty());
}

#[test]
fn active_policy_function_profiles_preserve_complete_world_and_decision_counters() {
    let run=||{let mut w=world(true);for _ in 0..26 {scheduler::process_day(&mut w).unwrap();}w};
    let plain=run();let session=teros_simulation::profiling::Session::start_with_callers(true).unwrap();
    let measured=run();let report=session.finish();assert!(plain==measured);
    assert!(i(&report["components"]["recovery.choice"]["calls"])>0);
    assert!(i(&report["components"]["recovery.journal.open"]["calls"])>0);
    assert!(report.get("callers").is_some());
    assert!(scheduler::validate(&measured).is_empty());
}
