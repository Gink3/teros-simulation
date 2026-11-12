mod common;
use flate2::read::GzDecoder;
use serde_json::Value;
use std::io::Read;
use teros_simulation::{residents::contested, util::same};
fn fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/contested-closures-reference.json.gz").as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}
fn first_diff(a: &Value, b: &Value, path: &str) -> Option<String> {
    if teros_simulation::util::same(a, b) {
        return None;
    }
    if let (Some(x), Some(y)) = (a.as_object(), b.as_object()) {
        for key in x.keys().chain(y.keys()) {
            let next = if path.is_empty() {
                key.clone()
            } else {
                format!("{path}.{key}")
            };
            match (x.get(key), y.get(key)) {
                (Some(l), Some(r)) => {
                    if let Some(diff) = first_diff(l, r, &next) {
                        return Some(diff);
                    }
                }
                _ => return Some(format!("{next}: key missing")),
            }
        }
    } else if let (Some(x), Some(y)) = (a.as_array(), b.as_array()) {
        if x.len() != y.len() {
            return Some(format!("{path}: lengths {} vs {}", x.len(), y.len()));
        }
        for (index, (l, r)) in x.iter().zip(y).enumerate() {
            if let Some(diff) = first_diff(l, r, &format!("{path}[{index}]")) {
                return Some(diff);
            }
        }
    }
    Some(format!("{path}: actual {a}, expected {b}"))
}

fn checked_diff(actual: &Value, expected: &Value, label: &str, failures: &mut Vec<String>) {
    let actual = common::semantic_blocks(actual);
    let expected = common::semantic_blocks(expected);
    if !same(&actual, &expected) {
        failures.push(format!(
            "{label}: {}",
            first_diff(&actual, &expected, "").unwrap()
        ));
    }
}
#[test]
fn closure_reasons_and_observations_match_source_and_do_not_repeat() {
    let f = fixture();
    assert_eq!(f["cases"].as_array().unwrap().len(), 10);
    let mut failures = Vec::new();
    for c in f["cases"].as_array().unwrap() {
        for reloaded in [false, true] {
            let label = format!("{} reloaded={reloaded}", c["name"]);
            let mut world: Value = if reloaded {
                serde_json::from_slice(&serde_json::to_vec(&c["before"]).unwrap()).unwrap()
            } else {
                c["before"].clone()
            };
            contested::reconcile(&mut world, c["day"].as_i64().unwrap()).unwrap();
            checked_diff(&world, &c["after"], &label, &mut failures);
            let once = world.clone();
            contested::reconcile(&mut world, c["day"].as_i64().unwrap()).unwrap();
            assert!(
                same(&once, &world),
                "{label}: repeated closure changed state/history"
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
#[test]
fn phase_zero_closure_matches_source_across_json_boundaries() {
    let f = fixture();
    let mut failures = Vec::new();
    for c in f["cases"].as_array().unwrap() {
        for reloaded in [false, true] {
            let label = format!("{} cursor reloaded={reloaded}", c["name"]);
            let mut world: Value = if reloaded {
                serde_json::from_slice(&serde_json::to_vec(&c["cursor_before"]).unwrap()).unwrap()
            } else {
                c["cursor_before"].clone()
            };
            let done = contested::process_job(
                &mut world,
                "reform_contestation",
                c["day"].as_i64().unwrap(),
            )
            .unwrap();
            assert_eq!(done, c["done"].as_bool().unwrap(), "{label}");
            checked_diff(&world, &c["cursor_after"], &label, &mut failures);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
