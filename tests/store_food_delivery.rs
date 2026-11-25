//! Real saved-world store releases. New preferences are explicit component
//! controls; the archived world, stock, residents, dates and old rules are intact.
use serde_json::{json,Value};
use teros_simulation::{native_document::NativeDocument,residents::food_aid::{stores,accounts::Account},scheduler,util::{array,i}};
const TOWN:&str="settlement/6/7";
const GIVER:&str="person/founder/11/0";
const HOLDER:&str="person/founder/8/0";
const FAMILY:&str="founders/8";
fn source_world()->Value{
    use std::io::Read;
    let mut bytes=Vec::new();flate2::read::GzDecoder::new(&include_bytes!("fixtures/store-food-natural-90.json.gz")[..]).read_to_end(&mut bytes).unwrap();
    assert_eq!(teros_simulation::codec::digest(&bytes),"e0d161f57de1ae2065939b9c6beff57217f4ce744ee455d5e886f3ecc159f345");
    let mut w:Value=serde_json::from_slice(&bytes).unwrap();teros_simulation::util::canonicalize_in_place(&mut w);
    w
}
fn world()->Value{
    // Reach a real opportunity without resetting labor, changing legacy choices,
    // or adding stock. Days 91-93 have no available owners after their own meal.
    static READY:std::sync::OnceLock<Value>=std::sync::OnceLock::new();
    let mut w=READY.get_or_init(||{
        let mut w=source_world();
        for _ in 0..1500{
            if w["regional_graph"]["day_work"]["day"]==94&&w["regional_graph"]["day_work"]["stage"]==8{return w;}
            scheduler::process_job(&mut w).unwrap();
        }panic!("source cursor never reached day94 after subsistence");
    }).clone();
    for (id,kind,a,b) in [(GIVER,"offer","offer","keep"),(GIVER,"revoke","revoke","keep"),(HOLDER,"reply","accept","decline")]{
        w["society"]["people"][id]["weights"][format!("store_food_{kind}_{a}")]=json!(1);w["society"]["people"][id]["weights"][format!("store_food_{kind}_{b}")]=json!(0);
    }w
}
fn stock(w:&Value)->i64{i(&array(&w["regional_graph"]["sites"]).iter().find(|t|t["id"]==TOWN).unwrap()["food_reserve"])}
fn support(w:&Value)->Value{let mut out=json!({});for id in teros_simulation::residents::members_in_state(&w["society"],FAMILY){out[&id]=w["society"]["people"][&id]["reproductive"]["food"].clone();}out}
fn offer(w:&mut Value)->(String,i64){let p=stores::prepare_offer(w,TOWN,GIVER,HOLDER).unwrap();let id=p.terms.id.clone();let receipt=stores::publish(w,&p).unwrap();(id,receipt)}
#[test]fn actual_private_stock_is_conserved_and_a_later_source_meal_uses_the_received_food(){
    let mut w=world();assert_eq!(stock(&w),26);assert_eq!(w["society"]["frontier"]["parties"][FAMILY]["food"],0);let old_support=support(&w);let before_account=Account::observe(&w["society"],FAMILY).unwrap();
    let mut native=NativeDocument::from_value(w.clone());let before=serde_json::to_vec(&native).unwrap();
    let intent=stores::prepare_offer(&w,TOWN,GIVER,HOLDER).unwrap();assert_eq!(intent.terms.quantity,7);let counterpart=native.with_world(|v|stores::prepare_offer(v,TOWN,GIVER,HOLDER)).unwrap().unwrap();assert_eq!(intent,counterpart);assert_eq!(serde_json::to_vec(&native).unwrap(),before);
    let receipt=stores::publish(&mut w,&intent).unwrap();assert_eq!(native.with_world(|v|stores::publish(v,&counterpart)).unwrap().unwrap(),receipt);assert_eq!(stock(&w),26);assert_eq!(support(&w),old_support);
    assert_eq!(stores::offers_for(&w,HOLDER).unwrap().len(),1);assert!(stores::offers_for(&w,"person/founder/8/1").unwrap().is_empty());
    let public=stores::offers_for(&w,HOLDER).unwrap()[0].to_string();for hidden in ["founding","born_day","account","counter","hunger","fatigue"]{assert!(!public.contains(hidden));}
    let reply=stores::prepare_reply(&w,&intent.terms.id,HOLDER).unwrap();let peer=native.with_world(|v|stores::prepare_reply(v,&intent.terms.id,HOLDER)).unwrap().unwrap();assert_eq!(reply,peer);
    let accepted=stores::reply(&mut w,&reply).unwrap();assert_eq!(native.with_world(|v|stores::reply(v,&peer)).unwrap().unwrap(),accepted);
    assert_eq!(stock(&w),19);let p=&w["society"]["frontier"]["parties"][FAMILY];assert_eq!(p["food"],7);assert_eq!(p["ledger"]["store_aid_received_food"],7);assert_eq!(p["hunger"],1);assert_eq!(support(&w),old_support);
    let after=Account::observe(&w["society"],FAMILY).unwrap();after.check_change(&before_account).unwrap();assert_eq!(after.received_food-before_account.received_food,7);assert_eq!(after.aid_received_food,before_account.aid_received_food);assert_eq!(after.unexplained_food(),0);
    assert_eq!(serde_json::to_value(&native).unwrap(),w);assert!(stores::load(&w).is_ok());assert!(stores::offers_for(&w,HOLDER).unwrap().is_empty());
    let before=w.clone();assert!(stores::is_refusal(&stores::reply(&mut w,&reply).unwrap_err()));assert_eq!(w,before);
    let errors=scheduler::validate_checkpoint(&mut w);assert!(errors.is_empty(),"{errors:?}");assert!(native.with_world(scheduler::validate_checkpoint).unwrap().is_empty());
    scheduler::process_day(&mut w).unwrap();native.with_world(scheduler::process_day).unwrap().unwrap();assert_eq!(serde_json::to_value(&native).unwrap(),w);
    let current=Account::observe(&w["society"],FAMILY).unwrap();assert!(current.consumed_food>=after.consumed_food+7);assert_eq!(current.unexplained_food(),0);assert_eq!(w["society"]["frontier"]["parties"][FAMILY]["hunger"],0);
    assert!(support(&w).as_object().unwrap().values().all(|v|v["day"]==94&&v["received"].as_f64()==Some(1.0)&&v["score"]==100));assert!(stores::load(&w).is_ok());
}
#[test]fn keep_and_decline_are_independent_paid_decisions_and_never_move_food(){
    let mut keep=world();keep["society"]["people"][GIVER]["weights"]["store_food_offer_offer"]=json!(0);keep["society"]["people"][GIVER]["weights"]["store_food_offer_keep"]=json!(1);
    let p=stores::prepare_offer(&keep,TOWN,GIVER,HOLDER).unwrap();assert_eq!(p.decision["chosen"],"keep");let count=i(&keep["society"]["people"][GIVER]["decision_counter"]);stores::publish(&mut keep,&p).unwrap();assert_eq!(stock(&keep),26);assert!(stores::offers_for(&keep,HOLDER).unwrap().is_empty());assert_eq!(keep["society"]["people"][GIVER]["decision_counter"],count+1);assert!(keep["society"]["labor"]["claims"].get(GIVER).is_some());
    let mut w=world();let(id,_)=offer(&mut w);w["society"]["people"][HOLDER]["weights"]["store_food_reply_accept"]=json!(0);w["society"]["people"][HOLDER]["weights"]["store_food_reply_decline"]=json!(1);
    let fatigue=i(&w["society"]["frontier"]["parties"][FAMILY]["fatigue"]);let p=stores::prepare_reply(&w,&id,HOLDER).unwrap();assert_eq!(p.decision["chosen"],"decline");stores::reply(&mut w,&p).unwrap();assert_eq!(stock(&w),26);assert_eq!(w["society"]["frontier"]["parties"][FAMILY]["food"],0);assert_eq!(w["society"]["frontier"]["parties"][FAMILY]["fatigue"],fatigue+1);assert!(stores::offers_for(&w,HOLDER).unwrap().is_empty());
}
#[test]fn a_changed_stock_is_an_honest_paid_unmet_attempt_not_new_food_or_escrow(){
    let mut w=world();let(id,_)=offer(&mut w);let p=stores::prepare_reply(&w,&id,HOLDER).unwrap();
    // Adversarial current-state debit between preview and commit, with the same
    // physical outgoing ledger delta. This is not a fabricated positive history.
    let t=w["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|t|t["id"]==TOWN).unwrap();t["food_reserve"]=json!(6);t["ledger_transferred"]=json!(20);
    let support_before=support(&w);let receipt=stores::reply(&mut w,&p).unwrap();assert_eq!(stock(&w),6);assert_eq!(w["society"]["frontier"]["parties"][FAMILY]["food"],0);assert_eq!(support(&w),support_before);
    let rows=teros_simulation::chronicle::rows(&w["setting_history"]).unwrap();let event=rows.iter().find(|v|v["id"]==receipt).unwrap();assert_eq!(event["data"]["effects"]["outcome"],"unavailable");assert_eq!(event["data"]["effects"]["food_transferred"],0);assert_eq!(stores::offers_for(&w,HOLDER).unwrap().len(),1);
    assert!(w["society"]["labor"]["claims"].get(HOLDER).is_some());assert!(stores::load(&w).is_ok());assert!(stores::prepare_reply(&w,&id,HOLDER).is_err());
}
#[test]fn absent_invalid_or_overflowing_preferences_cannot_publish_or_spend_work(){
    let original=world();for value in [Value::Null,json!(0),json!(-1),json!("1"),json!(i64::MAX)]{
        let mut w=original.clone();let weights=w["society"]["people"][GIVER]["weights"].as_object_mut().unwrap();
        if value.is_null(){weights.remove("store_food_offer_offer");}else{weights.insert("store_food_offer_offer".into(),value.clone());}if value==json!(i64::MAX){weights.insert("store_food_offer_keep".into(),json!(1));}
        let before=w.clone();let e=stores::prepare_offer(&w,TOWN,GIVER,HOLDER).unwrap_err();assert_eq!(e,if value.is_null()||value==json!(0){stores::Error::NoPreference}else if value==json!(i64::MAX){stores::Error::Overflow}else{stores::Error::Proof});assert_eq!(w,before);
    }
}
#[test]fn forged_offer_terms_and_stale_source_choices_refuse_before_any_write(){
    let original=world();let intent=stores::prepare_offer(&original,TOWN,GIVER,HOLDER).unwrap();
    for change in ["quantity","actor","counter","control","owner","work"]{
        let mut w=original.clone();let mut p=intent.clone();match change{
            "quantity"=>p.terms.quantity=1000,"actor"=>p.terms.giver.id=HOLDER.into(),"counter"=>w["society"]["people"][GIVER]["decision_counter"]=json!(i(&w["society"]["people"][GIVER]["decision_counter"])+1),
            "control"=>w["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|t|t["id"]==TOWN).unwrap()["controller"]=json!("foreign"),
            "owner"=>w["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|t|t["id"]==TOWN).unwrap()["owner_household"]=json!("other"),
            _=>assert!(teros_simulation::residents::reserve_labor_in_state(&mut w["society"],94,"competing-work","other",TOWN,&[GIVER.into()])),
        }let before=w.clone();assert!(stores::publish(&mut w,&p).is_err(),"{change}");assert_eq!(w,before,"{change}");
    }
}
#[test]fn recipient_identity_rosters_travel_rest_death_and_work_are_rechecked(){
    let mut original=world();let(id,_)=offer(&mut original);
    let before=original.clone();assert!(stores::prepare_reply(&original,&id,"person/founder/8/1").is_err());assert_eq!(original,before);
    for change in ["travel","tired","dead","roster","work","counter"]{
        let mut w=original.clone();let intent=stores::prepare_reply(&w,&id,HOLDER).unwrap();match change{
            "travel"=>w["society"]["frontier"]["parties"][FAMILY]["travel"]=json!({"destination":[0,0]}),"tired"=>w["society"]["frontier"]["parties"][FAMILY]["fatigue"]=json!(6),
            "dead"=>w["society"]["people"][HOLDER]["alive"]=json!(false),"roster"=>w["society"]["people"]["person/founder/8/6"]["alive"]=json!(false),
            "work"=>assert!(teros_simulation::residents::reserve_labor_in_state(&mut w["society"],94,"busy","other",FAMILY,&[HOLDER.into()])),
            _=>w["society"]["people"][HOLDER]["decision_counter"]=json!(i(&w["society"]["people"][HOLDER]["decision_counter"])+1),
        }let before=w.clone();assert!(stores::reply(&mut w,&intent).is_err(),"{change}");assert_eq!(w,before,"{change}");
    }
}
#[test]fn current_source_stock_has_no_accessible_escrow_and_must_keep_its_resident_buffer(){
    let original=world();for food in [0,6]{let mut w=original.clone();w["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|t|t["id"]==TOWN).unwrap()["food_reserve"]=json!(food);let before=w.clone();assert_eq!(stores::prepare_offer(&w,TOWN,GIVER,HOLDER),Err(stores::Error::Unavailable));assert_eq!(w,before);}
    let mut w=original;let(id,_)=offer(&mut w);let after=stores::prepare_reply(&w,&id,HOLDER).unwrap();stores::reply(&mut w,&after).unwrap();assert_eq!(stock(&w),19);assert!(stock(&w)>=6);assert!(stores::prepare_reply(&w,&id,HOLDER).is_err());assert_eq!(stock(&w),19);
}
#[test]fn actual_later_revocation_closes_the_specific_permission_and_keeps_history(){
    let mut w=world();let(id,_)=offer(&mut w);scheduler::process_day(&mut w).unwrap();scheduler::process_job(&mut w).unwrap();assert_eq!(w["regional_graph"]["day_work"]["day"],95);assert_eq!(w["regional_graph"]["simulation_day"],94);
    let before=stock(&w);let p=stores::prepare_revoke(&w,&id,GIVER).unwrap();assert_eq!(p.decision["chosen"],"revoke");stores::revoke(&mut w,&p).unwrap();assert_eq!(stock(&w),before);assert!(stores::offers_for(&w,HOLDER).unwrap().is_empty());assert!(stores::load(&w).is_ok());
}
#[test]fn whole_owner_clone_reload_archive_and_actual_partial_jobs_keep_the_transfer(){
    let mut w=world();let(id,_)=offer(&mut w);let p=stores::prepare_reply(&w,&id,HOLDER).unwrap();stores::reply(&mut w,&p).unwrap();let expected=stores::load(&w).unwrap();w["setting_history"]["events"]=json!([]);assert_eq!(stores::load(&w).unwrap(),expected);
    let mut owner=NativeDocument::from_value(w);let mut copied=owner.clone();
    for o in [&mut owner,&mut copied]{o.with_world(|v|assert_eq!(stores::load(v).unwrap(),expected)).unwrap();}
    let bytes=serde_json::to_vec(&owner).unwrap();let mut reloaded=NativeDocument::read(bytes.as_slice()).unwrap();assert_world_eq(&serde_json::to_value(&reloaded).unwrap(),&serde_json::to_value(&owner).unwrap());
    let mut boundaries=0;
    for n in 0..5{
        let a=owner.with_world(|v|{let before=v["regional_graph"]["day_work"].clone();let job=scheduler::process_job(v).unwrap();assert_ne!(v["regional_graph"]["day_work"],before);job}).unwrap();
        let b=reloaded.with_world(scheduler::process_job).unwrap().unwrap();assert_eq!(a,b);boundaries+=1;
        if n%4==0{reloaded=NativeDocument::read(serde_json::to_vec(&reloaded).unwrap().as_slice()).unwrap();}
    }assert_eq!(boundaries,5);
    owner.with_world(|v|assert!(v["regional_graph"]["day_work"].is_object())).unwrap();assert_world_eq(&serde_json::to_value(&owner).unwrap(),&serde_json::to_value(&reloaded).unwrap());let errors=reloaded.with_world(scheduler::validate_checkpoint).unwrap();assert!(errors.is_empty(),"{errors:?}");
}
#[test]fn old_strict_aid_headers_explicitly_reject_the_new_declaration(){
    #[derive(serde::Deserialize)]#[serde(deny_unknown_fields)]#[allow(dead_code)]struct OldHeader{version:u32,world:String,started_day:i64,accounts_sha256:Option<String>,policy:Value}
    let mut w=world();assert!(serde_json::from_value::<OldHeader>(w["setting_history"]["food_aid_model"].clone()).is_ok());offer(&mut w);assert!(serde_json::from_value::<OldHeader>(w["setting_history"]["food_aid_model"].clone()).is_err());assert!(stores::load(&w).is_ok());
}
#[test]fn action_capacity_and_duplicate_leases_refuse_before_claims_or_declarations(){
    let original=world();let p=stores::prepare_offer(&original,TOWN,GIVER,HOLDER).unwrap();
    for duplicate in [true,false]{let mut w=original.clone();w["regional_graph"]["action_day"]=json!(94);w["regional_graph"]["committed_actions"]=json!({});
        if duplicate{w["regional_graph"]["committed_actions"][p.decision["id"].as_str().unwrap()]=json!(77);}else{for n in 0..teros_simulation::actions::receipt_limit(&w["regional_graph"]){w["regional_graph"]["committed_actions"][format!("busy/{n}")]=json!(1);}}
        let before=w.clone();assert!(stores::is_refusal(&stores::publish(&mut w,&p).unwrap_err()));assert_eq!(w,before);
    }
}
#[test]fn changing_balanced_accounts_or_declarations_cannot_mint_or_erase_store_transfers(){
    let mut original=world();let(id,_)=offer(&mut original);let p=stores::prepare_reply(&original,&id,HOLDER).unwrap();stores::reply(&mut original,&p).unwrap();
    for change in ["given","received","balanced_received","undeclared","anchor","foreign"]{
        let mut w=original.clone();match change{
            "given"=>w["regional_graph"]["sites"].as_array_mut().unwrap().iter_mut().find(|t|t["id"]==TOWN).unwrap()["store_aid_given_food"]=json!(8),
            "received"=>w["society"]["frontier"]["parties"][FAMILY]["ledger"]["store_aid_received_food"]=json!(8),
            "balanced_received"=>{let p=&mut w["society"]["frontier"]["parties"][FAMILY];p["food"]=json!(8);p["ledger"]["received_food"]=json!(8);p["ledger"]["store_aid_received_food"]=json!(8);},
            "undeclared"=>{w["society"]["food_aid"].as_object_mut().unwrap().remove("store_food");w["setting_history"]["food_aid_model"].as_object_mut().unwrap().remove("store_food");},
            "anchor"=>{w["society"]["food_aid"]["store_food"]["first_sequence"]=json!(1);w["setting_history"]["food_aid_model"]["store_food"]["first_sequence"]=json!(1);},
            _=>{w["society"]["food_aid"]["store_food"]["world"]=json!("foreign");w["setting_history"]["food_aid_model"]["store_food"]["world"]=json!("foreign");},
        }let before=w.clone();let e=stores::load(&w).unwrap_err();assert!(!stores::is_refusal(&e),"{change}: {e:?}");assert_eq!(w,before);
    }
}
fn repack(w:&mut Value,id:i64,change:impl FnOnce(&mut Value)){
    let h=&mut w["setting_history"];let position=i(&h["chronicle"]["index"][id.to_string()])as usize;let blocks=array(&h["chronicle"]["blocks"]).len();
    let mut rows=if position<blocks{teros_simulation::codec::decode(&h["chronicle"]["blocks"][position],64).unwrap()}else{array(&h["chronicle"]["tail"]).to_vec()};
    change(rows.iter_mut().find(|r|r["id"]==id).unwrap());
    if position<blocks{h["chronicle"]["blocks"][position]=teros_simulation::codec::pack(&rows).unwrap();}else{h["chronicle"]["tail_bytes"]=json!(rows.iter().map(|r|teros_simulation::codec::text(r).len()).sum::<usize>());h["chronicle"]["tail"]=json!(rows);}
}
#[test]fn real_warm_native_proofs_cannot_hide_modified_sources_deeds_or_delta_receipts(){
    use teros_simulation::validation_profile::{Report,Phase};
    let mut w=world();let(id,_)=offer(&mut w);let p=stores::prepare_reply(&w,&id,HOLDER).unwrap();let reply=stores::reply(&mut w,&p).unwrap();let rows=teros_simulation::chronicle::rows(&w["setting_history"]).unwrap();let parent=i(&rows.iter().find(|r|r["id"]==reply).unwrap()["data"]["store_food_event"]["source"]["id"]);w["setting_history"]["events"]=json!([]);
    for variant in ["parent","deed","delta","declaration"]{
        let mut doc=NativeDocument::from_value(w.clone());doc.with_world(|v|stores::load(v)).unwrap().unwrap();let mut report=Report::new(true);
        doc.with_world(|v|report.measure(Phase::Checkpoint,||stores::load(v))).unwrap().unwrap().unwrap();assert!(i(&report.finish()["phases"]["checkpoint"]["counters"]["archive.reused_blocks"])>0);
        doc.with_world(|v|match variant{
            "parent"=>repack(v,parent,|r|r["data"]["unknown_extension"]=json!("changed")),
            "deed"=>repack(v,2050,|r|r["data"]["unknown_extension"]=json!("changed")),
            "delta"=>repack(v,reply,|r|r["data"]["store_food_event"]["change"]["source_after"]["food"]=json!(999)),
            _=>{v["society"]["food_aid"]["store_food"]["first_sequence"]=json!(1);v["setting_history"]["food_aid_model"]["store_food"]["first_sequence"]=json!(1);},
        }).unwrap();let error=doc.with_world(|v|stores::load(v)).unwrap().unwrap_err();assert!(!stores::is_refusal(&error),"{variant}: {error:?}");
    }
}
#[test]fn new_ledger_world_is_readable_by_current_cli_and_partial_resume_preserves_it(){
    use std::{fs,process::Command};
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("store-food-cli-{}",std::process::id()));fs::create_dir_all(&root).unwrap();
    let mut w=world();let(id,_)=offer(&mut w);let p=stores::prepare_reply(&w,&id,HOLDER).unwrap();stores::reply(&mut w,&p).unwrap();let owner=NativeDocument::from_value(w.clone());let input=root.join("gift-world.json");let partial=root.join("partial.json");let output=root.join("day94.json");fs::write(&input,serde_json::to_vec(&owner).unwrap()).unwrap();
    let run=|args:Vec<String>|{let out=Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap();assert!(out.status.success(),"{}",String::from_utf8_lossy(&out.stderr));};
    run(vec!["validate".into(),format!("--input={}",input.display())]);run(vec!["step".into(),format!("--input={}",input.display()),"--jobs=5".into(),format!("--output={}",partial.display())]);
    let mut doc=NativeDocument::read(fs::File::open(&partial).unwrap()).unwrap();doc.with_world(|v|{assert_eq!(v["regional_graph"]["day_work"]["day"],94);assert!(scheduler::validate_checkpoint(v).is_empty());}).unwrap();
    run(vec!["advance".into(),format!("--input={}",partial.display()),"--days=1".into(),format!("--output={}",output.display())]);run(vec!["validate".into(),format!("--input={}",output.display())]);
    scheduler::process_day(&mut w).unwrap();w["simulated_through_day"]=json!(94);let actual=NativeDocument::read(fs::File::open(&output).unwrap()).unwrap();assert_world_eq(&serde_json::to_value(&actual).unwrap(),&w);
    eprintln!("STORE_FOOD_CLI artifacts={}",root.display());
}

// Report the first differing field, never dump a complete multi-megabyte world.
fn assert_world_eq(a:&Value,b:&Value){
    // Native reads normalize integral JSON floats at the existing wire boundary.
    // Compare every field using that same numeric contract, not selected ledgers.
    let a=teros_simulation::util::canonical(a);let b=teros_simulation::util::canonical(b);
    let(a,b)=(&a,&b);
    fn difference(a:&Value,b:&Value,path:&str)->Option<String>{
        if a==b{return None;}match(a,b){
            (Value::Object(a),Value::Object(b))=>{for key in a.keys().chain(b.keys()){if let Some(d)=difference(a.get(key).unwrap_or(&Value::Null),b.get(key).unwrap_or(&Value::Null),&format!("{path}/{key}")){return Some(d);}}},
            (Value::Array(a),Value::Array(b))if a.len()==b.len()=>{for(n,(a,b))in a.iter().zip(b).enumerate(){if let Some(d)=difference(a,b,&format!("{path}/{n}")){return Some(d);}}},_=>{}
        }Some(format!("{path}: left={} right={}",a.to_string().chars().take(160).collect::<String>(),b.to_string().chars().take(160).collect::<String>()))
    }assert!(a==b,"{}",difference(a,b,"").unwrap_or_default());
}
#[test]fn completed_days_and_closed_ledger_phases_cannot_start_or_complete_transfers(){
    let w=source_world();assert_eq!(stores::prepare_offer(&w,TOWN,GIVER,HOLDER),Err(stores::Error::Frame));
    let mut w=world();let(id,_)=offer(&mut w);let intent=stores::prepare_reply(&w,&id,HOLDER).unwrap();
    for _ in 0..1000{if w["regional_graph"]["day_work"]["stage"]==25{break;}scheduler::process_job(&mut w).unwrap();}
    assert_eq!(w["regional_graph"]["day_work"]["stage"],25);let before=w.clone();
    assert_eq!(stores::reply(&mut w,&intent),Err(stores::Error::Unavailable));assert_world_eq(&w,&before);
}

#[test]fn real_monthly_close_preserves_the_transfer_and_its_original_meal_evidence(){
    let mut w=world();let(id,_)=offer(&mut w);let p=stores::prepare_reply(&w,&id,HOLDER).unwrap();stores::reply(&mut w,&p).unwrap();
    while i(&w["regional_graph"]["simulation_day"])<120{scheduler::process_day(&mut w).unwrap();}
    assert!(stores::load(&w).is_ok());let errors=scheduler::validate_checkpoint(&mut w);assert!(errors.is_empty(),"{errors:?}");
    let rows=teros_simulation::chronicle::rows(&w["setting_history"]).unwrap();
    let closing=rows.iter().find(|r|r["domain"]=="settlement"&&r["kind"]=="food_balance"&&r["subject"]==TOWN&&r["data"]["period"]==3).unwrap();let d=&closing["data"];
    assert!(i(&d["transferred"])>=7);assert_eq!(i(&d["opening"])+i(&d["harvested"])+i(&d["received"])-i(&d["consumed"])-i(&d["spoiled"])-i(&d["transferred"]),i(&d["closing"]));
    assert!(array(&d["action_receipts"]).iter().any(|r|r["day"]==94&&r["food_consumed"]==3));
    let mut doc=NativeDocument::read(serde_json::to_vec(&NativeDocument::from_value(w.clone())).unwrap().as_slice()).unwrap();
    doc.with_world(|v|{stores::load(v).unwrap();let errors=scheduler::validate_checkpoint(v);assert!(errors.is_empty(),"{errors:?}");}).unwrap();assert_world_eq(&serde_json::to_value(&doc).unwrap(),&w);
}
