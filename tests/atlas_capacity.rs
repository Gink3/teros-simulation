mod common;
use serde_json::{json, Value};
use teros_simulation::{
    actions, capacity, geography, scheduler,
    util::{self, array, i, s},
};
fn opening(families: i64) -> Value {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":32,"height":32,"width-km":1024,"biome":"forest","initialization":"settlers","settler-parties":families,"arrival-layout":"scattered","food-support":"catchment"})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    actions::enable_resident_budget(&mut w);
    w
}
fn big_world() -> Value {
    static CACHE: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            let mut w = opening(300);
            capacity::enable(&mut w).unwrap();
            // Authored activity preferences accelerate real surveying, gathering and
            // construction. No sites, people, meals, tools or completed work are injected.
            for p in w["society"]["people"].as_object_mut().unwrap().values_mut() {
                for (key, v) in [
                    ("work", 1000),
                    ("travel", 1000),
                    ("settle", 100000),
                    ("construction", 100000),
                    ("wait", 1),
                ] {
                    p["weights"][key] = json!(v);
                }
            }
            for _ in 0..24 {
                scheduler::process_day(&mut w).unwrap();
            }
            assert!(
                array(&w["regional_graph"]["sites"]).len() > 256,
                "not enough actual resident-built sites: {}",
                array(&w["regional_graph"]["sites"]).len()
            );
            let errors = scheduler::validate(&w);
            assert!(errors.is_empty(), "{errors:?}");
            w
        })
        .clone()
}
fn food_checkpoint() -> Value {
    static CACHE: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            let mut resumed = big_world();
            // Stop at the real food-stage boundary, after the caravan stage has
            // frozen the resident-built settlement roster. A fixed job count can stop
            // in crop work and never exercise an atlas-sized durable roster.
            while i(&resumed["regional_graph"]["day_work"]["stage"]) != 7 {
                assert!(scheduler::process_job(&mut resumed).unwrap().is_none());
            }
            assert!(array(&resumed["regional_graph"]["day_work"]["settlements"]).len() > 256);
            resumed
        })
        .clone()
}

#[test]
fn actual_resident_founding_crosses_legacy_limits_and_keeps_real_food_census() {
    let w = big_world();
    let sites = array(&w["regional_graph"]["sites"]);
    assert!(
        w["society"]["food_support"]["sites"]
            .as_object()
            .unwrap()
            .len()
            > 256
    );
    for site in sites
        .iter()
        .filter(|r| r["kind"] == "settlement" && i(&r["population"]) > 0)
    {
        let people = w["society"]["people"]
            .as_object()
            .unwrap()
            .values()
            .filter(|p| p["alive"] == true && p["location"] == site["id"])
            .count();
        assert_eq!(people as i64, i(&site["population"]));
        assert!(i(&site["food_reserve"]) >= 0);
    }
    let mut old = w.clone();
    old["regional_graph"]
        .as_object_mut()
        .unwrap()
        .remove("entity_capacity");
    old["regional_graph"]["version"] = json!(18);
    assert!(scheduler::validate(&old)
        .iter()
        .any(|e| e.contains("exceeds bounds")));
    assert!(scheduler::validate(&old)
        .iter()
        .any(|e| e.contains("sustainable food policy")));
}
#[test]
fn atlas_policy_preserves_existing_resources_people_stocks_and_history() {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":16,"height":16,"width-km":512,"initialization":"established","biome":"forest","food-support":"catchment"})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    let before = w.clone();
    capacity::enable(&mut w).unwrap();
    let mut stripped = w.clone();
    stripped["regional_graph"]
        .as_object_mut()
        .unwrap()
        .remove("entity_capacity");
    stripped["regional_graph"]["version"] = before["regional_graph"]["version"].clone();
    assert_eq!(stripped, before);
    let saved = w.clone();
    capacity::enable(&mut w).unwrap();
    assert_eq!(saved, w);
    let errors = scheduler::validate(&w);
    assert!(errors.is_empty(), "{errors:?}");
    let mut moved = w.clone();
    let resource = moved["regional_graph"]["sites"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["kind"] == "resource")
        .unwrap();
    resource["resource"] = json!("forged_anchor");
    assert!(capacity::limits(&moved["regional_graph"]).is_err());
    scheduler::process_job(&mut w).unwrap();
    let before = w.clone();
    assert!(capacity::enable(&mut w).is_err());
    assert_eq!(w, before);
}
#[test]
fn scaled_ledgers_reject_orphans_and_capacity_cannot_be_inflated_or_detached() {
    let w = big_world();
    for (field, value) in [
        ("version", json!(2)),
        ("chunk_grid", json!([64, 64])),
        (
            "resource_anchors",
            json!([{"id":"invented","resource":"food","chunk":[0,0]}]),
        ),
        ("max_sites", json!(999999)),
    ] {
        let mut bad = w.clone();
        bad["regional_graph"]["entity_capacity"][field] = value;
        assert!(!scheduler::validate(&bad).is_empty(), "accepted {field}");
    }
    let mut bad = w.clone();
    bad["regional_graph"]
        .as_object_mut()
        .unwrap()
        .remove("entity_capacity");
    assert!(!scheduler::validate(&bad).is_empty());
    let mut bad = w.clone();
    bad["regional_graph"]["version"] = json!(18);
    assert!(!scheduler::validate(&bad).is_empty());
    let mut bad = w.clone();
    let c = bad["regional_graph"]["sites"][0]["chunk"].clone();
    bad["regional_graph"]["sites"][1]["chunk"] = c;
    assert!(capacity::limits(&bad["regional_graph"]).is_err());
    let mut bad = w;
    let ledgers = bad["society"]["food_support"]["sites"]
        .as_object_mut()
        .unwrap();
    let first = ledgers.keys().next().unwrap().clone();
    let ledger = ledgers.remove(&first).unwrap();
    ledgers.insert("orphan".into(), ledger);
    bad["society"]["sites"]["orphan"] = json!({});
    assert!(teros_simulation::economy::food_support::validate(
        &bad["society"],
        &bad["regional_graph"]
    )
    .iter()
    .any(|e| e.contains("settlement food support ledger")));
}
#[test]
fn large_world_roundtrip_and_partial_day_continuation_keep_the_same_meaning() {
    let mut full = big_world();
    for _ in 0..3 {
        scheduler::process_day(&mut full).unwrap();
    }
    let mut resumed = food_checkpoint();
    let errors = scheduler::validate_checkpoint(&mut resumed);
    assert!(
        errors.is_empty(),
        "food-stage opening checkpoint: {errors:?}"
    );
    scheduler::process_job(&mut resumed).unwrap();
    assert_eq!(i(&resumed["regional_graph"]["day_work"]["stage"]), 7);
    assert_eq!(i(&resumed["regional_graph"]["day_work"]["index"]), 1);
    let errors = scheduler::validate_checkpoint(&mut resumed);
    assert!(errors.is_empty(), "{errors:?}");
    resumed = serde_json::from_slice(&serde_json::to_vec(&resumed).unwrap()).unwrap();
    while i(&resumed["regional_graph"]["simulation_day"]) < 27 {
        scheduler::process_day(&mut resumed).unwrap();
    }
    let errors = scheduler::validate(&resumed);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(util::same(
        &common::semantic_blocks(&full),
        &common::semantic_blocks(&resumed)
    ));
    assert!(array(&resumed["regional_graph"]["sites"])
        .iter()
        .all(|r| !s(&r["id"]).is_empty()));
}

#[test]
fn atlas_food_checkpoint_rejects_policy_roster_and_causal_cursor_corruption() {
    let original = food_checkpoint();
    let mut valid = original.clone();
    assert!(scheduler::validate_checkpoint(&mut valid).is_empty());
    assert_eq!(
        valid, original,
        "validation changed checkpoint state/calendar"
    );
    let roster = array(&original["regional_graph"]["day_work"]["settlements"]);
    assert!(roster.len() > 256);
    for kind in [
        "missing_policy",
        "wrong_grid",
        "inflated_policy",
        "legacy",
        "duplicate",
        "unknown",
        "resource",
        "omission",
        "index",
        "premature",
        "shape",
    ] {
        let mut bad = original.clone();
        match kind {
            "missing_policy" => {
                bad["regional_graph"]
                    .as_object_mut()
                    .unwrap()
                    .remove("entity_capacity");
            }
            "wrong_grid" => {
                bad["regional_graph"]["entity_capacity"]["chunk_grid"] = json!([64, 64])
            }
            "inflated_policy" => {
                bad["regional_graph"]["entity_capacity"]["max_sites"] = json!(999999)
            }
            "legacy" => {
                bad["regional_graph"]
                    .as_object_mut()
                    .unwrap()
                    .remove("entity_capacity");
                bad["regional_graph"]["version"] = json!(18);
            }
            "duplicate" => bad["regional_graph"]["day_work"]["settlements"][1] = roster[0].clone(),
            "unknown" => bad["regional_graph"]["day_work"]["settlements"][0] = json!("invented"),
            "resource" => {
                let id = s(&roster[0]).to_owned();
                let site = bad["regional_graph"]["sites"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|site| site["id"] == id)
                    .unwrap();
                site["kind"] = json!("resource");
                site["resource"] = json!("ore");
                let anchor = json!({"id":id,"resource":"ore","chunk":site["chunk"]});
                let anchors = bad["regional_graph"]["entity_capacity"]["resource_anchors"]
                    .as_array_mut()
                    .unwrap();
                anchors.push(anchor);
                anchors.sort_by(|a, b| s(&a["id"]).cmp(s(&b["id"])));
                assert!(capacity::limits(&bad["regional_graph"]).is_ok());
                assert!(scheduler::cursor_errors(&bad)
                    .iter()
                    .any(|error| error == "Invalid frozen settlement roster"));
            }
            "omission" => {
                bad["regional_graph"]["day_work"]["settlements"]
                    .as_array_mut()
                    .unwrap()
                    .pop();
            }
            "index" => bad["regional_graph"]["day_work"]["index"] = json!(roster.len()),
            "premature" => bad["regional_graph"]["day_work"]["stage"] = json!(6),
            _ => bad["regional_graph"]["day_work"]["settlements"] = json!({}),
        }
        assert!(
            !scheduler::cursor_errors(&bad).is_empty(),
            "accepted {kind}"
        );
        let untouched = bad.clone();
        assert!(
            !scheduler::validate_checkpoint(&mut bad).is_empty(),
            "accepted {kind}"
        );
        assert_eq!(bad, untouched, "mutated rejected {kind}");
    }
    let mut after_meal = original;
    scheduler::process_job(&mut after_meal).unwrap();
    assert!(scheduler::validate_checkpoint(&mut after_meal).is_empty());
    let food_causes = after_meal["regional_graph"]["day_work"]["causes"]
        .as_object()
        .unwrap();
    assert_eq!(food_causes.len(), 1);
    let first = food_causes.keys().next().unwrap().clone();
    for value in [
        json!({}),
        json!({first.clone():""}),
        json!({first.clone():17}),
    ] {
        let mut bad = after_meal.clone();
        bad["regional_graph"]["day_work"]["causes"] = value;
        assert!(!scheduler::cursor_errors(&bad).is_empty());
    }
}
