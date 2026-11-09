use serde_json::Value;

#[test]
fn matches_godot_from_evidence_parity_fixtures() {
    let fixtures: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/economy-food-support.json")).unwrap();
    assert_eq!(fixtures.len(), 16);
    for fixture in fixtures {
        assert_eq!(
            teros_simulation::economy::food_support::from_evidence(&fixture["evidence"]),
            fixture["capacity"].as_i64().unwrap(),
            "fixture {:?}",
            fixture["evidence"]
        );
    }
}

#[test]
fn matches_godot_settlement_food_day_proposals() {
    let fixtures: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/economy-food-days.json")).unwrap();
    assert_eq!(fixtures.len(), 18);
    for fixture in fixtures {
        let actual = teros_simulation::economy::food_support::propose_settlement_food_day(
            &fixture["site"],
            fixture["graph_day"].as_i64().unwrap(),
            fixture["day"].as_i64().unwrap(),
            fixture["world"].as_str().unwrap(),
            &fixture["harvest"],
        );
        assert_eq!(
            teros_simulation::util::canonical(&actual),
            teros_simulation::util::canonical(&fixture["proposal"]),
            "fixture day {} site {}",
            fixture["day"],
            fixture["site"]["id"]
        );
    }
}
