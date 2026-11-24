//! Accepted recovery history: immutable proofs never replace live validation.
use serde_json::{json, Value};
use teros_simulation::{
    geography, history, scheduler,
    native_document::NativeDocument,
    validation_reuse::Validator,
    validation_profile::{Report, Phase},
    util::{array, i},
};

fn partial_world() -> NativeDocument {
    let mut world = geography::generate(&json!({
        "seed":42,"scope":"region","width":8,"height":8,"width-km":512,
        "biome":"forest","initialization":"settlers","settler-parties":16,
        "arrival-layout":"clustered","food-support":"catchment",
        "founding-households":"varied_v1","founding-spacing":"local_claims_v1",
        "founding-communities":"cofounding_v4","frontier-farming":"household_v1",
        "household-planning":"food_work_v1","recovery-planning":"recovery_planning_v1",
        "recovery-danger-scale":16
    })).unwrap();
    scheduler::initialize(&mut world).unwrap();
    history::sample(&mut world, 0);
    let mut document = NativeDocument::from_value(world);
    document.with_world(|world| {
        // Exercise real settlement reserves, after residents choose to settle.
        // Do not manufacture a settlement or force a resident decision.
        let mut settled = false;
        for day in 1..=120 {
            scheduler::process_day(world).unwrap();
            settled = array(&world["regional_graph"]["sites"]).iter()
                .any(|site| site["kind"] == "settlement" && site.get("food_reserve").is_some());
            if day >= 10 && settled { break; }
        }
        assert!(settled, "natural fixture must reach an actual settlement");
        let mut jobs = 0;
        while world["regional_graph"]["day_work"]["stage"] != 20 {
            scheduler::process_job(world).unwrap();
            jobs += 1;
            assert!(jobs < 10000);
        }
        assert_eq!(world["setting_history"]["recovery_model"], "recovery_planning_v1");
        assert!(!array(&world["setting_history"]["chronicle"]["blocks"]).is_empty());
    }).unwrap();
    // Reload the whole document, including every prior native-owned census.
    NativeDocument::read(serde_json::to_vec(&document).unwrap().as_slice()).unwrap()
}

fn ordinary(document: &NativeDocument) -> Value {
    let mut world = serde_json::from_slice(&serde_json::to_vec(document).unwrap()).unwrap();
    teros_simulation::util::canonicalize_in_place(&mut world);
    world
}

fn check(document: &mut NativeDocument, validator: &mut Validator, initial: bool) -> Value {
    let mut profile = Report::new(true);
    let phase = if initial { Phase::Initial } else { Phase::Checkpoint };
    let errors = document.with_world(|world| profile.measure(phase, || {
        if initial { validator.initial(world) } else { validator.checkpoint(world) }
    })).unwrap().unwrap().unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    profile.finish()
}

fn count(profile: &Value, phase: &str, counter: &str) -> i64 {
    i(&profile["phases"][phase]["counters"][counter])
}

#[test]
fn real_recovery_validation_reuses_events_without_hiding_changed_state() {
    let original = partial_world();
    let mut document = original.clone();
    let before = serde_json::to_vec(&document).unwrap();
    let mut validator = Validator::default();
    let cold = check(&mut document, &mut validator, true);
    let warm = check(&mut document, &mut validator, false);
    assert!(i(&validator.report()["event_blocks"]) > 0);
    assert!(count(&warm, "checkpoint", "archive.decoded_blocks") < count(&cold, "initial", "archive.decoded_blocks"));
    assert!(count(&warm, "checkpoint", "archive.reused_header_rows") > 0);
    assert_eq!(serde_json::to_vec(&document).unwrap(), before);
    assert!(scheduler::validate_checkpoint(&mut ordinary(&document)).is_empty());

    for variant in ["missing_model", "unknown_model", "payload", "index", "stock"] {
        let mut document = original.clone();
        let mut validator = Validator::default();
        check(&mut document, &mut validator, true);
        check(&mut document, &mut validator, false);
        document.with_world(|world| match variant {
            "missing_model" => { world["setting_history"].as_object_mut().unwrap().remove("recovery_model"); },
            "unknown_model" => world["setting_history"]["recovery_model"] = json!("unsupported_recovery_v2"),
            "payload" => world["setting_history"]["chronicle"]["blocks"][0]["payload"] = json!("changed bytes, original checksums"),
            "index" => {
                let index = world["setting_history"]["chronicle"]["index"].as_object_mut().unwrap();
                let key = index.keys().next().unwrap().clone();
                index[&key] = json!(999);
            },
            _ => {
                let site = world["regional_graph"]["sites"].as_array_mut().unwrap()
                    .iter_mut().find(|site| site["kind"] == "settlement" && site.get("food_reserve").is_some())
                    .expect("natural settlement with authoritative food reserves");
                site["food_reserve"] = json!(-1);
            },
        }).unwrap();
        let mut reference = ordinary(&document);
        let expected = scheduler::validate_checkpoint(&mut reference);
        assert!(!expected.is_empty(), "{variant}");
        let before = serde_json::to_vec(&document).unwrap();
        let actual = document.with_world(|world| validator.checkpoint(world)).unwrap().unwrap();
        assert_eq!(actual, expected, "{variant}");
        assert_eq!(serde_json::to_vec(&document).unwrap(), before, "{variant}");
        assert_eq!(i(&validator.report()["event_blocks"]), 0, "{variant}");
    }
}

#[test]
fn warmed_validation_keeps_actual_partial_jobs_and_whole_reload_identical() {
    let mut document = partial_world();
    let mut validator = Validator::default();
    check(&mut document, &mut validator, true);
    check(&mut document, &mut validator, false);
    assert!(i(&validator.report()["event_blocks"]) > 0);
    let mut reference = ordinary(&document);
    for _ in 0..2 {
        scheduler::process_day(&mut reference).unwrap();
        document.with_world(scheduler::process_day).unwrap().unwrap();
        document = NativeDocument::read(serde_json::to_vec(&document).unwrap().as_slice()).unwrap();
        check(&mut document, &mut validator, true);
        teros_simulation::util::canonicalize_in_place(&mut reference);
    }
    assert_eq!(serde_json::to_value(&document).unwrap(), reference);
    assert_eq!(array(&reference["setting_history"]["snapshots"]).len() as i64,
        i(&reference["regional_graph"]["simulation_day"]) + 1);
    assert!(scheduler::validate_checkpoint(&mut reference).is_empty());
}
