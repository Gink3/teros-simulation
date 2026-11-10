use flate2::read::GzDecoder;
use serde_json::{json, Value};
use std::io::Read;

fn fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/residents-frontier-reference.json.gz").as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}
fn admission_fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/residents-frontier-admission.json.gz").as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}
fn normalize(v: &mut Value) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(normalize),
        Value::Object(o) => o.values_mut().for_each(normalize),
        Value::Number(n) => {
            if let Some(x) = n.as_f64() {
                if x.fract() == 0.0 {
                    *v = json!(x as i64);
                }
            }
        }
        _ => (),
    }
}
fn diff(a: &Value, b: &Value, path: &str) -> Option<String> {
    if a == b {
        return None;
    }
    if let (Some(x), Some(y)) = (a.as_object(), b.as_object()) {
        for k in x.keys().chain(y.keys()) {
            let p = if path.is_empty() {
                k.clone()
            } else {
                format!("{path}.{k}")
            };
            match (x.get(k), y.get(k)) {
                (Some(l), Some(r)) => {
                    if let Some(d) = diff(l, r, &p) {
                        return Some(d);
                    }
                }
                _ => return Some(format!("{p}: key missing")),
            }
        }
    } else if let (Some(x), Some(y)) = (a.as_array(), b.as_array()) {
        if x.len() != y.len() {
            return Some(format!("{path}: array length {} vs {}", x.len(), y.len()));
        }
        for (i, (l, r)) in x.iter().zip(y).enumerate() {
            if let Some(d) = diff(l, r, &format!("{path}[{i}]")) {
                return Some(d);
            }
        }
    }
    Some(format!("{path}: actual {a}, expected {b}"))
}

#[test]
fn frontier_stage_matches_named_godot_reference_states() {
    let f = fixture();
    for row in f["stages"].as_array().unwrap() {
        let mut world = row["before"].clone();
        teros_simulation::residents::frontier_day::advance(
            &mut world,
            row["day"].as_i64().unwrap(),
        )
        .unwrap();
        let mut expected = row["after"].clone();
        normalize(&mut world);
        normalize(&mut expected);
        assert!(
            diff(&world, &expected, "").is_none(),
            "frontier day {} mismatch: {}",
            row["day"],
            diff(&world, &expected, "").unwrap_or_default()
        );
    }
}

#[test]
fn frontier_admission_actions_match_named_godot_reference_states() {
    let f = admission_fixture();
    assert_eq!(f["stages"].as_array().unwrap().len(), 3);
    for row in f["stages"].as_array().unwrap() {
        let mut world = row["before"].clone();
        teros_simulation::residents::frontier_day::advance(
            &mut world,
            row["day"].as_i64().unwrap(),
        )
        .unwrap();
        let mut expected = row["after"].clone();
        normalize(&mut world);
        normalize(&mut expected);
        assert!(
            diff(&world, &expected, "").is_none(),
            "frontier admission {} day {} mismatch: {}",
            row["action"],
            row["day"],
            diff(&world, &expected, "").unwrap_or_default()
        );
    }
}
