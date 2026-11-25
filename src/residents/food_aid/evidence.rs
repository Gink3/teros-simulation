//! Capture immediate published offer evidence. This does not publish an offer,
//! prove a meal, maintain an active/revoked book or authorize a future transfer.
use super::{Terms, Refusal};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use crate::util::{array,s};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error { Context(Refusal), Decision, Work, Receipt, Terms }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferEvidence {
    pub terms: Terms,
    pub decision: Value,
    pub work: Value,
    pub receipt: Value,
}
// Read-only choice preflight shared with the dispatcher, before any work claim.
pub(super) fn check_choice(t:&Terms,d:&Value)->Result<(),Error>{
    t.check_shape().map_err(Error::Context)?;let action=s(&d["id"]);
    if action.is_empty() || d["day"]!=t.offered_day || d["accepted"]!=true
        || !["food_aid_offer",super::requests::book::RESPOND].contains(&s(&d["chosen"])) || d["action"]!=d["chosen"]
        || d["actor_id"]!=t.author || d["actor_name"]!=t.author_name || d["group_id"]!=t.donor
        || s(&d["group_name"]).is_empty() || d["member_ids"]!=json!([t.author])
        || !d["options"].as_object().is_some_and(|m| !m.is_empty() && m.iter().all(|(k,v)|!k.is_empty()&&v.as_i64().is_some_and(|n|n>=0)))
        || !d["options"][s(&d["chosen"])].as_i64().is_some_and(|n|n>0) {
        return Err(Error::Decision);
    }
    if d["food_aid_context"]["terms"]!=json!(t) {return Err(Error::Terms);}
    super::requests::book::check_response_choice(t,d).map_err(|_|Error::Decision)?;
    Ok(())
}
impl OfferEvidence {
    /// Static retained-shape/attribution consistency only. Never substitutes
    /// current membership, archived existence, actual authority or meal proof.
    pub fn check_retained(&self)->Result<(),Error> {
        let t=&self.terms;let d=&self.decision;let action=s(&d["id"]);
        check_choice(t,d)?;
        if self.work.as_object().map(|m|m.len())!=Some(3) || self.work["kind"]!="food_aid_offer"
            || self.work["location"]!=t.donor || self.work["workers"]!=d["member_ids"] {return Err(Error::Work);}
        let e=&self.receipt;let at=t.offered_day.checked_mul(crate::DAY).ok_or(Error::Receipt)?;
        let id=e["id"].as_i64().filter(|n|*n>0).ok_or(Error::Receipt)?;
        if !crate::history::valid_event(e,at,id) || e["at"]!=at || e["domain"]!="frontier"
            || e["kind"]!="food_aid_offered" || e["subject"]!=t.donor
            || e["cause"]!=format!("decision/{action}") || e["data"]["action_id"]!=action
            || e["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]}) {
            return Err(Error::Receipt);
        }
        if e["data"]["effects"]!=json!({"outcome":"food_aid_offered","terms":t,"labor":1,"food_transferred":0}) {
            return Err(Error::Terms);
        }
        Ok(())
    }
}
/// Captures an already recorded choice, real labor claim and completed current
/// receipt. A caller's draft alone cannot fabricate these missing links.
/// Still NOT a post-meal witness, durable book entry or accepted transfer.
pub fn capture(world:&Value,terms:&Terms,action:&str)->Result<OfferEvidence,Error> {
    let state=&world["society"];let graph=&world["regional_graph"];let day=terms.offered_day;
    let (donor,recipient)=terms.current_households(state,graph,day).map_err(Error::Context)?;
    super::balances(terms,&donor,&recipient,day).map_err(Error::Context)?;
    if world["setting_history"]["world"]!=terms.world {return Err(Error::Receipt);}
    let d=&state["decisions"][action];if !d.is_object() || d["id"]!=action {return Err(Error::Decision);}
    let labor=&state["labor"];
    if labor["day"]!=day || labor["claims"][&terms.author]!=action {return Err(Error::Work);}
    if graph["action_day"]!=day {return Err(Error::Receipt);}
    let id=graph["committed_actions"][action].as_i64().filter(|n|*n>0).ok_or(Error::Receipt)?;
    let row=array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==id).ok_or(Error::Receipt)?;
    let at=day.checked_mul(crate::DAY).ok_or(Error::Receipt)?;
    let sequence=world["setting_history"]["sequence"].as_i64().filter(|n|*n>=id).ok_or(Error::Receipt)?;
    if !crate::history::valid_event(row,at,sequence) {return Err(Error::Receipt);}
    let out=OfferEvidence{terms:terms.clone(),decision:d.clone(),work:labor["actions"][action].clone(),receipt:row.clone()};
    out.check_retained()?;
    if d["group_name"]!=state["frontier"]["parties"][&terms.donor]["name"] {return Err(Error::Decision);}
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base()->(Value,Terms) {
        let(mut state,graph)=super::super::tests::fixture();
        state["frontier"]["parties"]["donor"]["name"]=json!("Alder household");
        let t=super::super::draft(&state,&graph,"donor","recipient","donor/adult",10,4,2,11).unwrap();
        (json!({"society":state,"regional_graph":graph,"setting_history":crate::history::empty("world")}),t)
    }
    // Declared contract choice, NOT a natural scheduler or source-weighted aid
    // run. Labor, lease, event publication and completion use real public APIs.
    fn publish(world:&mut Value,t:&Terms) {
        let d=json!({"id":"offer/10","day":10,"action":"food_aid_offer","chosen":"food_aid_offer","accepted":true,
            "actor_id":t.author,"actor_name":t.author_name,"group_id":t.donor,"group_name":"Alder household",
            "member_ids":[t.author],"options":{"food_aid_offer":7,"rest":3},"food_aid_context":{"terms":t}});
        let graph=world["regional_graph"].clone();
        crate::residents::remember_decision(&mut world["society"],&d,&graph);
        assert!(crate::residents::reserve_labor_in_state(&mut world["society"],10,"offer/10","food_aid_offer","donor",&[t.author.clone()]));
        crate::actions::claim_action(&mut world["regional_graph"],"offer/10",10).unwrap();
        let id=crate::history::record(world,"frontier","food_aid_offered","donor",
            json!({"action_id":"offer/10","effects":{"outcome":"food_aid_offered","terms":t,"labor":1,"food_transferred":0}}),
            10,"decision/offer/10",json!([1,1]));
        crate::actions::complete_action(&mut world["regional_graph"],"offer/10",id);
    }
    #[test]fn published_named_work_capture_is_read_only_and_strictly_serializable() {
        let(mut w,t)=base();publish(&mut w,&t);let before=w.clone();let e=capture(&w,&t,"offer/10").unwrap();
        assert_eq!(e.decision["actor_name"],"donor/adult");assert_eq!(e.work["workers"],json!(["donor/adult"]));
        assert!(!crate::residents::worker_available_in_state(&w["society"],"donor/adult","donor",10,"other"));
        let restored:OfferEvidence=serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();assert_eq!(restored,e);assert!(restored.check_retained().is_ok());assert_eq!(w,before);
    }
    #[test]fn drafts_and_declined_or_other_choices_cannot_become_offer_evidence() {
        let(mut w,t)=base();assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Decision));publish(&mut w,&t);
        w["society"]["decisions"]["offer/10"]["accepted"]=json!(false);assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Decision));
        w["society"]["decisions"]["offer/10"]["accepted"]=json!(true);w["society"]["decisions"]["offer/10"]["chosen"]=json!("rest");assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Decision));
    }
    #[test]fn unspent_or_wrong_household_work_is_not_consent() {
        let(mut w,t)=base();publish(&mut w,&t);w["society"]["labor"]["claims"]=json!({});assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Work));
        let(mut w,t)=base();publish(&mut w,&t);w["society"]["labor"]["actions"]["offer/10"]["location"]=json!("recipient");assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Work));
    }
    #[test]fn a_claim_without_a_completed_published_receipt_is_not_an_offer() {
        let(mut w,t)=base();publish(&mut w,&t);w["regional_graph"]["committed_actions"]["offer/10"]=json!(0);assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Receipt));
        let(mut w,t)=base();publish(&mut w,&t);w["setting_history"]["events"]=json!([]);assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Receipt));
        let(mut w,t)=base();publish(&mut w,&t);w["setting_history"]["sequence"]=json!(0);assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Receipt));
    }
    #[test]fn substituted_terms_or_hidden_food_transfers_are_rejected() {
        let(mut w,t)=base();publish(&mut w,&t);let mut other=t.clone();other.quantity+=1;assert_eq!(capture(&w,&other,"offer/10"),Err(Error::Terms));
        w["setting_history"]["events"][0]["data"]["effects"]["food_transferred"]=json!(4);assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Terms));
    }
    #[test]fn historical_capture_never_substitutes_a_new_author_or_roster() {
        let(mut w,t)=base();publish(&mut w,&t);let e=capture(&w,&t,"offer/10").unwrap();
        w["society"]["people"]["donor/adult"]["alive"]=json!(false);assert!(matches!(capture(&w,&t,"offer/10"),Err(Error::Context(Refusal::Roster))));
        assert!(e.check_retained().is_ok()); // History consistency is not current permission.
    }
    #[test]fn actor_and_cause_tampering_cannot_inherit_named_work() {
        let(mut w,t)=base();publish(&mut w,&t);w["society"]["decisions"]["offer/10"]["actor_id"]=json!("recipient/adult");assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Decision));
        let(mut w,t)=base();publish(&mut w,&t);w["setting_history"]["events"][0]["cause"]=json!("calendar");assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Receipt));
        let(mut w,t)=base();publish(&mut w,&t);w["setting_history"]["events"][0]["data"]["attribution"]["actor_id"]=json!("other");assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Receipt));
    }
    #[test]fn unknown_serialized_authority_flags_and_old_clocks_are_rejected() {
        let(mut w,t)=base();publish(&mut w,&t);let e=capture(&w,&t,"offer/10").unwrap();let mut v=serde_json::to_value(e).unwrap();v["already_authorized"]=json!(true);assert!(serde_json::from_value::<OfferEvidence>(v).is_err());
        w["society"]["labor"]["day"]=json!(9);assert_eq!(capture(&w,&t,"offer/10"),Err(Error::Work));
    }
}
