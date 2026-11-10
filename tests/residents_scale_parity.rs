use flate2::read::GzDecoder;
use serde_json::Value;
use std::io::Read;

fn fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/residents-scale-100-reference.json.gz").as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn first_diff(actual: &Value, expected: &Value, path: &str) -> Option<String> {
    if actual == expected {
        return None;
    }
    if let (Some(actual), Some(expected)) = (actual.as_object(), expected.as_object()) {
        for key in actual.keys().chain(expected.keys()) {
            let child = if path.is_empty() {
                key.clone()
            } else {
                format!("{path}.{key}")
            };
            match (actual.get(key), expected.get(key)) {
                (Some(a), Some(e)) => {
                    if let Some(diff) = first_diff(a, e, &child) {
                        return Some(diff);
                    }
                }
                _ => return Some(format!("{child}: key missing")),
            }
        }
    } else if let (Some(actual), Some(expected)) = (actual.as_array(), expected.as_array()) {
        if actual.len() != expected.len() {
            return Some(format!(
                "{path}: length {} vs {}",
                actual.len(),
                expected.len()
            ));
        }
        for (index, (a, e)) in actual.iter().zip(expected).enumerate() {
            if let Some(diff) = first_diff(a, e, &format!("{path}[{index}]")) {
                return Some(diff);
            }
        }
    }
    Some(format!("{path}: {actual} != {expected}"))
}

#[test]
fn hundred_resident_thirty_day_full_source_state_matches() {
    let f = fixture();
    let mut actual = f["before"].clone();
    let mut expected = f["after"].clone();
    teros_simulation::util::canonicalize_in_place(&mut actual);
    teros_simulation::util::canonicalize_in_place(&mut expected);
    teros_simulation::scheduler::initialize(&mut actual).unwrap();
    for _ in 0..30 {
        teros_simulation::scheduler::process_day(&mut actual).unwrap();
    }
    let actual = common::semantic_blocks(&actual);
    let expected = common::semantic_blocks(&expected);
    let mut actual = serde_json::json!({
        "regional_plan":actual["regional_plan"],
        "regional_graph":actual["regional_graph"],
        "society":actual["society"],
        "regional_wildlife":actual["regional_wildlife"],
        "setting_history":actual["setting_history"]
    });
    let mut expected = serde_json::json!({
        "regional_plan":expected["regional_plan"],
        "regional_graph":expected["regional_graph"],
        "society":expected["society"],
        "regional_wildlife":expected["regional_wildlife"],
        "setting_history":expected["setting_history"]
    });
    teros_simulation::util::canonicalize_in_place(&mut actual);
    teros_simulation::util::canonicalize_in_place(&mut expected);
    assert!(
        actual == expected,
        "100-resident day-30 full replay differs at {}",
        first_diff(&actual, &expected, "").unwrap_or_default()
    );
}
mod common;
