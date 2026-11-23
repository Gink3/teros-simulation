use flate2::read::GzDecoder;
use serde_json::{json, Value};
use std::io::Read;
use teros_simulation::{conflict::{campaigns, militia}, util};

// Transaction harness reconstructed from the source export's retained opening
// observations. This is deliberately not presented as a historical checkpoint:
// the existing complete day90->120 fixture remains the independent source gate.
fn opening_transaction() -> (Value, Value) {
    let mut raw = String::new();
    GzDecoder::new(include_bytes!("fixtures/campaign-day90-120-reference.json.gz").as_slice())
        .read_to_string(&mut raw).unwrap();
    let mut world: Value = serde_json::from_str::<Value>(&raw).unwrap()["before"].clone();
    util::canonicalize_in_place(&mut world);
    let campaign = world["society"]["campaigns"]["records"]["campaign/1"].clone();
    let call = campaign["source_call"].clone();
    let lease = campaign["source"]["lease"].clone();
    let day = util::i(&campaign["issued_day"]);
    let leader = util::s(&campaign["leader"]).to_owned();
    let follower = util::s(&lease["person_id"]).to_owned();
    let state = &mut world["society"];
    state["campaigns"]["sequence"] = json!(0);
    state["campaigns"]["records"] = json!({});
    state["militia"]["calls"] = json!({util::s(&call["id"]):call});
    state["militia"]["records"] = json!({util::s(&lease["id"]):lease});
    state["contested_authority"]["cases"][util::s(&campaign["contest"])]["status"] = json!("resisting");
    state["contested_authority"]["cases"][util::s(&campaign["contest"])]["closed_day"] = json!(-1);
    state["people"][&follower]["reproductive"]["food"] = campaign["source"]["meal"].clone();
    state["people"][&leader]["weights"]["campaign_start"] = json!(100);
    state["people"][&leader]["weights"]["wait"] = json!(0);
    state["labor"] = json!({"day":day-1,"people":{}});
    state["decisions"] = json!({});
    state["decision_order"] = json!([]);
    state["pending"] = json!({});
    world["regional_graph"]["simulation_day"] = json!(day-1);
    world["regional_graph"]["day_work"] = json!({"version":17,"day":day,"stage":2});
    let proposal = campaigns::propose(&world["society"], &world["regional_graph"],
        "campaign_start", &leader, util::s(&call["id"]), day);
    assert_eq!(proposal["source_call"], call, "source call must be feasible");
    assert_eq!(proposal["source"]["lease"], lease);
    (world, proposal)
}

fn approval_valid(world: &Value, call: &Value) -> bool {
    let leader = util::s(&call["leader"]);
    militia::proof(&world["society"], &call["approval"], "militia_call", leader,
        util::s(&call["contest"]), call, "", util::i(&call["issued_day"]),
        util::i(&call["expires"]), &[leader.to_owned()])
}

#[test]
fn starting_campaign_preserves_source_authority_leases_and_individual_consent() {
    let (mut world, proposal) = opening_transaction();
    let original = world["society"]["militia"].clone();
    let call_id = util::s(&proposal["target"]);
    assert!(approval_valid(&world, &original["calls"][call_id]));
    let result = campaigns::commit(&mut world, &proposal).unwrap();
    assert_eq!(result["committed"], true);
    assert_eq!(world["society"]["militia"], original,
        "campaign founding must not relabel a call, extend service, or transfer equipment");
    let c = &world["society"]["campaigns"]["records"][util::s(&proposal["campaign"])];
    assert_eq!(c["source_call"], original["calls"][call_id]);
    assert!(approval_valid(&world, &original["calls"][call_id]));
    assert!(campaigns::proof(&world["society"], c, &c["opening"],
        "campaign_start", util::s(&proposal["person_id"])));
    assert_eq!(c["members"].as_object().unwrap().len(), 1);
    assert!(!campaigns::pledged(c, util::s(&proposal["source"]["lease"]["person_id"]),
        util::i(&proposal["day"])));
    assert!(!campaigns::command_ready(&world["society"], &world["regional_graph"], c,
        util::i(&proposal["day"])));
    let restored: Value = serde_json::from_str(&world.to_string()).unwrap();
    assert_eq!(restored["society"]["militia"], original);
    assert!(approval_valid(&restored, &restored["society"]["militia"]["calls"][call_id]));
}

#[test]
fn existing_authority_validator_rejects_relabelled_or_corrupted_source_proofs() {
    let (world, proposal) = opening_transaction();
    let call = &world["society"]["militia"]["calls"][util::s(&proposal["target"])];
    assert!(approval_valid(&world, call));
    for (name, pointer, value) in [
        ("retroactive campaign", "/campaign", json!("campaign/1")),
        ("different target", "/approval/decision/militia_context/target", json!("authority-contest/other")),
        ("foreign world", "/approval/decision/id", json!("foreign/militia/c/leader/72")),
        ("different actor", "/approval/decision/actor_id", json!("someone-else")),
        ("reused decision", "/approval/decision_id", json!("old-decision")),
        ("stale day", "/approval/day", json!(0)),
        ("missing labor", "/approval/decision/labor/person_days", json!(0)),
    ] {
        let mut corrupt = call.clone();
        if pointer == "/campaign" { corrupt["campaign"] = value; }
        else { *corrupt.pointer_mut(pointer).unwrap() = value; }
        assert!(!approval_valid(&world, &corrupt), "accepted {name}");
    }
}
