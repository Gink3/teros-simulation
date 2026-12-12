use super::*;
fn next_open(w:&mut Value){crate::scheduler::process_day(w).unwrap();crate::scheduler::process_job(w).unwrap();assert_eq!(w["regional_graph"]["day_work"]["stage"],1);}
fn grant(self_known:bool)->(Value,String,String){
    let(mut w,site,_)=super::super::tests::funded();next_open(&mut w);
    let a=food_authority::observe(&w,&site).unwrap();let d=day(&w).unwrap();
    let voters:Vec<_>=a.electorate.iter().filter(|m|crate::residents::worker_available_in_state(&w["society"],&m.id,&site,d,food_grants::ACTION)).take(a.required).map(|m|m.id.clone()).collect();
    assert_eq!(voters.len(),a.required,"source voters are not available after real day open");let closer=voters.last().unwrap().clone();
    let recipient=if self_known{closer.clone()}else{
        w["society"]["people"].as_object().unwrap().iter().find(|(id,p)|**id!=closer&&p["alive"]==true&&p["location"]==site&&d-p["born_day"].as_i64().unwrap()>=16*365).map(|(id,_)|id.clone()).expect("another actual adult beneficiary")
    };
    let p=food_grants::draft_issue(&w,&site,&recipient,2,(d+10).min(a.term_end)).unwrap();
    for id in voters{
        for(k,n)in [("approve",1),("refuse",0),("abstain",0)]{w["society"]["people"][&id]["weights"][format!("food_grant_{k}")]=json!(n);}
        let vote=food_grants::prepare_vote(&w,&p,&id).unwrap();food_grants::cast(&mut w,&vote).unwrap();
    }
    assert_eq!(food_grants::load(&w).unwrap().outcome(&p.id),Ok(food_grants::Outcome::Allowed));
    w["society"]["people"][&recipient]["weights"]["public_food_accept"]=json!(1);w["society"]["people"][&recipient]["weights"]["public_food_decline"]=json!(0);
    next_open(&mut w);(w,p.id,recipient)
}
#[test]fn actual_self_known_allowance_moves_only_public_food_and_consumes_its_cap(){
    let(mut w,g,actor)=grant(true);let before=w.clone();let intent=prepare(&w,&g,1).unwrap();assert_eq!(w,before);
    let source=intent.pool.clone();let receiver_before=intent.receiver.clone();let id=receive(&mut w,&intent).unwrap();assert!(id>intent.approval);
    let b=load(&w).unwrap();assert_eq!(b.pools[&source.polity].food,source.food-1);assert_eq!(b.pools[&source.polity].released,source.released+1);assert_eq!(b.used[&g],1);assert_eq!(b.received[&receiver_before.key()],1);
    assert_eq!(w["society"]["people"][&actor]["reproductive"],before["society"]["people"][&actor]["reproductive"]);
    assert_eq!(w["society"]["people"][&actor]["decision_counter"].as_i64(),before["society"]["people"][&actor]["decision_counter"].as_i64().map(|n|n+1));
    assert_eq!(w["society"]["labor"]["claims"][&actor],intent.decision["id"]);
    next_open(&mut w);let p=prepare(&w,&g,1).unwrap();receive(&mut w,&p).unwrap();assert_eq!(load(&w).unwrap().used[&g],2);
    next_open(&mut w);let before=w.clone();assert_eq!(prepare(&w,&g,1),Err(Error::Unavailable));assert_eq!(w,before);
}
#[test]fn original_addressed_hearing_precedes_independent_acceptance(){
    let(mut w,g,actor)=grant(false);let before=w.clone();assert_eq!(prepare(&w,&g,1),Err(Error::Unavailable));assert_eq!(w,before);
    let grants=food_grants::load(&w).unwrap();let a=grants.current_approval(&w,&g).unwrap();
    w["society"]["people"][&a.closer.id]["weights"]["food_grant_notice_tell"]=json!(1);w["society"]["people"][&a.closer.id]["weights"]["food_grant_notice_withhold"]=json!(0);
    let notice=food_notices::prepare(&w,&g).unwrap();let hearing=food_notices::deliver(&mut w,&notice).unwrap();
    let p=prepare(&w,&g,1).unwrap();assert_eq!(p.knowledge,hearing);assert_eq!(p.actor.id,actor);receive(&mut w,&p).unwrap();load(&w).unwrap();
}
#[test]fn declining_is_a_paid_choice_without_food_or_cap_consumption(){
    let(mut w,g,actor)=grant(true);w["society"]["people"][&actor]["weights"]["public_food_accept"]=json!(0);w["society"]["people"][&actor]["weights"]["public_food_decline"]=json!(1);
    let before=w.clone();let p=prepare(&w,&g,1).unwrap();assert_eq!(p.decision["chosen"],"decline");receive(&mut w,&p).unwrap();
    assert_eq!(w["regional_graph"]["sites"],before["regional_graph"]["sites"]);assert_eq!(w["society"]["institutions"]["food_stores"],before["society"]["institutions"]["food_stores"]);
    assert_eq!(*load(&w).unwrap().used.get(&g).unwrap_or(&0),0);assert_eq!(w["society"]["labor"]["claims"][&actor],p.decision["id"]);
}
#[test]fn stale_terms_missing_preferences_and_unbalanced_stock_refuse_without_spending_work(){
    let(w,g,actor)=grant(true);let p=prepare(&w,&g,1).unwrap();
    let mut stale=w.clone();stale["society"]["people"][&actor]["decision_counter"]=json!(number(&stale["society"]["people"][&actor]["decision_counter"]).unwrap()+1);let before=stale.clone();assert_eq!(receive(&mut stale,&p),Err(Error::Stale));assert_eq!(stale,before);
    let mut no=w.clone();no["society"]["people"][&actor]["weights"].as_object_mut().unwrap().remove("public_food_accept");no["society"]["people"][&actor]["weights"].as_object_mut().unwrap().remove("public_food_decline");let before=no.clone();assert_eq!(prepare(&no,&g,1),Err(Error::NoPreference));assert_eq!(no,before);
    let mut bad=w.clone();let n=array(&bad["regional_graph"]["sites"]).iter().position(|t|t["id"]==p.proposal.authority.settlement).unwrap();let q=number(&bad["regional_graph"]["sites"][n]["food_reserve"]).unwrap();bad["regional_graph"]["sites"][n]["food_reserve"]=json!(q+1);let before=bad.clone();assert!(prepare(&bad,&g,1).is_err());assert_eq!(bad,before);
}
#[test]fn complete_native_partial_reload_and_later_real_meal_match_ordinary(){
    use crate::native_document::NativeDocument;
    let(mut plain,g,_)=grant(true);let d=day(&plain).unwrap();let mut native=NativeDocument::from_value(plain.clone());
    let artifacts=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build").join(format!("public-food-delivery-{}",std::process::id()));std::fs::create_dir_all(&artifacts).unwrap();
    std::fs::write(artifacts.join("before-delivery.json"),serde_json::to_vec(&native).unwrap()).unwrap();
    let p=prepare(&plain,&g,1).unwrap();receive(&mut plain,&p).unwrap();
    native.with_world(|w|{let p=prepare(w,&g,1).unwrap();receive(w,&p).unwrap();}).unwrap();
    std::fs::write(artifacts.join("after-delivery.json"),serde_json::to_vec(&native).unwrap()).unwrap();
    // Save after a real subsequent atomic job, before ordinary subsistence.
    crate::scheduler::process_job(&mut plain).unwrap();native.with_world(crate::scheduler::process_job).unwrap().unwrap();
    let mut reload=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();
    for _ in 0..4{crate::scheduler::process_day(&mut plain).unwrap();native.with_world(crate::scheduler::process_day).unwrap().unwrap();reload.with_world(crate::scheduler::process_day).unwrap().unwrap();}
    assert_eq!(canonical(&plain),canonical(&serde_json::to_value(&native).unwrap()));assert_eq!(canonical(&plain),canonical(&serde_json::to_value(&reload).unwrap()));
    let b=load(&plain).unwrap();assert_eq!(b.used[&g],1);
    let t=town(&plain,&p.proposal.authority.settlement).unwrap();assert!(array(&t["food_action_window"]).iter().any(|r|r["day"]==d&&r["action"]=="settlement_food_day"&&r["food_consumed"].as_i64().is_some_and(|n|n>0)));
    assert_eq!(t["public_food_received"],1);assert!(crate::chronicle::validate(&plain["setting_history"],day(&plain).unwrap()*crate::DAY).is_empty());
    std::fs::write(artifacts.join("after-four-real-days.json"),serde_json::to_vec(&native).unwrap()).unwrap();
    std::fs::write(artifacts.join("summary.json"),serde_json::to_vec_pretty(&json!({"grant":g,"start_pending_day":d,"completed_day":plain["regional_graph"]["simulation_day"],"native_plain_partial_equal":true,"fixture_lacks_standalone_cli_envelope":true})).unwrap()).unwrap();
    eprintln!("PUBLIC_FOOD_DELIVERY_SNAPSHOTS={}",artifacts.display());
}
#[test]fn actual_later_revocation_blocks_new_receipts_without_erasing_old_delivery(){
    let(mut w,g,_)=grant(true);let p=prepare(&w,&g,1).unwrap();receive(&mut w,&p).unwrap();next_open(&mut w);
    let a=food_authority::observe(&w,&p.authority.settlement).unwrap();let d=day(&w).unwrap();let revoke=food_grants::draft_revoke(&w,&g,(d+5).min(a.term_end)).unwrap();
    for voter in a.electorate.iter().take(a.required){
        for(k,n)in [("approve",1),("refuse",0),("abstain",0)]{w["society"]["people"][&voter.id]["weights"][format!("food_grant_revoke_{k}")]=json!(n);}
        let vote=food_grants::prepare_vote(&w,&revoke,&voter.id).unwrap();food_grants::cast(&mut w,&vote).unwrap();
    }
    let before=w.clone();assert!(matches!(prepare(&w,&g,1),Err(Error::Grant(food_grants::Error::Closed))));assert_eq!(w,before);assert_eq!(load(&w).unwrap().used[&g],1);
    let mut cold=crate::native_document::NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();cold.with_world(|v|{assert_eq!(load(v).unwrap().used[&g],1);}).unwrap();
}
#[test]fn expired_delivery_survives_actual_monthly_close_without_reusing_its_allowance(){
    let(mut w,g,_)=grant(true);let p=prepare(&w,&g,1).unwrap();receive(&mut w,&p).unwrap();
    while w["regional_graph"]["simulation_day"].as_i64().unwrap()<100{crate::scheduler::process_day(&mut w).unwrap();}
    let t=town(&w,&p.authority.settlement).unwrap();assert_eq!(t["ledger_period"],3);assert_eq!(t["public_food_received"],1);
    assert!(food_grants::Book::allowances(&w).unwrap().iter().all(|v|v["grant"]["id"]!=g));
    let before=w.clone();assert!(prepare(&w,&g,1).is_err());assert_eq!(w,before);assert_eq!(load(&w).unwrap().used[&g],1);
}
#[test]fn forged_accounts_and_missing_or_unknown_delivery_contracts_fail_replay(){
    let(mut w,g,_)=grant(true);let p=prepare(&w,&g,1).unwrap();receive(&mut w,&p).unwrap();
    for change in ["missing","unknown","future","anchor","pool","received"]{let mut bad=w.clone();match change{
        "missing"=>{bad["setting_history"]["municipal_food_grants_model"][FIELD].as_object_mut().unwrap().remove("delivery");},
        "unknown"=>bad["setting_history"]["municipal_food_grants_model"][FIELD]["delivery"]["model"]=json!("unknown"),
        "future"=>bad["setting_history"]["municipal_food_grants_model"][FIELD]["delivery"]["started_day"]=json!(1000000),
        "anchor"=>bad["setting_history"]["municipal_food_grants_model"][FIELD]["delivery"]["first_sequence"]=json!(1),
        "pool"=>{let q=number(&bad["society"]["institutions"]["food_stores"][&p.pool.polity]["food"]).unwrap();let n=number(&bad["society"]["institutions"]["food_stores"][&p.pool.polity]["donated"]).unwrap();bad["society"]["institutions"]["food_stores"][&p.pool.polity]["food"]=json!(q+1);bad["society"]["institutions"]["food_stores"][&p.pool.polity]["donated"]=json!(n+1);},
        _=>{let n=array(&bad["regional_graph"]["sites"]).iter().position(|t|t["id"]==p.authority.settlement).unwrap();bad["regional_graph"]["sites"][n]["public_food_received"]=json!(2);},
    }assert!(load(&bad).is_err(),"{change}");}
}
#[test]fn another_actual_paid_vote_prevents_double_spending_receiving_work(){
    let(mut w,g,actor)=grant(true);let p=prepare(&w,&g,1).unwrap();let d=day(&w).unwrap();
    let other=food_grants::draft_issue(&w,&p.authority.settlement,&actor,1,(d+5).min(p.authority.term_end)).unwrap();
    let vote=food_grants::prepare_vote(&w,&other,&actor).unwrap();food_grants::cast(&mut w,&vote).unwrap();
    let before=w.clone();let refusal=receive(&mut w,&p).unwrap_err();assert!(is_refusal(&refusal),"{refusal:?}");assert_eq!(w,before);
}
#[test]fn optional_function_and_caller_profiling_keeps_complete_state_and_choices_identical(){
    let(w,g,_)=grant(true);let mut unmeasured=w.clone();let mut measured=w;
    let p=prepare(&unmeasured,&g,1).unwrap();receive(&mut unmeasured,&p).unwrap();
    let run=crate::profiling::Session::start_with_callers(true).unwrap();
    let p=prepare(&measured,&g,1).unwrap();receive(&mut measured,&p).unwrap();let report=run.finish();
    assert_eq!(crate::codec::digest(&serde_json::to_vec(&unmeasured).unwrap()),crate::codec::digest(&serde_json::to_vec(&measured).unwrap()));
    assert!(report["components"]["public_food.delivery.prepare"]["calls"].as_u64().is_some_and(|n|n>0));assert_eq!(report["components"]["public_food.delivery.commit"]["calls"],1);
    assert_eq!(report["counters"]["public_food.delivery.choices_executed"],1);assert_eq!(report["counters"]["public_food.delivery.units_received"],1);assert_eq!(report["counters"]["public_food.delivery.declined"],0);assert!(report["callers"].is_object());
}
#[test]fn repacked_matching_source_and_effect_cannot_substitute_the_worlds_decision_seed(){
    let(mut w,g,_)=grant(true);let p=prepare(&w,&g,1).unwrap();let receipt=receive(&mut w,&p).unwrap();
    let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let effect=rows.iter().find(|r|r["id"]==receipt).unwrap();
    let mut e:super::super::journal::Envelope=serde_json::from_value(effect["data"]["public_food_event"].clone()).unwrap();
    let parent=e.source["id"].as_i64().unwrap();
    if let super::super::journal::Change::Delivery{intent,..}=&mut e.change{
        let ctx=&mut intent.decision["public_food_delivery_context"];let seed=ctx["seed"].as_i64().unwrap().checked_add(1).unwrap();ctx["seed"]=json!(seed);
        let(roll,chosen)=draw(seed,&intent.actor.id,&intent.grant,day(&w).unwrap(),ctx["counter"].as_i64().unwrap(),&intent.decision["options"]).unwrap();
        intent.decision["public_food_delivery_context"]["draw"]=json!(roll);assert_eq!(intent.decision["chosen"],chosen);e.source["data"]["decision"]=intent.decision.clone();
    }else{panic!("not a delivery receipt");}
    e.source["data"]["public_food_commitment"]=json!(hash(&json!(e.change)));
    let change=|row:&mut Value|{
        if row["id"]==parent{row["data"]["decision"]=e.source["data"]["decision"].clone();row["data"]["public_food_commitment"]=e.source["data"]["public_food_commitment"].clone();}
        if row["id"]==receipt{row["data"]["public_food_event"]=json!(e);}
    };
    let h=&mut w["setting_history"];
    for block in h["chronicle"]["blocks"].as_array_mut().unwrap(){let mut rows=crate::codec::decode(block,64).unwrap();for row in &mut rows{change(row);}*block=crate::codec::pack(&rows).unwrap();}
    for row in h["chronicle"]["tail"].as_array_mut().unwrap(){change(row);}for row in h["events"].as_array_mut().unwrap(){change(row);}
    h["chronicle"]["tail_bytes"]=json!(array(&h["chronicle"]["tail"]).iter().map(|r|crate::codec::text(r).len()).sum::<usize>());
    assert!(load(&w).is_err(),"a self-consistent saved draw from a foreign seed was accepted");
}

#[test]
fn daily_relief_round_debits_once_and_never_manufactures_a_meal() {
    let (mut w, grant, actor) = grant(true);
    let expected=prepare(&w,&grant,1).unwrap();
    let before=w["regional_graph"]["sites"].clone();
    super::super::rounds::collect(&mut w).unwrap();
    super::super::rounds::collect(&mut w).unwrap();
    let book=load(&w).unwrap();
    assert_eq!(book.used[&grant],1);
    assert_eq!(book.pools[&expected.pool.polity].food,expected.pool.food-1);
    assert!(w["society"]["labor"]["claims"].get(&actor).is_some());
    for (a,b) in array(&before).iter().zip(array(&w["regional_graph"]["sites"])) {
        assert_eq!(a["ledger_consumed"],b["ledger_consumed"]);
    }
}

#[test]
fn public_journal_distinguishes_authorization_receipt_and_daily_meals() {
    let (mut w, grant, actor)=grant(false);
    let approval=food_grants::load(&w).unwrap().current_approval(&w,&grant).unwrap();
    let site=&approval.proposal.authority.settlement;
    let speaker=&approval.closer.id;
    w["society"]["people"][speaker]["weights"]["food_grant_notice_tell"]=json!(1);
    w["society"]["people"][speaker]["weights"]["food_grant_notice_withhold"]=json!(0);
    assert!(crate::projection::community_history(&w,site).is_err());
    super::super::rounds::collect(&mut w).unwrap();
    assert_eq!(load(&w).unwrap().used[&grant],1);
    crate::scheduler::process_day(&mut w).unwrap();
    let journal=crate::projection::community_history(&w,site).unwrap();
    let rows=array(&journal["events"]);
    assert!(rows.windows(2).all(|r|r[0]["sequence"].as_i64()<r[1]["sequence"].as_i64()));
    let delivered=rows.iter().find(|r|r["kind"]==ACTION && r["grant"]==grant).unwrap();
    assert_eq!(delivered["actor_id"],actor);
    assert!(rows.iter().any(|r|r["sequence"]==delivered["knowledge"] && r["heard"]==true));
    assert!(rows.iter().any(|r|r["sequence"]==delivered["approval"] && r["outcome"]=="allowed"));
    assert!(crate::util::i(&delivered["same_day_settlement_meal"]["consumed"])>0);
    assert!(!journal.to_string().contains("weights"));
}
