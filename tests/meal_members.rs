use serde_json::{json, Value};
use teros_simulation::residents::{politics, reproduction};

fn state(political: bool, reproductive: bool) -> Value {
    let mut state = json!({"people":{},"frontier":{"parties":{"family":{"household_members":["adult","child","dead","away"]}}}});
    for (id, alive, location) in [
        ("adult", true, "family"),
        ("child", true, "family"),
        ("visitor", true, "family"),
        ("dead", false, "family"),
        ("away", true, "elsewhere"),
    ] {
        state["people"][id] = json!({"id":id,"alive":alive,"location":location,"decision_counter":7,"politics":{"observations":{}},"reproductive":{}});
        state["people"][id]["born_day"] = json!(if id == "child" { 0 } else { -7300 });
    }
    if political {
        state["politics"] = json!({"version":1});
    }
    if reproductive {
        state["reproduction"] = json!({"version":1});
    }
    state
}

#[test]
fn communal_meals_keep_model_gates_and_authoritative_named_shares() {
    for political in [false, true] {
        for reproductive in [false, true] {
            let mut state = state(political, reproductive);
            for (quantity, cause) in [(2, "meal/first"), (1, "meal/second")] {
                politics::meal(&mut state, "family", 3, quantity, 4, cause);
            }
            for id in ["adult", "child"] {
                let person = &state["people"][id];
                if reproductive {
                    assert_eq!(
                        person["reproductive"]["food"],
                        json!({"day":3,"received":0.75,"score":75,"cause":"meal/second","location":"family"})
                    );
                } else {
                    assert!(person["reproductive"].get("food").is_none());
                }
                if political {
                    assert_eq!(
                        person["politics"]["observations"]["food"],
                        json!({"day":3,"received":0.75,"score":75,"cause":"meal/second","location":"family","allocation":"equal shared meal"})
                    );
                } else {
                    assert!(person["politics"]["observations"].get("food").is_none());
                }
                assert_eq!(person["decision_counter"], 7);
            }
            for id in ["visitor", "dead", "away"] {
                assert!(state["people"][id]["reproductive"].get("food").is_none());
                assert!(state["people"][id]["politics"]["observations"]
                    .get("food")
                    .is_none());
            }
            let before = state.clone();
            politics::meal(&mut state, "family", 3, 9, 0, "no population");
            assert_eq!(state, before);
            politics::meal(&mut state, "family", 4, 9, 4, "meal/new-day");
            for id in ["adult", "child"] {
                if reproductive {
                    assert_eq!(state["people"][id]["reproductive"]["food"]["received"], 1.0);
                }
                if political {
                    assert_eq!(
                        state["people"][id]["politics"]["observations"]["food"]["received"],
                        1.0
                    );
                }
            }
        }
    }
}

#[test]
fn later_meals_read_moves_deaths_roster_changes_and_new_arrivals() {
    let mut state = state(true, true);
    politics::meal(&mut state, "family", 1, 1, 4, "meal/before");
    state["people"]["adult"]["location"] = json!("elsewhere");
    state["people"]["child"]["alive"] = json!(false);
    state["frontier"]["parties"]["family"]["household_members"] = json!(["visitor"]);
    politics::meal(&mut state, "family", 1, 2, 4, "meal/after");
    for id in ["adult", "child"] {
        assert_eq!(
            state["people"][id]["reproductive"]["food"]["cause"],
            "meal/before"
        );
        assert_eq!(
            state["people"][id]["politics"]["observations"]["food"]["cause"],
            "meal/before"
        );
    }
    for path in ["reproductive", "politics"] {
        let food = if path == "reproductive" {
            &state["people"]["visitor"][path]["food"]
        } else {
            &state["people"]["visitor"][path]["observations"]["food"]
        };
        assert_eq!(food["received"], 0.5);
        assert_eq!(food["cause"], "meal/after");
    }
    state["frontier"]["parties"]["family"]["household_members"] = json!([]);
    let before = state.clone();
    politics::meal(&mut state, "family", 2, 2, 4, "empty roster");
    assert_eq!(state, before);

    // An ordinary location has no authoritative household list.
    reproduction::meal(&mut state, "elsewhere", 2, 1, 2, "direct reproduction");
    for id in ["adult", "away"] {
        assert_eq!(state["people"][id]["reproductive"]["food"]["received"], 0.5);
    }
    assert_eq!(
        state["people"]["adult"]["politics"]["observations"]["food"]["cause"],
        "meal/before"
    );
}
