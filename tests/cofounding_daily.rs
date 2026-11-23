use serde_json::{json,Value};
use teros_simulation::{residents::{cofounding::{daily,registry,FOUND_TERMS},frontier_day,survival},native_document::NativeDocument};
#[path="common/cofounding.rs"]mod shared;
#[path="common/cofounding_work.rs"]mod work_helpers;
#[path="common/cofounding_foundation.rs"]mod foundation_setup;

// Explicit signed, finite fixtures isolate the daily dispatcher. These are not
// unmodified generation-policy or natural population-survival acceptance.
fn fixture(complete:bool)->Value {
    let (mut w,_)=foundation_setup::ready(FOUND_TERMS,complete);
    w["regional_graph"]["simulation_day"]=json!(8);
    // Only the two consenting families participate in these daily controls.
    w["society"]["frontier"]["parties"]["c"]["last_day"]=json!(9);
    for h in ["a","b"] {
        w["society"]["frontier"]["parties"][h]["last_day"]=json!(8);
        w["society"]["frontier"]["parties"][h]["fatigue"]=json!(0);
        for n in 0..2 {
            w["society"]["people"][format!("{h}/{n}")]["skills"]["foraging"]=json!(1);
            w["society"]["people"][format!("{h}/{n}")]["weights"]=json!({"settle":100000,"work":1,"wait":0,"travel":0,"construction":0});
        }
    }
    w["society"]["frontier"]["founding_spacing"]=json!("local_claims_v1");
    survival::initialize(&mut w["society"],8,true);
    w
}
fn choice(w:&Value,h:&str)->Value {
    let party=&w["society"]["frontier"]["parties"][h];
    let workers:Vec<_>=(0..2).map(|n|format!("{h}/{n}")).collect();
    let key=format!("{},{}",party["chunk"][0],party["chunk"][1]);
    frontier_day::choose(&w["society"],&w["regional_plan"],&w["regional_graph"],party,
        &w["society"]["frontier"]["patches"][key],3,&workers,9).unwrap()
}
#[test]
fn early_actor_founds_only_after_both_families_eat_and_keeps_original_decision() {
    let mut w=fixture(true);let counters=w["society"]["people"].clone();
    assert_eq!(choice(&w,"a")["chosen"],"cofounding_found");
    frontier_day::advance(&mut w,9).unwrap();
    let book=registry::load(&w["society"],&w["regional_graph"],9).unwrap();let f=book.records["pact/1"].foundation.as_ref().unwrap();
    assert_eq!(f.evidence.decision["group_id"],"a","the last household must not replace the actual actor");
    assert_eq!(w["regional_graph"]["sites"][0]["food_reserve"],78,"84 initial provisions minus both three-person meals");
    for h in ["a","b"] {
        assert_eq!(w["society"]["frontier"]["parties"][h]["ledger"]["consumed_food"],3);
        assert_eq!(w["society"]["frontier"]["parties"][h]["last_day"],9);
        assert_eq!(w["society"]["frontier"]["parties"][h]["status"],"established");
        let decisions:Vec<_>=w["society"]["decisions"].as_object().unwrap().values().filter(|d|d["day"]==9 && d["group_id"]==h).collect();
        assert_eq!(decisions.len(),1);let d=decisions[0];assert_eq!(d["chosen"],"cofounding_found");
        assert!(d.get("local_founding_claims").is_none(),"fellow signers are not rival camps");
        let speaker=d["actor_id"].as_str().unwrap();
        assert_eq!(w["society"]["people"][speaker]["decision_counter"].as_i64().unwrap(),counters[speaker]["decision_counter"].as_i64().unwrap()+1);
        assert!(w["regional_graph"]["committed_actions"][d["id"].as_str().unwrap()].as_i64().unwrap()>0);
    }
    let before=w.clone();frontier_day::advance(&mut w,9).unwrap();assert_eq!(w,before,"same day cannot repeat work or meals");
}
#[test]
fn founding_food_threshold_is_checked_after_every_meal() {
    let mut w=fixture(true);
    for h in ["a","b"] {w["society"]["frontier"]["parties"][h]["food"]=json!(14);}
    frontier_day::advance(&mut w,9).unwrap();
    assert!(w["regional_graph"]["sites"].as_array().unwrap().is_empty());
    let book=registry::load(&w["society"],&w["regional_graph"],9).unwrap();assert!(book.records["pact/1"].foundation.is_none());
    for h in ["a","b"] {
        assert_eq!(w["society"]["frontier"]["parties"][h]["food"],11);
        assert_eq!(w["society"]["frontier"]["parties"][h]["ledger"]["consumed_food"],3);
    }
}
#[test]
fn daily_weighted_building_uses_real_tools_labor_and_shared_escrow() {
    let mut w=fixture(false);
    for h in ["a","b"] {for n in 0..2 {w["society"]["people"][format!("{h}/{n}")]["weights"]=json!({"construction":100000,"work":1,"wait":0,"travel":0,"settle":0});}}
    assert_eq!(choice(&w,"a")["chosen"],"cofounding_build");
    frontier_day::advance(&mut w,9).unwrap();
    let book=registry::load(&w["society"],&w["regional_graph"],9).unwrap();let entry=&book.records["pact/1"];
    let p=teros_simulation::residents::cofounding::construction::replay(entry.camp.as_ref().unwrap(),&entry.agreement.proposal,9).unwrap();
    assert_eq!(p.labor,4);assert_eq!(p.finished.len(),1);assert_eq!(p.escrow.values().sum::<i64>(),4);
    for h in ["a","b"] {
        assert_eq!(w["society"]["frontier"]["parties"][h]["ledger"]["cofounding_build_labor"],6);
        assert_eq!(w["society"]["frontier"]["parties"][h]["tool_uses"],37);
        for n in 0..2 {assert!(w["society"]["labor"]["claims"][format!("{h}/{n}")].is_string());}
    }
}
#[test]
fn urgent_hunger_preserves_foraging_and_does_not_force_shared_work() {
    let mut w=fixture(true);w["society"]["frontier"]["parties"]["a"]["food"]=json!(0);
    let workers=vec!["a/0".into(),"a/1".into()];let party=&w["society"]["frontier"]["parties"]["a"];
    let key=format!("{},{}",party["chunk"][0],party["chunk"][1]);
    let options=frontier_day::options(&w["society"],&w["regional_plan"],&w["regional_graph"],party,&w["society"]["frontier"]["patches"][key],3,&workers,9).unwrap();
    let urgent=survival::prioritize(&w["society"],party,3,&options);
    assert!(urgent.get("forage").is_some());assert!(urgent.get("cofounding_found").is_none());assert!(urgent.get("abandon").is_none());
}
#[test]
fn full_native_owner_reload_matches_daily_decisions_and_preserves_history() {
    let mut w=fixture(true);w["setting_history"]["snapshots"]=json!([{"day":0,"opaque":"earlier"},{"day":8,"opaque":"latest"}]);
    teros_simulation::util::canonicalize_in_place(&mut w);
    let owner=NativeDocument::from_value(w.clone());let mut owner=NativeDocument::read(serde_json::to_vec(&owner).unwrap().as_slice()).unwrap();
    frontier_day::advance(&mut w,9).unwrap();owner.with_world(|w|frontier_day::advance(w,9)).unwrap().unwrap();
    assert!(serde_json::to_value(owner).unwrap()==w,"whole native owner must equal the independent ordinary execution");
}
#[test]
fn a_foreign_or_corrupt_camp_is_an_error_not_legacy_individual_building() {
    let mut w=fixture(true);w["society"]["frontier"]["parties"]["a"]["cofounding_camp"]=json!("missing");
    let p=&w["society"]["frontier"]["parties"]["a"];
    assert!(daily::offers(&w["society"],&w["regional_graph"],p,&["a/0".into()],9).is_err());
    let before = w.clone();
    assert!(frontier_day::advance(&mut w,9).is_err());
    assert_eq!(w,before,"invalid camp must fail before any meal or cursor mutation");
}
#[test]
fn an_existing_work_claim_refuses_without_fatal_error_or_free_construction() {
    let mut w=fixture(false);let p=shared::book(&w,9).records["pact/1"].agreement.proposal.clone();
    let a=work_helpers::work_action(&mut w,&p,"a",9,1,&["a/0","a/1"]);
    w["society"]["labor"]["actions"].as_object_mut().unwrap().remove(&a);
    w["society"]["labor"]["claims"]["a/0"]=json!("another_action");
    let before=w["society"]["frontier"]["parties"].clone();
    assert_eq!(daily::execute(&mut w,&a,9).unwrap()["reason"],"workers_unavailable");
    assert_eq!(w["society"]["frontier"]["parties"],before);
}

#[test]
fn later_household_starvation_invalidates_the_earlier_selected_founding_normally() {
    let mut w=fixture(true);
    w["society"]["frontier"]["parties"]["b"]["food"]=json!(0);
    w["society"]["frontier"]["parties"]["b"]["hunger"]=json!(2);
    for n in 0..2 {w["society"]["people"][format!("b/{n}")]["skills"]["foraging"]=json!(0);}
    assert_eq!(choice(&w,"a")["chosen"],"cofounding_found");
    frontier_day::advance(&mut w,9).unwrap();
    assert_eq!(w["society"]["people"]["b/2"]["alive"],false);
    assert!(w["regional_graph"]["sites"].as_array().unwrap().is_empty());
    let b=registry::load(&w["society"],&w["regional_graph"],9).unwrap();assert!(b.records["pact/1"].foundation.is_none());
    assert_eq!(w["society"]["frontier"]["parties"]["a"]["food"],39);
    assert!(w["setting_history"]["events"].as_array().unwrap().iter().any(|event|
        event["data"]["effects"]["reason"]=="camp_authority_changed"),"changed roster must yield a retained ordinary refusal");
}

#[test]
fn daily_supplies_move_only_owned_timber_once_and_keep_tool_durability() {
    let (mut w,_)=foundation_setup::camp_ready(FOUND_TERMS,None);
    w["regional_graph"]["simulation_day"]=json!(3);
    w["society"]["frontier"]["parties"]["c"]["last_day"]=json!(4);
    for h in ["a","b"] {
        w["society"]["frontier"]["parties"][h]["last_day"]=json!(3);
        for n in 0..2 {w["society"]["people"][format!("{h}/{n}")]["weights"]=json!({"work":100,"wait":0,"travel":0,"construction":0,"settle":0});}
    }
    survival::initialize(&mut w["society"],3,true);
    frontier_day::advance(&mut w,4).unwrap();
    let book=registry::load(&w["society"],&w["regional_graph"],4).unwrap();let camp=book.records["pact/1"].camp.as_ref().unwrap();
    assert_eq!(camp.deposits.len(),2);assert_eq!(camp.escrow().unwrap().values().sum::<i64>(),8);
    for h in ["a","b"] {
        assert_eq!(w["society"]["frontier"]["parties"][h]["timber"],0);
        assert_eq!(w["society"]["frontier"]["parties"][h]["ledger"]["cofounding_supplied_timber"],4);
        assert_eq!(w["society"]["frontier"]["parties"][h]["tool_uses"],40);
        assert_eq!(w["society"]["frontier"]["parties"][h]["ledger"]["consumed_food"],3);
    }
    let before=w.clone();frontier_day::advance(&mut w,4).unwrap();assert_eq!(w,before);
}

#[test]
fn a_hungry_named_signer_can_choose_withdrawal_and_preserve_owned_property_on_reload() {
    let mut w=fixture(false);
    w["society"]["frontier"]["parties"]["a"]["food"]=json!(0);
    // Explicit transaction-test preferences, not a natural-world survival control.
    for n in 0..2 {
        w["society"]["people"][format!("a/{n}")]["weights"]=json!({"wait":1000,"work":0,"travel":0,"settle":0,"construction":0});
    }
    let initial_choice=choice(&w,"a");
    assert!(initial_choice["weighted"].get("cofounding_withdraw").is_some(),
        "a valid signed withdrawal must survive the actual urgent daily-choice filter");
    // Pick a deterministic fixture counter at which this unchanged weighted
    // choice selects withdrawal rather than rest; this grants no new authority.
    let mut selected=None;
    for counter in 0..64 {
        for n in 0..2 {w["society"]["people"][format!("a/{n}")]["decision_counter"]=json!(counter);}
        let d=choice(&w,"a");
        if d["chosen"]=="cofounding_withdraw" {selected=Some(d);break;}
    }
    let selected=selected.expect("declared fixture has a seeded withdrawal opportunity");
    let actor=selected["speaker"].as_str().unwrap().to_owned();
    let counter=w["society"]["people"][&actor]["decision_counter"].as_i64().unwrap();
    w["setting_history"]["snapshots"]=json!([{"day":0,"opaque":"prior"},{"day":8,"opaque":"latest"}]);
    let input=serde_json::to_vec(&w).unwrap();
    let mut ordinary:Value=serde_json::from_slice(&input).unwrap();
    teros_simulation::util::canonicalize_in_place(&mut ordinary);
    let mut owner=NativeDocument::read(input.as_slice()).unwrap();
    frontier_day::advance(&mut ordinary,9).unwrap();
    owner.with_world(|w|frontier_day::advance(w,9)).unwrap().unwrap();
    assert_eq!(serde_json::to_value(&owner).unwrap(),ordinary);
    let book=registry::load(&ordinary["society"],&ordinary["regional_graph"],9).unwrap();
    let entry=&book.records["pact/1"];
    let ending=entry.ending.as_ref().unwrap();
    assert_eq!(ending.reason,registry::EndReason::Withdrawal);
    assert_eq!(ending.evidence.decision["actor_id"],actor);
    assert_eq!(ending.evidence.decision["actor_name"],ordinary["society"]["people"][&actor]["name"]);
    assert_eq!(ending.evidence.decision["chosen"],"cofounding_withdraw");
    assert_eq!(ordinary["society"]["people"][&actor]["decision_counter"],counter+1);
    let camp=entry.camp.as_ref().unwrap();
    assert_eq!(camp.release.as_ref().unwrap().refunds.iter().map(|r|r.quantity).sum::<i64>(),4,
        "only the unspent escrow is returned; the completed shelter still owns its timber");
    assert_eq!(camp.escrow().unwrap().values().sum::<i64>(),0);
    assert_eq!(teros_simulation::residents::cofounding::construction::replay(camp,&entry.agreement.proposal,9).unwrap().finished.len(),1);
    assert!(entry.foundation.is_none());assert!(book.commitments.is_empty());
    for h in ["a","b"] {assert!(ordinary["society"]["frontier"]["parties"][h].get("cofounding_camp").is_none());}
    assert_eq!(ordinary["society"]["frontier"]["parties"]["a"]["food"],0,"withdrawing grants no meal");
    assert_eq!(ordinary["society"]["frontier"]["parties"]["a"]["hunger"],1);
    let before=ordinary.clone();frontier_day::advance(&mut ordinary,9).unwrap();assert_eq!(ordinary,before);
}

#[test]
fn one_readonly_choice_reuses_offers_but_later_queries_recheck_current_state() {
    let mut w=fixture(true);let before=w.clone();
    let party=&w["society"]["frontier"]["parties"]["a"];
    let workers=vec!["a/0".into(),"a/1".into()];
    let key=format!("{},{}",party["chunk"][0],party["chunk"][1]);
    let run=teros_simulation::profiling::Session::start().unwrap();
    let options=frontier_day::options(&w["society"],&w["regional_plan"],&w["regional_graph"],party,
        &w["society"]["frontier"]["patches"][key],3,&workers,9).unwrap();
    let option_reads=run.finish()["components"]["cofounding.registry.load"]["calls"].as_u64().unwrap();
    let run=teros_simulation::profiling::Session::start().unwrap();
    let selected=choice(&w,"a");
    let choice_reads=run.finish()["components"]["cofounding.registry.load"]["calls"].as_u64().unwrap();
    assert!(option_reads>0);
    assert_eq!(choice_reads,option_reads,"attaching context must not repeat the already validated immutable offer query");
    let independent=daily::resident_offers(&w["society"],&w["regional_graph"],party,&workers,9).unwrap();
    let kind=selected["chosen"].as_str().unwrap();assert!(options.get(kind).is_some());
    assert_eq!(selected["cofounding_context"],independent[kind].context);
    assert_eq!(selected["crew"],json!(independent[kind].crew));
    assert_eq!(w,before,"query cannot spend work, move stocks or advance RNG");
    w["society"]["frontier"]["parties"]["a"]["fatigue"]=json!(6);
    let rested=choice(&w,"a");assert_eq!(rested["chosen"],"rest");
    assert!(rested.get("cofounding_context").is_none(),"a later call cannot reuse an earlier authority snapshot");
    w=before;w["society"]["frontier"]["cofounding_drafts"]["records"]["pact/1"]["agreement"]["proposal"]["terms"]=json!("unsupported");
    let party=&w["society"]["frontier"]["parties"]["a"];
    let key=format!("{},{}",party["chunk"][0],party["chunk"][1]);
    assert!(frontier_day::choose(&w["society"],&w["regional_plan"],&w["regional_graph"],party,
        &w["society"]["frontier"]["patches"][key],3,&workers,9).is_err(),"a fresh query must reject a changed malformed book");
}
