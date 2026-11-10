use flate2::read::GzDecoder;
use serde_json::Value;
use std::io::Read;

fn fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/residents-association-reference.json.gz").as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}
fn leadership_fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/residents-leadership-reference.json.gz").as_slice())
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn first_diff(a: &Value, b: &Value, path: &str) -> Option<String> {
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
                    if let Some(d) = first_diff(l, r, &p) {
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
            if let Some(d) = first_diff(l, r, &format!("{path}[{i}]")) {
                return Some(d);
            }
        }
    }
    Some(format!("{path}: actual {a}, expected {b}"))
}

#[test]
fn association_day_matches_named_godot_state() {
    let f = fixture();
    let mut world = f["before"].clone();
    teros_simulation::residents::organizations::advance(&mut world, 32).unwrap();
    assert!(
        teros_simulation::util::same(&world, &f["after"]),
        "association stage diverged from the source day ({} jobs), first difference: {}",
        f["jobs"],
        first_diff(&world, &f["after"], "").unwrap_or_default()
    );
}

#[test]
fn association_work_cursor_matches_source_partial_states() {
    let f = fixture();
    for row in f["checkpoints"].as_array().unwrap() {
        let mut world = row["before"].clone();
        let done =
            teros_simulation::residents::organizations::process_job(&mut world, "associations", 32)
                .unwrap();
        assert_eq!(done, row["done"], "association cursor completion flag");
        assert!(
            teros_simulation::util::same(&world, &row["after"]),
            "association cursor diverged at serial {}",
            row["after"]["regional_graph"]["day_work"]["association_work"]["serial"]
        );
    }
}

#[test]
fn leadership_day_and_cursor_match_named_godot_states() {
    let f = leadership_fixture();
    let mut world = f["before"].clone();
    teros_simulation::residents::leadership::advance(&mut world, 37).unwrap();
    assert!(
        teros_simulation::util::same(&world, &f["after"]),
        "leadership day diverged from the source ({} jobs): {}",
        f["jobs"],
        first_diff(&world, &f["after"], "").unwrap_or_default()
    );
    for row in f["checkpoints"].as_array().unwrap() {
        let mut partial = row["before"].clone();
        let done = teros_simulation::residents::leadership::process_job(
            &mut partial,
            "reform_leadership",
            37,
        )
        .unwrap();
        assert_eq!(done, row["done"]);
        assert!(
            teros_simulation::util::same(&partial, &row["after"]),
            "leadership cursor diverged at serial {}: {}",
            row["after"]["regional_graph"]["day_work"]["leadership_work"]["serial"],
            first_diff(&partial, &row["after"], "").unwrap_or_default()
        );
    }
}
