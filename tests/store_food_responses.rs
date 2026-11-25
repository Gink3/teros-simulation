//! Complete saved-world automatic responses. No source stocks/old weights or
//! identities are changed to create the natural history.
use serde_json::{json,Value};
use teros_simulation::{native_document::NativeDocument,residents::food_aid::{stores,requests},scheduler,util::{array,i,canonical}};
fn source()->NativeDocument{
    use std::io::Read;let mut bytes=Vec::new();flate2::read::GzDecoder::new(&include_bytes!("fixtures/store-food-natural-90.json.gz")[..]).read_to_end(&mut bytes).unwrap();
    assert_eq!(teros_simulation::codec::digest(&bytes),"e0d161f57de1ae2065939b9c6beff57217f4ce744ee455d5e886f3ecc159f345");NativeDocument::read(bytes.as_slice()).unwrap()
}
fn rows(w:&Value)->Vec<Value>{teros_simulation::chronicle::rows(&w["setting_history"]).unwrap()}
#[test]fn activation_is_explicit_idempotent_nonphysical_and_rejects_partial_or_broken_dependencies(){
    let mut doc=source();doc.with_world(|w|{
        let old=w.clone();stores::policy::enable(w).unwrap();let enabled=w.clone();assert!(stores::policy::enabled(w));assert!(stores::load(w).is_ok());assert!(scheduler::validate_checkpoint(w).is_empty());
        stores::policy::enable(w).unwrap();assert_eq!(w,&enabled);
        w["society"]["food_aid"].as_object_mut().unwrap().remove("store_food");w["setting_history"]["food_aid_model"].as_object_mut().unwrap().remove("store_food");w["generation_settings"].as_object_mut().unwrap().remove("store_food_responses");assert_eq!(w,&old);
        scheduler::process_job(w).unwrap();let old=w.clone();assert!(stores::policy::enable(w).is_err());assert_eq!(w,&old);
    }).unwrap();
    let mut doc=source();doc.with_world(|w|{w["society"].as_object_mut().unwrap().remove("food_requests");let before=w.clone();assert!(stores::policy::enable(w).is_err());assert_eq!(w,&before);}).unwrap();
}
#[test]fn generation_requires_explicit_dependencies_and_can_initialize_an_empty_automatic_ledger(){
    let options=json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,"biome":"forest","initialization":"settlers","settler-parties":16,"arrival-layout":"clustered","food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1","founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1","food-aid":"household_food_aid_v1","food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1,"food-requests":"household_food_requests_v1","food-request-days":1,"store-food-responses":stores::policy::MODEL});
    let mut w=teros_simulation::geography::generate(&options).unwrap();scheduler::initialize(&mut w).unwrap();assert!(stores::policy::enabled(&w));assert!(stores::load(&w).is_ok());assert!(scheduler::validate_checkpoint(&mut w).is_empty());
    let before=w.clone();scheduler::initialize(&mut w).unwrap();assert_eq!(w,before);
    for key in ["food-requests","food-aid"]{let mut bad=options.clone();bad.as_object_mut().unwrap().remove(key);assert!(teros_simulation::geography::generate(&bad).is_err());}
}
#[test]fn unmodified_residents_make_real_requests_and_independent_store_decisions(){
    let mut doc=source();doc.with_world(|w|stores::policy::enable(w)).unwrap().unwrap();
    for _ in 0..20{doc.with_world(scheduler::process_day).unwrap().unwrap();}
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("store-responses-natural-{}",std::process::id()));std::fs::create_dir_all(&root).unwrap();std::fs::write(root.join("day110.json"),serde_json::to_vec(&doc).unwrap()).unwrap();
    doc.with_world(|w|{
        let errors=scheduler::validate_checkpoint(w);assert!(errors.is_empty(),"{errors:?}");stores::load(w).unwrap();let all=rows(w);
        let store_contacts=all.iter().filter(|r|r["kind"]=="food_request_heard"&&r["data"]["request_event"]["change"]["value"]["contact"]["rule"]==requests::communication::STORE_RULE).count();
        let actions:Vec<_>=all.iter().filter(|r|r["data"]["settlement_food_delivery"]==stores::MODEL).collect();let delivered: i64=actions.iter().map(|r|i(&r["data"]["effects"]["food_transferred"])).sum();
        eprintln!("NATURAL_STORE_RESPONSES day={} contacts={} paid_actions={} food={}",w["regional_graph"]["simulation_day"],store_contacts,actions.len(),delivered);
        assert!(store_contacts>0);assert!(!actions.is_empty());assert_eq!(stores::summary(w).unwrap()["food_delivered"],delivered);
        for row in actions{assert!(row["data"]["attribution"]["actor_name"].as_str().is_some_and(|s|!s.is_empty()));}
    }).unwrap();
}
#[test]fn malformed_automatic_metadata_fails_before_any_job_or_repairs(){
    let mut original=source();original.with_world(stores::policy::enable).unwrap().unwrap();
        for change in ["settings","model","header","future","anchor","pending_baseline"]{
            let mut doc=original.clone();doc.with_world(|w|{match change{
                "settings"=>{w["generation_settings"].as_object_mut().unwrap().remove("store_food_responses");},
                "model"=>w["generation_settings"]["store_food_responses"]["model"]=json!("future"),
                "header"=>{w["setting_history"]["food_aid_model"]["store_food"].as_object_mut().unwrap().remove("automatic");},
                "pending_baseline"=>{scheduler::process_job(w).unwrap();for root in [["society","food_aid"],["setting_history","food_aid_model"]]{w[root[0]][root[1]]["store_food"]["started_day"]=json!(91);w[root[0]][root[1]]["store_food"]["automatic"]["started_day"]=json!(91);}},
                "future"=>{w["society"]["food_aid"]["store_food"]["automatic"]["started_day"]=json!(91);w["setting_history"]["food_aid_model"]["store_food"]["automatic"]["started_day"]=json!(91);},
                _=>{w["society"]["food_aid"]["store_food"]["automatic"]["sequence"]=json!(i64::MAX);w["setting_history"]["food_aid_model"]["store_food"]["automatic"]["sequence"]=json!(i64::MAX);},
            }let before=w.clone();assert!(scheduler::process_job(w).is_err(),"{change}");assert_eq!(w,&before,"{change}");assert!(stores::policy::enable(w).is_err(),"{change}");assert_eq!(w,&before,"{change}");
            }).unwrap();
        }
}

#[test]fn configured_new_preferences_dispatch_real_delivery_and_complete_cli_partial_continuation(){
    use std::{fs,process::Command};
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("store-responses-configured-{}",std::process::id()));fs::create_dir_all(&root).unwrap();
    let mut doc=source();doc.with_world(|w|{
        stores::policy::enable(w).unwrap();
        // Controlled per-action preferences exercise the entered branch. The
        // natural control above is separate; no stock, old work/forage weights,
        // dates, identities, claims or rules are edited here.
        for id in ["person/founder/8/0","person/founder/8/1"]{
            let weights=&mut w["society"]["people"][id]["weights"];weights[requests::ACTION]=json!(100_000);weights["store_food_reply_accept"]=json!(1);weights["store_food_reply_decline"]=json!(0);
        }
        for id in ["person/founder/11/0","person/founder/11/1"]{let weights=&mut w["society"]["people"][id]["weights"];weights["store_food_offer_offer"]=json!(1);weights["store_food_offer_keep"]=json!(0);}
    }).unwrap();
    let mut checked_live=false;
    for _ in 0..10{
        loop{
            let done=doc.with_world(scheduler::process_job).unwrap().unwrap().is_some();
            if !checked_live{doc.with_world(|w|{
                if w["regional_graph"]["day_work"]["stage"]!=21{return;}
                let all=rows(w);let actual=all.iter().find(|r|r["data"]["settlement_food_delivery"]==stores::MODEL&&r["kind"]=="store_food_offer"&&r["data"]["store_food_event"]["change"]["intent"]["decision"]["chosen"]=="offer");
                if let Some(row)=actual{
                    let t:stores::Terms=serde_json::from_value(row["data"]["store_food_event"]["change"]["intent"]["terms"].clone()).unwrap();let h=t.request.as_ref().unwrap();
                    assert_eq!(stores::prepare_response(w,&t.owner.store,&t.giver.id,h),Err(stores::Error::Closed));
                    let before=w.clone();let mut fake=h.clone();fake.receipt+=1;assert_eq!(stores::prepare_response(w,&t.owner.store,&t.giver.id,&fake),Err(stores::Error::Unavailable));assert_eq!(w,&before);
                    let mut fake=h.clone();fake.publication.need.quantity+=1;assert_eq!(stores::prepare_response(w,&t.owner.store,&t.giver.id,&fake),Err(stores::Error::Unavailable));assert_eq!(w,&before);
                    let views=stores::offers_for(w,&t.holder.id).unwrap();assert!(views.iter().any(|v|v["terms"]["request"]["publication"]==h.publication.receipt));checked_live=true;
                }
            }).unwrap();}
            if done{break;}
        }
    }
    fs::write(root.join("day100.json"),serde_json::to_vec(&doc).unwrap()).unwrap();assert!(checked_live);
    doc.with_world(|w|{
        let errors=scheduler::validate_checkpoint(w);assert!(errors.is_empty(),"{errors:?}");let summary=stores::summary(w).unwrap();assert!(i(&summary["food_delivered"])>0,"{summary}");
        let p=&w["society"]["frontier"]["parties"]["founders/8"];assert!(i(&p["ledger"]["store_aid_received_food"])>0);
        eprintln!("CONFIGURED_STORE_RESPONSES {summary}");
    }).unwrap();
    let input=root.join("day100.json");let partial=root.join("partial.json");let final_path=root.join("day101.json");let profile=root.join("profile.json");
    let run=|args:Vec<String>|{let out=Command::new(env!("CARGO_BIN_EXE_teros-simulation")).args(args).output().unwrap();assert!(out.status.success(),"{}",String::from_utf8_lossy(&out.stderr));};
    run(vec!["validate".into(),format!("--input={}",input.display())]);
    run(vec!["step".into(),format!("--input={}",input.display()),"--jobs=10".into(),format!("--output={}",partial.display())]);
    let mut pending=NativeDocument::read(fs::File::open(&partial).unwrap()).unwrap();pending.with_world(|w|{assert_eq!(w["regional_graph"]["day_work"]["day"],101);assert!(scheduler::validate_checkpoint(w).is_empty());}).unwrap();
    run(vec!["advance".into(),format!("--input={}",partial.display()),"--days=1".into(),format!("--output={}",final_path.display()),format!("--profile-output={}",profile.display()),"--profile-functions".into(),"--profile-stages".into()]);
    let mut ordinary=serde_json::to_value(&doc).unwrap();scheduler::process_day(&mut ordinary).unwrap();ordinary["simulated_through_day"]=json!(101);ordinary["regional_wildlife_version"]=json!(1);
    doc.with_world(scheduler::process_day).unwrap().unwrap();doc.with_world(|w|{w["simulated_through_day"]=json!(101);w["regional_wildlife_version"]=json!(1);}).unwrap();
    let actual=NativeDocument::read(fs::File::open(&final_path).unwrap()).unwrap();let a=canonical(&serde_json::to_value(&actual).unwrap());let b=canonical(&serde_json::to_value(&doc).unwrap());assert!(a==b,"CLI and native complete export differ");assert!(a==canonical(&ordinary),"Ordinary and native complete export differ");
    let p:Value=serde_json::from_slice(&fs::read(profile).unwrap()).unwrap();assert_eq!(p["models"]["store_food_responses"]["model"],stores::policy::MODEL);assert!(p["functions"]["counters"]["store_food.response_pass.begins"].as_i64().is_some_and(|n|n==2));
}

#[test]fn a_later_activation_preserves_earlier_explicit_delivery_receipts(){
    let mut doc=source();let mut reached=false;for _ in 0..1500{let yes=doc.with_world(|w|{if w["regional_graph"]["day_work"]["day"]==94&&w["regional_graph"]["day_work"]["stage"]==8{return true;}scheduler::process_job(w).unwrap();false}).unwrap();if yes{reached=true;break;}}assert!(reached);
    doc.with_world(|w|{
        let giver="person/founder/11/0";let holder="person/founder/8/0";
        w["society"]["people"][giver]["weights"]["store_food_offer_offer"]=json!(1);w["society"]["people"][holder]["weights"]["store_food_reply_accept"]=json!(1);
        let p=stores::prepare_offer(w,"settlement/6/7",giver,holder).unwrap();let id=p.terms.id.clone();stores::publish(w,&p).unwrap();let p=stores::prepare_reply(w,&id,holder).unwrap();stores::reply(w,&p).unwrap();
        scheduler::process_day(w).unwrap();scheduler::process_day(w).unwrap();assert_eq!(w["regional_graph"]["simulation_day"],95);let before=rows(w);let anchor=w["society"]["food_aid"]["store_food"]["first_sequence"].clone();
        stores::policy::enable(w).unwrap();assert_eq!(rows(w),before);assert_eq!(w["society"]["food_aid"]["store_food"]["first_sequence"],anchor);stores::load(w).unwrap();let e=scheduler::validate_checkpoint(w);assert!(e.is_empty(),"{e:?}");
    }).unwrap();
    let mut cold=NativeDocument::read(serde_json::to_vec(&doc).unwrap().as_slice()).unwrap();cold.with_world(|w|{stores::load(w).unwrap();scheduler::process_day(w).unwrap();assert!(scheduler::validate_checkpoint(w).is_empty());}).unwrap();
}

#[test]fn settled_contacts_use_public_presence_and_never_private_stock_preferences_or_work(){
    fn enter(doc:&mut NativeDocument){for _ in 0..1000{let ready=doc.with_world(|w|{if w["regional_graph"]["day_work"]["day"]==91&&w["regional_graph"]["day_work"]["stage"]==20{return true;}scheduler::process_job(w).unwrap();false}).unwrap();if ready{return;}}panic!("source did not reach the encounter phase");}
    let mut original=source();original.with_world(stores::policy::enable).unwrap().unwrap();enter(&mut original);
    let contact=original.with_world(|w|requests::communication::observe(w,"founders/8","person/founder/8/0","person/founder/11/0",91)).unwrap().unwrap();
    for change in ["stock","need","preferences","claims","dead","child","away"]{
        let mut doc=original.clone();doc.with_world(|w|{
            let town=array(&w["regional_graph"]["sites"]).iter().position(|t|t["id"]=="settlement/6/7").unwrap();
            // Adversarial observer inputs only, never calibrated positive worlds.
            match change{
                "stock"=>w["regional_graph"]["sites"][town]["food_reserve"]=json!(0),
                "need"=>{w["society"]["frontier"]["parties"]["founders/11"]["food"]=json!(9999);w["society"]["frontier"]["parties"]["founders/11"]["fatigue"]=json!(6);},
                "preferences"=>w["society"]["people"]["person/founder/11/0"]["weights"]=json!({"contribute":0,"family":99999}),
                "claims"=>{w["society"]["labor"]["day"]=json!(91);w["society"]["labor"]["claims"]["person/founder/11/0"]=json!("already-working");},
                "dead"=>w["society"]["people"]["person/founder/11/0"]["alive"]=json!(false),
                "child"=>{},_=>w["society"]["people"]["person/founder/11/0"]["location"]=json!("away"),
            }
            let before=w.clone();let listener=if change=="child"{"person/founder/11/2"}else{"person/founder/11/0"};
            let result=requests::communication::observe(w,"founders/8","person/founder/8/0",listener,91);
            if ["dead","child","away"].contains(&change){assert_eq!(result,Err(requests::communication::Error::Unavailable));}else{assert_eq!(result,Ok(contact.clone()));}assert_eq!(w,&before);
        }).unwrap();
    }
    let mut disabled=source();enter(&mut disabled);disabled.with_world(|w|{let before=w.clone();assert_eq!(requests::communication::observe(w,"founders/8","person/founder/8/0","person/founder/11/0",91),Err(requests::communication::Error::Unavailable));assert_eq!(w,&before);}).unwrap();
}
