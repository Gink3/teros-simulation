//! Real recovery histories must keep content-bound event proofs without caching rights.
use serde_json::{json,Value};
use teros_simulation::{geography,history,scheduler,native_document::NativeDocument,
    residents::food_aid::offers::{self,Book},validation_profile::{Report,Phase},util::{array,i}};
fn pending()->NativeDocument {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,
        "biome":"forest","initialization":"settlers","settler-parties":16,"arrival-layout":"clustered",
        "food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1",
        "founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1",
        "recovery-planning":"recovery_planning_v1","recovery-danger-scale":16,
        "food-aid":"household_food_aid_v1","food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1})).unwrap();
    scheduler::initialize(&mut w).unwrap();history::sample(&mut w,0);let mut doc=NativeDocument::from_value(w);
    doc.with_world(|w|{
        for _ in 0..10{scheduler::process_day(w).unwrap();}
        let mut jobs=0;while w["regional_graph"]["day_work"]["stage"]!=20{scheduler::process_job(w).unwrap();jobs+=1;assert!(jobs<10000);}
        assert!(array(&w["setting_history"]["chronicle"]["blocks"]).len()>0);
        assert_eq!(w["setting_history"]["recovery_model"],"recovery_planning_v1");
    }).unwrap();
    NativeDocument::read(serde_json::to_vec(&doc).unwrap().as_slice()).unwrap()
}
fn ordinary(doc:&NativeDocument)->Value {
    let mut w:Value=serde_json::from_slice(&serde_json::to_vec(doc).unwrap()).unwrap();teros_simulation::util::canonicalize_in_place(&mut w);w
}
fn load(doc:&mut NativeDocument)->(Book,Value) {
    // This phase scopes one immutable book observation, not a full checkpoint.
    let mut report=Report::new(true);let book=doc.with_world(|w|report.measure(Phase::Checkpoint,||offers::load(w,11))).unwrap().unwrap().unwrap();
    (book,report.finish())
}
fn count(v:&Value,key:&str)->i64{i(&v["phases"]["checkpoint"]["counters"][key])}
#[test]
fn natural_recovery_events_reuse_proofs_and_changed_contexts_or_payloads_still_refuse() {
    let base=pending();let reference=ordinary(&base);let expected=offers::load(&reference,11).unwrap();assert!(!expected.transfers.is_empty());
    let mut doc=base.clone();let before=serde_json::to_vec(&doc).unwrap();let(first,cold)=load(&mut doc);let(second,warm)=load(&mut doc);
    assert_eq!(first,expected);assert_eq!(second,expected);assert_eq!(serde_json::to_vec(&doc).unwrap(),before);
    assert!(i(&doc.storage_report()["aid_history_proofs"]["event_blocks"])>0,"Recovery declaration must not disable event proofs");
    assert!(count(&warm,"archive.decoded_blocks")<count(&cold,"archive.decoded_blocks"));
    for variant in ["missing_recovery","unknown_recovery","payload","missing_aid"] {
        let mut doc=base.clone();load(&mut doc);load(&mut doc);
        doc.with_world(|w|match variant {
            "missing_recovery"=>{w["setting_history"].as_object_mut().unwrap().remove("recovery_model");},
            "unknown_recovery"=>w["setting_history"]["recovery_model"]=json!("unsupported_recovery_v2"),
            "payload"=>w["setting_history"]["chronicle"]["blocks"][0]["payload"]=json!("changed bytes with original checksum"),
            _=>{w["setting_history"].as_object_mut().unwrap().remove("food_aid_model");},
        }).unwrap();
        let reference=ordinary(&doc);let expected=offers::load(&reference,11);assert!(expected.is_err(),"{variant}");
        let before=serde_json::to_vec(&doc).unwrap();assert_eq!(doc.with_world(|w|offers::load(w,11)).unwrap(),expected,"{variant}");
        assert_eq!(serde_json::to_vec(&doc).unwrap(),before);assert_eq!(i(&doc.storage_report()["aid_history_proofs"]["event_blocks"]),0);
    }
}
#[test]
fn warmed_actual_recovery_partial_jobs_continue_identically_with_full_native_reload() {
    let mut doc=pending();load(&mut doc);load(&mut doc);
    assert!(i(&doc.storage_report()["aid_history_proofs"]["event_blocks"])>0);
    let mut reference=ordinary(&doc);
    for _ in 0..2 {
        scheduler::process_day(&mut reference).unwrap();doc.with_world(scheduler::process_day).unwrap().unwrap();
        doc=NativeDocument::read(serde_json::to_vec(&doc).unwrap().as_slice()).unwrap();teros_simulation::util::canonicalize_in_place(&mut reference);
    }
    assert_eq!(serde_json::to_value(&doc).unwrap(),reference);assert_eq!(array(&reference["setting_history"]["snapshots"]).len(),13);
    assert!(doc.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
}
