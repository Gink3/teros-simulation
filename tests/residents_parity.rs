use serde_json::{json, Value};
use teros_simulation::residents;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/residents_reference.json")).unwrap()
}

fn first_diff(a: &Value, b: &Value, path: &str) -> Option<String> {
    if a == b {
        return None;
    }
    if let (Some(aa), Some(bb)) = (a.as_object(), b.as_object()) {
        for k in aa.keys().chain(bb.keys()) {
            let p = if path.is_empty() {
                k.clone()
            } else {
                format!("{path}.{k}")
            };
            match (aa.get(k), bb.get(k)) {
                (Some(x), Some(y)) => {
                    if let Some(d) = first_diff(x, y, &p) {
                        return Some(d);
                    }
                }
                _ => return Some(format!("{p}: key missing")),
            }
        }
    } else if let (Some(aa), Some(bb)) = (a.as_array(), b.as_array()) {
        if aa.len() != bb.len() {
            return Some(format!("{path}: lengths {} vs {}", aa.len(), bb.len()));
        }
        for (i, (x, y)) in aa.iter().zip(bb).enumerate() {
            if let Some(d) = first_diff(x, y, &format!("{path}[{i}]")) {
                return Some(d);
            }
        }
    }
    Some(format!("{path}: actual {a}, expected {b}"))
}

fn normalize_numbers(v: &mut Value) {
    match v {
        Value::Array(a) => {
            for x in a {
                normalize_numbers(x);
            }
        }
        Value::Object(m) => {
            for x in m.values_mut() {
                normalize_numbers(x);
            }
        }
        Value::Number(n) => {
            if let Some(x) = n.as_f64() {
                if x.fract() == 0.0 && x >= i64::MIN as f64 && x <= i64::MAX as f64 {
                    *v = json!(x as i64);
                }
            }
        }
        _ => (),
    }
}

#[test]
fn founder_initialization_matches_godot_full_state_cases() {
    let f = fixture();
    for row in f["founders"].as_array().unwrap() {
        let plan = &f["worlds"][row["world_index"].as_u64().unwrap() as usize]["plan"];
        let mut world = json!({
            "kind":"teros_setting_export",
            "seed":plan["seed"],
            "initialization":"settlers",
            "regional_plan":plan,
            "regional_graph":row["graph"],
            "generation_settings":{
                "settler_parties":row["parties"],
                "arrival_layout":row["layout"],
                "food_support":if row["food"]==true {"catchment"} else {"legacy"}
            },
            "food_support_version":if row["food"]==true {2} else {0}
        });
        residents::initialize(&mut world).unwrap();
        let mut actual = world["society"].clone();
        let mut expected = row["state"].clone();
        normalize_numbers(&mut actual);
        normalize_numbers(&mut expected);
        assert!(
            first_diff(&actual, &expected, "").is_none(),
            "founder state {} mismatch: {}",
            row["layout"],
            first_diff(&actual, &expected, "").unwrap_or_default()
        );
        assert_eq!(
            world["regional_graph"], row["graph"],
            "founder graph {}",
            row["layout"]
        );
    }
}

#[test]
fn reproduction_matches_godot_full_state_continuation_cases() {
    let f = fixture();
    for row in f["reproduction"].as_array().unwrap() {
        let mut world = row["before"].clone();
        for _ in 0..row["days"].as_i64().unwrap() {
            let day = world["regional_graph"]["simulation_day"].as_i64().unwrap() + 1;
            let meals: Vec<(String, i64)> = world["regional_graph"]["sites"]
                .as_array()
                .unwrap()
                .iter()
                .map(|site| {
                    (
                        site["id"].as_str().unwrap().to_owned(),
                        site["population"].as_i64().unwrap(),
                    )
                })
                .collect();
            for (id, population) in meals {
                residents::politics::meal(
                    &mut world["society"],
                    &id,
                    day,
                    population,
                    population,
                    "declared test meal",
                );
            }
            residents::reproduction::advance(&mut world, day).unwrap();
            world["regional_graph"]["simulation_day"] = json!(day);
        }
        assert_eq!(
            world["regional_graph"], row["after"]["regional_graph"],
            "reproduction graph count {}",
            row["count"]
        );
        assert_eq!(
            world["society"], row["after"]["society"],
            "reproduction society count {}",
            row["count"]
        );
        assert_eq!(
            world["setting_history"]["events"], row["after"]["events"],
            "reproduction events count {}",
            row["count"]
        );
    }
}
