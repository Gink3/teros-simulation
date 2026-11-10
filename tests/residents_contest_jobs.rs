use flate2::read::GzDecoder;
use serde_json::json;
use serde_json::Value;
use std::io::Read;
use teros_simulation::residents::contested;

fn partial_fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/residents-contest-partial.json.gz").as_slice())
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
fn contest_cursor_resumes_and_finishes_an_empty_review() {
    let mut world = json!({
        "society": {
            "contested_authority": {"version":1,"started_day":0,"last_day":0,"sequence":0,"cases":{},"origin":"fixture"},
            "institutions": {"autonomous":true,"proposals":{}},
            "people": {}, "organizations": {"movements":{}}, "politics": {"profiles":{}},
            "seed": 1
        },
        "regional_graph": {"simulation_day":0,"world":"fixture","day_work":{"version":17,"day":1,"stage":2}}
    });
    let mut jobs = 0;
    loop {
        let done = contested::process_job(&mut world, "reform_contestation", 1).unwrap();
        jobs += 1;
        world = serde_json::from_str(&world.to_string()).unwrap();
        assert!(jobs < 8);
        if done {
            break;
        }
        assert!(world["regional_graph"]["day_work"]["contest_work"].is_object());
    }
    assert_eq!(world["society"]["contested_authority"]["last_day"], 1);
    assert!(world["regional_graph"]["day_work"]["contest_work"].is_null());
}

#[test]
fn contest_review_matches_a_nonempty_godot_cursor_step() {
    let f = partial_fixture();
    let mut world = f["before"].clone();
    assert_eq!(
        world["society"]["contested_authority"]["cases"]
            .as_object()
            .unwrap()
            .len(),
        1
    );
    let done = contested::process_job(&mut world, "reform_contestation", 71).unwrap();
    assert_eq!(done, f["done"]);
    assert!(
        teros_simulation::util::same(&world, &f["after"]),
        "nonempty contest cursor diverged from Godot after one job: {}",
        first_diff(&world, &f["after"], "").unwrap_or_default()
    );
}
