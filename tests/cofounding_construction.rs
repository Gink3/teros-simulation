use serde_json::{json,Value};
use teros_simulation::{history,residents::{self,cofounding::{camp,construction,registry::{self,EndReason},Proposal,BUILD_TERMS,CAMP_TERMS}}};
#[path="common/cofounding.rs"]
mod shared;
use shared::*;

fn setup(terms:&str,deposit_b:bool,adolescent:bool)->(Value,Proposal) {
    let (mut w,ids)=fixture();registry::initialize_drafts(&mut w).unwrap();
    for h in ["a","b"] {
        let party=&mut w["society"]["frontier"]["parties"][h];party["timber"]=json!(4);party["ledger"]["initial_timber"]=json!(4);
        for n in 0..3 {w["society"]["people"][format!("{h}/{n}")]["skills"]["building"]=json!(1);}
    }
    if adolescent {w["society"]["people"]["a/2"]["born_day"]=json!(-16*365);}
    let mut p=proposal(&w,"pact/1","a",&ids,1);p.terms=terms.into();register(&mut w,&p,1);
    respond(&mut w,&p,"a",2);respond(&mut w,&p,"b",2);
    let a=action(&mut w,&p,"a","cofounding_camp",3);camp::start(&mut w,&p.id,&a,3).unwrap();
    for h in if deposit_b {vec!["a","b"]} else {vec!["a"]} {
        supply(&mut w,&p,h,4);
    }
    (w,p)
}
fn supply(w:&mut Value,p:&Proposal,h:&str,day:i64) {
    let a=action(w,p,h,"cofounding_supply",day);
    w["society"]["decisions"][&a]["cofounding_context"]["quantity"]=json!(4);
    assert!(camp::supply(w,&p.id,&a,4,day).unwrap().get("history_id").is_some());
}
fn work_action(w:&mut Value,p:&Proposal,h:&str,day:i64,unit:i64,members:&[&str])->String {
    w["regional_graph"]["simulation_day"]=json!(day-1);
    let a=format!("{}/{h}/cofounding_build/day/{day}",p.id);
    let workers:Vec<_>=members.iter().map(|id|id.to_string()).collect();
    let decision=json!({"id":a,"day":day,"accepted":true,"action":"cofounding_build","chosen":"cofounding_build",
        "actor_id":workers[0],"actor_name":w["society"]["people"][&workers[0]]["name"],"group_id":h,
        "group_name":format!("House {h}"),"member_ids":workers,"cofounding_context":{"proposal":p,"unit":unit}});
    w["society"]["decisions"][&a]=decision.clone();
    let _=residents::reserve_labor_in_state(&mut w["society"],day,&a,"cofounding_build",h,&workers);
    history::record(w,"decision","cofounding_build",h,json!({"action_id":a,"decision":decision}),day,"signed shared project",json!(p.chunk));a
}
fn build(w:&mut Value,p:&Proposal,h:&str,day:i64,unit:i64,members:&[&str])->Value {
    let a=work_action(w,p,h,day,unit,members);construction::build(w,&p.id,&a,day).unwrap()
}
fn progress(w:&Value,p:&Proposal,day:i64)->construction::Progress {
    let b=book(w,day);construction::replay(b.records[&p.id].camp.as_ref().unwrap(),p,day).unwrap()
}
fn finish_first(w:&mut Value,p:&Proposal) {
    for (h,day,crew) in [("a",5,vec!["a/0","a/1"]),("b",5,vec!["b/0","b/1"]),
        ("a",6,vec!["a/0","a/1"]),("b",6,vec!["b/0","b/1"])] {
        assert!(build(w,p,h,day,0,&crew).get("history_id").is_some());
    }
}

#[test]
fn eight_real_person_days_finish_one_four_place_shelter_from_four_owned_timber() {
    let (mut w,p)=setup(BUILD_TERMS,true,false);
    build(&mut w,&p,"a",5,0,&["a/0","a/1"]);
    let r=progress(&w,&p,5);assert_eq!(r.capacity(),0);assert_eq!(r.labor,2);assert_eq!(r.escrow.values().sum::<i64>(),8);
    build(&mut w,&p,"b",5,0,&["b/0","b/1"]);build(&mut w,&p,"a",6,0,&["a/0","a/1"]);
    assert_eq!(progress(&w,&p,6).capacity(),0);
    build(&mut w,&p,"b",6,0,&["b/0","b/1"]);
    let r=progress(&w,&p,6);assert_eq!(r.capacity(),4);assert_eq!(r.labor,0);assert_eq!(r.escrow.values().sum::<i64>(),4);
    assert_eq!(r.finished[0].person_days.values().sum::<i64>(),8);
    assert_eq!(r.finished[0].material_sources.get("a"),Some(&4));assert_eq!(r.finished[0].owners,vec!["a","b"]);
    assert!(w["regional_graph"]["sites"].as_array().unwrap().is_empty(),"a finished camp shelter is not an invented town");
}

#[test]
fn all_planned_shelters_spend_the_full_budget_and_no_third_shelter_is_created() {
    let (mut w,p)=setup(BUILD_TERMS,true,false);finish_first(&mut w,&p);
    for day in [7,8] {build(&mut w,&p,"a",day,1,&["a/0","a/1"]);build(&mut w,&p,"b",day,1,&["b/0","b/1"]);}
    let r=progress(&w,&p,8);assert_eq!(r.capacity(),8);assert!(r.escrow.is_empty());
    assert_eq!(r.finished[0].id,"pact/1/shelter/0");assert_eq!(r.finished[1].id,"pact/1/shelter/1");
    for h in ["a","b"] {
        assert_eq!(w["society"]["frontier"]["parties"][h]["ledger"]["cofounding_spent_timber"],4);
        assert_eq!(w["society"]["frontier"]["parties"][h]["ledger"]["cofounding_build_labor"],8);
        assert_eq!(w["society"]["frontier"]["parties"][h]["tool_uses"],36);
    }
    let a=work_action(&mut w,&p,"b",9,2,&["b/0"]);let before=w.clone();
    assert_eq!(construction::build(&mut w,&p.id,&a,9).unwrap()["reason"],"housing_complete");assert_eq!(w,before);
}

#[test]
fn older_camp_terms_cannot_authorize_spending_another_households_escrow() {
    let (mut w,p)=setup(CAMP_TERMS,true,false);let a=work_action(&mut w,&p,"b",5,0,&["b/0"]);let before=w.clone();
    assert_eq!(construction::build(&mut w,&p.id,&a,5).unwrap()["reason"],"construction_terms_not_signed");assert_eq!(w,before);
}

#[test]
fn no_owned_usable_tool_or_skill_means_no_work_no_progress_and_no_stock_changes() {
    for variant in 0..4 {
        let (mut w,p)=setup(BUILD_TERMS,true,false);
        match variant {
            0=>w["society"]["frontier"]["parties"]["a"]["tools"]["axe"]=json!(0),
            1=>w["society"]["frontier"]["parties"]["a"]["tool_uses"]=json!(0),
            2=>w["society"]["people"]["a/0"]["skills"]["building"]=json!(0),
            _=>w["society"]["frontier"]["parties"]["a"]["fatigue"]=json!(6),
        }
        let a=work_action(&mut w,&p,"a",5,0,&["a/0"]);let before=w.clone();
        assert_eq!(construction::build(&mut w,&p.id,&a,5).unwrap()["outcome"],"cofounding_unavailable");assert_eq!(w,before);
    }
}

#[test]
fn changed_work_claim_or_unit_is_a_normal_refusal_before_tool_use() {
    for variant in 0..2 {
        let (mut w,p)=setup(BUILD_TERMS,true,false);let a=work_action(&mut w,&p,"a",5,if variant==0 {1}else{0},&["a/0"]);
        if variant==1 {w["society"]["labor"]["claims"]["a/0"]=json!("other work");}
        let before=w.clone();assert_eq!(construction::build(&mut w,&p.id,&a,5).unwrap()["outcome"],"cofounding_unavailable");assert_eq!(w,before);
    }
}

#[test]
fn work_does_not_start_until_four_real_timber_are_available() {
    let (mut w,p)=setup(BUILD_TERMS,false,false);finish_first(&mut w,&p);
    let a=work_action(&mut w,&p,"b",7,1,&["b/0"]);let before=w.clone();
    assert_eq!(construction::build(&mut w,&p.id,&a,7).unwrap()["reason"],"owned_timber_unavailable");assert_eq!(w,before);
}

#[test]
fn a_second_family_can_supply_after_work_starts_without_reallocating_its_funded_unit() {
    let (mut w,p)=setup(BUILD_TERMS,false,false);build(&mut w,&p,"a",5,0,&["a/0","a/1"]);
    supply(&mut w,&p,"b",5);build(&mut w,&p,"b",6,0,&["b/0","b/1"]);
    build(&mut w,&p,"a",6,0,&["a/0","a/1"]);build(&mut w,&p,"b",7,0,&["b/0","b/1"]);
    let r=progress(&w,&p,7);assert_eq!(r.finished[0].material_sources.get("a"),Some(&4));assert_eq!(r.escrow.get("b"),Some(&4));
}

#[test]
fn excess_workers_do_not_gain_unearned_person_days_at_the_completion_boundary() {
    let (mut w,p)=setup(BUILD_TERMS,true,false);
    build(&mut w,&p,"a",5,0,&["a/0","a/1"]);build(&mut w,&p,"b",5,0,&["b/0","b/1"]);
    build(&mut w,&p,"a",6,0,&["a/0","a/1"]);build(&mut w,&p,"b",6,0,&["b/0"]);
    let a=work_action(&mut w,&p,"a",7,0,&["a/0","a/1"]);let before=w.clone();
    assert_eq!(construction::build(&mut w,&p.id,&a,7).unwrap()["reason"],"worker_count_changed");assert_eq!(w,before);
    build(&mut w,&p,"b",7,0,&["b/0"]);assert_eq!(progress(&w,&p,7).capacity(),4);
}

#[test]
fn sixteen_year_old_members_can_help_but_younger_children_cannot_supply_labor() {
    let (mut w,p)=setup(BUILD_TERMS,true,true);
    assert!(!p.households["a"].adults.contains(&"a/2".into()));
    assert!(build(&mut w,&p,"a",5,0,&["a/2"]).get("history_id").is_some());
    let a=work_action(&mut w,&p,"b",5,0,&["b/2"]);let before=w.clone();
    assert_eq!(construction::build(&mut w,&p.id,&a,5).unwrap()["reason"],"workers_unavailable");assert_eq!(w,before);
}

#[test]
fn release_refunds_unspent_partial_escrow_but_preserves_finished_structures_and_spent_tools() {
    let (mut w,p)=setup(BUILD_TERMS,true,false);finish_first(&mut w,&p);
    build(&mut w,&p,"a",7,1,&["a/0","a/1"]);
    let a=action(&mut w,&p,"b","cofounding_withdraw",8);camp::release(&mut w,&p.id,EndReason::Withdrawal,&a,8).unwrap();
    let b=book(&w,8);let c=b.records[&p.id].camp.as_ref().unwrap();let r=construction::replay(c,&p,8).unwrap();
    assert_eq!(r.capacity(),4);assert_eq!(r.labor,2);assert!(c.escrow().unwrap().is_empty());
    assert_eq!(w["society"]["frontier"]["parties"]["a"]["timber"],0);
    assert_eq!(w["society"]["frontier"]["parties"]["b"]["timber"],4);
    assert_eq!(w["society"]["frontier"]["parties"]["a"]["tool_uses"],37);
}

#[test]
fn repeating_a_build_action_cannot_add_labor_or_spend_a_second_tool_use() {
    let (mut w,p)=setup(BUILD_TERMS,true,false);let a=work_action(&mut w,&p,"a",5,0,&["a/0","a/1"]);
    construction::build(&mut w,&p.id,&a,5).unwrap();let before=w.clone();
    assert_eq!(construction::build(&mut w,&p.id,&a,5).unwrap()["reason"],"already_executed");assert_eq!(w,before);
}

#[test]
fn corrupt_material_tool_labor_or_sequence_evidence_is_not_accepted_as_progress() {
    let (mut w,p)=setup(BUILD_TERMS,true,false);finish_first(&mut w,&p);
    for variant in 0..4 {
        let mut bad=w.clone();let row=&mut bad["society"]["frontier"]["cofounding_drafts"]["records"][&p.id]["camp"]["construction"][0];
        match variant {0=>row["progress_after"]=json!(3),1=>row["tools"]["after"]=json!(40),
            2=>row["sequence"]=json!(1),_=>row["funding"]=json!({"b":4})}
        assert!(registry::load(&bad["society"],&bad["regional_graph"],6).is_err());
    }
}

#[test]
fn complete_native_document_reload_preserves_partial_work_and_identical_completion() {
    use teros_simulation::native_document::NativeDocument;
    let (mut w,p)=setup(BUILD_TERMS,true,false);build(&mut w,&p,"a",5,0,&["a/0","a/1"]);
    w["setting_history"]["snapshots"]=json!([{"day":0,"opaque":"old"},{"day":1,"opaque":"latest"}]);
    let owner=NativeDocument::from_value(w.clone());let bytes=serde_json::to_vec(&owner).unwrap();
    let mut restored=NativeDocument::read(bytes.as_slice()).unwrap();
    let complete=|world:&mut Value| {
        build(world,&p,"b",5,0,&["b/0","b/1"]);build(world,&p,"a",6,0,&["a/0","a/1"]);build(world,&p,"b",6,0,&["b/0","b/1"]);
    };
    complete(&mut w);restored.with_world(complete).unwrap();assert_eq!(serde_json::to_value(restored).unwrap(),w);
    assert_eq!(progress(&w,&p,6).capacity(),4);
}

#[test]
fn standalone_construction_replay_checks_origin_and_stock_evidence_without_trusting_a_cached_book() {
    let (w,p)=setup(BUILD_TERMS,true,false);let b=book(&w,4);let original=b.records[&p.id].camp.as_ref().unwrap();
    for variant in 0..3 {
        let mut c=original.clone();
        match variant {
            0=>c.deposits[0].carried_after=4,
            1=>c.started.decision["actor_id"]=json!("someone else"),
            _=>c.deposits[0].evidence.decision["cofounding_context"]["quantity"]=json!(0),
        }
        assert!(construction::replay(&c,&p,4).is_err());
    }
}
