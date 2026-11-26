use super::*;
use crate::{native_document::NativeDocument,scheduler};
fn legacy()->NativeDocument{
    use std::io::Read;let mut raw=Vec::new();flate2::read::GzDecoder::new(&include_bytes!("../../../../tests/fixtures/public-food-legacy-funded66.json.gz")[..]).read_to_end(&mut raw).unwrap();
    assert_eq!(crate::codec::digest(&raw),"48500f43bd384c383c21d158df5d071a7bf579d8d78fe785f427c0050332013b");
    NativeDocument::read(raw.as_slice()).unwrap()
}
#[test]fn public_food_occupies_capacity_without_becoming_a_private_meal(){
    let site=json!({"id":"s","kind":"settlement","population":2,"food_reserve":9,"forage_stock":0,"forage_capacity":0,"forage_rate":0,"forage_last_day":0,"ledger_period":0,"ledger_opening_reserve":9,"ledger_harvested":0,"ledger_received":0,"ledger_consumed":0,"ledger_spoiled":0,"ledger_transferred":0});
    let harvest=json!({"quantity":0,"work_allowed":false,"storage_policy":{"capacity":8,"decay_bps":0},"public_storage":{"model":MODEL,"food":5}});
    let p=crate::economy::food_support::propose_settlement_food_day(&site,0,1,"w",&harvest);
    assert_eq!(p["effects"]["food_capacity"],3);assert_eq!(p["effects"]["shared_food_capacity"],8);assert_eq!(p["effects"]["public_food_held"],5);assert_eq!(p["effects"]["storage_spoilage"],6);assert_eq!(p["effects"]["food_consumed"],2);assert_eq!(p["effects"]["food_closing"],1);
    let mut all_public=harvest.clone();all_public["public_storage"]["food"]=json!(12);let p=crate::economy::food_support::propose_settlement_food_day(&site,0,1,"w",&all_public);assert_eq!(p["effects"]["food_capacity"],0);assert_eq!(p["effects"]["food_consumed"],0);assert_eq!(p["effects"]["food_closing"],0);
}
#[test]fn legacy_funded_world_remains_byte_identical_without_a_storage_upgrade(){
    let mut doc=legacy();doc.with_world(|w|{load(w).unwrap();assert!(current(w).unwrap().is_none());}).unwrap();
    doc.with_world(scheduler::process_job).unwrap().unwrap();for _ in 0..35{doc.with_world(scheduler::process_day).unwrap().unwrap();}
    let raw=serde_json::to_vec(&doc).unwrap();assert_eq!(crate::codec::digest(&raw),"ff07e47e88edfcf1580c3fae5707dbdaeba87b8e164d34d545c234f08cf8ca53");
}
#[test]fn explicit_completed_upgrade_preserves_old_receipts_and_reloads_new_capacity_jobs(){
    let mut doc=legacy();doc.with_world(|w|{let before=w.clone();assert_eq!(enable(w),Err(Error::Frame));assert_eq!(w,&before);}).unwrap();
    for _ in 0..5{doc.with_world(scheduler::process_day).unwrap().unwrap();}
    doc.with_world(|w|{assert_eq!(w["regional_graph"]["simulation_day"],70);let people=w["society"]["people"].clone();let sites=w["regional_graph"]["sites"].clone();let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();enable(w).unwrap();enable(w).unwrap();assert_eq!(w["society"]["people"],people);assert_eq!(w["regional_graph"]["sites"],sites);assert_eq!(crate::chronicle::rows(&w["setting_history"]).unwrap(),rows);load(w).unwrap();}).unwrap();
    let mut plain=serde_json::to_value(&doc).unwrap();doc.with_world(scheduler::process_job).unwrap().unwrap();scheduler::process_job(&mut plain).unwrap();let mut reload=NativeDocument::read(serde_json::to_vec(&doc).unwrap().as_slice()).unwrap();
    for _ in 0..3{doc.with_world(scheduler::process_day).unwrap().unwrap();reload.with_world(scheduler::process_day).unwrap().unwrap();scheduler::process_day(&mut plain).unwrap();}
    assert_eq!(canonical(&serde_json::to_value(&doc).unwrap()),canonical(&serde_json::to_value(&reload).unwrap()));assert_eq!(canonical(&plain),canonical(&serde_json::to_value(&doc).unwrap()));
    doc.with_world(|w|{let b=load(w).unwrap();assert_eq!(b.pools.len(),1);let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();assert!(rows.iter().any(|r|r["data"]["public_food_event"]["change"]["storage"].is_object()));let site=array(&w["regional_graph"]["sites"]).iter().find(|t|t["id"]==b.pools.values().next().unwrap().location).unwrap();assert!(array(&site["food_action_window"]).iter().any(|r|r["public_food_held"].as_i64().is_some_and(|n|n>0)&&r["shared_food_capacity"].as_i64().is_some_and(|n|n>0)));}).unwrap();
}
#[test]fn new_funding_binds_storage_mode_and_missing_or_future_models_refuse(){
    let(w,_,_)=super::super::tests::funded();assert!(current(&w).unwrap().is_some());load(&w).unwrap();
    for change in ["missing","model","future","cursor"]{let mut bad=w.clone();let data=&mut bad["setting_history"]["municipal_food_grants_model"][FIELD];match change{
        "missing"=>{data.as_object_mut().unwrap().remove("storage");},"model"=>data["storage"]["model"]=json!("unknown"),"future"=>data["storage"]["started_day"]=json!(1000000),_=>data["storage"]["after_sequence"]=json!(i64::MAX),
    }assert!(load(&bad).is_err(),"{change}");}
}
#[test]fn public_overflow_and_multiple_pool_priority_cannot_create_capacity_or_food(){
    let pool=Pool{world:"w".into(),polity:"p".into(),location:"s".into(),food:100,donated:100,released:0,spoiled:0,remainder:0,last_day:1};
    let step=Step{activation:Activation{model:MODEL.into(),started_day:1,after_sequence:1},capacity:Capacity::Housing{places:1},earlier_public:85};let after=step.apply(&pool,2).unwrap();assert_eq!(after.food,5);assert_eq!(after.spoiled,95);assert_eq!(after.food+after.spoiled,100);
    let effects=super::super::journal::decay_effects(&pool,&after,Some(&step)).unwrap();assert_eq!(effects["food_spoiled"],95);assert_eq!(effects["storage_overflow"],94);assert_eq!(pool.decay(2).unwrap().spoiled,1);
    let zero=Step{capacity:Capacity::Housing{places:0},..step};let after=zero.apply(&pool,2).unwrap();assert_eq!(after.food,0);assert_eq!(after.spoiled,100);assert_eq!(after.remainder,0);
}

#[test]fn malformed_or_foreign_storage_declarations_fail_before_a_job_mutates_work(){
    let(w,_,_)=super::super::tests::funded();
    for change in ["model","future","cursor","world"]{let mut bad=w.clone();match change{
        "model"=>bad["setting_history"]["municipal_food_grants_model"][FIELD]["storage"]["model"]=json!("future_storage"),
        "future"=>bad["setting_history"]["municipal_food_grants_model"][FIELD]["storage"]["started_day"]=json!(1000000),
        "cursor"=>bad["setting_history"]["municipal_food_grants_model"][FIELD]["storage"]["after_sequence"]=json!(i64::MAX),
        _=>bad["regional_graph"]["world"]=json!("foreign"),
    }let before=bad.clone();assert!(scheduler::process_job(&mut bad).is_err(),"{change}");assert_eq!(bad,before,"{change}");}
}
