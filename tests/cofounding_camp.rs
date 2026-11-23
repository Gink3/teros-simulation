use serde_json::{json,Value};
use teros_simulation::residents::cofounding::{camp,registry::{self,EndReason},CAMP_TERMS};
#[path="common/cofounding.rs"]
mod shared;
use shared::*;

fn signed(modern:bool)->(Value,teros_simulation::residents::cofounding::Proposal) {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    // Explicitly declared finite fixture imports; not generated gathering or
    // evidence that an unmodified world naturally selects these actions.
    for h in ["a","b"] {
        w["society"]["frontier"]["parties"][h]["timber"]=json!(4);
        w["society"]["frontier"]["parties"][h]["ledger"]["initial_timber"]=json!(4);
    }
    let mut p=proposal(&w,"pact/1","a",&ids,1);
    if modern {p.terms=CAMP_TERMS.into();}
    register(&mut w,&p,1);respond(&mut w,&p,"a",2);respond(&mut w,&p,"b",2);
    (w,p)
}
fn started()->(Value,teros_simulation::residents::cofounding::Proposal) {
    let (mut w,p)=signed(true);let a=action(&mut w,&p,"a","cofounding_camp",3);
    let result=camp::start(&mut w,&p.id,&a,3).unwrap();assert!(result.get("history_id").is_some());(w,p)
}
fn deposit(w:&mut Value,p:&teros_simulation::residents::cofounding::Proposal,h:&str,day:i64,n:i64)->Value {
    let a=action(w,p,h,"cofounding_supply",day);
    w["society"]["decisions"][&a]["cofounding_context"]["quantity"]=json!(n);
    camp::supply(w,&p.id,&a,n,day).unwrap()
}

#[test]
fn consenting_families_establish_one_shared_camp_without_a_town_or_free_resources() {
    let (w,p)=started();let b=book(&w,3);assert!(b.records[&p.id].camp.is_some());
    assert!(w["regional_graph"]["sites"].as_array().unwrap().is_empty());
    for h in ["a","b"] {
        let party=&w["society"]["frontier"]["parties"][h];
        assert_eq!(party["status"],"camped");assert_eq!(party["cofounding_camp"],p.id);
        assert_eq!(party["timber"],4);assert_eq!(party["food"],42);assert_eq!(party["tool_uses"],40);
        for n in 0..3 {assert_eq!(w["society"]["people"][format!("{h}/{n}")]["location"],h);}
    }
    assert!(camp::present(&w["society"],&b.records[&p.id]));
}

#[test]
fn earlier_consent_terms_never_authorize_new_camp_permissions() {
    let (mut w,p)=signed(false);let a=action(&mut w,&p,"a","cofounding_camp",3);let before=w.clone();
    let r=camp::start(&mut w,&p.id,&a,3).unwrap();assert_eq!(r["reason"],"camp_terms_not_signed");
    assert_eq!(w,before);
}

#[test]
fn one_dissenting_adult_blocks_the_group_claim() {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    let mut p=proposal(&w,"pact/1","a",&ids,1);p.terms=CAMP_TERMS.into();register(&mut w,&p,1);
    respond(&mut w,&p,"a",2);w["society"]["people"]["b/1"]["weights"]=json!({"settlement_join":0,"wait":100});
    respond(&mut w,&p,"b",2);let a=action(&mut w,&p,"a","cofounding_camp",3);let before=w.clone();
    assert_eq!(camp::start(&mut w,&p.id,&a,3).unwrap()["outcome"],"cofounding_unavailable");assert_eq!(w,before);
}

#[test]
fn real_owned_timber_moves_once_into_owned_camp_escrow() {
    let (mut w,p)=started();let r=deposit(&mut w,&p,"a",4,4);assert!(r.get("history_id").is_some());
    let b=book(&w,4);let c=b.records[&p.id].camp.as_ref().unwrap();
    assert_eq!(c.escrow().unwrap().get("a"),Some(&4));
    assert_eq!(w["society"]["frontier"]["parties"]["a"]["timber"],0);
    assert_eq!(w["society"]["frontier"]["parties"]["b"]["timber"],4);
    assert_eq!(w["society"]["frontier"]["parties"]["a"]["ledger"]["cofounding_supplied_timber"],4);
    let a=c.deposits[0].evidence.decision["id"].as_str().unwrap().to_owned();let before=w.clone();
    assert_eq!(camp::supply(&mut w,&p.id,&a,4,4).unwrap()["reason"],"already_executed");assert_eq!(w,before);
}

#[test]
fn missing_owned_stock_and_changed_quantity_or_workers_are_normal_refusals() {
    for variant in 0..3 {
        let (mut w,p)=started();
        if variant==0 {w["society"]["frontier"]["parties"]["a"]["timber"]=json!(0);}
        let a=action(&mut w,&p,"a","cofounding_supply",4);
        w["society"]["decisions"][&a]["cofounding_context"]["quantity"]=json!(if variant==1 {3}else{4});
        if variant==2 {w["society"]["labor"]["claims"]["a/0"]=json!("other work");}
        let before=w.clone();let r=camp::supply(&mut w,&p.id,&a,4,4).unwrap();
        assert_eq!(r["outcome"],"cofounding_unavailable");assert_eq!(w,before);
    }
}

#[test]
fn planned_material_budget_cannot_be_exceeded() {
    let (mut w,p)=started();deposit(&mut w,&p,"a",4,4);deposit(&mut w,&p,"b",4,4);
    w["society"]["frontier"]["parties"]["a"]["timber"]=json!(4);
    let a=action(&mut w,&p,"a","cofounding_supply",5);
    w["society"]["decisions"][&a]["cofounding_context"]["quantity"]=json!(1);let before=w.clone();
    assert_eq!(camp::supply(&mut w,&p.id,&a,1,5).unwrap()["reason"],"quantity_not_authorized");assert_eq!(w,before);
}

#[test]
fn funded_camps_cannot_end_through_the_old_draft_only_api() {
    let (mut w,p)=started();deposit(&mut w,&p,"a",4,4);
    let a=action(&mut w,&p,"a","cofounding_withdraw",5);let before=w.clone();
    assert!(registry::end_draft(&mut w,&p.id,EndReason::Withdrawal,&a,5).unwrap_err().contains("property_release"));
    assert_eq!(w,before);
}

#[test]
fn named_release_returns_unspent_material_once_and_preserves_spent_service_work() {
    let (mut w,p)=started();deposit(&mut w,&p,"a",4,4);deposit(&mut w,&p,"b",4,4);
    let a=action(&mut w,&p,"b","cofounding_withdraw",5);
    camp::release(&mut w,&p.id,EndReason::Withdrawal,&a,5).unwrap();
    let b=book(&w,5);assert!(b.commitments.is_empty());assert!(b.records[&p.id].camp.as_ref().unwrap().escrow().unwrap().is_empty());
    for h in ["a","b"] {
        let party=&w["society"]["frontier"]["parties"][h];assert_eq!(party["timber"],4);
        assert_eq!(party["ledger"]["cofounding_returned_timber"],4);assert_eq!(party["status"],"searching");
        assert!(party.get("cofounding_camp").is_none());assert!(party["ledger"]["labor"].as_i64().unwrap()>0);
    }
    let before=w.clone();assert_eq!(camp::release(&mut w,&p.id,EndReason::Withdrawal,&a,5).unwrap()["reason"],"already_executed");assert_eq!(w,before);
}

#[test]
fn absent_owners_escrow_remains_at_the_camp_instead_of_teleporting() {
    let (mut w,p)=started();deposit(&mut w,&p,"a",4,4);deposit(&mut w,&p,"b",4,4);
    w["society"]["frontier"]["parties"]["b"]["chunk"]=json!([5,5]);
    let a=action(&mut w,&p,"a","cofounding_reconsider",5);
    camp::release(&mut w,&p.id,EndReason::Stale,&a,5).unwrap();
    let b=book(&w,5);let stock=b.records[&p.id].camp.as_ref().unwrap().escrow().unwrap();
    assert_eq!(stock.get("b"),Some(&4));assert_eq!(w["society"]["frontier"]["parties"]["b"]["timber"],0);
    assert_eq!(w["society"]["frontier"]["parties"]["a"]["timber"],4);
}

#[test]
fn corrupt_escrow_ledger_or_claims_fail_without_fabricating_a_refusal() {
    let (mut w,p)=started();deposit(&mut w,&p,"a",4,4);
    for variant in 0..3 {
        let mut bad=w.clone();
        match variant {
            0=>bad["society"]["frontier"]["parties"]["a"]["ledger"]["cofounding_supplied_timber"]=json!(3),
            1=>bad["society"]["frontier"]["cofounding_drafts"]["records"][&p.id]["camp"]["deposits"][0]["quantity"]=json!(5),
            _=>bad["society"]["frontier"]["parties"]["a"]["cofounding_camp"]=json!("other"),
        }
        assert!(registry::load(&bad["society"],&bad["regional_graph"],4).is_err());
    }
}

#[test]
fn complete_native_owner_roundtrip_preserves_owned_escrow_and_release_history() {
    use teros_simulation::native_document::NativeDocument;
    let (mut w,p)=started();deposit(&mut w,&p,"a",4,4);
    w["setting_history"]["snapshots"]=json!([{"day":0,"opaque":"old"},{"day":1,"opaque":"latest"}]);
    let mut owner=NativeDocument::from_value(w.clone());
    let release=|world:&mut Value| {
        let a=action(world,&p,"a","cofounding_withdraw",5);
        camp::release(world,&p.id,EndReason::Withdrawal,&a,5).unwrap();
    };
    release(&mut w);owner.with_world(release).unwrap();
    assert_eq!(serde_json::to_value(&owner).unwrap(),w);
    let mut loaded=NativeDocument::read(serde_json::to_vec(&owner).unwrap().as_slice()).unwrap();
    loaded.with_world(|world|{assert!(book(world,5).records[&p.id].camp.as_ref().unwrap().escrow().unwrap().is_empty());}).unwrap();
}
