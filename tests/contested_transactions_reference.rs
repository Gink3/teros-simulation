mod common;
use flate2::read::GzDecoder;
use serde_json::{json, Value};
use std::io::Read;
use teros_simulation::{residents::contested, util::same};

fn fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/contested-transactions-reference.json.gz").as_slice())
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

#[test]
fn transactions_preserve_source_choices_state_and_checked_history() {
    let f = fixture();
    assert_eq!(f["cases"].as_array().unwrap().len(), 10);
    assert_eq!(
        f["reference"]["source_sha256"]["scripts/systems/contested_authority.gd"],
        "5203dde6e7bd0522d43ab9a870d4a8b6d479d032f3a316e2f3e621df409289e7"
    );
    let mut failures = Vec::new();
    for case in f["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        for reloaded in [false, true] {
            let name = format!("{name} reloaded={reloaded}");
            let mut world = if reloaded {
                serde_json::from_slice(&serde_json::to_vec(&case["before"]).unwrap()).unwrap()
            } else {
                case["before"].clone()
            };
            let proposal = contested::propose(
                &world["society"],
                &world["regional_graph"],
                case["kind"].as_str().unwrap(),
                case["person"].as_str().unwrap(),
                case["target"].as_str().unwrap(),
                case["day"].as_i64().unwrap(),
            );
            if !same(&proposal, &case["fresh_proposal"]) {
                failures.push(format!(
                    "{name} proposal: {}",
                    first_diff(&proposal, &case["fresh_proposal"], "").unwrap()
                ));
            }
            let result = if case["proposal"].as_object().unwrap().is_empty() {
                json!({"skipped":true})
            } else {
                contested::commit(&mut world, &case["proposal"]).unwrap()
            };
            if !same(&result, &case["result"]) {
                failures.push(format!(
                    "{name} result: {}",
                    first_diff(&result, &case["result"], "").unwrap()
                ));
            }
            let actual = common::semantic_blocks(&world);
            let expected = common::semantic_blocks(&case["after"]);
            if !same(&actual, &expected) {
                failures.push(format!(
                    "{name} state: {}",
                    first_diff(&actual, &expected, "").unwrap()
                ));
            }
            // Stale/zero-weight attempts do not claim labor; intentional refusals may retain decisions.
            if result["reason"] == "stale_inputs" || result["skipped"] == true {
                assert!(
                    same(&world, &case["before"]),
                    "{name}: refused transaction mutated state"
                );
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn missing_zero_negative_and_positive_choice_overrides_match_source() {
    let f = fixture();
    assert_eq!(f["choice_cases"].as_array().unwrap().len(), 8);
    for case in f["choice_cases"].as_array().unwrap() {
        assert_eq!(
            contested::choice(
                &case["person"],
                &case["proposal"],
                case["base"].as_i64().unwrap()
            ),
            case["expected"].as_i64().unwrap(),
            "{}",
            case["proposal"]
        );
    }
}
