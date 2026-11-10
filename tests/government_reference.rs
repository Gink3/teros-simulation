use serde_json::{json, Value};
use std::io::Read;
use teros_simulation::{government, history, util};

fn fixture(name: &str) -> Value {
    let bytes: &[u8] = match name {
        "charter" => include_bytes!("fixtures/government-charter-enact.json.gz"),
        "contribution" => include_bytes!("fixtures/government-contribution.json.gz"),
        "reform" => include_bytes!("fixtures/government-reform-accept.json.gz"),
        "refuse" => include_bytes!("fixtures/government-reform-refuse.json.gz"),
        _ => unreachable!(),
    };
    let mut raw = String::new();
    flate2::read::GzDecoder::new(bytes)
        .read_to_string(&mut raw)
        .unwrap();
    let mut value: Value = serde_json::from_str(&raw).unwrap();
    util::canonicalize_in_place(&mut value);
    value
}

fn check(name: &str) {
    let f = fixture(name);
    let mut world = f["before"].clone();
    let p = &f["proposal"];
    let fresh = government::propose(
        &world["society"],
        &world["regional_graph"],
        util::s(&p["kind"]),
        util::s(&p["person_id"]),
        util::s(&p["target"]),
        util::i(&p["day"]),
    );
    assert!(
        util::same(&fresh, p),
        "{name} proposal differs: {}",
        diff(&fresh, p, "proposal")
    );
    let result = government::commit(&mut world, p).unwrap();
    assert!(
        util::same(&result, &f["result"]),
        "{name} commit result differs: {result}"
    );
    let day = util::i(&p["day"]);
    world["regional_graph"]["simulation_day"] = serde_json::json!(day);
    if util::i(&world["regional_graph"]["action_day"]) < day {
        world["regional_graph"]["action_day"] = serde_json::json!(day);
        world["regional_graph"]["committed_actions"] = serde_json::json!({});
    }
    let _ = history::sample(&mut world, day);
    for field in ["regional_graph", "society", "setting_history"] {
        let mut actual = world[field].clone();
        let mut expected = f["after"][field].clone();
        if field == "setting_history" {
            // The daily replay stream is deliberately asserted here. Its
            // current direct-action mismatch is tracked with the root history
            // integration, which owns the scheduler replay cursor.
            actual = json!({"events":actual["events"],"chronicle":actual["chronicle"],"replay":actual["replay"]});
            expected = json!({"events":expected["events"],"chronicle":expected["chronicle"],"replay":expected["replay"]});
        }
        assert!(
            util::same(&actual, &expected),
            "{name} after-state differs in {}",
            diff(&actual, &expected, field)
        );
    }
}

fn diff(a: &Value, b: &Value, path: &str) -> String {
    if util::same(a, b) {
        return String::new();
    }
    if let (Some(x), Some(y)) = (a.as_object(), b.as_object()) {
        for key in x.keys().chain(y.keys()) {
            match (x.get(key), y.get(key)) {
                (Some(a), Some(b)) => {
                    let d = diff(a, b, &format!("{path}.{key}"));
                    if !d.is_empty() {
                        return d;
                    }
                }
                _ => return format!("{path}.{key} missing"),
            }
        }
    }
    if let (Some(x), Some(y)) = (a.as_array(), b.as_array()) {
        for (i, (a, b)) in x.iter().zip(y).enumerate() {
            let d = diff(a, b, &format!("{path}[{i}]"));
            if !d.is_empty() {
                return d;
            }
        }
        if x.len() != y.len() {
            return format!("{path} array length {} vs {}", x.len(), y.len());
        }
    }
    format!("{path}: {} vs {}", a, b)
}

#[test]
fn charter_enact_matches_godot_source() {
    check("charter");
}

#[test]
fn public_contribution_matches_godot_source() {
    check("contribution");
}

#[test]
fn incumbent_reform_response_matches_godot_source() {
    check("reform");
}

#[test]
fn incumbent_reform_refusal_matches_godot_source() {
    check("refuse");
}

#[test]
fn voluntary_civic_decline_returns_uncommitted_without_aborting_stage() {
    let f = fixture("contribution");
    let mut world = f["before"].clone();
    let source_proposal = f["proposal"].clone();
    for worker in util::array(&source_proposal["eligible_workers"]) {
        let id = util::s(worker);
        world["society"]["people"][id]["weights"]["contribute"] = json!(0);
    }
    let current = government::propose(
        &world["society"],
        &world["regional_graph"],
        util::s(&source_proposal["kind"]),
        util::s(&source_proposal["person_id"]),
        util::s(&source_proposal["target"]),
        util::i(&source_proposal["day"]),
    );
    assert!(
        current.is_object() && !current.as_object().unwrap().is_empty(),
        "decline setup did not produce a proposal"
    );

    let result = government::commit(&mut world, &current).unwrap();
    assert_eq!(
        result,
        json!({"committed":false,"reason":"decision_declined"})
    );
    assert_eq!(
        world["regional_graph"]["committed_actions"][util::s(&current["action_id"])],
        0
    );
    assert!(world["society"]["pending"]
        .get(util::s(&current["action_id"]))
        .is_none());
    assert_eq!(
        world["setting_history"]["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["domain"] == "decision"
                && event["data"]["action_id"] == current["action_id"])
            .count(),
        1
    );
}

#[test]
fn civic_ballot_uses_recorded_place_not_mobile_decision_group() {
    let f = fixture("charter");
    let mut world = f["after"].clone();
    let id = world["society"]["institutions"]["polities"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    let selection = &mut world["society"]["institutions"]["polities"][&id]["selection"];
    let voter = selection["votes"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    assert_eq!(
        selection["votes"][&voter]["decision"]["civic_context"]["place"],
        selection["site"]
    );
    selection["votes"][&voter]["decision"]["group_id"] = json!("group/mobile-civic-voter");
    assert!(
        government::validate(&world).is_empty(),
        "{}",
        government::validate(&world).join("; ")
    );
    world["society"]["institutions"]["polities"][&id]["selection"]["votes"][&voter]["decision"]
        ["civic_context"]["place"] = json!("settlement/wrong-place");
    let errors = government::validate(&world);
    assert!(
        !errors.is_empty(),
        "a ballot with the wrong civic place must still fail validation"
    );
}
