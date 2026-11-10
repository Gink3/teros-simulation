use flate2::read::GzDecoder;
use serde_json::Value;
use std::io::Read;
mod common;

fn fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/residents-migration-reference.json.gz").as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}
fn diff(a: &Value, b: &Value, path: &str) -> Option<String> {
    if teros_simulation::util::same(a, b) {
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
                _ => return Some(format!("{p}: missing")),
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
fn migration_prepare_and_departure_match_godot_full_state() {
    let f = fixture();
    let day = teros_simulation::util::i(&f["day"]);
    let mut world = f["before"].clone();
    teros_simulation::residents::migration::prepare(&mut world, day).unwrap();
    assert!(
        teros_simulation::util::same(
            &common::semantic_blocks(&world),
            &common::semantic_blocks(&f["prepared"])
        ),
        "prepare mismatch: {}",
        diff(
            &common::semantic_blocks(&world),
            &common::semantic_blocks(&f["prepared"]),
            ""
        )
        .unwrap_or_default()
    );
    world = serde_json::from_str(&world.to_string()).unwrap();
    teros_simulation::residents::migration::execute(&mut world, day).unwrap();
    assert!(
        teros_simulation::util::same(
            &common::semantic_blocks(&world),
            &common::semantic_blocks(&f["after"])
        ),
        "departure mismatch: {}",
        diff(
            &common::semantic_blocks(&world),
            &common::semantic_blocks(&f["after"]),
            ""
        )
        .unwrap_or_default()
    );
}
#[test]
fn pending_departure_consent_and_labor_are_validated() {
    let f = fixture();
    let mut world = f["prepared"].clone();
    assert!(teros_simulation::residents::migration::pending_errors(
        &world["society"],
        &world["regional_graph"]
    )
    .is_empty());
    world["society"]["frontier"]["pending_departures"]["founders/0"]["adults"][0] =
        Value::String("forged".into());
    assert!(!teros_simulation::residents::migration::pending_errors(
        &world["society"],
        &world["regional_graph"]
    )
    .is_empty());
}
