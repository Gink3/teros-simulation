use flate2::read::GzDecoder;
use serde_json::{json, Value};
use teros_simulation::{
    economy::{commerce, knowledge, travel},
    residents::migration,
};

const HH: &str = "founders/0";
const LEADER: &str = "person/founder/0/0";
const HOME: &str = "settlement/1/0";
const TO: &str = "settlement/3/0";

fn world() -> Value {
    let fixture: Value = serde_json::from_reader(GzDecoder::new(
        include_bytes!("fixtures/residents-migration-reference.json.gz").as_slice(),
    ))
    .unwrap();
    let mut w = fixture["before"].clone();
    w["regional_plan"]["climate"]["landscape"] = json!("living_v1");
    w["regional_plan"]["climate"]["width_km"] = json!(80);
    w["regional_plan"]["chunk_grid"] = json!([4, 4]);
    w["regional_graph"]["chunk_grid"] = json!([4, 4]);
    w["society"]["admissions"] = json!({"records":{},"pending":{}});
    w["society"]["commerce"] = json!({"travel_policy":travel::policy(&w["regional_plan"],0,false)});
    let home = &mut w["regional_graph"]["sites"][1];
    home["food_ecology"] = json!({"living":true});
    home["food_reserve"] = json!(44);
    home["forage_stock"] = json!(150);
    home["housing_capacity"] = json!(5);
    home["stress_days"] = json!(0);
    home["condition"] = json!(85);
    let target = json!({"kind":"settlement","id":TO,"chunk":[3,0],"name":"East","housing_capacity":10,
      "population":4,"food_reserve":160,"status":"stable","condition":90,"food_ecology":{"living":true}});
    w["regional_graph"]["sites"]
        .as_array_mut()
        .unwrap()
        .push(target.clone());
    w["regional_graph"]["roads"] =
        json!([{"id":"east","from":HOME,"to":TO,"path":[[1,0],[2,0],[3,0]],"condition":100}]);
    w["society"]["people"]["host"] =
        json!({"id":"host","name":"Ira","location":TO,"alive":true,"born_day":-15000});
    w["society"]["people"][LEADER]["parent_ids"] = json!(["host", "relative"]);
    let mut report = knowledge::facts(&target, &w["society"]["people"][LEADER], 365, "local_scout");
    report["work_notice"] = json!({"beds":6,"activity":"road construction","skill":"building","work_available":true,"host_id":"host","host_name":"Ira","household":"host-family"});
    knowledge::learn(&mut w["society"]["people"][LEADER], &report, 365, "");
    for pid in [LEADER, "person/founder/0/1"] {
        w["society"]["people"][pid]["weights"]["migration"] = json!(100);
        w["society"]["people"][pid]["weights"]["wait"] = json!(0);
    }
    w
}

#[test]
fn voluntary_move_needs_real_evidence_and_resources() {
    for mode in [
        "stale",
        "no_food",
        "no_road",
        "refused",
        "no_beds",
        "no_knowledge",
    ] {
        let mut w = world();
        match mode {
            "stale" => w["society"]["people"][LEADER]["knowledge"][TO]["observed_day"] = json!(335),
            "no_food" => w["regional_graph"]["sites"][1]["food_reserve"] = json!(17),
            "no_road" => w["regional_graph"]["roads"][0]["condition"] = json!(0),
            "refused" => {
                w["society"]["people"]["person/founder/0/1"]["weights"]["migration"] = json!(0)
            }
            "no_beds" => {
                w["society"]["people"][LEADER]["knowledge"][TO]["work_notice"]["beds"] = json!(2)
            }
            _ => w["society"]["people"][LEADER]["knowledge"] = json!({}),
        }
        migration::prepare(&mut w, 366).unwrap();
        assert_eq!(
            w["society"]["frontier"]["pending_departures"],
            json!({}),
            "{mode}"
        );
    }
}

#[test]
fn known_work_and_kin_support_a_funded_move_but_do_not_grant_admission() {
    let mut w = world();
    migration::prepare(&mut w, 366).unwrap();
    let pending = &w["society"]["frontier"]["pending_departures"][HH];
    let lead = &pending["decision"]["consolidation"];
    assert_eq!(lead["relationship"], "kin");
    assert_eq!(lead["prospective_worker"], LEADER);
    assert_eq!(lead["route"]["days"], 2);
    let mut w: Value = serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
    assert!(migration::pending_errors(&w["society"], &w["regional_graph"]).is_empty());
    let mut stale = w.clone();
    stale["regional_graph"]["roads"][0]["condition"] = json!(0);
    assert!(!migration::pending_errors(&stale["society"], &stale["regional_graph"]).is_empty());
    migration::execute(&mut stale, 366).unwrap();
    assert_eq!(stale["regional_graph"]["sites"][1]["food_reserve"], 44);
    migration::execute(&mut w, 366).unwrap();
    let party = &w["society"]["frontier"]["parties"][HH];
    assert_eq!(party["travel"], json!({"target":[3,0],"remaining_days":2}));
    assert_eq!(party["food"], 32);
    assert_eq!(w["regional_graph"]["sites"][1]["food_reserve"], 12);
    assert_eq!(w["regional_graph"]["sites"][2]["population"], 4);
    assert_eq!(w["society"]["people"][LEADER]["location"], HH);
    assert_eq!(w["society"]["admissions"]["records"], json!({}));
}

#[test]
fn productive_surplus_does_not_spend_the_local_buffer() {
    let mut w = world();
    w["society"]["people"][LEADER]["merchant_purse"] = json!({"coins":100});
    w["society"]["people"][LEADER]["knowledge"][TO]["market"] =
        json!({"id":"order/1","buyer":"host-family","remaining":16,"bid":3,"expires":390});
    w["society"]["commerce"]["wallets"][HH] = json!({"location":HOME,"coins":100});
    w["regional_graph"]["sites"][1]["food_reserve"] = json!(88);
    let quote = |world: &Value| {
        commerce::propose_departure(
            &world["society"],
            &world["regional_graph"],
            LEADER,
            TO,
            366,
            &world["setting_history"],
        )
    };
    assert_eq!(quote(&w), json!({}));
    w["society"]["food_support"]["sites"][HOME]["farm"] = json!([[365, 200]]);
    let offer = quote(&w);
    assert_eq!(offer["export_terms"]["specialty"], "recent harvest");
    assert_eq!(offer["quantity"], 16);
    assert!(commerce::expected_profit(&offer) > 0);
    w["regional_graph"]["sites"][1]["food_reserve"] = json!(62);
    assert_eq!(quote(&w), json!({}));
}

#[test]
fn a_known_host_still_has_to_approve_the_arriving_family() {
    use teros_simulation::households::admissions;
    let mut w = world();
    migration::prepare(&mut w, 366).unwrap();
    migration::execute(&mut w, 366).unwrap();
    // At the local application boundary the guest has traveled and surveyed.
    let mut graph = w["regional_graph"].take();
    graph["simulation_day"] = json!(368);
    graph["day_work"]["day"] = json!(369);
    let state = &mut w["society"];
    let family = &mut state["frontier"]["parties"][HH];
    family["chunk"] = family["travel"]["target"].take();
    family["travel"] = json!({});
    family["known"]["3,0"] = json!({"ruin":{"id":TO},"observed_day":369});
    state["frontier"]["parties"]["host-family"] =
        json!({"status":"established","settlement_id":TO,"household_members":["host"]});
    let roster = admissions::guest_roster(state, &state["frontier"]["parties"][HH]);
    let adults = admissions::adults(state, &roster, 369, 16);
    for pid in &adults {
        state["people"][pid]["weights"]["settlement_join"] = json!(100);
        state["people"][pid]["weights"]["wait"] = json!(0);
    }
    state["decisions"]["apply"] = json!({"id":"apply","chosen":"seek_admission"});
    let action = admissions::request(state, &graph, HH, &adults, 369, "apply");
    assert_eq!(action["outcome"], "admission_requested");
    assert_eq!(action["request"]["hosts"]["host-family"], "host");
    assert!(!admissions::can_enter(
        state,
        &graph,
        &state["frontier"]["parties"][HH],
        369
    ));
    assert_eq!(
        admissions::enter(state, &mut graph, HH, &adults, 369, "entry")["outcome"],
        "admission_not_ready"
    );
    assert_eq!(state["people"][LEADER]["location"], HH);
}
