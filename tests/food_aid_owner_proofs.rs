//! Native history proofs are diagnostics/private computation, never permissions.
use serde_json::{json,Value};
use teros_simulation::{codec,geography,history,scheduler,native_document::NativeDocument,
    residents::food_aid::offers::{self,Book},validation_profile::{Report,Phase},util::{array,i}};

fn pending() -> NativeDocument {
    let mut w=geography::generate(&json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,
        "biome":"forest","initialization":"settlers","settler-parties":16,"arrival-layout":"clustered",
        "food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1",
        "founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1",
        "food-aid":"household_food_aid_v1","food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1})).unwrap();
    scheduler::initialize(&mut w).unwrap();history::sample(&mut w,0);
    let mut doc=NativeDocument::from_value(w);
    doc.with_world(|w|{for _ in 0..30{scheduler::process_day(w).unwrap();}
        let mut jobs=0;while w["regional_graph"]["day_work"]["stage"]!=20{scheduler::process_job(w).unwrap();jobs+=1;assert!(jobs<10000);}
    }).unwrap();
    // Repartition only existing durable receipts into accepted small blocks.
    // The natural month has one sealed block containing all four aid markers;
    // no actor, action, food, clock, event or decision is invented here.
    doc.with_world(|w|{
        let archive=&mut w["setting_history"]["chronicle"];
        let mut rows=Vec::new();for block in array(&archive["blocks"]){rows.extend(codec::decode(block,64).unwrap());}
        rows.extend(array(&archive["tail"]).iter().cloned());
        archive["blocks"]=json!([]);archive["tail"]=json!([]);archive["tail_bytes"]=json!(0);archive["index"]=json!({});
        for (position,chunk)in rows.chunks(8).enumerate(){
            archive["blocks"].as_array_mut().unwrap().push(codec::pack(chunk).unwrap());
            for row in chunk{archive["index"][i(&row["id"]).to_string()]=json!(position);}
        }
        assert!(history::validate(&w["setting_history"],31*teros_simulation::DAY).is_empty());
    }).unwrap();
    // A fresh file owner makes the first observed book read genuinely cold.
    NativeDocument::read(serde_json::to_vec(&doc).unwrap().as_slice()).unwrap()
}
fn load(doc:&mut NativeDocument)->(Book,Value){
    let mut report=Report::new(true);
    let book=doc.with_world(|w|report.measure(Phase::Checkpoint,||offers::load(w,31))).unwrap().unwrap().unwrap();
    (book,report.finish())
}
fn count(report:&Value,key:&str)->i64{i(&report["phases"]["checkpoint"]["counters"][key])}
fn ordinary(doc:&NativeDocument)->Value{
    let mut w:Value=serde_json::from_slice(&serde_json::to_vec(doc).unwrap()).unwrap();
    teros_simulation::util::canonicalize_in_place(&mut w);w
}
fn repack(w:&mut Value,id:i64,change:impl FnOnce(&mut Value)){
    let h=&mut w["setting_history"];let position=i(&h["chronicle"]["index"][id.to_string()])as usize;
    let n=array(&h["chronicle"]["blocks"]).len();
    let mut rows=if position<n{codec::decode(&h["chronicle"]["blocks"][position],64).unwrap()}else{array(&h["chronicle"]["tail"]).to_vec()};
    change(rows.iter_mut().find(|r|i(&r["id"])==id).unwrap());
    if position<n{h["chronicle"]["blocks"][position]=codec::pack(&rows).unwrap();}
    else{h["chronicle"]["tail_bytes"]=json!(rows.iter().map(|r|codec::text(r).len()).sum::<usize>());h["chronicle"]["tail"]=json!(rows);}
}
#[test]
fn warm_owner_reuses_only_static_history_and_plain_cold_validation_remains_independent(){
    let mut doc=pending();let reference=ordinary(&doc);let expected=offers::load(&reference,31).unwrap();
    let before=serde_json::to_vec(&doc).unwrap();let(cold,first)=load(&mut doc);let(warm,second)=load(&mut doc);
    assert_eq!(cold,expected);assert_eq!(warm,expected);assert_eq!(serde_json::to_vec(&doc).unwrap(),before);
    assert!(!warm.transfers.is_empty(),"Real natural gift must remain replayed");
    assert!(count(&second,"archive.reused_blocks")>0);
    assert!(count(&second,"archive.decoded_blocks")<count(&first,"archive.decoded_blocks"));
    let storage=doc.storage_report();assert!(i(&storage["aid_history_proofs"]["event_blocks"])>0);
    assert!(i(&storage["aid_history_proofs"]["aid_free_blocks"])>0);
    let mut full=Report::new(true);let errors=doc.with_world(|w|full.measure(Phase::Checkpoint,||scheduler::validate_checkpoint(w))).unwrap().unwrap();
    assert!(errors.is_empty(),"{errors:?}");assert_eq!(count(&full.finish(),"archive.reused_blocks"),0);
}
#[test]
fn cloning_reloading_and_error_return_discard_native_proofs(){
    let mut doc=pending();load(&mut doc);assert!(i(&doc.storage_report()["aid_history_proofs"]["event_blocks"])>0);
    let cloned=doc.clone();assert_eq!(i(&cloned.storage_report()["aid_history_proofs"]["event_blocks"]),0);
    let reloaded=NativeDocument::read(serde_json::to_vec(&doc).unwrap().as_slice()).unwrap();assert_eq!(i(&reloaded.storage_report()["aid_history_proofs"]["event_blocks"]),0);
    doc.with_world(|w|w["society"]["frontier"]["parties"]["founders/4"]["food"]=json!(i(&w["society"]["frontier"]["parties"]["founders/4"]["food"])+1)).unwrap();
    assert!(doc.with_world(|w|offers::load(w,31)).unwrap().is_err());assert_eq!(i(&doc.storage_report()["aid_history_proofs"]["event_blocks"]),0);
}
#[test]
fn warmed_proofs_do_not_hide_changed_declarations_payloads_or_current_balances(){
    let base=pending();
    for variant in ["declaration","payload","physical_food","balanced_counter","book_transfer"]{
        let mut doc=base.clone();load(&mut doc);load(&mut doc);
        doc.with_world(|w|match variant{
            "declaration"=>{w["setting_history"].as_object_mut().unwrap().remove("food_aid_model");},
            "payload"=>w["setting_history"]["chronicle"]["blocks"][0]["payload"]=json!("changed payload, original declared checksums"),
            "physical_food"=>{let p=&mut w["society"]["frontier"]["parties"]["founders/4"];p["food"]=json!(i(&p["food"])+1);},
            "balanced_counter"=>{let p=&mut w["society"]["frontier"]["parties"]["founders/4"];p["food"]=json!(i(&p["food"])+1);p["ledger"]["aid_received_food"]=json!(i(&p["ledger"]["aid_received_food"])+1);},
            _=>{let t=&mut w["society"]["food_aid"]["transfers"]["founders/4"];t["received"]=json!(i(&t["received"])+1);},
        }).unwrap();
        let reference=ordinary(&doc);let expected=offers::load(&reference,31);assert!(expected.is_err(),"{variant}");
        let before=serde_json::to_vec(&doc).unwrap();assert_eq!(doc.with_world(|w|offers::load(w,31)).unwrap(),expected,"{variant}");
        assert_eq!(serde_json::to_vec(&doc).unwrap(),before,"{variant}");assert_eq!(i(&doc.storage_report()["aid_history_proofs"]["event_blocks"]),0);
    }
}
#[test]
fn changed_repacked_actual_offer_and_recipient_sources_still_refuse_when_warm(){
    let base=pending();
    for kind in ["offer","recipient"]{
        let mut doc=base.clone();load(&mut doc);load(&mut doc);
        doc.with_world(|w|{
            let rows=teros_simulation::chronicle::rows(&w["setting_history"]).unwrap();
            let marked=rows.iter().find(|r|r["kind"]==if kind=="offer"{"food_aid_opened"}else{"food_aid_accepted"}).unwrap();
            let facts=&marked["data"]["aid_event"]["change"]["facts"];
            let id=if kind=="offer"{i(&facts["evidence"]["receipt"]["id"])}else{i(&facts["decision_receipt"])};assert!(id>0);
            repack(w,id,|row|if kind=="offer"{row["data"]["source_probe"]=json!(true);}else{row["data"]["decision"]["source_probe"]=json!(true);});
            assert!(history::validate(&w["setting_history"],31*teros_simulation::DAY).is_empty(),"Generic history must remain valid; rejection must rejoin the actual source");
        }).unwrap();
        let reference=ordinary(&doc);assert!(offers::load(&reference,31).is_err());assert!(doc.with_world(|w|offers::load(w,31)).unwrap().is_err(),"{kind}");
    }
}
#[test]
fn accepted_extended_blocks_fall_back_and_foreign_histories_cannot_use_owner_proofs(){
    let mut doc=pending();let(expected,_)=load(&mut doc);
    doc.with_world(|w|w["setting_history"]["chronicle"]["blocks"][0]["ignored_extension"]=json!({"nested":true})).unwrap();
    assert_eq!(offers::load(&ordinary(&doc),31).unwrap(),expected);assert_eq!(load(&mut doc).0,expected);
    let foreign=ordinary(&doc);
    assert!(doc.with_world(|_|offers::load(&foreign,31)).is_err(),"Foreign access must fault the active owner instead of importing old census");
    assert_eq!(i(&doc.storage_report()["aid_history_proofs"]["event_blocks"]),0);
}
#[test]
fn ordinary_and_native_continue_exactly_after_a_warmed_partial_book_read(){
    let mut doc=pending();load(&mut doc);load(&mut doc);let mut reference=ordinary(&doc);
    for _ in 0..2{
        scheduler::process_day(&mut reference).unwrap();doc.with_world(scheduler::process_day).unwrap().unwrap();
        doc=NativeDocument::read(serde_json::to_vec(&doc).unwrap().as_slice()).unwrap();teros_simulation::util::canonicalize_in_place(&mut reference);
    }
    assert_eq!(serde_json::to_value(&doc).unwrap(),reference);assert_eq!(array(&reference["setting_history"]["snapshots"]).len(),33);
    assert!(doc.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
}
#[test]
fn panic_faults_the_owner_and_discards_its_history_proofs(){
    let mut doc=pending();load(&mut doc);
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{let _=doc.with_world(|_|panic!("expected owner unwind"));}));assert!(result.is_err());
    assert_eq!(i(&doc.storage_report()["aid_history_proofs"]["event_blocks"]),0);assert!(doc.with_world(|_|()).is_err());
}

#[test]
fn sorted_negative_summaries_preserve_valid_archived_precedence_over_recent_aid_duplicates(){
    let mut doc=pending();let(expected,_)=load(&mut doc);
    doc.with_world(|w|{
        let rows=teros_simulation::chronicle::rows(&w["setting_history"]).unwrap();
        let mut shadow=rows.iter().find(|r|r["kind"]=="food_aid_expired").unwrap().clone();
        let expiry=i(&shadow["id"]);let blocks=array(&w["setting_history"]["chronicle"]["blocks"]);
        let (position,target)=blocks.iter().enumerate().find_map(|(p,b)|{
            let r=codec::decode(b,64).unwrap();
            if r.iter().all(|r|r["data"].get("household_food_aid").is_none()){
                r.iter().find(|r|i(&r["id"])>expiry&&array(&w["setting_history"]["events"]).iter().any(|recent|recent["id"]==r["id"]))
                    .map(|row|(p,i(&row["id"])))
            }else{None}
        }).expect("A real later ordinary sealed block and recent duplicate");
        // Reversed physical order is accepted; the reference replay sorts IDs.
        let mut r=codec::decode(&w["setting_history"]["chronicle"]["blocks"][position],64).unwrap();r.reverse();
        w["setting_history"]["chronicle"]["blocks"][position]=codec::pack(&r).unwrap();
        shadow["id"]=json!(target);
        let recent=w["setting_history"]["events"].as_array_mut().unwrap().iter_mut().find(|r|i(&r["id"])==target).unwrap();*recent=shadow;
        assert!(history::validate(&w["setting_history"],31*teros_simulation::DAY).is_empty(),"The precedence case must be an accepted history");
    }).unwrap();
    let reference=ordinary(&doc);assert_eq!(offers::load(&reference,31).unwrap(),expected);
    assert_eq!(load(&mut doc).0,expected);assert_eq!(load(&mut doc).0,expected);
}
