//! Post-choice meal evidence for request preparation. Not publication or work.
//! Captures an actual saved choice/receipt and post-meal state only. It does
//! not publish a request, claim work, grant donor authority or change a world.
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use crate::{util::{canonical,s,array},residents::food_aid::{meal::{BeforeMeal,PostMeal},requests::{Intent,ACTION}}};
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error{Intent,Frame,Decision,Receipt,Meal,ChangedHousehold,Unavailable}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MealEvidence{pub intent:Intent,pub meal:PostMeal,pub decision_receipt:Value}
impl MealEvidence{
    pub fn check_retained(&self)->Result<(),Error>{
        self.intent.check_retained().map_err(|_|Error::Intent)?;
        self.meal.check_retained().map_err(|_|Error::Meal)?;
        let r=&self.intent.request;let d=&self.intent.decision;let m=&self.meal;let e=&self.decision_receipt;
        if canonical(&json!(m.before))!=canonical(&json!(r.before_meal))||m.decision_id!=s(&d["id"])
            ||m.actor_id!=r.author||m.actor_name!=r.author_name{return Err(Error::Meal);}
        let at=r.observed_day.checked_mul(crate::DAY).ok_or(Error::Frame)?;
        let id=e["id"].as_i64().filter(|n|*n>0).ok_or(Error::Receipt)?;
        if !crate::history::valid_event(e,at,id)||e["at"]!=at||e["domain"]!="decision"||e["kind"]!=ACTION
            ||e["subject"]!=r.household||e["cause"]!="frontier_needs"||e["location"]!=json!(r.chunk)
            ||e["data"]["action_id"]!=d["id"]||canonical(&e["data"]["decision"])!=canonical(d)
            ||e["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]}){
            return Err(Error::Receipt);
        }
        Ok(())
    }
}
pub fn capture(world:&Value,intent:&Intent,decision_receipt:i64)->Result<MealEvidence,Error>{
    intent.check_retained().map_err(|_|Error::Intent)?;
    let r=&intent.request;let state=&world["society"];let graph=&world["regional_graph"];let d=&intent.decision;
    if world["setting_history"]["world"]!=r.world||state["world"]!=r.world||graph["world"]!=r.world{return Err(Error::Frame);}
    if canonical(&state["decisions"][s(&d["id"])])!=canonical(d){return Err(Error::Decision);}
    let current=BeforeMeal::observe(state,graph,&r.household,r.observed_day).map_err(|_|Error::Frame)?;
    if current.members!=r.before_meal.members||current.fatigue!=r.before_meal.fatigue
        ||state["frontier"]["parties"][&r.household]["chunk"]!=json!(r.chunk)
        ||state["frontier"]["parties"][&r.household]["name"]!=r.household_name{return Err(Error::ChangedHousehold);}
    if !crate::residents::worker_available_in_state(state,&r.author,&r.household,r.observed_day,"food_request"){
        return Err(Error::Unavailable);
    }
    let consumed=current.consumed_ledger.checked_sub(r.before_meal.consumed_ledger).ok_or(Error::Meal)?;
    let meal=PostMeal{before:r.before_meal.clone(),decision_id:s(&d["id"]).into(),actor_id:r.author.clone(),actor_name:r.author_name.clone(),
        consumed,closing_food:current.carried_food,closing_consumed_ledger:current.consumed_ledger,closing_hunger:current.underfed_days,support:current.previous_support};
    let row=array(&world["setting_history"]["events"]).iter().find(|e|e["id"]==decision_receipt).ok_or(Error::Receipt)?;
    let seq=world["setting_history"]["sequence"].as_i64().ok_or(Error::Receipt)?;
    if decision_receipt<=0||seq<decision_receipt{return Err(Error::Receipt);}
    let evidence=MealEvidence{intent:intent.clone(),meal,decision_receipt:row.clone()};evidence.check_retained()?;Ok(evidence)
}
#[cfg(test)]pub(super) mod tests{
    use super::*;
    pub(in crate::residents::food_aid::requests) fn prepared()->(Value,Intent,i64){prepared_with_ledger(0)}
    pub(in crate::residents::food_aid::requests) fn prepared_with_ledger(consumed_ledger:i64)->(Value,Intent,i64){
        let mut w=json!({"society":{"world":"world","reproduction":{"version":1},"people":{},"decisions":{},"labor":{"day":9,"claims":{}},
            "frontier":{"survival":{"version":2,"meal_order":"chosen_foraging_before_meal"},"parties":{"h":{"id":"h","name":"Household","status":"camped","last_day":10,"travel":{},"chunk":[1,1],"food":1,"fatigue":0,"hunger":0,"ledger":{"consumed_food":consumed_ledger},"household_members":["adult","child"]}}}},
            "regional_graph":{"world":"world","simulation_day":9,"chunk_grid":[4,4],"day_work":{"version":15,"day":10,"stage":20}},"setting_history":crate::history::empty("world")});
        for(id,born)in [("adult",-8000),("child",-1000)]{
            w["society"]["people"][id]=json!({"id":id,"name":id,"alive":true,"household_id":"h","location":"h","born_day":born});
        }
        let request=crate::residents::food_aid::requests::draft(&w["society"],&w["regional_graph"],"h","adult",10,11).unwrap();
        let id="world/frontier/h/day/10";let decision=json!({"id":id,"day":10,"action":ACTION,"chosen":ACTION,"accepted":true,"actor_id":"adult","actor_name":"adult","group_id":"h","group_name":"Household","member_ids":["adult"],"options":{ACTION:1,"rest":1},"food_request_context":{"request":request}});
        w["society"]["decisions"][id]=decision.clone();let intent=crate::residents::food_aid::requests::bind(&w,&request,id).unwrap();
        let receipt=crate::history::record(&mut w,"decision",ACTION,"h",json!({"action_id":id,"decision":decision}),10,"frontier_needs",json!([1,1]));
        (w,intent,receipt)
    }
    // Controlled source-equation debit, not a real naturally selected request
    // or full frontier-day run. The public source meal observer writes support.
    pub(in crate::residents::food_aid::requests) fn eat(w:&mut Value){
        let p=&mut w["society"]["frontier"]["parties"]["h"];
        let prior=p["ledger"]["consumed_food"].as_i64().unwrap();
        p["food"]=json!(0);p["ledger"]["consumed_food"]=json!(prior+1);p["hunger"]=json!(1);
        crate::residents::politics::meal(&mut w["society"],"h",10,1,2,"frontier_subsistence/h/day/10");
    }
    #[test]fn premeal_intent_is_not_a_postmeal_certificate(){let(w,i,r)=prepared();assert_eq!(capture(&w,&i,r),Err(Error::Meal));}
    #[test]fn observed_source_meal_and_real_named_receipt_bind_without_mutation(){
        let(mut w,i,r)=prepared();eat(&mut w);let old=w.clone();let e=capture(&w,&i,r).unwrap();assert_eq!(e.meal.consumed,1);assert_eq!(e.meal.closing_food,0);assert_eq!(w,old);
        let e:MealEvidence=serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();assert!(e.check_retained().is_ok());
        let mut owner=crate::native_document::NativeDocument::from_value(w);
        let before=serde_json::to_vec(&owner).unwrap();assert_eq!(owner.with_world(|w|capture(w,&i,r)).unwrap().unwrap(),e);assert_eq!(serde_json::to_vec(&owner).unwrap(),before);
    }
    #[test]fn postmeal_death_movement_and_new_work_cannot_inherit_a_choice(){
        for kind in ["death","move","claim","fatigue"]{
            let(mut w,i,r)=prepared();eat(&mut w);
            match kind{"death"=>w["society"]["people"]["child"]["alive"]=json!(false),"move"=>w["society"]["frontier"]["parties"]["h"]["chunk"]=json!([2,1]),
                "claim"=>{w["society"]["labor"]["day"]=json!(10);w["society"]["labor"]["claims"]["adult"]=json!("other");},_=>w["society"]["frontier"]["parties"]["h"]["fatigue"]=json!(1)};
            let old=w.clone();assert!(capture(&w,&i,r).is_err(),"{kind}");assert_eq!(w,old);
        }
    }
    #[test]fn stale_receipts_decisions_and_meal_counters_are_not_repaired(){
        for kind in ["receipt","decision","food","hunger","ledger","support","world"]{
            let(mut w,i,r)=prepared();eat(&mut w);
            match kind{"receipt"=>w["setting_history"]["events"][0]["subject"]=json!("other"),"decision"=>w["society"]["decisions"]["world/frontier/h/day/10"]["accepted"]=json!(false),
                "food"=>w["society"]["frontier"]["parties"]["h"]["food"]=json!(1),"hunger"=>w["society"]["frontier"]["parties"]["h"]["hunger"]=json!(0),
                "ledger"=>w["society"]["frontier"]["parties"]["h"]["ledger"]["consumed_food"]=json!(2),"support"=>w["society"]["people"]["child"]["reproductive"]["food"]["received"]=json!(1.0),
                _=>w["setting_history"]["world"]=json!("other")};
            assert!(capture(&w,&i,r).is_err(),"{kind}");
        }
    }
    #[test]fn a_third_short_meal_is_never_a_live_roster_witness(){
        let(mut w,mut i,r)=prepared();i.request.before_meal.underfed_days=2;
        i.decision["food_request_context"]["request"]=json!(i.request);
        w["society"]["decisions"]["world/frontier/h/day/10"]=i.decision.clone();
        w["setting_history"]["events"][0]["data"]["decision"]=i.decision.clone();eat(&mut w);
        w["society"]["frontier"]["parties"]["h"]["hunger"]=json!(3);
        assert_eq!(capture(&w,&i,r),Err(Error::Meal));
    }
}
