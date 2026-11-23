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
fn scout_dispatch_reaches_both_resident_and_bandit_dispatchers() {
    let operations = teros_simulation::scheduler::stage_operations("scout_dispatch");
    assert!(operations.contains(&(
        teros_simulation::scheduler::Domain::Economy,
        "scout_dispatch"
    )));
    assert!(operations.contains(&(
        teros_simulation::scheduler::Domain::Conflict,
        "scout_dispatch"
    )));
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
    let no_meal_record = json!({"weights":{},"reproductive":{"food":{}}});
    assert_eq!(
        conflict::campaigns::choice(&no_meal_record, &json!({"kind":"campaign_leave"}), 40),
        0
    );
    assert_eq!(
        conflict::militia::choice(
            &no_meal_record,
            &json!({"kind":"militia_return","expected_record":{"status":"enlisted"}}),
            40
        ),
        0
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

#[test]
fn clash_outcome_matches_godot_seeded_roll_fixture() {
    let state = json!({"seed":42});
    let row = json!({"id":"clash/7","rules":{"casualty_bps":2500}});
    let attackers = json!({
        "person/a":{"unit":"militia-lease/1","evidence":{"vigor":[70,40],"combat":4}},
        "person/b":{"unit":"militia-lease/2","evidence":{"vigor":[45,82],"combat":11}}
    });
    let defenders = json!({
        "person/c":{"unit":"militia-lease/3","evidence":{"vigor":[66,61],"combat":7}},
        "person/d":{"unit":"militia-lease/4","evidence":{"vigor":[90,30],"combat":2}}
    });
    let actual = conflict::clashes::outcome(&state, &row, &attackers, &defenders);
    assert_eq!(actual["rolls"]["attacking"]["casualty"], 5603);
    assert_eq!(actual["rolls"]["attacking"]["strength"], 174);
    assert_eq!(actual["rolls"]["defending"]["casualty"], 4226);
    assert_eq!(actual["rolls"]["defending"]["strength"], 186);
    assert_eq!(actual["outcome"], "defender_advantage");
    assert_eq!(
        actual["spent"],
        json!([
            "militia-lease/1",
            "militia-lease/2",
            "militia-lease/3",
            "militia-lease/4"
        ])
    );
}

#[test]
fn scout_group_retirement_requires_latest_census_and_keeps_64_slots() {
    let groups = (0..512)
        .map(|n| {
            json!({"id":format!("g{n:03}"),"status":"dissolved","population":0,"provisions":0,"last_step_day":511-n})
        })
        .collect::<Vec<_>>();
    let graph = json!({"groups":groups});
    assert!(
        conflict::bandit_scouting::retirable_group_ids(&graph, &json!({"snapshots":[]})).is_empty()
    );
    let census = (0..512)
        .map(|n| {
            (
                format!("g{n:03}"),
                json!({"status":"dissolved","population":0}),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    let history = json!({"snapshots":[{"regional_groups":census}]});
    let retired = conflict::bandit_scouting::retirable_group_ids(&graph, &history);
    assert_eq!(retired.len(), 64);
    assert_eq!(retired.first().map(String::as_str), Some("g511"));
    assert_eq!(retired.last().map(String::as_str), Some("g448"));
}

#[test]
fn camp_scout_late_return_claims_an_available_ruined_home() {
    let scout_id = "scout/camp/bandit/camp/7";
    let mut world = json!({
        "regional_graph":{
            "world":"fixture/seed/42","simulation_day":11,
            "sites":[{"id":"ruin/camp","kind":"settlement","status":"ruined","condition":35,"population":0,"housing_capacity":8,"occupant_group":"","frontier_claim":"","food_reserve":0,"ledger_received":0,"chunk":[2,3]}],
            "groups":[
                {"id":"bandit/camp","kind":"bandit","status":"settled","location":"ruin/camp","population":2,"provisions":4,"provision_batches":{"camp/food":4}},
                {"id":scout_id,"kind":"scout","status":"traveling","location":"ruin/camp","destination":"ruin/camp","route":["ruin/camp","settlement/old","ruin/camp"],"route_index":2,"population":1,"provisions":6,"provision_batches":{"old/food":6}}
            ]
        },
        "society":{
            "people":{"scout":{"id":"scout","name":"Cai","location":scout_id,"alive":true}},
            "groups":{(scout_id):{"scouting":{"purpose":"camp_recon","home":"ruin/camp","home_group":"bandit/camp","target":"settlement/old","person_id":"scout","phase":"returning","dispatched_day":7,"camp_return_day":11,"home_wait_until":35,"packing":{},"report":{"site_id":"settlement/old","observed_day":8,"observer_id":"scout"}}}}
        },
        "setting_history":teros_simulation::history::empty("fixture/seed/42")
    });
    conflict::bandit_scouting::complete_returns(&mut world, 11).unwrap();
    assert_eq!(world["regional_graph"]["groups"][1]["kind"], "displaced");
    assert_eq!(world["regional_graph"]["groups"][1]["status"], "settled");
    assert_eq!(
        world["regional_graph"]["sites"][0]["occupant_group"],
        scout_id
    );
    assert_eq!(
        world["society"]["groups"][scout_id]["scouting"]["phase"],
        "failed"
    );
}

#[test]
fn camp_scout_return_waits_for_home_group_then_returns_food_and_report() {
    let world_id = "fixture/seed/42";
    let mut world = json!({
        "regional_graph":{
            "world":world_id,"simulation_day":10,
            "sites":[{"id":"ruin/camp","kind":"settlement","occupant_group":"bandit/camp","chunk":[2,3]}],
            "groups":[
                {"id":"bandit/camp","kind":"bandit","status":"settled","location":"ruin/camp","population":2,"provisions":4,"provision_batches":{"camp/food":4}},
                {"id":"scout/camp/bandit/camp/7","kind":"scout","status":"traveling","location":"ruin/camp","route":["ruin/camp","settlement/old","ruin/camp"],"route_index":2,"population":1,"provisions":6,"provision_batches":{"old/food":6}}
            ]
        },
        "society":{
            "people":{
                "resident/1":{"id":"resident/1","name":"Ada","location":"bandit/camp","alive":true,"knowledge":{}},
                "resident/2":{"id":"resident/2","name":"Bex","location":"bandit/camp","alive":true,"knowledge":{}},
                "scout":{"id":"scout","name":"Cai","location":"scout/camp/bandit/camp/7","alive":true,"knowledge":{}}
            },
            "groups":{
                "scout/camp/bandit/camp/7":{"scouting":{"purpose":"camp_recon","home":"ruin/camp","home_group":"bandit/camp","target":"settlement/old","person_id":"scout","phase":"returning","dispatched_day":7,"home_wait_until":35,"packing":{},"report":{"site_id":"settlement/old","site_name":"Old Settlement","observed_day":8,"observer_id":"scout","observer_name":"Cai","method":"raid_observation","status":"stable","occupied":true,"food_status":"surplus"}}}
            }
        },
        "setting_history":teros_simulation::history::empty(world_id)
    });
    let scout_id = "scout/camp/bandit/camp/7";
    assert!(
        conflict::bandit_scouting::begin_return(&mut world, scout_id, 11, "travel/action", 23)
            .unwrap()
    );
    assert_eq!(
        world["society"]["groups"][scout_id]["scouting"]["camp_return_day"],
        11
    );
    let pending = world["setting_history"]["events"].as_array().unwrap().iter().find(|e|e["kind"]=="camp_return_pending").unwrap();
    assert_eq!(pending["at"],11*teros_simulation::DAY);
    assert_eq!(pending["cause"],"history/23");
    assert!(teros_simulation::history::validate(&world["setting_history"],11*teros_simulation::DAY).is_empty());
    conflict::groups_finish(&mut world, 11).unwrap();
    assert_eq!(world["regional_graph"]["groups"][0]["population"], 3);
    assert_eq!(world["regional_graph"]["groups"][0]["provisions"], 10);
    assert_eq!(world["regional_graph"]["groups"][1]["status"], "dissolved");
    assert_eq!(
        world["society"]["people"]["scout"]["location"],
        "bandit/camp"
    );
    assert_eq!(
        world["society"]["people"]["resident/1"]["knowledge"]["settlement/old"]["learned_day"],
        11
    );
    let row=world["setting_history"]["events"].as_array().unwrap().iter().find(|e|e["kind"]=="camp_report_returned").unwrap();
    assert_eq!(row["at"],11*teros_simulation::DAY);assert_eq!(row["cause"],"history/23");
    assert_eq!(row["data"]["person_name"],"Cai");
    assert_eq!(world["regional_graph"]["groups"][0]["provision_batches"],json!({"camp/food":4,"old/food":6}));
    assert_eq!(world["regional_graph"]["groups"][1]["provision_batches"],json!({}));
    assert!(teros_simulation::history::validate(&world["setting_history"],11*teros_simulation::DAY).is_empty());
    let bytes=serde_json::to_vec(&world).unwrap();
    let mut owner=teros_simulation::native_document::NativeDocument::read(bytes.as_slice()).unwrap();
    assert!(owner.with_world(|w|teros_simulation::history::validate(&w["setting_history"],11*teros_simulation::DAY)).unwrap().is_empty());
    assert!(serde_json::to_value(&owner).unwrap()==world);

}
