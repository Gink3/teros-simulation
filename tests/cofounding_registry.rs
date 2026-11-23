use serde_json::{json, Value};
use serde::Deserialize;
use teros_simulation::residents::cofounding::registry::{self,EndReason,Status};

#[path="common/cofounding.rs"]
mod shared;
use shared::*;

#[test]
fn borrowed_registry_decoding_matches_owned_reference_without_mutating_storage() {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let p=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&p,1);respond(&mut w,&p,"a",2);
    let stored=w["society"]["frontier"]["cofounding_drafts"].clone();
    for variant in 0..11 {
        let mut candidate=stored.clone();
        match variant {
            0=>{},
            1=>candidate["unknown"]=json!(true),
            2=>{candidate.as_object_mut().unwrap().remove("world");},
            3=>candidate["records"]=json!([]),
            4=>candidate["seed"]=json!(42.0),
            5=>candidate["seed"]=json!(42.5),
            6=>candidate["version"]=json!(1.0),
            7=>candidate["started_day"]=json!(0.5),
            8=>candidate["records"]["pact/1"]["opening"]["unknown"]=json!(true),
            9=>candidate["records"]["pact/1"]["agreement"]["responses"]["a"]["votes"]=json!(null),
            _=>candidate=Value::Null,
        }
        let before=candidate.clone();
        let owned=serde_json::from_value::<registry::Registry>(candidate.clone());
        let borrowed=registry::Registry::deserialize(&candidate);
        assert_eq!(borrowed.as_ref().map_err(ToString::to_string),owned.as_ref().map_err(ToString::to_string),"codec variant {variant}");
        assert_eq!(candidate,before);
        if variant==0 {assert_eq!(borrowed.unwrap(),registry::load(&w["society"],&w["regional_graph"],2).unwrap());}
        else {assert!(borrowed.is_err(),"malformed fixture {variant} must remain refused");}
    }
    assert_eq!(w["society"]["frontier"]["cofounding_drafts"],stored);
}

#[test]
fn unanswered_invitations_do_not_claim_a_household_but_real_consent_does() {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let first=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&first,1);
    let second=proposal(&w,"pact/2","c",&["b".into(),"c".into()],1);register(&mut w,&second,1);
    assert!(book(&w,1).commitments.is_empty());
    respond(&mut w,&first,"b",2);
    assert_eq!(book(&w,2).commitments.get("b").unwrap(),"pact/1");
    let a=action(&mut w,&second,"b","cofounding_consent",3);let before=w.clone();
    assert!(registry::respond_draft(&mut w,"pact/2","b",&a,3).is_err());
    assert_eq!(w,before,"competing offers must not mutate counters, history or stocks");
}

#[test]
fn one_named_refusal_releases_prior_commitments_and_preserves_ballots() {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let p=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&p,1);respond(&mut w,&p,"a",2);
    w["society"]["people"]["b/1"]["weights"]=json!({"settlement_join":0,"wait":100});
    respond(&mut w,&p,"b",2);
    let b=book(&w,2);assert!(b.commitments.is_empty());
    assert_eq!(b.records["pact/1"].status(),Status::Refused);
    assert_eq!(b.records["pact/1"].agreement.responses.len(),2);
    assert!(b.valid(2));
    let event=w["setting_history"]["events"].as_array().unwrap().last().unwrap();
    assert_eq!(event["kind"],"cofounding_refused");
    assert_eq!(event["data"]["attribution"]["actor_name"],"Named b/0");
    assert_eq!(event["data"]["detail"]["response"]["votes"][1]["person_name"],"Named b/1");
}

#[test]
fn signed_withdrawal_is_named_releases_commitments_and_is_not_replayed() {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let p=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&p,1);
    respond(&mut w,&p,"a",2);respond(&mut w,&p,"b",2);
    assert_eq!(book(&w,2).records["pact/1"].status(),Status::Consented);
    let a=action(&mut w,&p,"b","cofounding_withdraw",3);
    registry::end_draft(&mut w,&p.id,EndReason::Withdrawal,&a,3).unwrap();
    assert_eq!(book(&w,3).records["pact/1"].status(),Status::Withdrawn);
    assert!(book(&w,3).commitments.is_empty());let before=w.clone();
    assert!(registry::end_draft(&mut w,&p.id,EndReason::Withdrawal,&a,3).is_err());
    assert_eq!(w,before);
}

#[test]
fn unsigned_households_cannot_withdraw_and_only_proposer_can_cancel() {
    for reason in [EndReason::Withdrawal,EndReason::Cancelled] {
        let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
        let p=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&p,1);
        let kind=if reason==EndReason::Withdrawal {"cofounding_withdraw"} else {"cofounding_cancel"};
        let a=action(&mut w,&p,"b",kind,2);let before=w.clone();
        assert!(registry::end_draft(&mut w,&p.id,reason,&a,2).is_err());assert_eq!(w,before);
    }
}

#[test]
fn stale_plan_requires_a_real_reconsideration_action_before_releasing_signers() {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let p=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&p,1);respond(&mut w,&p,"a",2);
    w["society"]["people"]["b/0"]["reproductive"]["pregnancy"]=json!({"count":2});
    assert_eq!(book(&w,2).commitments.get("a").unwrap(),&p.id);
    let a=action(&mut w,&p,"a","cofounding_reconsider",3);
    registry::end_draft(&mut w,&p.id,EndReason::Stale,&a,3).unwrap();
    assert_eq!(book(&w,3).records[&p.id].status(),Status::Stale);
    assert!(book(&w,3).commitments.is_empty());
}

#[test]
fn current_plans_cannot_be_closed_by_claiming_they_are_stale() {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let p=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&p,1);
    let a=action(&mut w,&p,"a","cofounding_reconsider",2);let before=w.clone();
    assert!(registry::end_draft(&mut w,&p.id,EndReason::Stale,&a,2).is_err());assert_eq!(w,before);
}

#[test]
fn partial_json_reload_retains_household_exclusivity_and_later_ballots() {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let p=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&p,1);respond(&mut w,&p,"a",2);
    let mut restored:Value=serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
    for world in [&mut w,&mut restored] {respond(world,&p,"b",3);}
    assert_eq!(w,restored);assert!(book(&w,3).records[&p.id].agreement.consent_complete());
}

#[test]
fn corrupted_indices_foreign_worlds_unknown_versions_and_future_rows_are_rejected() {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let p=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&p,1);respond(&mut w,&p,"a",2);
    for mutation in 0..5 {
        let mut bad=w.clone();
        match mutation {
            0=>bad["society"]["frontier"]["cofounding_drafts"]["commitments"]=json!({}),
            1=>bad["society"]["frontier"]["cofounding_drafts"]["world"]=json!("foreign"),
            2=>bad["society"]["frontier"]["cofounding_drafts"]["version"]=json!(99),
            3=>bad["society"]["frontier"]["cofounding_drafts"]["seed"]=json!(43),
            _=>bad["society"]["frontier"]["cofounding_drafts"]["valid"]=json!(true),
        }
        assert!(registry::load(&bad["society"],&bad["regional_graph"],2).is_err(),"mutation {mutation}");
    }
    assert!(registry::load(&w["society"],&w["regional_graph"],1).is_err());
}

#[test]
fn initialization_preserves_bad_storage_and_refuses_partial_days() {
    let (mut w,_)=fixture();w["regional_graph"]["day_work"]=json!({"stage":1});let before=w.clone();
    assert!(registry::initialize_drafts(&mut w).is_err());assert_eq!(w,before);
    let (mut w,_)=fixture();w["society"]["frontier"]["cofounding_drafts"]=json!(null);let before=w.clone();
    assert!(registry::initialize_drafts(&mut w).is_err());assert_eq!(w,before);
}

#[test]
fn native_document_owner_preserves_prior_rows_while_draft_response_continues() {
    use teros_simulation::native_document::NativeDocument;
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let p=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&p,1);respond(&mut w,&p,"a",2);
    // Deliberately opaque historical observations test owner preservation. This
    // fixture tests draft roundtrips, not complete scheduler/world acceptance.
    w["setting_history"]["snapshots"]=json!([
        {"day":0,"marker":"prior observation","unknown":{"retained":[1,2,3]}},
        {"day":1,"marker":"current observation"}]);
    let mut owner=NativeDocument::from_value(w.clone());
    assert_eq!(owner.storage_report()["retained_prior_rows"],1);
    respond(&mut w,&p,"b",3);
    owner.with_world(|world|respond(world,&p,"b",3)).unwrap();
    let bytes=serde_json::to_vec(&owner).unwrap();
    let complete:Value=serde_json::from_slice(&bytes).unwrap();
    assert_eq!(complete,w,"serialize the complete owner, never its execution Value");
    let mut restored=NativeDocument::read(bytes.as_slice()).unwrap();
    restored.with_world(|world| {
        let b=book(world,3);assert!(b.records[&p.id].agreement.consent_complete());
        assert_eq!(b.commitments.len(),2);
    }).unwrap();
    assert_eq!(serde_json::to_value(restored).unwrap(),complete);
}

#[test]
fn draft_storage_does_not_expose_an_incomplete_generation_mode() {
    let result=teros_simulation::geography::generate(&json!({"founding-communities":"cofounding_drafts"}));
    assert!(result.is_err());
}

#[test]
fn independent_registry_validation_rejects_reused_counters_across_closed_and_new_pacts() {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let first=proposal(&w,"pact/1","a",&ids,1);register(&mut w,&first,1);
    respond(&mut w,&first,"a",2);
    w["society"]["people"]["b/1"]["weights"]=json!({"settlement_join":0,"wait":100});
    respond(&mut w,&first,"b",2);
    let next=proposal(&w,"pact/2","c",&["a".into(),"c".into()],3);register(&mut w,&next,3);
    respond(&mut w,&next,"a",4);
    let mut forged=book(&w,4);
    let old=forged.records["pact/1"].agreement.responses["a"].votes[0].counter;
    let response=forged.records.get_mut("pact/2").unwrap().agreement.responses.get_mut("a").unwrap();
    let vote=&mut response.votes[0];vote.counter=old;
    vote.draw=teros_simulation::geography::roll(42,&vote.person_id,
        &format!("pact/2/{}/consent/{old}",response.decision["id"].as_str().unwrap()),100) as i64;
    response.decision["cofounding_context"]["counters"][&vote.person_id]=json!(old);
    assert!(forged.records["pact/2"].agreement.valid(),"each ballot still replays independently");
    assert!(!forged.valid(4),"cross-agreement history cannot reuse a resident's consumed counter");
}

#[test]
fn unfinished_draft_execution_fails_before_any_scheduler_job_or_day_mutates_the_world() {
    let (mut w,_)=fixture();registry::initialize_drafts(&mut w).unwrap();
    assert!(registry::errors(&w).is_empty());
    for whole_day in [false,true] {
        let mut attempt=w.clone();
        let result=if whole_day {teros_simulation::scheduler::process_day(&mut attempt).map(|_| ())}
            else {teros_simulation::scheduler::process_job(&mut attempt).map(|_| ())};
        assert!(result.unwrap_err().contains("draft_execution_not_implemented"));
        assert_eq!(attempt,w);
    }
    w["society"]["frontier"]["cofounding_drafts"]["version"]=json!(99);
    assert!(!registry::errors(&w).is_empty());
}
