use serde_json::{json,Value};
use teros_simulation::{economy::{farming,frontier_farming as fields},residents::{self,cofounding::{foundation,FOUND_TERMS},frontier_day},history};
#[path="common/cofounding.rs"]mod shared;
#[path="common/cofounding_work.rs"]mod work_helpers;
#[path="common/cofounding_foundation.rs"]mod foundation_setup;

// Explicit finite domain-calendar fixture. Natural full scheduler controls are
// separate: this helper neither claims natural choices nor daily subsistence.
fn world()->Value {
    let (mut w,_)=foundation_setup::camp_ready(FOUND_TERMS,None);
    w["regional_graph"]["simulation_day"]=json!(3);
    farming::initial_kit(&mut w["society"]["people"]["b/0"]);
    fields::enable(&mut w).unwrap();w
}
fn action(w:&mut Value,day:i64)->(String,Value) {
    w["regional_graph"]["simulation_day"]=json!(day-1);
    let p=fields::propose(&w["society"],&w["regional_plan"],&w["regional_graph"],"b","b/0",day).unwrap().unwrap();
    let a=format!("b/field/day/{day}");let kind=p["kind"].as_str().unwrap().to_owned();
    let d=json!({"id":a,"day":day,"action":kind,"chosen":kind,"accepted":true,"actor_id":"b/0","actor_name":w["society"]["people"]["b/0"]["name"],"group_id":"b","group_name":"House b","member_ids":["b/0"],"cofounding_context":{"frontier_farm":p}});
    let graph=w["regional_graph"].clone();residents::remember_decision(&mut w["society"],&d,&graph);
    history::record(w,"decision",&kind,"b",json!({"action_id":a,"decision":d}),day,"declared farming work",p["chunk"].clone());(a,p)
}
fn work(w:&mut Value,day:i64,expected:&str)->Value {
    let (a,p)=action(w,day);assert_eq!(p["kind"],expected);
    let effect=fields::execute(w,&a,day).unwrap();assert_eq!(effect["outcome"],expected,"{effect}");
    let receipt=if ["frontier_farm_sow","frontier_farm_harvest"].contains(&expected){
        fields::record_crop_effect(w,"b",&a,&effect,day,&format!("decision/{a}"),&p["chunk"]).unwrap()
    }else{history::record(w,"frontier",expected,"b",json!({"action_id":a,"effects":effect}),day,&format!("decision/{a}"),p["chunk"].clone())};
    teros_simulation::actions::complete_action(&mut w["regional_graph"],&a,receipt);effect
}
fn complete_day(w:&mut Value,day:i64) {
    w["regional_graph"]["simulation_day"]=json!(day);
    assert!(fields::errors(w).is_empty(),"{:?}",fields::errors(w));
    assert!(farming::validate(&w["society"],&w["regional_graph"]).is_empty(),"{:?}",farming::validate(&w["society"],&w["regional_graph"]));
}
fn rest(w:&mut Value,day:i64) {
    for h in ["a","c"] {w["society"]["frontier"]["parties"][h]["last_day"]=json!(day);}
    assert_eq!(w["society"]["frontier"]["parties"]["b"]["fatigue"],6);
    frontier_day::advance(w,day).unwrap();
    assert_eq!(w["society"]["frontier"]["parties"]["b"]["fatigue"],4);
}
fn crop(harvest:bool)->Value {
    let mut w=world();
    for day in 4..=if harvest {180}else{211} {
        w["regional_graph"]["simulation_day"]=json!(day-1);fields::grow(&mut w,day).unwrap();
        match day {
            4|5=>{work(&mut w,day,"frontier_farm_prepare");},
            90=>{work(&mut w,day,"frontier_farm_sow");},
            105|119|133|147=>{work(&mut w,day,"frontier_farm_tend");},
            146=>rest(&mut w,day),
            180 if harvest=>{work(&mut w,day,"frontier_farm_harvest");},
            _=>{},
        }
        complete_day(&mut w,day);
    }w
}
#[test]
fn owned_seed_tools_work_and_real_biomass_produce_food_only_after_growth() {
    let w=crop(true);let p=&w["society"]["frontier"]["farming"]["parcels"].as_object().unwrap().values().next().unwrap()["plots"][0];
    assert_eq!(p["phase"],"ready");assert_eq!(p["harvest_count"],1);assert_eq!(p["tends"],4);
    assert_eq!(w["society"]["people"]["b/0"]["farming"]["uses"],72);assert_eq!(w["society"]["people"]["b/0"]["farming"]["seeds"],8);
    assert_eq!(w["society"]["frontier"]["parties"]["b"]["ledger"]["frontier_harvested_food"],p["harvested_food"]);
    assert!(p["harvested_food"].as_i64().unwrap()>0);assert!(w["regional_graph"]["sites"].as_array().unwrap().is_empty());
}
#[test]
fn abandoned_ripe_fields_spoil_at_the_same_physical_location() {
    let w=crop(false);let parcel=w["society"]["frontier"]["farming"]["parcels"].as_object().unwrap().values().next().unwrap();let p=&parcel["plots"][0];
    assert_eq!(p["phase"],"ready");assert_eq!(p["lost_seeds"],4);assert_eq!(p["biomass"],0);assert_eq!(p["harvested_food"],0);
    assert_eq!(p["grown_biomass"],p["spoiled_biomass"]);assert_eq!(w["society"]["people"]["b/0"]["farming"]["seeds"],4);
}
#[test]
fn missing_tools_skills_seed_and_claimed_workers_never_create_free_fields() {
    for variant in 0..7 {
        let mut w=world();w["regional_graph"]["simulation_day"]=json!(3);
        match variant {
            0=>w["society"]["people"]["b/0"]["farming"]["hoe"]=json!(0),
            1=>w["society"]["people"]["b/0"]["farming"]["uses"]=json!(0),
            2=>w["society"]["people"]["b/0"]["farming"]["seeds"]=json!(0),
            3=>w["society"]["people"]["b/0"]["skills"]["farming"]=json!(0),
            4=>{w["society"]["labor"]=json!({"day":4,"claims":{"b/0":"another_action"},"actions":{}});},
            5=>w["society"]["people"]["b/0"]["alive"]=json!(false),
            _=>w["society"]["frontier"]["parties"]["b"]["fatigue"]=json!(6),
        }
        assert!(fields::propose(&w["society"],&w["regional_plan"],&w["regional_graph"],"b","b/0",4).unwrap().is_none());
        assert!(w["society"]["frontier"]["farming"]["parcels"].as_object().unwrap().is_empty());
    }
}
#[test]
fn camp_sowing_respects_season_and_cannot_borrow_another_residents_private_kit() {
    let mut w=world();
    work(&mut w,4,"frontier_farm_prepare");
    work(&mut w,5,"frontier_farm_prepare");
    w["regional_graph"]["simulation_day"]=json!(89);
    let before=w.clone();
    let open=fields::propose(&w["society"],&w["regional_plan"],&w["regional_graph"],"b","b/0",90).unwrap().unwrap();
    assert_eq!(open["kind"],"frontier_farm_sow");
    // Another living adult in the same household does not own this kit/plot.
    assert!(fields::propose(&w["society"],&w["regional_plan"],&w["regional_graph"],"b","b/1",90).unwrap().is_none());
    assert_eq!(w,before,"proposal inspection must not spend seed, tools or labor");
    w["regional_graph"]["simulation_day"]=json!(149);
    let before=w.clone();
    let closed=fields::propose(&w["society"],&w["regional_plan"],&w["regional_graph"],"b","b/0",150).unwrap();
    assert!(closed.as_ref().map_or(true,|offer|offer["kind"]!="frontier_farm_sow"));
    assert_eq!(w,before,"closed seasons must not spend or grant resources");
}
#[test]
fn stale_kit_wrong_actor_and_duplicate_action_do_not_spend_resources_twice() {
    let mut w=world();let (a,_)=action(&mut w,4);w["society"]["people"]["b/0"]["farming"]["uses"]=json!(79);let before=w.clone();
    assert_eq!(fields::execute(&mut w,&a,4).unwrap()["reason"],"inputs_changed");assert_eq!(w,before);
    let mut w=world();let (a,_)=action(&mut w,4);w["society"]["decisions"][&a]["actor_id"]=json!("a/0");let before=w.clone();assert!(fields::execute(&mut w,&a,4).is_err());assert_eq!(w,before);
    let mut w=world();let (a,_)=action(&mut w,4);fields::execute(&mut w,&a,4).unwrap();let before=w.clone();
    assert_eq!(fields::execute(&mut w,&a,4).unwrap()["reason"],"inputs_changed");assert_eq!(w,before);
}
#[test]
fn native_owner_roundtrip_continues_the_actual_crop_with_all_older_rows() {
    use teros_simulation::native_document::NativeDocument;
    let mut w=world();work(&mut w,4,"frontier_farm_prepare");complete_day(&mut w,4);
    w["setting_history"]["snapshots"]=json!([{"day":0,"opaque":"earlier"},{"day":4,"opaque":"latest"}]);teros_simulation::util::canonicalize_in_place(&mut w);
    // Both paths cross the same portable file-input boundary before execution.
    // serde_json's decimal reader can round an in-memory f64 by one ULP.
    let bytes=serde_json::to_vec(&w).unwrap();
    w=serde_json::from_slice(&bytes).unwrap();teros_simulation::util::canonicalize_in_place(&mut w);
    let mut owner=NativeDocument::read(bytes.as_slice()).unwrap();
    work(&mut w,5,"frontier_farm_prepare");owner.with_world(|w|{work(w,5,"frontier_farm_prepare");}).unwrap();
    let actual=serde_json::to_value(owner).unwrap();
    if actual!=w {
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build/frontier-farm-checks");
        std::fs::write(root.join("native-expected.json"),serde_json::to_vec(&w).unwrap()).unwrap();
        std::fs::write(root.join("native-actual.json"),serde_json::to_vec(&actual).unwrap()).unwrap();
        panic!("complete native owner differs; bounded diagnostics use retained native-expected/native-actual files");
    }
}
#[test]
fn completed_real_town_adopts_same_location_fields_without_duplicate_ownership() {
    let (mut w,p)=foundation_setup::ready(FOUND_TERMS,true);w["regional_graph"]["simulation_day"]=json!(8);
    farming::initial_kit(&mut w["society"]["people"]["b/0"]);fields::enable(&mut w).unwrap();
    // The b household accrued five real earlier work days. One field action
    // reaches six, so the ordinary rest path supplies recovery before founding.
    work(&mut w,9,"frontier_farm_prepare");complete_day(&mut w,9);
    w["regional_graph"]["simulation_day"]=json!(9);rest(&mut w,10);complete_day(&mut w,10);
    let plan=w["regional_plan"].clone();let graph=w["regional_graph"].clone();frontier_day::patch(&mut w["society"],&plan,&json!(p.chunk),11,&graph);
    let a=shared::action(&mut w,&p,"b","cofounding_found",11);foundation::found(&mut w,&p.id,&a,11).unwrap();
    fields::adopt(&mut w,&a,11).unwrap();let sid=w["regional_graph"]["sites"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(farming::plots(&w["society"],&sid).len(),1);let parcel=w["society"]["frontier"]["farming"]["parcels"].as_object().unwrap().values().next().unwrap();
    assert!(parcel["plots"].as_array().unwrap().is_empty());assert_eq!(parcel["transfers"].as_array().unwrap().len(),1);assert_eq!(parcel["transfers"][0]["owner"],"b/0");
    complete_day(&mut w,11);let before=w.clone();fields::adopt(&mut w,&a,11).unwrap();assert_eq!(w,before);
}

#[test]
fn harvested_food_requires_the_named_receipt_and_exact_household_prefix() {
    let w=crop(true);let key=w["society"]["frontier"]["farming"]["parcels"].as_object().unwrap().keys().next().unwrap().clone();
    let amount=w["society"]["frontier"]["parties"]["b"]["ledger"]["frontier_harvested_food"].as_i64().unwrap();
    assert_eq!(w["society"]["frontier"]["parties"]["b"]["food"],39+amount,"only the actual harvest minus the actual rest-day meal reaches this household");
    for variant in 0..5 {
        let mut bad=w.clone();
        match variant {
            0=>bad["society"]["frontier"]["parties"]["b"]["ledger"]["frontier_harvested_food"]=json!(amount+1),
            1=>bad["society"]["frontier"]["farming"]["parcels"][&key]["harvests"][0]["quantity"]=json!(amount+1),
            2=>bad["society"]["frontier"]["farming"]["parcels"][&key]["harvests"][0]["decision"]["actor_id"]=json!("a/0"),
            3=>bad["society"]["frontier"]["farming"]["parcels"][&key]["harvests"][0]["work"]["workers"]=json!([]),
            _=>bad["society"]["frontier"]["farming"]["parcels"][&key]["harvests"]=json!([]),
        }
        assert!(!fields::errors(&bad).is_empty(),"variant{variant}");
    }
}
#[test]
fn unsupported_or_lost_model_cannot_run_a_reduced_scheduler() {
    for variant in 0..4 {
        let mut w=teros_simulation::geography::generate(&json!({"scope":"region","width":8,"height":8,"biome":"forest","settler-parties":2,"frontier-farming":"household_v1"})).unwrap();
        teros_simulation::scheduler::initialize(&mut w).unwrap();let initial=w.clone();fields::enable(&mut w).unwrap();assert_eq!(w,initial);
        match variant {
            0=>{w["society"]["frontier"].as_object_mut().unwrap().remove("farming");},
            1=>w["society"]["frontier"]["farming"]["version"]=json!(999),
            2=>{w["generation_settings"].as_object_mut().unwrap().remove("frontier_farming");},
            _=>w["society"]["frontier"]["farming"]["parcels"]=json!(false),
        }
        let before=w.clone();assert!(teros_simulation::scheduler::process_job(&mut w).is_err());assert_eq!(w,before);
    }
}

#[test]
fn mature_crop_has_a_durable_named_sowing_cause_after_cache_eviction() {
    let mut w=crop(true);w["kind"]=json!("teros_setting_export");
    let growth=w["setting_history"]["events"].as_array().unwrap().iter().find(|r|r["kind"]=="crop_matured").unwrap().clone();
    let event=growth["id"].as_i64().unwrap();let source=growth["data"]["sowing_event"].as_i64().unwrap();
    assert_eq!(growth["cause"],format!("history/{source}"));
    for _ in 0..2100 {history::record(&mut w,"diagnostic","sample","w",json!({}),180,"audit",json!([]));}
    w["society"]["decisions"]=json!({});w["society"]["decision_order"]=json!([]);
    w["society"]["people"]["b/0"]["name"]=json!("Later name");
    let report=teros_simulation::event_inspection::report(&w,event).unwrap();assert_eq!(report["status"],"found");
    assert!(report["nodes"].as_array().unwrap().iter().any(|n|n["capture"]["event"]["id"]==source && n["status"]=="retained"));
    let decision=teros_simulation::decision_inspection::report(&w,"b/field/day/90").unwrap();
    assert!(decision["variants"].as_array().unwrap().iter().any(|v|v["record"]["actor_name"]=="Named b/0"));
    assert!(history::validate(&w["setting_history"],180*teros_simulation::DAY).is_empty());
}
