use serde_json::{json, Value};
use teros_simulation::residents::organizations;
use teros_simulation::residents::{available_workers_in_state, worker_available_in_state};

#[test]
fn civic_offers_follow_current_household_claims_group_location_and_service() {
    let mut state = json!({"organizations":{"movements":{"m":{"status":"active","members":["a"]}}},"politics":{},"people":{
        "a":{"id":"a","alive":true,"location":"town","born_day":-7300,"weights":{"work":100},"politics":{}}},
        "frontier":{"parties":{}}});
    let mut graph = json!({"simulation_day":3,"sites":[{"id":"town","kind":"settlement","status":"stable"}],"groups":[]});
    for purpose in [
        "association_meet",
        "institution_vote",
        "authority_challenge",
    ] {
        let offer = organizations::base(&state, &graph, "a", 4, purpose);
        assert_eq!(offer["person_id"], "a");
        assert_eq!(offer["place"], "town");
        assert_eq!(offer["expected_person"]["memberships"], json!(["m"]));
    }
    state["frontier"]["parties"]["town"] = json!({"household_members":[]});
    assert_eq!(
        organizations::base(&state, &graph, "a", 4, "institution_vote"),
        json!({})
    );
    state["frontier"]["parties"]["town"]["household_members"] = json!(["a"]);
    state["labor"] = json!({"day":4,"claims":{"a":"farm"}});
    assert_eq!(
        organizations::base(&state, &graph, "a", 4, "institution_vote"),
        json!({})
    );
    state["labor"]["day"] = json!(5);
    assert_eq!(
        organizations::base(&state, &graph, "a", 4, "institution_vote"),
        json!({})
    );
    state["labor"]["day"] = json!(3);
    state["people"]["a"]["location"] = json!("travelers");
    graph["groups"] = json!([{"id":"travelers","location":"town"}]);
    let offer = organizations::base(&state, &graph, "a", 4, "institution_vote");
    assert_eq!(offer["site"], "travelers");
    assert_eq!(offer["place"], "town");
    graph["groups"][0]["location"] = json!("unsettled");
    assert_eq!(
        organizations::base(&state, &graph, "a", 4, "institution_vote"),
        json!({})
    );
    graph["groups"][0]["location"] = json!("town");
    state["militia"] = json!({"assignments":{"a":"unit/a"},"records":{"unit/a":{"person_id":"a","status":"enlisted"}}});
    assert_eq!(
        organizations::base(&state, &graph, "a", 4, "institution_vote")["person_id"],
        "a"
    );
    assert_eq!(
        organizations::base(&state, &graph, "a", 4, "association_meet"),
        json!({})
    );
    graph["sites"][0]["status"] = json!("ruined");
    assert_eq!(
        organizations::base(&state, &graph, "a", 4, "militia_return")["person_id"],
        "a"
    );
    graph["sites"][0]["status"] = json!("stable");
    state["militia"]["assignments"] = json!({});
    state["people"]["a"]["born_day"] = json!(-5000);
    assert_eq!(
        organizations::base(&state, &graph, "a", 4, "institution_vote"),
        json!({})
    );
    state["people"]["a"]["born_day"] = json!(-7300);
    state["people"]["a"]["alive"] = json!(false);
    assert_eq!(
        organizations::base(&state, &graph, "a", 4, "institution_vote"),
        json!({})
    );
}
fn check(state: &Value) {
    for day in [0, 1, 2, 365] {
        for location in ["town", "family", "away", ""] {
            for kind in [
                "",
                "farm_prepare",
                "militia_duty",
                "association_meet",
                "institution_vote",
                "authority_challenge",
                "militia_return",
            ] {
                let eligible = available_workers_in_state(state, location, day, kind);
                for id in ["a", "b", "child", "dead", "unknown"] {
                    assert_eq!(
                        worker_available_in_state(state, id, location, day, kind),
                        eligible.iter().any(|p| p == id),
                        "{id} {location} {day} {kind} {state}"
                    );
                }
            }
        }
    }
}
#[test]
fn single_worker_lookup_preserves_roster_and_workday_authority_after_changes() {
    let mut s = json!({"people":{
        "a":{"id":"a","alive":true,"location":"town","born_day":-6000},
        "b":{"id":"b","alive":true,"location":"family","born_day":-7000},
        "child":{"id":"child","alive":true,"location":"town","born_day":-5000},
        "dead":{"id":"dead","alive":false,"location":"town","born_day":-7000}},
        "frontier":{"parties":{"family":{"household_members":["b"]}}}});
    check(&s);
    assert_eq!(available_workers_in_state(&s, "town", 1, ""), vec!["a"]);
    assert!(!worker_available_in_state(&s, "child", "town", 1, ""));
    for day in [0, 1, 2] {
        s["labor"] = json!({"day":day,"claims":{"a":"work","b":"other work"}});
        check(&s);
    }
    s["people"]["a"]["location"] = json!("family");
    check(&s); // Not on its authoritative roster.
    s["frontier"]["parties"]["family"]["household_members"] = json!(["a", "b"]);
    check(&s);
    s["frontier"]["parties"]["family"]["household_members"] = json!([]);
    check(&s);
    s["labor"] = json!({"day":-1,"claims":{}});
    s["people"]["a"]["location"] = json!("town");
    s["militia"] = json!({"assignments":{"a":"unit/a"},"records":{"unit/a":{"person_id":"a","status":"enlisted"}}});
    check(&s);
    assert!(!worker_available_in_state(
        &s,
        "a",
        "town",
        2,
        "farm_prepare"
    ));
    assert!(worker_available_in_state(
        &s,
        "a",
        "town",
        2,
        "militia_duty"
    ));
    s["militia"]["records"]["unit/a"]["status"] = json!("return_due");
    check(&s);
    s["people"]["a"]["alive"] = json!(false);
    check(&s);
    for state in [Value::Null, json!({}), json!({"people":{}})] {
        check(&state);
    }
}
