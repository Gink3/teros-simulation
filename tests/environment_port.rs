use serde_json::{json, Value};
use teros_simulation::{
    environment as env, history,
    util::{canonicalize_in_place, i, s, same},
};
#[test]
fn environmental_proposals_match_actual_source_fixtures() {
    let mut fixture: Value =
        serde_json::from_str(include_str!("fixtures/environment-reference.json")).unwrap();
    canonicalize_in_place(&mut fixture);
    for row in fixture["environment"].as_array().unwrap() {
        let day = i(&row["day"]);
        let got = match s(&row["function"]) {
            "resource_regrowth" => {
                env::propose_resource_regrowth(&row["resource"], day - 1, day, "fixture-world")
            }
            "ruin_weathering" => {
                env::propose_ruin_weathering(&row["site"], day - 1, day, "fixture-world")
            }
            "road_construction" => env::propose_road_construction(
                &row["graph"],
                &fixture["worlds"][i(&row["world_index"]) as usize]["plan"],
                &row["road"],
                s(&row["timber"]),
                s(&row["owner"]),
                &row["labor"],
                day - 1,
                day,
                "fixture-world",
            ),
            "road_activity" => env::propose_road_activity(
                &row["graph"],
                &row["road"],
                day - 1,
                day,
                "fixture-world",
            ),
            "road_accumulation" => env::propose_road_activity_accumulation(
                &row["graph"],
                &json!({}),
                &history::empty("fixture-world"),
                day - 1,
                day,
                "fixture-world",
            ),
            "road_maintenance" => env::propose_road_maintenance(
                &row["road"],
                &row["timber"],
                &row["labor"],
                s(&row["owner"]),
                1,
                day - 1,
                day,
                "fixture-world",
                "history/1",
                &row["receipt_data"],
            ),
            _ => panic!("Unknown source fixture"),
        };
        assert!(
            same(&got, &row["proposal"]),
            "{} day{} mismatched source proposal",
            s(&row["function"]),
            day
        );
    }
}
#[test]
fn finite_regrowth_updates_the_observed_calendar_and_rejects_repetition() {
    let resource = json!({"id":"timber","kind":"resource","resource":"timber","remaining":4,"capacity":24,"renewable":true,"renewal_rate":3,"renewal_last_day":0,"chunk":[0,0]});
    let mut world = json!({"regional_graph":{"world":"fixture","simulation_day":89,"sites":[resource],"roads":[],"groups":[],"action_day":89,"committed_actions":{}},"society":{}});
    let p = env::propose_resource_regrowth(&world["regional_graph"]["sites"][0], 89, 90, "fixture");
    let result = env::commit_resource_regrowth(&mut world, &p).unwrap();
    assert_eq!(result["committed"], true);
    assert_eq!(world["regional_graph"]["sites"][0]["remaining"], 13);
    assert_eq!(world["regional_graph"]["sites"][0]["renewal_last_day"], 90);
    assert_eq!(
        env::commit_resource_regrowth(&mut world, &p).unwrap()["committed"],
        false
    );
    assert_eq!(world["regional_graph"]["sites"][0]["remaining"], 13);
}
#[test]
fn ruined_structures_decay_once_and_keep_the_causal_receipt() {
    let site = json!({"id":"ruin","kind":"settlement","status":"ruined","condition":55,"last_ruin_decay_day":0,"ruin_since_day":0,"ruin_event_id":0,"chunk":[0,0]});
    let mut world = json!({"regional_graph":{"world":"fixture","simulation_day":89,"sites":[site],"roads":[],"groups":[],"action_day":89,"committed_actions":{}},"society":{}});
    let p = env::propose_ruin_weathering(&world["regional_graph"]["sites"][0], 89, 90, "fixture");
    assert_eq!(
        env::commit_ruin_weathering(&mut world, &p).unwrap()["committed"],
        true
    );
    assert_eq!(world["regional_graph"]["sites"][0]["condition"], 54);
    assert_eq!(
        env::commit_ruin_weathering(&mut world, &p).unwrap()["committed"],
        false
    );
    assert_eq!(world["setting_history"]["events"][0]["kind"], "weathering");
}
