use super::*;
use crate::native_document::NativeDocument;
pub(super) fn opened()->Value{
    let bytes:&[u8]=include_bytes!("../../../../tests/fixtures/municipal-shared-private-food-day120.json.gz");
    let mut w:Value=serde_json::from_reader(flate2::read::GzDecoder::new(bytes)).unwrap();crate::util::canonicalize_in_place(&mut w);
    crate::scheduler::process_job(&mut w).unwrap();assert_eq!(w["regional_graph"]["day_work"]["stage"],1);w
}
pub(super) fn ready()->(Value,Proposal,Vec<String>){
    let mut w=opened();let d=day(&w).unwrap();let p=draft(&w,"settlement/249/102",1,2,d+4).unwrap();
    let actors:Vec<_>=p.owners.adults().into_iter().map(|p|p.id.clone()).collect();assert_eq!(actors.len(),4);
    for id in &actors{w["society"]["people"][id]["weights"]["public_food_give"]=json!(1);w["society"]["people"][id]["weights"]["public_food_keep"]=json!(0);}
    (w,p,actors)
}
pub(super) fn next_open(w:&mut Value){crate::scheduler::process_day(w).unwrap();crate::scheduler::process_job(w).unwrap();assert_eq!(w["regional_graph"]["day_work"]["stage"],1);}
#[test]fn actual_paid_publication_and_independent_local_votes_accumulate_across_real_days_without_food(){
    let(mut w,p,actors)=ready();let sites=w["regional_graph"]["sites"].clone();let parties=w["society"]["frontier"]["parties"].clone();
    let first=prepare_vote(&w,&p,&actors[0]).unwrap();let before=w.clone();let receipt=cast(&mut w,&first).unwrap();
    assert_eq!(w["regional_graph"]["sites"],sites);assert_eq!(w["society"]["frontier"]["parties"],parties);
    assert_eq!(w["society"]["people"][&actors[0]]["decision_counter"].as_i64(),before["society"]["people"][&actors[0]]["decision_counter"].as_i64().map(|n|n+1));
    assert_eq!(w["society"]["labor"]["claims"][&actors[0]],first.decision["id"]);
    let report=inspect(&w,&p.id).unwrap();assert_eq!(report["publication"],receipt);assert_eq!(report["recorded_unanimity"],false);assert_eq!(report["food_transferred"],0);
    assert!(load(&w).unwrap().pools.is_empty());
    next_open(&mut w);
    for actor in &actors[1..]{let intent=prepare_vote(&w,&p,actor).unwrap();assert_eq!(intent.opening,Some(receipt));cast(&mut w,&intent).unwrap();}
    assert_eq!(inspect(&w,&p.id).unwrap()["recorded_unanimity"],true);assert!(load(&w).unwrap().pools.is_empty());
    let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let receipts:Vec<_>=rows.iter().filter(|r|r["domain"]=="public_food"&&r["kind"]==ACTION).collect();assert_eq!(receipts.len(),4);
    for r in receipts{assert_eq!(r["data"]["effects"]["food_transferred"],0);assert_eq!(r["data"]["effects"]["labor"],1);}
}
#[test]fn a_later_paid_keep_vote_withdraws_only_its_own_consent(){
    let(mut w,p,actors)=ready();for actor in &actors{let i=prepare_vote(&w,&p,actor).unwrap();cast(&mut w,&i).unwrap();}
    assert_eq!(inspect(&w,&p.id).unwrap()["recorded_unanimity"],true);next_open(&mut w);
    w["society"]["people"][&actors[0]]["weights"]["public_food_give"]=json!(0);w["society"]["people"][&actors[0]]["weights"]["public_food_keep"]=json!(1);
    let i=prepare_vote(&w,&p,&actors[0]).unwrap();let before=w.clone();assert!(i.prior.as_ref().is_some_and(|p|p.chosen=="give"));let receipt=cast(&mut w,&i).unwrap();
    assert_eq!(w["regional_graph"]["sites"],before["regional_graph"]["sites"]);assert_eq!(inspect(&w,&p.id).unwrap()["recorded_unanimity"],false);
    let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let r=rows.iter().find(|r|r["id"]==receipt).unwrap();assert_eq!(r["data"]["effects"]["withdrawal"],true);
}
#[test]fn real_ballot_native_owner_partial_reload_and_expiry_preserve_all_history_and_zero_transfer(){
    let(mut plain,p,actors)=ready();let mut native=NativeDocument::from_value(plain.clone());
    let before=serde_json::to_vec(&native).unwrap();let i=prepare_vote(&plain,&p,&actors[0]).unwrap();cast(&mut plain,&i).unwrap();
    native.with_world(|w|{let i=prepare_vote(w,&p,&actors[0]).unwrap();cast(w,&i).unwrap();}).unwrap();
    assert_eq!(canonical(&plain),canonical(&serde_json::to_value(&native).unwrap()));
    crate::scheduler::process_job(&mut plain).unwrap();native.with_world(crate::scheduler::process_job).unwrap().unwrap();
    let mut cold=NativeDocument::read(serde_json::to_vec(&native).unwrap().as_slice()).unwrap();
    for _ in 0..6{crate::scheduler::process_day(&mut plain).unwrap();native.with_world(crate::scheduler::process_day).unwrap().unwrap();cold.with_world(crate::scheduler::process_day).unwrap().unwrap();}
    assert_eq!(canonical(&plain),canonical(&serde_json::to_value(&native).unwrap()));assert_eq!(serde_json::to_vec(&native).unwrap(),serde_json::to_vec(&cold).unwrap());
    native.with_world(|w|{assert_eq!(inspect(w,&p.id).unwrap()["expired"],true);assert!(load(w).unwrap().pools.is_empty());assert!(prepare_vote(w,&p,&actors[1]).is_err());}).unwrap();
    let out=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("build/collective-ballots-{}",std::process::id()));std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("before-ballot.json"),before).unwrap();std::fs::write(out.join("after-expiry.json"),serde_json::to_vec(&native).unwrap()).unwrap();
}
#[test]fn stale_ballots_and_unknown_metadata_refuse_without_work_or_permission(){
    let(mut w,p,actors)=ready();let i=prepare_vote(&w,&p,&actors[0]).unwrap();let original=w.clone();
    w["society"]["people"][&actors[0]]["decision_counter"]=json!(number(&w["society"]["people"][&actors[0]]["decision_counter"]).unwrap()+1);
    let before=w.clone();assert_eq!(cast(&mut w,&i),Err(Error::Stale));assert_eq!(w,before);w=original;
    let i=prepare_vote(&w,&p,&actors[0]).unwrap();cast(&mut w,&i).unwrap();
    for kind in ["missing","unknown","future","anchor"]{let mut bad=w.clone();let c=&mut bad["setting_history"]["municipal_food_grants_model"][FIELD];match kind{
        "missing"=>{c.as_object_mut().unwrap().remove("collective");},"unknown"=>c["collective"]["model"]=json!("unsupported"),"future"=>c["collective"]["started_day"]=json!(100000),_=>c["collective"]["first_sequence"]=json!(1),
    }let before=bad.clone();assert!(load(&bad).is_err(),"{kind}");assert_eq!(bad,before);}
}

#[test]fn private_admission_account_evidence_never_salts_a_public_proposal_id(){
    let(w,p,actors)=ready();let mut altered=p.clone();
    let t=altered.owners.titles.iter_mut().find(|t|t["kind"]=="household_admitted").unwrap();
    for key in ["before","after"]{let n=number(&t["data"]["effects"]["entry"][key]["food"]).unwrap();t["data"]["effects"]["entry"][key]["food"]=json!(n+1);}
    assert_ne!(altered.owners,p.owners);assert_eq!(altered.expected_id(),p.expected_id());
    let before=w.clone();assert!(prepare_vote(&w,&altered,&actors[0]).is_err());assert_eq!(w,before);
}
fn repack_ballot(w:&mut Value,receipt:i64,mut e:super::super::journal::Envelope){
    let super::super::journal::Change::CollectiveBallot{intent}=&e.change else{panic!("not a ballot")};
    let decision=intent.decision.clone();let proposal=intent.proposal.id.clone();let action=decision["id"].clone();let parent=e.source["id"].clone();
    e.source["data"]["decision"]=decision;e.source["data"]["action_id"]=action.clone();e.source["data"]["decision_id"]=action.clone();
    e.source["data"]["public_food_commitment"]=json!(hash(&json!(e.change)));
    let change=|r:&mut Value|{if r["id"]==parent{*r=e.source.clone();}if r["id"]==receipt{
        r["data"]["action_id"]=action.clone();r["data"]["decision_id"]=action.clone();r["data"]["effects"]["proposal"]=json!(proposal);r["data"]["public_food_event"]=json!(e);
    }};
    let h=&mut w["setting_history"];
    for block in h["chronicle"]["blocks"].as_array_mut().unwrap(){let mut rows=crate::codec::decode(block,64).unwrap();for r in &mut rows{change(r);}*block=crate::codec::pack(&rows).unwrap();}
    for r in h["chronicle"]["tail"].as_array_mut().unwrap(){change(r);}for r in h["events"].as_array_mut().unwrap(){change(r);}
    h["chronicle"]["tail_bytes"]=json!(array(&h["chronicle"]["tail"]).iter().map(|r|crate::codec::text(r).len()).sum::<usize>());
}
#[test]fn repacked_matching_ballot_cannot_omit_an_entire_original_owner_family(){
    let mut w=opened();let d=day(&w).unwrap();let p=draft(&w,"settlement/252/102",1,2,d+4).unwrap();assert_eq!(p.owners.households.len(),3);
    let actor=p.owners.adults()[0].id.clone();w["society"]["people"][&actor]["weights"]["public_food_give"]=json!(1);w["society"]["people"][&actor]["weights"]["public_food_keep"]=json!(0);
    let i=prepare_vote(&w,&p,&actor).unwrap();let receipt=cast(&mut w,&i).unwrap();let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();
    let row=rows.iter().find(|r|r["id"]==receipt).unwrap();let mut e:super::super::journal::Envelope=serde_json::from_value(row["data"]["public_food_event"].clone()).unwrap();
    let super::super::journal::Change::CollectiveBallot{intent}=&mut e.change else{panic!("not a ballot")};
    let household=intent.proposal.owners.households.iter().find(|(_,h)|!h.members.iter().any(|p|p.id==actor)).unwrap().0.clone();
    intent.proposal.owners.households.remove(&household);intent.proposal.owners.titles.retain(|r|r["subject"]!=household);
    intent.proposal.id=intent.proposal.expected_id();intent.decision["id"]=json!(format!("{}/{actor}/{d}",intent.proposal.id));intent.decision["collective_context"]["proposal"]=json!(intent.proposal.id);
    repack_ballot(&mut w,receipt,e);
    assert!(load(&w).is_err(),"a rewritten vote excluded a whole co-owner family and its real admission deed");
}

#[test]fn historical_binding_requires_the_complete_ownership_deed_prefix(){
    let w=opened();let mut owners=Owners::observe(&w,"settlement/252/102").unwrap();let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let before=number(&w["setting_history"]["sequence"]).unwrap()+1;
    owners.bind(&w,&rows,before).unwrap();assert_eq!(owners.households.len(),3);
    let household=owners.households.keys().last().unwrap().clone();owners.households.remove(&household);owners.titles.retain(|r|r["subject"]!=household);
    assert_eq!(owners.bind(&w,&rows,before),Err(Error::Source));
}

#[test]fn original_cofounded_town_requires_every_surviving_owner_family_and_real_paid_ballots(){
    let bytes:&[u8]=include_bytes!("../../../../tests/fixtures/municipal-cofounding-private-food-day100.json.gz");
    let mut document=NativeDocument::read(flate2::read::GzDecoder::new(bytes)).unwrap();
    let p=document.with_world(|w|{
        crate::scheduler::process_job(w).unwrap();assert_eq!(w["regional_graph"]["day_work"]["stage"],1);
        let site="settlement/1/22";let owners=Owners::observe(w,site).unwrap();assert!(owners.households.len()>=2);
        let cofound=owners.titles.iter().find(|r|r["kind"]=="cofounding_settlement_founded").unwrap();
        let families: BTreeSet<_>=cofound["data"]["detail"]["foundation"]["transfers"].as_object().unwrap().keys().cloned().collect();
        assert!(families.len()>=2);assert!(families.iter().all(|id|owners.households.contains_key(id)));
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();let before=number(&w["setting_history"]["sequence"]).unwrap()+1;
        owners.bind(w,&rows,before).unwrap();let d=day(w).unwrap();let p=draft(w,site,1,2,(d+4).min(owners.authority.term_end)).unwrap();
        let actors:Vec<_>=p.owners.adults().into_iter().map(|p|p.id.clone()).collect();
        for actor in &actors{
            w["society"]["people"][actor]["weights"]["public_food_give"]=json!(1);w["society"]["people"][actor]["weights"]["public_food_keep"]=json!(0);
            let i=prepare_vote(w,&p,actor).unwrap();cast(w,&i).unwrap();
        }
        assert_eq!(inspect(w,&p.id).unwrap()["recorded_unanimity"],true);assert!(load(w).unwrap().pools.is_empty());p
    }).unwrap();
    let mut cold=NativeDocument::read(serde_json::to_vec(&document).unwrap().as_slice()).unwrap();
    cold.with_world(|w|{load(w).unwrap();}).unwrap();
    // The charter and ballots prove title/consent, not a debit. Complete actual
    // scheduler work and the next real meal before asking an available owner
    // for a separately paid physical contribution.
    cold.with_world(|w|{
        next_open(w);let mut funded=false;
        for _ in 0..5000{
            assert!(day(w).unwrap()<=p.expires,"cofounding gift expired before an actual post-meal owner was available");
            if w["regional_graph"]["day_work"]["stage"]==8{
                let actor=p.owners.adults().into_iter().find(|m|crate::residents::worker_available_in_state(&w["society"],&m.id,&p.owners.authority.settlement,day(w).unwrap(),deposits::ACTION)).map(|m|m.id.clone());
                if let Some(actor)=actor{
                    let i=deposits::prepare(w,&p.id,&actor).unwrap();deposits::commit(w,&i).unwrap();funded=true;break;
                }
            }
            crate::scheduler::process_job(w).unwrap();
        }
        assert!(funded);let b=load(w).unwrap();assert_eq!(b.pools[&p.owners.authority.polity].donated,1);
        assert_eq!(inspect(w,&p.id).unwrap()["closed"],true);
    }).unwrap();
    let bytes=serde_json::to_vec(&cold).unwrap();let mut reloaded=NativeDocument::read(bytes.as_slice()).unwrap();reloaded.with_world(|w|{assert_eq!(load(w).unwrap().pools[&p.owners.authority.polity].donated,1);}).unwrap();
}
