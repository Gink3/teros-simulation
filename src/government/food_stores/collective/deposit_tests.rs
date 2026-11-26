use super::*;
use crate::native_document::NativeDocument;
fn signed()->(Value,Proposal,Vec<String>){
    let(mut w,p,actors)=super::super::entered_tests::ready();
    for actor in &actors{let i=prepare_vote(&w,&p,actor).unwrap();cast(&mut w,&i).unwrap();}
    assert_eq!(inspect(&w,&p.id).unwrap()["recorded_unanimity"],true);(w,p,actors)
}
fn after_meal(mut w:Value,p:&Proposal,actors:&[String])->(Value,String){
    super::super::entered_tests::next_open(&mut w);
    for _ in 0..2000{
        let d=day(&w).unwrap();if d>p.expires{panic!("No real owner had post-meal work before proposal expiry");}
        if w["regional_graph"]["day_work"]["stage"]==8{
            for actor in actors{if crate::residents::worker_available_in_state(&w["society"],actor,&p.owners.authority.settlement,d,ACTION){
                prepare(&w,&p.id,actor).unwrap();return(w,actor.clone());
            }}
        }
        crate::scheduler::process_job(&mut w).unwrap();
    }panic!("No actual completed meal with available owner");
}
#[test]fn all_paid_owner_consents_fund_one_finite_public_pool_and_cannot_be_spent_twice(){
    let(w,p,actors)=signed();let(mut w,actor)=after_meal(w,&p,&actors);let before=w.clone();let i=prepare(&w,&p.id,&actor).unwrap();let receipt=commit(&mut w,&i).unwrap();
    let site=&p.owners.authority.settlement;let a=town(&before,site).unwrap();let b=town(&w,site).unwrap();assert_eq!(number(&b["food_reserve"]).unwrap()+1,number(&a["food_reserve"]).unwrap());assert_eq!(number(&b["ledger_transferred"]).unwrap(),number(&a["ledger_transferred"]).unwrap()+1);assert_eq!(b["public_food_given"],1);
    let book=load(&w).unwrap();assert_eq!(book.pools[&p.owners.authority.polity].food,1);assert_eq!(book.pools[&p.owners.authority.polity].donated,1);
    let report=inspect(&w,&p.id).unwrap();assert_eq!(report["closed"],true);assert_eq!(report["closing_receipt"],receipt);assert_eq!(report["food_transferred"],1);
    for(id,person)in before["society"]["people"].as_object().unwrap(){assert_eq!(person["reproductive"],w["society"]["people"][id]["reproductive"]);}
    let before=w.clone();assert_eq!(prepare(&w,&p.id,&actor),Err(Error::Unavailable));assert_eq!(w,before);
    let mut plain=w.clone();let mut native=NativeDocument::from_value(w.clone());crate::scheduler::process_job(&mut plain).unwrap();native.with_world(crate::scheduler::process_job).unwrap().unwrap();let mut cold=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();
    for _ in 0..4{crate::scheduler::process_day(&mut plain).unwrap();native.with_world(crate::scheduler::process_day).unwrap().unwrap();cold.with_world(crate::scheduler::process_day).unwrap().unwrap();}
    let warm_value=serde_json::to_value(&native).unwrap();let cold_value=serde_json::to_value(&cold).unwrap();
    let warm_bytes=serde_json::to_vec(&native).unwrap();let cold_bytes=serde_json::to_vec(&cold).unwrap();
    let out=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("build/collective-deposit-{}",std::process::id()));std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("after-deposit.json"),serde_json::to_vec(&w).unwrap()).unwrap();std::fs::write(out.join("ordinary-four-days.json"),serde_json::to_vec(&plain).unwrap()).unwrap();
    std::fs::write(out.join("warm-four-days.json"),&warm_bytes).unwrap();std::fs::write(out.join("cold-four-days.json"),&cold_bytes).unwrap();
    std::fs::write(out.join("summary.json"),serde_json::to_vec_pretty(&json!({"warm_sha256":crate::codec::digest(&warm_bytes),"cold_sha256":crate::codec::digest(&cold_bytes),"canonical_plain_warm_equal":canonical(&plain)==canonical(&warm_value),"canonical_warm_cold_equal":canonical(&warm_value)==canonical(&cold_value),"raw_bytes_equal":warm_bytes==cold_bytes,"day":plain["regional_graph"]["simulation_day"]})).unwrap()).unwrap();
    assert!(canonical(&plain)==canonical(&warm_value),"ordinary/native state differs; inspect saved artifacts");
    assert!(canonical(&warm_value)==canonical(&cold_value),"native/cold complete state differs; inspect saved artifacts");
    // NativeDocument::read deliberately canonicalizes integral floating values.
    // Compare wire bytes after the same supported load boundary on both paths.
    let loaded_warm=NativeDocument::read(warm_bytes.as_slice()).unwrap();let loaded_cold=NativeDocument::read(cold_bytes.as_slice()).unwrap();
    let a=serde_json::to_vec(&loaded_warm).unwrap();let b=serde_json::to_vec(&loaded_cold).unwrap();
    std::fs::write(out.join("loaded-warm-four-days.json"),&a).unwrap();std::fs::write(out.join("loaded-cold-four-days.json"),&b).unwrap();
    assert!(a==b,"matched loaded native/cold bytes differ; inspect full saved artifacts");
    while number(&plain["regional_graph"]["simulation_day"]).unwrap()<155{crate::scheduler::process_day(&mut plain).unwrap();}
    let site=town(&plain,&p.owners.authority.settlement).unwrap();assert!(number(&site["ledger_period"]).unwrap()>=5);assert_eq!(site["public_food_given"],1);
    let book=load(&plain).unwrap();let pool=&book.pools[&p.owners.authority.polity];assert_eq!(pool.food+pool.spoiled+pool.released,1);assert_eq!(inspect(&plain,&p.id).unwrap()["closed"],true);
    std::fs::write(out.join("after-monthly-close.json"),serde_json::to_vec(&plain).unwrap()).unwrap();
}
#[test]fn a_final_independent_keep_choice_spends_work_and_closes_without_any_food(){
    let(w,p,actors)=signed();let(mut w,actor)=after_meal(w,&p,&actors);
    w["society"]["people"][&actor]["weights"]["public_food_give"]=json!(0);w["society"]["people"][&actor]["weights"]["public_food_keep"]=json!(1);
    let before=w.clone();let i=prepare(&w,&p.id,&actor).unwrap();assert_eq!(i.decision["chosen"],"keep");commit(&mut w,&i).unwrap();assert_eq!(w["regional_graph"]["sites"],before["regional_graph"]["sites"]);assert!(load(&w).unwrap().pools.is_empty());
    assert_eq!(inspect(&w,&p.id).unwrap()["recorded_unanimity"],false);assert_eq!(inspect(&w,&p.id).unwrap()["closed"],true);assert_eq!(w["society"]["labor"]["claims"][&actor],i.decision["id"]);
}
#[test]fn missing_or_withdrawn_private_consent_never_spends_stocks_or_labor(){
    let(mut w,p,actors)=super::super::entered_tests::ready();let before=w.clone();assert_eq!(prepare(&w,&p.id,&actors[0]),Err(Error::Unavailable));assert_eq!(w,before);
    for actor in &actors[..3]{let i=prepare_vote(&w,&p,actor).unwrap();cast(&mut w,&i).unwrap();}
    let before=w.clone();assert_eq!(prepare(&w,&p.id,&actors[0]),Err(Error::Unavailable));assert_eq!(w,before);
    let actor=&actors[3];w["society"]["people"][actor]["weights"]["public_food_give"]=json!(0);w["society"]["people"][actor]["weights"]["public_food_keep"]=json!(1);let i=prepare_vote(&w,&p,actor).unwrap();cast(&mut w,&i).unwrap();let before=w.clone();assert_eq!(prepare(&w,&p.id,&actors[0]),Err(Error::Unavailable));assert_eq!(w,before);
}

// Rewrite both the archived decision and its matching effect. A checksum of
// caller-supplied evidence is not independent proof of a paid owner decision.
fn repack_deposit(w:&mut Value,receipt:i64,mut e:journal::Envelope){
    let journal::Change::CollectiveDeposit{intent,..}=&e.change else{panic!("not a deposit")};
    let effects=intent.effects().unwrap();let decision=intent.decision.clone();let parent=e.source["id"].clone();
    e.source["data"]["decision"]=decision;
    e.source["data"]["public_food_commitment"]=json!(hash(&json!(e.change)));
    let rewrite=|r:&mut Value|{
        if r["id"]==parent{*r=e.source.clone();}
        if r["id"]==receipt{r["data"]["public_food_event"]=json!(e);r["data"]["effects"]=effects.clone();}
    };
    let h=&mut w["setting_history"];
    for block in h["chronicle"]["blocks"].as_array_mut().unwrap(){let mut rows=crate::codec::decode(block,64).unwrap();for r in &mut rows{rewrite(r);}*block=crate::codec::pack(&rows).unwrap();}
    for r in h["chronicle"]["tail"].as_array_mut().unwrap(){rewrite(r);}for r in h["events"].as_array_mut().unwrap(){rewrite(r);}
    h["chronicle"]["tail_bytes"]=json!(array(&h["chronicle"]["tail"]).iter().map(|r|crate::codec::text(r).len()).sum::<usize>());
}
#[test]fn matching_repacked_gift_cannot_replace_world_seed_or_paid_owner_receipts(){
    let(w,p,actors)=signed();let(mut w,actor)=after_meal(w,&p,&actors);let i=prepare(&w,&p.id,&actor).unwrap();let receipt=commit(&mut w,&i).unwrap();
    let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let row=rows.iter().find(|r|r["id"]==receipt).unwrap();
    let original:journal::Envelope=serde_json::from_value(row["data"]["public_food_event"].clone()).unwrap();
    for case in ["foreign_seed","unpaid_ballot","wrong_opening"]{
        let mut e=original.clone();let journal::Change::CollectiveDeposit{intent,..}=&mut e.change else{panic!("not a deposit")};
        match case{
            "foreign_seed"=>{
                let ctx=&intent.decision["collective_deposit_context"];let seed=ctx["seed"].as_i64().unwrap().checked_add(1).unwrap();let counter=number(&ctx["counter"]).unwrap();
                intent.decision=decision(&intent.proposal,&intent.actor,intent.opening,day(&w).unwrap(),seed,counter,intent.decision["options"].clone()).unwrap();
            },
            "unpaid_ballot"=>{let parent=number(&e.source["id"]).unwrap();intent.ballots.values_mut().next().unwrap().receipt=parent;},
            _=>{intent.opening=number(&e.source["id"]).unwrap();intent.decision["collective_deposit_context"]["opening"]=json!(intent.opening);},
        }
        // These remain internally self-consistent intents. Replay must join
        // the real world seed and the exact earlier paid consent receipts.
        intent.check().unwrap();let mut bad=w.clone();repack_deposit(&mut bad,receipt,e);
        let before=crate::codec::digest(&serde_json::to_vec(&bad).unwrap());assert!(load(&bad).is_err(),"{case}");
        assert_eq!(before,crate::codec::digest(&serde_json::to_vec(&bad).unwrap()));
    }
}
#[test]fn profiling_real_collective_deposit_preserves_complete_state_and_choices(){
    let(w,p,actors)=signed();let(mut plain,actor)=after_meal(w,&p,&actors);let mut measured=plain.clone();
    let i=prepare(&plain,&p.id,&actor).unwrap();commit(&mut plain,&i).unwrap();
    let session=crate::profiling::Session::start_with_callers(true).unwrap();
    let i=prepare(&measured,&p.id,&actor).unwrap();commit(&mut measured,&i).unwrap();let report=session.finish();
    assert_eq!(crate::codec::digest(&serde_json::to_vec(&plain).unwrap()),crate::codec::digest(&serde_json::to_vec(&measured).unwrap()));
    assert!(report["components"]["public_food.collective.prepare_deposit"]["calls"].as_u64().is_some_and(|n|n>0));
    assert_eq!(report["components"]["public_food.collective.deposit"]["calls"],1);
    assert!(report["callers"].is_object());
}
