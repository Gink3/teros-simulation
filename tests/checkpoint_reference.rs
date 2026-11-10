mod common;
use serde_json::Value;
use std::io::Read;
use teros_simulation::{scheduler, util};
fn diff(a: &Value, b: &Value, p: &str) -> Option<String> {
    if util::same(a, b) {
        return None;
    }
    if let (Some(a), Some(b)) = (a.as_object(), b.as_object()) {
        for k in a.keys().chain(b.keys()) {
            match (a.get(k), b.get(k)) {
                (Some(a), Some(b)) => {
                    if let Some(d) = diff(a, b, &format!("{p}.{k}")) {
                        return Some(d);
                    }
                }
                _ => return Some(format!("{p}.{k}: missing")),
            }
        }
    }
    if let (Some(a), Some(b)) = (a.as_array(), b.as_array()) {
        if a.len() != b.len() {
            return Some(format!("{p}: lengths {} vs {}", a.len(), b.len()));
        }
        for (n, (a, b)) in a.iter().zip(b).enumerate() {
            if let Some(d) = diff(a, b, &format!("{p}[{n}]")) {
                return Some(d);
            }
        }
    }
    Some(format!("{p}:actual {a},expected {b}"))
}
#[test]
fn current_godot_job_checkpoints_continue_to_the_same_completed_day() {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/checkpoint-reference.json.gz")[..])
        .read_to_string(&mut raw)
        .unwrap();
    let mut fixture: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut fixture);
    for case in fixture["cases"].as_array().unwrap() {
        let mut world = case["before"].clone();
        let label = util::s(&case["label"]);
        assert!(
            scheduler::validate_checkpoint(&mut world).is_empty(),
            "{label}: {:?}",
            scheduler::validate_checkpoint(&mut world)
        );
        scheduler::initialize(&mut world).unwrap();
        scheduler::process_day(&mut world).unwrap();
        for field in [
            "regional_plan",
            "regional_graph",
            "society",
            "regional_wildlife",
            "setting_history",
        ] {
            if let Some(d) = diff(
                &common::semantic_blocks(&world[field]),
                &common::semantic_blocks(&fixture["after"][field]),
                field,
            ) {
                panic!("{label}: {d}");
            }
        }
    }
}

#[test]
fn durable_jobs_reject_cross_phase_and_overlapping_work() {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/checkpoint-reference.json.gz")[..])
        .read_to_string(&mut raw)
        .unwrap();
    let mut fixture: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut fixture);
    let world = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| {
            case["before"]["regional_graph"]["day_work"]
                .get("tool_work")
                .is_some()
        })
        .unwrap()["before"]
        .clone();
    let mut misplaced = world.clone();
    misplaced["regional_graph"]["day_work"]["stage"] = serde_json::json!(3);
    assert!(!scheduler::cursor_errors(&misplaced).is_empty());
    let mut overlapping = world.clone();
    overlapping["regional_graph"]["day_work"]["admission_work"] = serde_json::json!({"version":1});
    assert!(!scheduler::cursor_errors(&overlapping).is_empty());
    let mut unsupported = world;
    unsupported["regional_graph"]["day_work"]["version"] = serde_json::json!(4);
    assert!(!scheduler::cursor_errors(&unsupported).is_empty());
}
