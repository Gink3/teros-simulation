mod common;

use serde_json::Value;
use std::io::Read;
use teros_simulation::{scheduler, util};

fn fixture() -> Value {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("fixtures/campaign-day90-120-reference.json.gz")[..],
    )
    .read_to_string(&mut raw)
    .unwrap();
    let mut value: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut value);
    value
}

fn first_diff(a: &Value, b: &Value, path: &str) -> Option<String> {
    if util::same(a, b) {
        return None;
    }
    if let (Some(a), Some(b)) = (a.as_object(), b.as_object()) {
        for key in a.keys().chain(b.keys()) {
            match (a.get(key), b.get(key)) {
                (Some(left), Some(right)) => {
                    if let Some(diff) = first_diff(left, right, &format!("{path}.{key}")) {
                        return Some(diff);
                    }
                }
                _ => return Some(format!("{path}.{key}: missing")),
            }
        }
    }
    if let (Some(a), Some(b)) = (a.as_array(), b.as_array()) {
        if a.len() != b.len() {
            return Some(format!("{path}: length {} vs {}", a.len(), b.len()));
        }
        for (index, (left, right)) in a.iter().zip(b).enumerate() {
            if let Some(diff) = first_diff(left, right, &format!("{path}[{index}]")) {
                return Some(diff);
            }
        }
    }
    Some(format!("{path}: actual {a}, expected {b}"))
}

#[test]
fn autonomous_campaign_month_matches_complete_godot_export() {
    let f = fixture();
    let mut world = f["before"].clone();
    assert!(
        scheduler::validate_checkpoint(&mut world).is_empty(),
        "day90 source checkpoint must remain importable"
    );
    scheduler::initialize(&mut world).unwrap();
    for _ in 0..util::i(&f["days"]) {
        scheduler::process_day(&mut world).unwrap();
    }
    let errors = scheduler::validate(&world);
    assert!(errors.is_empty(), "Rust day120 checkpoint invalid: {errors:?}");

    for field in [
        "regional_plan",
        "regional_graph",
        "society",
        "regional_wildlife",
        "setting_history",
    ] {
        let actual = common::semantic_blocks(&world[field]);
        let expected = common::semantic_blocks(&f["after"][field]);
        if let Some(diff) = first_diff(&actual, &expected, field) {
            panic!("day90→120 source parity failed: {diff}");
        }
    }
}
