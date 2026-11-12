use serde_json::{json, Value};
use teros_simulation::{government, util::i};

fn person(location: &str, household: &str, born: i64, alive: bool) -> Value {
    json!({"location":location,"household_id":household,"born_day":born,"alive":alive})
}
fn linear_citizens(state: &Value, graph: &Value, site: &str, day: i64) -> Vec<String> {
    let mut ids: Vec<_> = state["people"]
        .as_object()
        .into_iter()
        .flat_map(|p| p.iter())
        .filter(|(_, p)| {
            p["alive"] == true
                && day - i(&p["born_day"]) >= 16 * 365
                && government::home(state, graph, p) == site
        })
        .map(|(id, _)| id.clone())
        .collect();
    ids.sort();
    ids
}

#[test]
fn citizenship_preserves_address_priority_and_reads_later_world_changes() {
    let mut state = json!({"frontier":{"parties":{"family":{"status":"established","settlement_id":"town"}}},"people":{},"labor":{"day":5,"claims":{"claimed":"work"}},"militia":{"assignments":{"claimed":"unit"},"records":{"unit":{"status":"enlisted","person_id":"claimed"}}}});
    for (id, location, household, born, alive) in [
        ("camp", "group", "", -7000, true),
        ("claimed", "town", "family", -7000, true),
        ("declared", "unknown", "family", -7000, true),
        ("home", "town", "family", -7000, true),
        ("ore", "resource", "family", -7000, true),
        ("visitor", "away", "family", -7000, true),
        ("unhoused", "unknown", "", -7000, true),
        ("child", "town", "family", -5000, true),
        ("dead", "town", "family", -7000, false),
    ] {
        state["people"][id] = person(location, household, born, alive);
    }
    let mut graph = json!({"sites":[{"id":"town","kind":"settlement"},{"id":"away","kind":"settlement"},{"id":"resource","kind":"resource"}],"groups":[{"id":"group","source":"town","location":"away"}]});
    assert_eq!(
        government::citizens(&state, &graph, "town", 1),
        vec!["camp", "claimed", "declared", "home", "ore"]
    );
    assert_eq!(
        government::citizens(&state, &graph, "away", 1),
        vec!["visitor"]
    );
    assert_eq!(
        government::citizens(&state, &graph, "", 1),
        vec!["unhoused"]
    );
    // Being physically in a settlement overrides the established household;
    // a mobile group otherwise retains its source, not its current stop.
    assert_eq!(
        government::home(&state, &graph, &state["people"]["visitor"]),
        "away"
    );
    assert_eq!(
        government::home(&state, &graph, &state["people"]["camp"]),
        "town"
    );
    graph["groups"][0]["source"] = json!("away");
    state["frontier"]["parties"]["family"]["status"] = json!("searching");
    state["people"]["claimed"]["alive"] = json!(false);
    graph["sites"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"newtown","kind":"settlement"}));
    state["people"]["home"]["location"] = json!("newtown");
    state["people"]["newborn"] = person("town", "family", 1000, true);
    assert_eq!(
        government::citizens(&state, &graph, "town", 1000),
        vec!["child"]
    );
    assert_eq!(
        government::citizens(&state, &graph, "away", 1000),
        vec!["camp", "visitor"]
    );
    assert_eq!(
        government::citizens(&state, &graph, "newtown", 1000),
        vec!["home"]
    );
    assert_eq!(
        government::citizens(&state, &graph, "", 1000),
        vec!["declared", "ore", "unhoused"]
    );
}

#[test]
fn indexed_queries_match_public_home_for_legacy_duplicates_and_absent_data() {
    let mut graph = json!({"sites":[{"id":"dup","kind":"resource"},{"id":"dup","kind":"settlement"},{"id":"town","kind":"settlement"}],"groups":[{"id":"group","source":"town"},{"id":"group","source":"other"}]});
    let mut state = json!({"frontier":{"parties":{"family":{"status":"established","settlement_id":"town"}}},"people":{}});
    for (n, location) in ["dup", "group", "town", "missing", ""].iter().enumerate() {
        state["people"][format!("adult/{n}")] = person(location, "family", -7000, true);
        state["people"][format!("child/{n}")] = person(location, "", 0, true);
    }
    // First-match duplicate semantics are retained by the public resolver and
    // the private index; no last-entry overwrite may alter the address.
    assert_eq!(
        government::home(&state, &graph, &state["people"]["adult/0"]),
        "town"
    );
    assert_eq!(
        government::home(&state, &graph, &state["people"]["child/1"]),
        "town"
    );
    for pass in 0..3 {
        for day in [0, 1, 5840] {
            for site in ["dup", "group", "town", "other", "missing", ""] {
                assert_eq!(
                    government::citizens(&state, &graph, site, day),
                    linear_citizens(&state, &graph, site, day),
                    "{pass} {day} {site}"
                );
            }
        }
        graph["sites"].as_array_mut().unwrap().reverse();
        graph["groups"].as_array_mut().unwrap().reverse();
        state["frontier"]["parties"]["family"]["status"] = json!("searching");
    }
    for p in state["people"].as_object_mut().unwrap().values_mut() {
        p["alive"] = json!(false);
    }
    assert!(government::citizens(&state, &graph, "town", 6000).is_empty());
    for absent in [Value::Null, json!({}), json!({"people":{}})] {
        assert!(government::citizens(&absent, &graph, "", 6000).is_empty());
    }
}
