use serde_json::{json, Value};
use teros_simulation::{decision_inspection as inspect, geography, history, scheduler};
fn empty() -> Value {
    json!({"kind":"teros_setting_export","regional_graph":{"world":"test","simulation_day":0},"society":{"version":1,"decisions":{},"people":{}}})
}
fn choice(id: &str) -> Value {
    json!({"id":id,"actor_id":"p","actor_name":"Ada Ålder","group_id":"town","group_name":"Old Town","day":0,"action":"build","accepted":true,"chosen":"build","options":{"build":5,"wait":1},"known":{"ore":"rumor"},"welfare_choice":{"base":5,"effective":5},"public_contract":{"authority":"signed"},"labor":{"workers":["p"]}})
}
#[test]
fn actual_choices_are_read_only_and_never_reconstructed_from_current_characters() {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"biome":"forest","initialization":"established"})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    for _ in 0..3 {
        scheduler::process_day(&mut w).unwrap();
    }
    let (id, d) = w["society"]["decisions"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, d)| d["actor_name"].as_str().is_some_and(|s| !s.is_empty()))
        .unwrap();
    let id = id.clone();
    let d = d.clone();
    let before = w.clone();
    let r = inspect::report(&w, &id).unwrap();
    assert_eq!(w, before);
    assert_eq!(r["status"], "found");
    assert_eq!(
        r["variants"][0]["record"],
        teros_simulation::util::canonical(&d)
    );
    assert_eq!(
        r["variants"][0]["captured"]["choice"]["options"],
        d["options"]
    );
    let actor = d["actor_id"].as_str().unwrap();
    w["society"]["people"][actor]["name"] = json!("Different current name");
    w["society"]["people"][actor]["politics"]["experience"] = json!({"authority":100});
    assert_eq!(inspect::report(&w, &id).unwrap(), r);
}
#[test]
fn compressed_evidence_survives_both_rings_and_reports_actual_receipts_separately() {
    let mut w = empty();
    history::record(
        &mut w,
        "decision",
        "build",
        "town",
        json!({"action_id":"a","decision":choice("a")}),
        0,
        "weighted_choice",
        json!([]),
    );
    history::record(
        &mut w,
        "development",
        "shelter_completed",
        "town",
        json!({"action_id":"a","effects":{"timber":-4}}),
        0,
        "decision/a",
        json!([]),
    );
    for n in 0..70 {
        history::record(
            &mut w,
            "government",
            "charter",
            "town",
            json!({"n":n}),
            0,
            "calendar",
            json!([]),
        );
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
    assert!(!w["setting_history"]["chronicle"]["blocks"]
        .as_array()
        .unwrap()
        .is_empty());
    let before = serde_json::to_vec(&w).unwrap();
    let r = inspect::report(&w, "a").unwrap();
    assert_eq!(serde_json::to_vec(&w).unwrap(), before);
    assert_eq!(r["status"], "found");
    assert!(r["coverage"]["decoded_blocks"].as_u64().unwrap() > 0);
    assert_eq!(r["variants"][0]["record"], choice("a"));
    let outcome = r["related_events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["event"]["kind"] == "shelter_completed")
        .unwrap();
    assert_eq!(outcome["event"]["data"]["effects"]["timber"], -4);
    assert!(outcome["sources"]
        .as_array()
        .unwrap()
        .iter()
        .all(|s| s["container"] != "setting_history.events"));
    let mut broken = w.clone();
    broken["setting_history"]["chronicle"]["blocks"][0]["payload_sha256"] = json!("corrupt");
    assert!(
        inspect::report(&broken, "missing").is_err(),
        "Unrelated corrupt blocks must not be silently skipped"
    );
}
#[test]
fn variants_and_missing_records_do_not_invent_completion_or_rejection() {
    let mut w = empty();
    w["society"]["decisions"]["a"] = choice("a");
    let only = inspect::report(&w, "a").unwrap();
    assert_eq!(only["status"], "found");
    assert_eq!(only["related_events"], json!([]));
    assert!(only.get("completed").is_none());
    let mut old = choice("a");
    old["actor_name"] = json!("Earlier capture");
    history::record(
        &mut w,
        "decision",
        "build",
        "town",
        json!({"action_id":"a","decision":old}),
        0,
        "weighted_choice",
        json!([]),
    );
    let r = inspect::report(&w, "a").unwrap();
    assert_eq!(r["status"], "conflicting_captures");
    assert_eq!(r["variants"].as_array().unwrap().len(), 2);
    assert_eq!(
        inspect::report(&w, "absent").unwrap()["status"],
        "not_retained"
    );
    w["society"]["decisions"]["declined"] = json!({"id":"declined","action":"build","accepted":false,"day":0,"actor_id":"","actor_name":"","options":{}});
    assert_eq!(
        inspect::report(&w, "declined").unwrap()["variants"][0]["record"]["accepted"],
        false
    );
    w["society"]["decisions"]["a"]["options"] = json!([]);
    assert!(inspect::report(&w, "a").is_err());
}
#[test]
fn legacy_ring_overlap_and_unsupported_or_malformed_shapes_are_explicit() {
    let mut w = empty();
    history::record(
        &mut w,
        "government",
        "charter",
        "town",
        json!({"action_id":"a","decision":choice("a")}),
        0,
        "decision/a",
        json!([]),
    );
    let r = inspect::report(&w, "a").unwrap();
    assert_eq!(r["variants"].as_array().unwrap().len(), 1);
    assert_eq!(r["related_events"].as_array().unwrap().len(), 1);
    assert_eq!(
        r["related_events"][0]["sources"].as_array().unwrap().len(),
        2
    );
    let mut conflicting = w.clone();
    conflicting["setting_history"]["events"][0]["data"]["changed_capture"] = json!(true);
    assert!(inspect::report(&conflicting, "a").is_err());
    let mut unknown = w.clone();
    unknown["society"]["version"] = json!(99);
    assert!(inspect::report(&unknown, "a").is_err());
    w["setting_history"]
        .as_object_mut()
        .unwrap()
        .remove("chronicle");
    assert_eq!(
        inspect::report(&w, "a").unwrap()["coverage"]["archive_available"],
        false
    );
    w["setting_history"]["chronicle"] = json!({"version":99});
    assert!(inspect::report(&w, "a").is_err());
    w["setting_history"]
        .as_object_mut()
        .unwrap()
        .remove("chronicle");
    w["setting_history"]["events"] = json!({});
    assert!(inspect::report(&w, "a").is_err());
    assert!(inspect::report(&empty(), "").is_err());
}

#[test]
fn partial_day_records_use_observed_day_and_dont_advance_the_cursor() {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"biome":"forest","initialization":"established"})).unwrap();
    scheduler::initialize(&mut w).unwrap();
    for _ in 0..10000 {
        scheduler::process_job(&mut w).unwrap();
        if w["regional_graph"]["day_work"]["day"]
            .as_i64()
            .is_some_and(|day| {
                w["society"]["decisions"]
                    .as_object()
                    .unwrap()
                    .values()
                    .any(|d| d["day"] == day)
            })
        {
            break;
        }
    }
    assert_eq!(w["regional_graph"]["simulation_day"], 0);
    let id = w["society"]["decisions"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, v)| v["day"] == 1)
        .unwrap()
        .0
        .clone();
    let before = w.clone();
    let r = inspect::report(&w, &id).unwrap();
    assert_eq!(r["completed_day"], 0);
    assert_eq!(r["observed_day"], 1);
    assert_eq!(r["status"], "found");
    assert_eq!(w, before);
}
