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

fn generation_options() -> Value {
    json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,
        "biome":"forest","initialization":"settlers","settler-parties":4,
        "founding-communities":"cofounding_v4","frontier-farming":"household_v1",
        "food-support":"catchment"})
}

#[test]
fn new_world_policy_starts_at_day_zero_without_spending_capital_or_worker_days() {
    let mut options = generation_options();
    let mut legacy = geography::generate(&options).unwrap();scheduler::initialize(&mut legacy).unwrap();
    options["household-planning"] = json!(planning::MODEL);
    let mut active = geography::generate(&options).unwrap();scheduler::initialize(&mut active).unwrap();
    let mut expected = legacy.clone();
    expected["generation_settings"]["household_planning"] = json!(planning::MODEL);
    teros_simulation::residents::survival::initialize(&mut expected["society"],0,true);
    expected["society"]["frontier"]["household_planning"] = json!({"version":1,"enabled_day":0});
    assert!(active == expected,"generation may add only its requested planning/survival metadata");
    assert!(scheduler::validate(&active).is_empty(),"{:?}",scheduler::validate(&active));
    let before = active.clone();scheduler::initialize(&mut active).unwrap();assert!(active==before);
    planning::enable(&mut legacy).unwrap();
    assert!(legacy==active,"explicit day-zero activation must match requested new-world policy without regenerating residents");
}

#[test]
fn explicitly_disabled_generation_preserves_the_complete_default_world() {
    let options = generation_options();
    let mut default = geography::generate(&options).unwrap();scheduler::initialize(&mut default).unwrap();
    let mut options = options;options["household-planning"] = json!("legacy");
    let mut disabled = geography::generate(&options).unwrap();scheduler::initialize(&mut disabled).unwrap();
    assert!(disabled==default);
    assert!(disabled["generation_settings"].get("household_planning").is_none());
    assert!(disabled["society"]["frontier"].get("household_planning").is_none());
}

#[test]
fn generation_rejects_unknown_models_and_missing_dependencies() {
    for variant in 0..7 {
        let mut options = generation_options();options["household-planning"] = json!(planning::MODEL);
        match variant {
            0 => options["household-planning"] = json!("future_v9"),
            1 => options["household-planning"] = Value::Null,
            2 => options["household-planning"] = json!(true),
            3 => options["founding-communities"] = json!("legacy"),
            4 => options["frontier-farming"] = json!("legacy"),
            5 => options["food-support"] = json!("legacy"),
            _ => options["initialization"] = json!("established"),
        }
        assert!(geography::generate(&options).is_err(),"invalid generation variant {variant}");
    }
}

#[test]
fn initialization_cannot_repair_a_lost_policy_or_repopulate_a_saved_world() {
    let mut options = generation_options();options["household-planning"] = json!(planning::MODEL);
    let initial = geography::generate(&options).unwrap();
    for variant in 0..5 {
        let mut w = initial.clone();
        match variant {
            0 => {
                scheduler::initialize(&mut w).unwrap();
                w["society"]["frontier"].as_object_mut().unwrap().remove("household_planning");
            },
            1 => {scheduler::initialize(&mut w).unwrap();w["society"].as_object_mut().unwrap().remove("people");},
            2 => w["regional_graph"]["simulation_day"] = json!(10),
            3 => w["setting_history"]["snapshots"] = json!([{"day":0,"retained":"prior census"}]),
            _ => w["society"]["retained_saved_state"] = json!(true),
        }
        let before = w.clone();
        assert!(scheduler::initialize(&mut w).is_err(),"saved-world variant {variant}");
        assert!(w==before,"failed activation must preserve existing state");
    }
}

#[test]
fn refused_day_zero_activation_restores_missing_survival_and_preserves_older_rules() {
    let mut options=generation_options();options["frontier-farming"]=json!("legacy");
    let mut no_fields=geography::generate(&options).unwrap();scheduler::initialize(&mut no_fields).unwrap();
    let before=no_fields.clone();assert!(planning::enable(&mut no_fields).is_err());assert!(no_fields==before);
    let mut options=generation_options();options["frontier-farming"]=json!("household_v1");
    let mut older=geography::generate(&options).unwrap();scheduler::initialize(&mut older).unwrap();
    teros_simulation::residents::survival::initialize(&mut older["society"],0,false);
    let before=older.clone();assert!(planning::enable(&mut older).is_err());assert!(older==before);
    let mut absent=json!({"regional_graph":{"simulation_day":0},"society":{},"generation_settings":{}});
    let before=absent.clone();assert!(planning::enable(&mut absent).is_err());assert!(absent==before);
}
