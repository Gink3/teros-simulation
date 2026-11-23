use serde_json::{json, Value};
use teros_simulation::{geography, scheduler, native_document::NativeDocument,
    residents::household_planning as planning, util::i};

fn world() -> Value {
    let mut w = geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,
        "width-km":512,"biome":"forest","initialization":"settlers","settler-parties":4,
        "arrival-layout":"clustered","food-support":"catchment","founding-households":"varied_v1",
        "founding-spacing":"local_claims_v1","founding-communities":"cofounding_v4",
        "frontier-farming":"household_v1"})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    teros_simulation::history::sample(&mut w,0);
    while i(&w["regional_graph"]["simulation_day"]) < 1 { scheduler::process_job(&mut w).unwrap(); }
    w
}

#[test]
fn explicit_completed_boundary_activation_changes_only_policy_metadata() {
    let mut w = world(); let mut expected = w.clone();
    planning::enable(&mut w).unwrap();
    expected["society"]["frontier"]["household_planning"] = json!({"version":1,"enabled_day":1});
    expected["generation_settings"]["household_planning"] = json!(planning::MODEL);
    assert_eq!(w, expected);
    assert!(scheduler::validate(&w).is_empty(), "{:?}", scheduler::validate(&w));
    let before = w.clone(); planning::enable(&mut w).unwrap(); assert_eq!(w,before);
}

#[test]
fn malformed_or_missing_policies_fail_before_any_job_mutation_and_cannot_be_repaired_by_enable() {
    let base = world();
    for variant in 0..10 {
        let mut w = base.clone(); planning::enable(&mut w).unwrap();
        match variant {
            0 => {w["society"]["frontier"].as_object_mut().unwrap().remove("household_planning");},
            1 => w["society"]["frontier"]["household_planning"]["version"] = json!(99),
            2 => w["generation_settings"]["household_planning"] = json!("unknown"),
            3 => {w["society"]["frontier"].as_object_mut().unwrap().remove("farming");},
            4 => w["society"]["frontier"]["survival"]["version"] = json!(1),
            5 => w["society"]["food_support"]["version"] = json!(1),
            6 => w["society"]["world"] = json!("foreign"),
            7 => w["regional_graph"]["simulation_day"] = json!(-1),
            8 => {
                w["society"]["frontier"].as_object_mut().unwrap().remove("household_planning");
                w["generation_settings"]["household_planning"] = Value::Null;
            },
            _ => {w["society"]["frontier"].as_object_mut().unwrap().remove("parties");},
        }
        let before = w.clone();
        assert!(scheduler::process_job(&mut w).is_err());assert_eq!(w,before);
        let day = i(&w["regional_graph"]["simulation_day"])+1;
        assert!(teros_simulation::residents::frontier_day::advance(&mut w,day).is_err());assert_eq!(w,before);
        assert!(planning::enable(&mut w).is_err());assert_eq!(w,before);
    }
}

#[test]
fn activation_refuses_a_partial_day_but_an_active_policy_can_resume_it() {
    let mut w = world(); scheduler::process_job(&mut w).unwrap(); let before = w.clone();
    assert!(planning::enable(&mut w).is_err()); assert_eq!(w,before);
    let mut w = world(); planning::enable(&mut w).unwrap();scheduler::process_job(&mut w).unwrap();
    let before = w.clone(); planning::enable(&mut w).unwrap();assert_eq!(w,before);
}

#[test]
fn whole_native_partial_reload_matches_ordinary_execution_and_retains_older_census() {
    let mut w = world(); planning::enable(&mut w).unwrap();
    for _ in 0..12 { scheduler::process_job(&mut w).unwrap(); }
    let bytes = serde_json::to_vec(&w).unwrap();
    let mut reference: Value = serde_json::from_slice(&bytes).unwrap();
    teros_simulation::util::canonicalize_in_place(&mut reference);
    let mut native = NativeDocument::read(bytes.as_slice()).unwrap();
    let target = 4;
    while i(&reference["regional_graph"]["simulation_day"]) < target {scheduler::process_job(&mut reference).unwrap();}
    while native.with_world(|world| i(&world["regional_graph"]["simulation_day"]) < target).unwrap() {
        native.with_world(scheduler::process_job).unwrap().unwrap();
    }
    let actual = serde_json::to_value(native).unwrap();
    if actual != reference {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build/planning-policy-tests");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("native-actual.json"),serde_json::to_vec(&actual).unwrap()).unwrap();
        std::fs::write(root.join("native-expected.json"),serde_json::to_vec(&reference).unwrap()).unwrap();
        panic!("native/ordinary mismatch; artifacts in {}",root.display());
    }
    assert_eq!(actual["setting_history"]["snapshots"][0]["day"],0);
    assert_eq!(actual["setting_history"]["snapshots"].as_array().unwrap().len(),5);
    assert!(scheduler::validate(&actual).is_empty(), "{:?}", scheduler::validate(&actual));
}
