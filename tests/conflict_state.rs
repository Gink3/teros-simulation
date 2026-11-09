use serde_json::json;
use teros_simulation::conflict;

#[test]
fn open_initializes_missing_ledgers_without_inventing_prior_events() {
    let mut world = json!({
        "regional_graph":{"simulation_day":0,"day_work":{"version":17},"sites":[],"groups":[]},
        "society":{
            "world":"fixture","people":{},"groups":{},
            "contested_authority":{"version":1,"started_day":0,"last_day":0,"sequence":0,"cases":{},"origin":"no earlier contests inferred"},
            "militia":{"version":1,"started_day":0,"last_day":0,"sequence":0,"calls":{},"records":{},"assignments":{},"ledger":{},"opening_axes":-1,"equipment_day":-1,"origin":"equipment enrollment starts at first actual call; no earlier armed service inferred"}
        }
    });
    conflict::initialize(&mut world, 0).unwrap();
    assert_eq!(world["society"]["campaigns"]["records"], json!({}));
    assert_eq!(world["society"]["clashes"]["records"], json!({}));
    assert_eq!(world["society"]["bandit_plans"]["records"], json!({}));
    assert_eq!(world["society"]["bandit_scouting"]["started_day"], 0);
    assert_eq!(world["society"]["militia"]["records"], json!({}));
    assert!(
        conflict::validate(&world).is_empty(),
        "{:?}",
        conflict::validate(&world)
    );
}

#[test]
fn missing_campaign_registry_is_not_inferred_without_militia() {
    let mut world = json!({"regional_graph":{"simulation_day":0,"day_work":{"version":17}},"society":{"people":{},"groups":{}}});
    conflict::initialize(&mut world, 0).unwrap();
    assert!(world["society"].get("campaigns").is_none());
    assert!(world["society"].get("militia").is_none());
}

#[test]
fn choice_fallbacks_preserve_source_policy_rules() {
    let person = json!({"weights":{"campaign_start":0,"militia_call":0,"clash_order":0},"reproductive":{"food":{"score":20}}});
    assert_eq!(
        conflict::campaigns::choice(&person, &json!({"kind":"campaign_start"}), 40),
        0
    );
    assert_eq!(
        conflict::campaigns::choice(&person, &json!({"kind":"campaign_close"}), 40),
        50
    );
    let person = json!({"weights":{},"reproductive":{"food":{"score":20}}});
    assert_eq!(
        conflict::campaigns::choice(&person, &json!({"kind":"campaign_start"}), 40),
        10
    );
    assert_eq!(
        conflict::militia::choice(&person, &json!({"kind":"militia_call"}), 30),
        10
    );
    assert_eq!(
        conflict::clashes::choice(&person, &json!({"kind":"clash_order"}), 30),
        3
    );
}

#[test]
fn bandit_intent_uses_dated_surplus_reports_routes_and_finite_preparation() {
    let world = "fixture/seed/42";
    let state = json!({
        "world":world,
        "people":{
            "p1":{"id":"p1","alive":true,"location":"bandit/camp","born_day":-7300,"knowledge":{"settlement/a":{"site_id":"settlement/a","observed_day":30,"food_status":"surplus","occupied":true}}},
            "p2":{"id":"p2","alive":true,"location":"bandit/camp","born_day":-7300,"knowledge":{}}
        },
        "groups":{"bandit/camp":{"bandit_plan_policy":1}},
        "bandit_plans":{"version":1,"started_day":0,"sequence":0,"revision":0,"records":{}},
        "bandit_scouting":{"version":1,"started_day":0,"origin":"fixture"}
    });
    let graph = json!({
        "world":world,"simulation_day":33,"day_work":{"version":17},
        "sites":[
            {"id":"ruin/camp","kind":"settlement","status":"ruined","condition":40,"frontier_claim":"","occupant_group":"bandit/camp","food_reserve":24,"forage_stock":0},
            {"id":"settlement/a","kind":"settlement","status":"stable","population":10,"food_reserve":1000,"occupant_group":"","condition":60,"housing_capacity":20}
        ],
        "roads":[{"id":"road/1","from":"ruin/camp","to":"settlement/a","condition":90}],
        "groups":[{"id":"bandit/camp","kind":"bandit","status":"settled","location":"ruin/camp","raid_target":"","population":2,"provisions":4}]
    });
    let proposal =
        conflict::bandit_plans::propose(&state, &graph, "bandit/camp", "bandit_plan", 34);
    assert_eq!(proposal["target"], "settlement/a");
    assert_eq!(
        proposal["plan"]["outward"],
        json!(["ruin/camp", "settlement/a"])
    );
    assert_eq!(proposal["plan"]["required"], 18);
    assert_eq!(proposal["plan"]["preparation_days"], 4);
    assert_eq!(proposal["plan"]["need"]["camp_food"], 24);
}

#[test]
fn camp_recon_prefers_oldest_stale_known_settlement_on_an_open_direct_road() {
    let world = "fixture/seed/42";
    let state = json!({
        "world":world,"seed":42,
        "people":{
            "p1":{"id":"p1","alive":true,"location":"bandit/camp","born_day":-7300,"knowledge":{"settlement/a":{"site_id":"settlement/a","observed_day":1,"food_status":"surplus","occupied":true}}},
            "p2":{"id":"p2","alive":true,"location":"bandit/camp","born_day":-7300,"knowledge":{}}
        },
        "groups":{"bandit/camp":{"bandit_plan_policy":1}},
        "bandit_plans":{"version":1,"started_day":0,"sequence":0,"revision":0,"records":{}},
        "bandit_scouting":{"version":1,"started_day":0,"origin":"fixture"}
    });
    let graph = json!({
        "world":world,"simulation_day":33,"day_work":{"version":17},
        "sites":[
            {"id":"ruin/camp","kind":"settlement","status":"ruined","condition":40,"frontier_claim":"","occupant_group":"bandit/camp","food_reserve":24,"forage_stock":0},
            {"id":"settlement/a","kind":"settlement","status":"stable","population":10,"food_reserve":1000,"occupant_group":"","condition":60,"housing_capacity":20}
        ],
        "roads":[{"id":"road/1","from":"ruin/camp","to":"settlement/a","condition":90}],
        "groups":[{"id":"bandit/camp","kind":"bandit","status":"settled","location":"ruin/camp","raid_target":"","population":2,"provisions":4}]
    });
    let group = &graph["groups"][0];
    let candidate = teros_simulation::conflict::bandit_scouting::target(&state, &graph, group, 34);
    assert_eq!(candidate["target"], "settlement/a");
    assert_eq!(candidate["holder"], "p1");
    assert_eq!(
        teros_simulation::conflict::bandit_scouting::required(group),
        20
    );
}
