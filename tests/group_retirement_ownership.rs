use serde_json::{json, Value};
use teros_simulation::conflict::bandit_scouting::retirable_group_ids;
fn pressure(ordinary_closed: usize) -> (Value, Value) {
    let mut groups = Vec::new();
    let mut census = serde_json::Map::new();
    for n in 0..512 {
        let closed = n <= ordinary_closed;
        let row = json!({"id":format!("g{n:03}"),"kind":if n==0{"border_party"}else{"scout"},"status":if closed{"dissolved"}else{"traveling"},"population":if closed{0}else{1},"provisions":0,"last_step_day":n});
        census.insert(
            format!("g{n:03}"),
            json!({"status":row["status"],"population":row["population"]}),
        );
        groups.push(row);
    }
    (
        json!({"groups":groups}),
        json!({"snapshots":[{"regional_groups":census}]}),
    )
}
#[test]
fn generic_capacity_cleanup_preserves_border_owned_rows_and_ordinary_ordering() {
    // A terminal border row still belongs to its retained expedition record.
    // This isolates capacity selection, not a claimed complete simulated world.
    let (graph, history) = pressure(511);
    let original = (graph.clone(), history.clone());
    let selected = retirable_group_ids(&graph, &history);
    assert_eq!(selected.len(), 64);
    assert!(
        !selected.iter().any(|id| id == "g000"),
        "generic cleanup stole the border subsystem's row"
    );
    assert_eq!(selected.first().map(String::as_str), Some("g001"));
    assert_eq!(selected.last().map(String::as_str), Some("g064"));
    assert_eq!((graph, history), original);
}
#[test]
fn insufficient_unowned_retirement_candidates_keep_the_existing_headroom_rule() {
    let (graph, history) = pressure(63);
    assert!(
        retirable_group_ids(&graph, &history).is_empty(),
        "must not delete a retained border row to manufacture the64-group headroom"
    );
    let mut one_more = graph.clone();
    one_more["groups"][64]["status"] = json!("dissolved");
    one_more["groups"][64]["population"] = json!(0);
    // The last persisted census must independently confirm the extra candidate.
    assert!(retirable_group_ids(&one_more, &history).is_empty());
    let mut census = history.clone();
    census["snapshots"][0]["regional_groups"]["g064"] =
        json!({"status":"dissolved","population":0});
    assert_eq!(retirable_group_ids(&one_more, &census).len(), 64);
}

fn closed_fixture() -> Value {
    use std::io::Read;
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(
        include_bytes!("fixtures/border-retirement-closed-world.json.gz").as_slice(),
    )
    .read_to_end(&mut raw)
    .unwrap();
    serde_json::from_slice(&raw).unwrap()
}
#[test]
fn real_closed_expedition_survives_foreign_capacity_selection_with_its_proof_intact() {
    use teros_simulation::{
        scheduler,
        util::{array, s},
    };
    let fixture = closed_fixture();
    let mut world = fixture["world"].clone();
    let original = world.clone();
    assert!(scheduler::validate(&world).is_empty());
    let owner = s(&fixture["owner_id"]);
    let row = array(&world["regional_graph"]["groups"])
        .iter()
        .find(|g| s(&g["id"]) == owner)
        .unwrap()
        .clone();
    assert_eq!(row["population"], 0);
    assert_eq!(row["provisions"], 0);
    assert_eq!(
        world["society"]["neighborhoods"]["expeditions"][owner]["stage"],
        "returned"
    );
    // A real validated border row is projected into isolated capacity pressure.
    // The filler identities are selector inputs, not generated residents/worlds.
    let mut groups = vec![row.clone()];
    let mut census = serde_json::Map::new();
    census.insert(
        owner.to_owned(),
        json!({"status":"dissolved","population":0}),
    );
    for n in 0..511 {
        let id = format!("zz-selector-only/{n:03}");
        assert!(!array(&world["regional_graph"]["groups"])
            .iter()
            .any(|g| s(&g["id"]) == id));
        groups.push(json!({"id":id,"kind":"scout","status":"dissolved","population":0,"provisions":0,"last_step_day":row["last_step_day"]}));
        census.insert(id, json!({"status":"dissolved","population":0}));
    }
    let selected = retirable_group_ids(
        &json!({"groups":groups}),
        &json!({"snapshots":[{"regional_groups":census}]}),
    );
    assert_eq!(selected.len(), 64);
    world["regional_graph"]["groups"]
        .as_array_mut()
        .unwrap()
        .retain(|g| !selected.iter().any(|id| id == s(&g["id"])));
    let errors = scheduler::validate(&world);
    assert!(
        errors.is_empty(),
        "Foreign cleanup broke an actual retained expedition: {errors:?}"
    );
    assert_eq!(
        world, original,
        "Selection changed the real resident, resources or retained proof"
    );
}
#[test]
fn missing_or_corrupt_owned_rows_are_still_rejected() {
    use teros_simulation::{
        scheduler,
        util::{array, s},
    };
    let fixture = closed_fixture();
    let world = &fixture["world"];
    let closed = s(&fixture["owner_id"]);
    let active = world["society"]["neighborhoods"]["expeditions"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, e)| !["returned", "dead"].contains(&s(&e["stage"])))
        .unwrap()
        .0
        .clone();
    for id in [closed, active.as_str()] {
        let mut bad = world.clone();
        bad["regional_graph"]["groups"]
            .as_array_mut()
            .unwrap()
            .retain(|g| s(&g["id"]) != id);
        let errors = scheduler::validate(&bad);
        assert!(
            errors
                .iter()
                .any(|s| s == "Border party lost its live graph row"),
            "{id}: {errors:?}"
        );
    }
    let ix = array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| s(&g["id"]) == closed)
        .unwrap();
    let mut bad = world.clone();
    bad["regional_graph"]["groups"][ix]["provisions"] = json!(1);
    bad["regional_graph"]["groups"][ix]["provision_batches"][closed] = json!(1);
    assert!(!scheduler::validate(&bad).is_empty());
    let mut bad = world.clone();
    bad["society"]["neighborhoods"]["expeditions"]
        .as_object_mut()
        .unwrap()
        .remove(closed);
    assert!(!scheduler::validate(&bad).is_empty());
}
