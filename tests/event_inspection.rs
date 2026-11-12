use serde_json::{json, Value};
use teros_simulation::{event_inspection as inspect, geography, history, scheduler};
fn world() -> Value {
    json!({"kind":"teros_setting_export","regional_graph":{"world":"w","simulation_day":0},"society":{"version":1,"decisions":{"choice-a":{"id":"choice-a","day":0,"action":"build","accepted":true,"actor_id":"p","actor_name":"Ada Ålder","group_id":"town","group_name":"Old Town"}},"people":{}}})
}
fn record(w: &mut Value, cause: &str) -> i64 {
    history::record(
        w,
        "government",
        "charter",
        "town",
        json!({"action_id":"choice-a","effects":{"food":2}}),
        0,
        cause,
        json!([]),
    )
}
#[test]
fn compressed_ancestors_survive_eviction_and_preserve_captured_attribution() {
    let mut w = world();
    let first = record(&mut w, "decision/choice-a");
    let second = record(&mut w, &format!("history/{first}"));
    for _ in 0..70 {
        record(&mut w, "calendar");
    }
    for day in 1..=2100 {
        history::record(
            &mut w,
            "diagnostic",
            "sample",
            "town",
            json!({}),
            day,
            "calendar",
            json!([]),
        );
    }
    w["regional_graph"]["simulation_day"] = json!(2100);
    let before = w.clone();
    let r = inspect::report(&w, second).unwrap();
    assert_eq!(w, before);
    assert_eq!(r["status"], "found");
    assert_eq!(r["nodes"].as_array().unwrap().len(), 3);
    assert_eq!(
        r["nodes"][1]["capture"]["event"]["data"]["attribution"]["actor_name"],
        "Ada Ålder"
    );
    assert_eq!(r["nodes"][2]["decision_id"], "choice-a");
    assert_eq!(r["nodes"][2]["status"], "not_resolved_in_this_report");
    assert_eq!(r["coverage"]["block_decode_calls"], 1);
    w["society"]["people"]["p"] = json!({"name":"Current name"});
    assert_eq!(inspect::report(&w, second).unwrap(), r);
}
#[test]
fn unresolved_ancestors_and_absent_or_legacy_history_are_explicit() {
    let mut w = world();
    let id = record(&mut w, "history/999");
    let r = inspect::report(&w, id).unwrap();
    assert_eq!(r["status"], "found");
    assert_eq!(r["nodes"][1]["status"], "not_retained");
    assert_eq!(r["nodes"][1]["declared_unresolved_by"], id);
    assert_eq!(inspect::report(&w, 998).unwrap()["status"], "not_retained");
    w["setting_history"]
        .as_object_mut()
        .unwrap()
        .remove("chronicle");
    w["setting_history"]["events"][0]["id"] = json!(1.0);
    let r = inspect::report(&w, id).unwrap();
    assert_eq!(r["coverage"]["archive_available"], false);
    assert!(r["nodes"][1]["declared_unresolved_by"].is_null());
    w.as_object_mut().unwrap().remove("setting_history");
    assert_eq!(
        inspect::report(&w, id).unwrap()["status"],
        "history_unavailable"
    );
    assert!(inspect::report(&w, 0).is_err());
}
#[test]
fn only_selected_blocks_are_checked_and_bad_indexes_or_conflicting_copies_fail() {
    let mut w = world();
    for _ in 0..70 {
        record(&mut w, "weighted_choice");
    }
    let mut broken = w.clone();
    broken["setting_history"]["chronicle"]["blocks"][0]["payload_sha256"] = json!("corrupt");
    let r = inspect::report(&broken, 70).unwrap();
    assert_eq!(r["coverage"]["unvisited_archive_blocks"], 1);
    assert_eq!(r["coverage"]["block_decode_calls"], 0);
    assert_eq!(r["coverage"]["tail_checked"], true);
    assert!(inspect::report(&broken, 1).is_err());
    for position in [-1, 0, 9999] {
        let mut bad = w.clone();
        bad["setting_history"]["chronicle"]["index"]["70"] = json!(position);
        assert!(inspect::report(&bad, 70).is_err());
    }
    let mut conflict = w.clone();
    conflict["setting_history"]["events"][69]["data"]["effects"]["food"] = json!(99);
    assert!(inspect::report(&conflict, 70).is_err());
    w["setting_history"]["chronicle"]["version"] = json!(99);
    assert!(inspect::report(&w, 70).is_err());
}
#[test]
fn long_valid_ancestry_is_iterative_without_a_depth_cutoff_and_cycles_fail() {
    let mut w = world();
    for n in 1..=2200 {
        record(
            &mut w,
            &if n == 1 {
                "calendar".into()
            } else {
                format!("history/{}", n - 1)
            },
        );
    }
    assert!(history::validate(&w["setting_history"], 0).is_empty());
    let r = inspect::report(&w, 2200).unwrap();
    assert_eq!(r["nodes"].as_array().unwrap().len(), 2202);
    assert_eq!(
        r["edges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] != "recorded_decision_attribution")
            .count(),
        2200
    );
    assert_eq!(
        r["coverage"]["block_decode_calls"],
        r["coverage"]["archive_blocks_total"]
    );
    // Use a legacy ring to isolate causal-cycle detection from archive metadata.
    w["setting_history"] = json!({"sequence":2,"events":[
        {"id":1,"at":0,"domain":"action","kind":"receipt","subject":"town","location":[],"data":{},"cause":"history/2"},
        {"id":2,"at":0,"domain":"action","kind":"receipt","subject":"town","location":[],"data":{},"cause":"history/1"}]});
    assert!(inspect::report(&w, 2).unwrap_err().contains("cyclic"));
    w["setting_history"]["events"][1]["cause"] = json!("history/not-a-number");
    assert!(inspect::report(&w, 2).is_err());
    w["setting_history"]["events"][1]["cause"] = json!("calendar");
    w["setting_history"]["events"][1]["data"]["parent_decision_ids"] =
        json!(["parent-a", "parent-b"]);
    let r = inspect::report(&w, 2).unwrap();
    assert_eq!(
        r["edges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "recorded_parent_decision_reference")
            .count(),
        2
    );
    assert_eq!(
        r["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["kind"] == "event")
            .count(),
        1
    );
}
#[test]
fn real_partial_day_inspection_preserves_cursor_and_observed_clock() {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"biome":"forest","initialization":"established"})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    for _ in 0..10000 {
        scheduler::process_job(&mut w).unwrap();
        if w["regional_graph"]["day_work"].is_object()
            && w["setting_history"]["sequence"].as_i64().unwrap_or(0) > 0
        {
            break;
        }
    }
    let id = w["setting_history"]["sequence"].as_i64().unwrap();
    let before = w.clone();
    let r = inspect::report(&w, id).unwrap();
    assert_eq!(r["completed_day"], 0);
    assert_eq!(r["observed_day"], 1);
    assert_eq!(w, before);
    assert_eq!(r["status"], "found");
}
