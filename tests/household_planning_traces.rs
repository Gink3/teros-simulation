use serde_json::{json,Value};
use teros_simulation::{history,chronicle,residents::{food_context,household_planning::{self as planning,trace}}};

// Declared domain fixture: these records test quotes/history, not a natural
// simulation or permission to perform farming. Natural controls are separate.
fn fixture()->(Value,Value) {
    let mut state=json!({"world":"w","seed":42,"people":{},"groups":{"a":{"name":"House A"}},"decisions":{},
        "food_support":{"version":2},"labor":{"day":101,"claims":{"a/1":"other-work","a/2":"other-work"}},
        "frontier":{"household_planning":{"version":1,"enabled_day":0},"parties":{"a":{
            "id":"a","name":"House A","status":"camped","chunk":[0,0],"travel":{},"household_members":["a/0","a/1","a/2"],
            "last_day":100,"food":0,"hunger":1,"fatigue":4}},
            "patches":{"0,0":{"food":40,"capacity":40,"rate":8,"last_day":101}}}});
    for n in 0..3 {
        let id=format!("a/{n}");state["people"][&id]=json!({"id":id,"name":format!("Named A{n}"),
            "alive":true,"household_id":"a","location":"a","born_day":-10000,
            "skills":{"foraging":if n==0 {0}else{1},"farming":1},"reproductive":{"pregnancy":{}}});
    }
    let graph=json!({"world":"w","simulation_day":100,"sites":[]});
    let facts=food_context::observe(&state,&graph,"a",101).unwrap();let forecast=facts.forecast().unwrap();
    let needs=json!({"version":1,"day":101,"people":3,"carried_food":0,"meal_due":3,"planning_food":0,
        "accessible_wild_food":40,"source":"habitat/0,0","access":"common","fatigue":4,"underfed_days":1,"work_before_meal":false});
    let d=json!({"id":"w/frontier/a/day/101","day":101,"action":"frontier_farm_prepare","chosen":"frontier_farm_prepare",
        "accepted":true,"actor_id":"a/0","actor_name":"Named A0","group_id":"a","group_name":"House A","member_ids":["a/0"],
        "options":{"frontier_farm_prepare":240,"rest":0},"frontier_needs":needs,
        "food_planning":{"model":planning::MODEL,"format_version":1,"selection":{"seed":42,"counter":0},
            "reviewed":{"frontier_farm_prepare":{"retained_weight":240}},"facts":facts,"forecast":forecast}});
    state["decisions"][d["id"].as_str().unwrap()]=d.clone();
    (json!({"regional_graph":graph,"society":state,"setting_history":history::empty("w")}),d)
}

#[test]
fn selected_budget_replays_arithmetic_and_draw_without_mutating_the_world() {
    let (world,decision)=fixture();let before=world.clone();
    assert!(trace::decision_error(&decision).is_none());assert_eq!(world,before);
    let mut legacy=decision.clone();legacy["food_planning"].as_object_mut().unwrap().remove("format_version");
    legacy["food_planning"].as_object_mut().unwrap().remove("selection");
    assert!(trace::decision_error(&legacy).is_none(),"older quotes remain readable without invented counters");
}

#[test]
fn corrupted_inputs_meals_competition_crews_and_weights_cannot_be_valid_quotes() {
    let (_,valid)=fixture();
    for variant in 0..13 {
        let mut d=valid.clone();
        match variant {
            0=>d["food_planning"]["forecast"]["meals"][0]["consumed"]=json!(1),
            1=>d["food_planning"]["facts"]["input"]["carried_food"]=json!(999),
            2=>d["food_planning"]["facts"]["input"]["other_withdrawals"]=json!([1,1,1]),
            3=>d["food_planning"]["facts"]["input"]["own_foraging_capacity"]=json!(100),
            4=>d["food_planning"]["facts"]["current_members"]=json!(["a/0","a/1","a/1"]),
            5=>d["member_ids"]=json!(["a/1"]),
            6=>d["food_planning"]["facts"]["household"]=json!("other"),
            7=>d["food_planning"]["reviewed"]["frontier_farm_prepare"]["retained_weight"]=json!(241),
            8=>d["food_planning"]["format_version"]=json!(99),
            9=>{d["food_planning"].as_object_mut().unwrap().remove("selection");},
            10=>d["food_planning"]["selection"]["counter"]=json!(-1),
            11=>d["options"]=json!({"frontier_farm_prepare":0,"rest":240}),
            _=>d["food_planning"]["facts"]["input"]["future_harvest_food"]=json!(1000),
        }
        assert!(trace::decision_error(&d).is_some(),"corruption variant {variant}");
    }
}

#[test]
fn compact_refusals_keep_named_reasons_without_inventing_facts() {
    let (_,mut d)=fixture();d["chosen"]=json!("rest");d["action"]=json!("rest");d["options"]=json!({"rest":1});
    d["food_planning"]["reviewed"]=json!({"frontier_farm_prepare":{"refusal":"local_food_recovery_insufficient"}});
    d["food_planning"].as_object_mut().unwrap().remove("facts");d["food_planning"].as_object_mut().unwrap().remove("forecast");
    assert!(trace::decision_error(&d).is_none());
    d["food_planning"]["reviewed"]["frontier_farm_prepare"]["refusal"]=json!("unknown_magic_food");
    assert!(trace::decision_error(&d).is_some());
}

#[test]
fn planning_records_survive_rings_compressed_archive_and_complete_native_reload() {
    let (mut world,decision)=fixture();let id=decision["id"].as_str().unwrap();
    let choice=history::record(&mut world,"decision","frontier_farm_prepare","a",
        json!({"action_id":id,"decision":decision}),101,"frontier_needs",json!([0,0]));
    let effect=history::record(&mut world,"frontier","frontier_farm_prepare","a",
        json!({"action_id":id,"effects":{"outcome":"frontier_farm_prepare","labor":1}}),101,&format!("decision/{id}"),json!([0,0]));
    world["society"]["decisions"]=json!({});
    for n in 0..64 {history::record(&mut world,"population","fixture_marker","a",json!({"n":n}),102,"archive packing fixture",json!([0,0]));}
    for n in 0..2050 {history::record(&mut world,"diagnostic","minor","a",json!({"n":n}),102,"retention fixture",json!([0,0]));}
    assert!(!world["setting_history"]["events"].as_array().unwrap().iter().any(|r|r["id"]==choice||r["id"]==effect));
    let bytes=serde_json::to_vec(&world).unwrap();let reload:Value=serde_json::from_slice(&bytes).unwrap();
    let rows=chronicle::rows(&reload["setting_history"]).unwrap();
    for expected in [choice,effect] {
        let row=rows.iter().find(|r|r["id"]==expected).expect("named planning record must survive eviction");
        assert!(trace::event_valid(row));assert_eq!(row["data"]["attribution"]["actor_name"],"Named A0");
        if expected==effect {assert_eq!(row["data"]["archive_evidence"]["decisions"][id]["food_planning"],decision["food_planning"]);}
    }
    assert!(!reload["setting_history"]["chronicle"]["blocks"].as_array().unwrap().is_empty());
    assert!(chronicle::validate(&reload["setting_history"],102*teros_simulation::DAY).is_empty());
    let mut corrupted=reload.clone();
    let mut packed=teros_simulation::codec::decode(&corrupted["setting_history"]["chronicle"]["blocks"][0],64).unwrap();
    packed.iter_mut().find(|row|row["id"]==choice).unwrap()["data"]["decision"]["food_planning"]["forecast"]["projected_gather"]=json!(999);
    corrupted["setting_history"]["chronicle"]["blocks"][0]=teros_simulation::codec::pack(&packed).unwrap();
    assert!(!chronicle::validate(&corrupted["setting_history"],102*teros_simulation::DAY).is_empty());
    // Whole-owner continuation retains older opaque census fixtures as well as
    // the archived quotes; never serialize a borrowed native execution Value.
    let mut ordinary=reload;ordinary["setting_history"]["snapshots"]=json!([{"day":0,"opaque":"earlier"},{"day":102,"opaque":"latest"}]);
    let bytes=serde_json::to_vec(&ordinary).unwrap();teros_simulation::util::canonicalize_in_place(&mut ordinary);
    let mut native=teros_simulation::native_document::NativeDocument::read(bytes.as_slice()).unwrap();
    history::record(&mut ordinary,"diagnostic","minor","a",json!({}),103,"owner fixture",json!([0,0]));
    native.with_world(|w|history::record(w,"diagnostic","minor","a",json!({}),103,"owner fixture",json!([0,0]))).unwrap();
    let actual=serde_json::to_value(native).unwrap();assert!(actual==ordinary);
    assert_eq!(actual["setting_history"]["snapshots"][0]["opaque"],"earlier");
}

#[test]
fn invalid_archived_quotes_fail_event_validation_and_ordinary_events_stay_compatible() {
    let (mut world,mut d)=fixture();d["food_planning"]["forecast"]["projected_gather"]=json!(999);
    let id=history::record(&mut world,"decision","frontier_farm_prepare","a",json!({"action_id":d["id"],"decision":d}),101,"fixture",json!([0,0]));
    let row=world["setting_history"]["events"].as_array().unwrap().iter().find(|r|r["id"]==id).unwrap();
    assert!(!history::valid_event(row,101*teros_simulation::DAY,id));
    let mut ordinary=row.clone();ordinary["data"]=json!({"unrelated":"legacy opaque data"});assert!(history::valid_event(&ordinary,101*teros_simulation::DAY,id));
}

#[test]
fn older_unindexed_ring_plans_remain_importable_without_invented_archive_rows() {
    let (mut world,mut d)=fixture();
    d["food_planning"].as_object_mut().unwrap().remove("format_version");d["food_planning"].as_object_mut().unwrap().remove("selection");
    let action=d["id"].as_str().unwrap().to_owned();world["society"]["decisions"][&action]=d.clone();
    let id=history::record(&mut world,"decision","frontier_farm_prepare","a",json!({"action_id":action,"decision":d}),101,"older fixture",json!([0,0]));
    world["setting_history"]["events"][0]["data"].as_object_mut().unwrap().remove("household_planning");
    world["setting_history"]["chronicle"]=chronicle::empty(1,0);world["setting_history"]["chronicle"]["through_sequence"]=json!(id);
    let before=world.clone();assert!(chronicle::validate(&world["setting_history"],101*teros_simulation::DAY).is_empty());assert_eq!(world,before);
}

#[test]
fn actual_natural_sowing_recovery_and_harvest_evidence_remain_readable() {
    // A small evidence excerpt from a full, unsampled 365-day run. This verifies
    // the observed legacy trace contract; it does not re-simulate that world.
    let evidence:Value=serde_json::from_str(include_str!("fixtures/household_food_harvest.json")).unwrap();
    let sow=&evidence["sowing_decision"];let rest=&evidence["recovery"]["rest_decision"];let forage=&evidence["recovery"]["forage_decision"];
    assert!(trace::decision_error(sow).is_none());assert!(trace::decision_error(forage).is_none());
    assert_eq!(sow["actor_name"],"Vera Mossley");assert_eq!(sow["day"],96);
    assert_eq!(sow["food_planning"]["forecast"]["mandatory_rests"],1);
    assert_eq!(rest["chosen"],"rest");assert_eq!(rest["day"],97);
    assert_eq!(rest["frontier_needs"]["underfed_days"],1);
    assert_eq!(forage["chosen"],"forage");assert_eq!(forage["day"],98);
    assert_eq!(forage["frontier_needs"]["underfed_days"],2);
    let gathered=evidence["recovery"]["forage_effects"].as_array().unwrap().iter()
        .map(|r|teros_simulation::util::i(&r["data"]["effects"]["food"])).sum::<i64>();
    assert_eq!(gathered,8);assert_eq!(forage["frontier_needs"]["meal_due"],6);
    let harvest=&evidence["harvest_receipt"];
    assert_eq!(harvest["owner"],sow["actor_id"]);assert_eq!(harvest["day"],188);
    assert_eq!(harvest["plot"],sow["cofounding_context"]["frontier_farm"]["plot"]["id"]);
    assert_eq!(harvest["work"]["workers"],json!([sow["actor_id"]]));
    assert_eq!(harvest["biomass"],497);assert_eq!(harvest["quantity"],493);
    assert_eq!(harvest["carried_before"],0);assert_eq!(harvest["carried_after"],493);
    assert_eq!(harvest["ledger_before"],0);assert_eq!(harvest["ledger_after"],493);
    assert_eq!(evidence["current_farmer_kit"]["opening_uses"],80);
    assert_eq!(evidence["current_farmer_kit"]["spent_uses"],13);
    assert_eq!(evidence["current_farmer_kit"]["uses"],67);
}
