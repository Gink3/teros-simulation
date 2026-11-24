//! Optional diagnostics must not change actual choices, receipts or old census.
use serde_json::{json, Value};
use teros_simulation::{geography, history, native_document::NativeDocument,
    profiling, scheduler, util::{array, i}};

fn initial() -> Vec<u8> {
    let mut world = geography::generate(&json!({
        "seed":42,"scope":"region","width":8,"height":8,"width-km":512,
        "biome":"forest","initialization":"settlers","settler-parties":16,
        "arrival-layout":"clustered","food-support":"catchment",
        "founding-households":"varied_v1","founding-spacing":"local_claims_v1",
        "founding-communities":"cofounding_v4","frontier-farming":"household_v1",
        "household-planning":"food_work_v1","food-aid":"household_food_aid_v1",
        "food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1
    })).unwrap();
    scheduler::initialize(&mut world).unwrap();
    history::sample(&mut world, 0);
    serde_json::to_vec(&world).unwrap()
}

fn run(document: &mut NativeDocument) {
    // Both independent runs cross the same real save/load boundary. Reloading
    // the complete owner also keeps this useful when history proofs are reused.
    for half in 0..2 {
        document.with_world(|world| -> Result<(), String> {
            for _ in 0..15 { scheduler::process_day(world)?; }
            Ok(())
        }).unwrap().unwrap();
        if half == 0 {
            *document = NativeDocument::read(
                serde_json::to_vec(&*document).unwrap().as_slice()).unwrap();
        }
    }
}

#[test]
fn optional_food_aid_profiles_preserve_actual_native_world_and_reload() {
    let input = initial();
    let mut plain = NativeDocument::read(input.as_slice()).unwrap();
    run(&mut plain);
    let mut measured = NativeDocument::read(input.as_slice()).unwrap();
    let session = profiling::Session::start_with_callers(true).unwrap();
    run(&mut measured);
    let report = session.finish();
    let plain_world: Value = serde_json::to_value(&plain).unwrap();
    assert_eq!(serde_json::to_value(&measured).unwrap(), plain_world);
    assert_eq!(array(&plain_world["setting_history"]["snapshots"]).len(), 31);
    assert_eq!(plain_world["regional_graph"]["simulation_day"], 30);
    let rows = teros_simulation::chronicle::rows(&plain_world["setting_history"]).unwrap();
    assert!(rows.iter().any(|r| r["kind"] == "food_aid_accepted"),
        "The unchanged generated seed must exercise an actual receipt-backed gift");
    for phase in ["food_aid.book.read", "food_aid.book.parse",
        "food_aid.book.history_validate", "food_aid.book.accounts_validate",
        "food_aid.book.replay", "food_aid.book.counters_validate",
        "food_aid.source.receipt", "food_aid.source.open", "food_aid.source.accept"] {
        assert!(i(&report["components"][phase]["calls"]) > 0, "Missing {phase}");
    }
    assert!(i(&report["counters"]["food_aid.book.marked_rows"]) > 0);
    assert!(report.get("callers").is_some());
    assert!(plain.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
    assert!(measured.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
}
