use flate2::read::GzDecoder;
use serde_json::Value;
use std::io::Read;

fn fixture() -> Value {
    let mut bytes = Vec::new();
    GzDecoder::new(include_bytes!("fixtures/residents-politics-reference.json.gz").as_slice())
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
fn welfare_day_matches_named_godot_state() {
    let f = fixture();
    let mut world = f["before"].clone();
    teros_simulation::residents::politics::advance(&mut world, 44).unwrap();
    assert!(
        teros_simulation::util::same(&world, &f["after"]),
        "resident politics diverged from source, first difference: {}",
        first_diff(&world, &f["after"], "").unwrap_or_default()
    );

    let id = f["after"]["society"]["people"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, p)| p["politics"]["assessments"]["fear"] == 90)
        .map(|(id, _)| id)
        .unwrap();
    let welfare = teros_simulation::residents::politics::snapshot(&f["after"]["society"]);
    assert!(
        teros_simulation::residents::politics::snapshot_errors(&welfare).is_empty(),
        "source-shaped welfare census should validate"
    );
    let mut bad_welfare = welfare.clone();
    bad_welfare["known"] = serde_json::json!(0);
    assert!(
        !teros_simulation::residents::politics::snapshot_errors(&bad_welfare).is_empty(),
        "duplicated aggregate counts should be rejected"
    );
    let person = &f["after"]["society"]["people"][id];
    assert_eq!(person["politics"]["assessments"]["fear"], 90);
    assert_eq!(person["politics"]["experience"]["participation"], 1);
    assert_eq!(person["politics"]["experience"]["redistribution"], 4);
    let opinion_events: Vec<_> = f["after"]["setting_history"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| {
            e["domain"] == "welfare"
                && e["kind"] == "opinion_changed"
                && e["at"] == 44 * teros_simulation::DAY
        })
        .collect();
    assert_eq!(
        opinion_events.len(),
        1,
        "one record for a multi-axis belief update"
    );
    assert_eq!(
        opinion_events[0]["cause"],
        person["politics"]["observations"]["food"]["cause"]
    );
    assert_eq!(
        opinion_events[0]["data"]["changes"]
            .as_object()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn welfare_snapshot_supports_large_world_location_census() {
    let row = serde_json::json!({"known":0,"unknown":0,"low":0,"mean":null});
    let mut locations = serde_json::Map::new();
    for index in 0..4096 {
        locations.insert(format!("site/{index}"), row.clone());
    }
    let mut snapshot = serde_json::json!({
        "known":0,"unknown":0,"low":0,"mean":null,
        "locations":locations
    });
    assert!(
        teros_simulation::residents::politics::snapshot_errors(&snapshot).is_empty(),
        "4096 locations should fit the scalable snapshot bound"
    );
    snapshot["locations"]
        .as_object_mut()
        .unwrap()
        .insert("site/4096".into(), row);
    assert!(
        !teros_simulation::residents::politics::snapshot_errors(&snapshot).is_empty(),
        "location count above 4096 should be rejected"
    );
}
