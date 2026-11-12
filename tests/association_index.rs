mod common;
use serde_json::{json, Value};
use teros_simulation::{geography, profiling, residents::organizations, scheduler, util};
fn opening() -> Value {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"biome":"forest","initialization":"established","food-support":"catchment"})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    w
}
fn public_day(w: &mut Value) -> Value {
    for _ in 0..100000 {
        if let Some(sample) = scheduler::process_job(w).unwrap() {
            return sample;
        }
    }
    panic!("public day did not finish");
}
fn calls(v: &Value, key: &str) -> u64 {
    v["components"][key]["calls"].as_u64().unwrap_or(0)
}
#[test]
fn uninterrupted_associations_preserve_public_job_worlds_and_activity() {
    let mut fast = opening();
    let mut ordinary = fast.clone();
    let mut indexed_queries = 0;
    for _ in 0..8 {
        let session = profiling::Session::start().unwrap();
        let sample = scheduler::process_day(&mut fast).unwrap();
        let measured = session.finish();
        let session = profiling::Session::start().unwrap();
        let expected = public_day(&mut ordinary);
        let reference = session.finish();
        assert_eq!(sample, expected);
        assert_eq!(fast, ordinary);
        assert_eq!(measured["counters"], reference["counters"]);
        let queries = calls(&measured, "organizations.available_from_address_index");
        indexed_queries += queries;
        assert_eq!(
            queries + calls(&measured, "organizations.available_at"),
            calls(&reference, "organizations.available_at")
        );
        assert_eq!(
            calls(&measured, "organizations.index_resident_addresses"),
            u64::from(queries > 0)
        );
    }
    assert!(indexed_queries > 1);
    assert!(!util::keys(&fast["society"]["organizations"]["contacts"]).is_empty());
    assert!(scheduler::validate(&fast).is_empty());
    assert_eq!(
        common::semantic_blocks(&fast),
        common::semantic_blocks(&ordinary)
    );
}
#[test]
fn partially_captured_association_review_rebuilds_after_reload_and_next_day() {
    let mut paused = opening();
    for _ in 0..100000 {
        scheduler::process_job(&mut paused).unwrap();
        let w = &paused["regional_graph"]["day_work"];
        if w["stage"] == 22 && w["association_work"]["scope"]["people"].is_array() {
            break;
        }
    }
    assert_eq!(paused["regional_graph"]["day_work"]["stage"], 22);
    assert!(paused["regional_graph"]["day_work"]["association_work"]["scope"]["people"].is_array());
    assert!(scheduler::cursor_errors(&paused).is_empty());
    let mut resumed: Value = serde_json::from_slice(&serde_json::to_vec(&paused).unwrap()).unwrap();
    let mut ordinary = resumed.clone();
    for _ in 0..3 {
        assert_eq!(
            scheduler::process_day(&mut resumed).unwrap(),
            public_day(&mut ordinary)
        );
        assert_eq!(resumed, ordinary);
    }
    assert!(scheduler::validate(&resumed).is_empty());
}
#[test]
fn direct_complete_association_api_matches_its_public_units() {
    let mut fast = opening();
    // Run the earlier stages, then exercise the direct domain boundary itself.
    while fast["regional_graph"]["day_work"]["stage"] != 22 {
        scheduler::process_job(&mut fast).unwrap();
    }
    let mut ordinary = fast.clone();
    organizations::advance(&mut fast, 1).unwrap();
    while !organizations::process_job(&mut ordinary, "associations", 1).unwrap() {}
    assert_eq!(fast, ordinary);
}
