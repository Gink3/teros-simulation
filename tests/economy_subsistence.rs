use flate2::read::GzDecoder;
use serde_json::{json, Value};
use std::io::Read;

fn fixture() -> Value {
    let mut raw = String::new();
    GzDecoder::new(include_bytes!("fixtures/economy-subsistence-oracle.json.gz").as_slice())
        .read_to_string(&mut raw)
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}

fn first_difference(a: &Value, b: &Value, path: &str) -> Option<String> {
    if a == b {
        return None;
    }
    if let (Some(left), Some(right)) = (a.as_object(), b.as_object()) {
        for key in left.keys().chain(right.keys()) {
            if left.get(key) != right.get(key) {
                return first_difference(
                    left.get(key).unwrap_or(&Value::Null),
                    right.get(key).unwrap_or(&Value::Null),
                    &format!("{path}.{key}"),
                );
            }
        }
    }
    if let (Some(left), Some(right)) = (a.as_array(), b.as_array()) {
        if left.len() != right.len() {
            return Some(format!("{path}: length {} vs {}", left.len(), right.len()));
        }
        for (index, (x, y)) in left.iter().zip(right).enumerate() {
            if x != y {
                return first_difference(x, y, &format!("{path}[{index}]"));
            }
        }
    }
    Some(format!("{path}: actual {a} expected {b}"))
}

#[test]
fn settlement_subsistence_matches_godot_stage_states() {
    let fixture = fixture();
    for case in fixture["stages"].as_array().unwrap() {
        let day = case["day"].as_i64().unwrap();
        let mut world = json!({
            "regional_graph":case["before"]["regional_graph"],
            "regional_plan":case["before"]["regional_plan"],
            "setting_history":case["before"]["setting_history"],
            "society":case["before"]["society"]
        });
        teros_simulation::economy::food_support::advance_settlements(&mut world, day)
            .unwrap_or_else(|e| panic!("subsistence day {day}: {e}"));

        let mut actual_graph = world["regional_graph"].clone();
        actual_graph.as_object_mut().unwrap().remove("day_work");
        let mut expected_graph = case["after"]["regional_graph"].clone();
        expected_graph.as_object_mut().unwrap().remove("day_work");
        let expected_society = &case["after"]["society"];
        let expected_history = &case["after"]["setting_history"];
        let mismatch = first_difference(&actual_graph, &expected_graph, "regional_graph")
            .or_else(|| first_difference(&world["society"], expected_society, "society"))
            .or_else(|| {
                first_difference(
                    &world["setting_history"],
                    expected_history,
                    "setting_history",
                )
            });
        assert!(
            mismatch.is_none(),
            "day {day}: {}",
            mismatch.unwrap_or_default()
        );
    }
}
