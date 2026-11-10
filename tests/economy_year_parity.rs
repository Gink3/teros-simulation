mod common;

use serde_json::Value;
use std::io::Read;
use teros_simulation::{scheduler, util};

fn first_diff(actual: &Value, expected: &Value, path: &str) -> Option<String> {
    if util::same(actual, expected) {
        return None;
    }
    if let (Some(a), Some(e)) = (actual.as_object(), expected.as_object()) {
        for key in a.keys().chain(e.keys()) {
            match (a.get(key), e.get(key)) {
                (Some(a), Some(e)) => {
                    if let Some(diff) = first_diff(a, e, &format!("{path}/{key}")) {
                        return Some(diff);
                    }
                }
                _ => return Some(format!("{path}/{key}: missing key")),
            }
        }
    }
    if let (Some(a), Some(e)) = (actual.as_array(), expected.as_array()) {
        if a.len() != e.len() {
            return Some(format!("{path}: length {} != {}", a.len(), e.len()));
        }
        for (index, (a, e)) in a.iter().zip(e).enumerate() {
            if let Some(diff) = first_diff(a, e, &format!("{path}[{index}]")) {
                return Some(diff);
            }
        }
    }
    Some(format!("{path}: actual {actual}, expected {expected}"))
}

#[test]
fn full_year_matches_source_state_and_history() {
    let mut raw = String::new();
    flate2::read::GzDecoder::new(&include_bytes!("fixtures/economy-forest-16-365.json.gz")[..])
        .read_to_string(&mut raw)
        .unwrap();
    let mut fixture: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut fixture);
    let mut world = fixture["before"].clone();
    assert!(scheduler::validate(&world).is_empty());
    scheduler::initialize(&mut world).unwrap();
    for _ in 0..util::i(&fixture["days"]) {
        scheduler::process_day(&mut world).unwrap();
    }
    assert!(
        scheduler::validate(&world).is_empty(),
        "{:?}",
        scheduler::validate(&world)
    );
    for field in [
        "regional_plan",
        "regional_graph",
        "society",
        "regional_wildlife",
        "setting_history",
    ] {
        let actual = common::semantic_blocks(&world[field]);
        let expected = common::semantic_blocks(&fixture["after"][field]);
        if let Some(diff) = first_diff(&actual, &expected, field) {
            panic!("{diff}");
        }
    }
}
