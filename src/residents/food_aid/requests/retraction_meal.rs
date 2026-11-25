//! Post-choice meal evidence for withdrawal preparation only.
//! Creates no withdrawal, work claim, transfer change or communicated retraction.
use super::{Intent,ACTION};
use serde::{Serialize,Deserialize};
use serde_json::{Value,json};
use crate::{util::{canonical,s,array},residents::{self,food_aid::{meal::{BeforeMeal,PostMeal},requests::{book::Book,communication}}}};
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error{Book,Frame,Decision,Receipt,Meal,ChangedHousehold,Unavailable}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence{pub intent:Intent,pub meal:PostMeal,pub decision_receipt:Value}
pub(in crate::residents::food_aid::requests) fn check_source(intent:&Intent,row:&Value)->Result<(),Error>{
 intent.check_retained().map_err(|_|Error::Decision)?;let d=&intent.decision;let q=&intent.draft;let n=&q.publication.need;let at=q.before_meal.day.checked_mul(crate::DAY).ok_or(Error::Frame)?;
 let id=row["id"].as_i64().filter(|n|*n>0).ok_or(Error::Receipt)?;
 if !crate::history::valid_event(row,at,id)||row["at"]!=at||row["domain"]!="decision"||row["kind"]!=ACTION||row["subject"]!=n.household
  ||row["cause"]!="frontier_needs"||row["location"]!=json!(q.contact.chunk)||row["data"]["action_id"]!=d["id"]||canonical(&row["data"]["decision"])!=canonical(d)
  ||row["data"]["attribution"]!=json!({"actor_id":d["actor_id"],"actor_name":d["actor_name"],"group_id":d["group_id"],"group_name":d["group_name"]}){return Err(Error::Receipt);}Ok(())
}
impl Evidence{
 pub fn check_retained(&self)->Result<(),Error>{
  check_source(&self.intent,&self.decision_receipt)?;self.meal.check_retained().map_err(|_|Error::Meal)?;
  let q=&self.intent.draft;let n=&q.publication.need;
  if canonical(&json!(self.meal.before))!=canonical(&json!(q.before_meal))||self.meal.actor_id!=n.author||self.meal.actor_name!=q.author_name||self.meal.decision_id!=s(&self.intent.decision["id"]){return Err(Error::Meal);}Ok(())
 }
}
pub fn capture(world:&Value,book:&Book,intent:&Intent,receipt:i64)->Result<Evidence,Error>{
 intent.check_retained().map_err(|_|Error::Decision)?;let q=&intent.draft;let b=&q.before_meal;
 if !book.public_needs(world,b.day).map_err(|_|Error::Book)?.contains(&q.publication)||!book.known_needs(world,&q.heard.listener,b.day).map_err(|_|Error::Book)?.contains(&q.heard){return Err(Error::Book);}
 capture_entered(world,intent,receipt)
}
/// Requires the exclusive caller to have freshly checked its request book.
/// Rechecks source/physical/contact facts without another historical replay.
pub(in crate::residents::food_aid::requests) fn capture_entered(world:&Value,intent:&Intent,receipt:i64)->Result<Evidence,Error>{
 intent.check_retained().map_err(|_|Error::Decision)?;let q=&intent.draft;let n=&q.publication.need;let b=&q.before_meal;let d=&intent.decision;let state=&world["society"];let graph=&world["regional_graph"];
 if world["setting_history"]["world"]!=n.world||state["world"]!=n.world||graph["world"]!=n.world{return Err(Error::Frame);}
 if canonical(&state["decisions"][s(&d["id"])])!=canonical(d){return Err(Error::Decision);}
 let members=residents::food_context::members(state,&n.household).map_err(|_|Error::Frame)?;
 if members!=b.members.iter().map(|m|m.id.clone()).collect::<Vec<_>>(){return Err(Error::ChangedHousehold);}
 let party=&state["frontier"]["parties"][&n.household];
 if party["id"]!=n.household{return Err(Error::Frame);}
 if ["established","dissolved"].contains(&s(&party["status"])){return Err(Error::ChangedHousehold);}
 if !party["travel"].as_object().ok_or(Error::Frame)?.is_empty(){return Err(Error::Unavailable);}
 let current=BeforeMeal::observe(state,graph,&n.household,b.day).map_err(|_|Error::Frame)?;
 if current.members!=b.members||current.fatigue!=b.fatigue||state["frontier"]["parties"][&n.household]["chunk"]!=json!(q.contact.chunk)||state["frontier"]["parties"][&n.household]["name"]!=q.household_name{return Err(Error::ChangedHousehold);}
 if !residents::worker_available_in_state(state,&n.author,&n.household,b.day,"food_request"){return Err(Error::Unavailable);}
 let contact=communication::observe(world,&n.household,&n.author,&q.heard.listener,b.day).map_err(|e|if e==communication::Error::Unavailable{Error::Unavailable}else{Error::Frame})?;
 if contact!=q.contact{return Err(Error::Unavailable);}
 let consumed=current.consumed_ledger.checked_sub(b.consumed_ledger).ok_or(Error::Meal)?;
 let meal=PostMeal{before:b.clone(),decision_id:s(&d["id"]).into(),actor_id:n.author.clone(),actor_name:q.author_name.clone(),consumed,closing_food:current.carried_food,closing_consumed_ledger:current.consumed_ledger,closing_hunger:current.underfed_days,support:current.previous_support};
 let row=array(&world["setting_history"]["events"]).iter().find(|r|r["id"]==receipt).ok_or(Error::Receipt)?;
 if receipt<=0||world["setting_history"]["sequence"].as_i64().map_or(true,|sequence|receipt>sequence){return Err(Error::Receipt);}
 let evidence=Evidence{intent:intent.clone(),meal,decision_receipt:row.clone()};evidence.check_retained()?;Ok(evidence)
}

#[cfg(test)]mod tests{
 use super::*;
 use super::super::tests::ready;
 fn prepared()->(Value,Book,Intent,i64){
  let(mut w,b,p)=ready(false);let draft=super::super::observe(&w,&b,"recipient","recipient/adult",p,"donor/adult",11).unwrap();let id="world/frontier/recipient/day/11";
  w["society"]["decisions"][id]=json!({"id":id,"day":11,"accepted":true,"chosen":ACTION,"action":ACTION,"actor_id":"recipient/adult","actor_name":draft.author_name,"group_id":"recipient","group_name":draft.household_name,"member_ids":["recipient/adult"],"options":{ACTION:1,"rest":1},"food_request_retraction":draft,"future":{"kept":true}});
  let intent=super::super::bind(&w,&b,&draft,id).unwrap();let receipt=crate::history::record(&mut w,"decision",ACTION,"recipient",json!({"action_id":id,"decision":intent.decision}),11,"frontier_needs",json!([1,1]));(w,b,intent,receipt)
 }
 // Controlled source-equation meal, not a naturally selected withdrawal.
 fn eat(w:&mut Value,intent:&Intent){let b=&intent.draft.before_meal;let count=b.members.len()as i64;let eaten=b.carried_food.min(count);let party=&mut w["society"]["frontier"]["parties"][&b.household];party["food"]=json!(b.carried_food-eaten);party["ledger"]["consumed_food"]=json!(b.consumed_ledger+eaten);party["hunger"]=json!(if eaten==count{0}else{b.underfed_days+1});residents::reproduction::meal(&mut w["society"],&b.household,b.day,eaten,count,&format!("frontier_subsistence/{}/day/{}",b.household,b.day));}
 #[test]fn withdrawal_choice_requires_its_actual_post_choice_meal(){let(w,b,intent,id)=prepared();let old=w.clone();assert_eq!(capture(&w,&b,&intent,id),Err(Error::Meal));assert_eq!(w,old);}
 #[test]fn retained_source_receipt_and_actual_meal_bind_without_cancelling_anything(){let(mut w,b,intent,id)=prepared();eat(&mut w,&intent);let before=(w.clone(),b.clone());let e=capture(&w,&b,&intent,id).unwrap();assert_eq!(e.meal.consumed,0);assert_eq!(e.meal.closing_hunger,2);assert!(e.check_retained().is_ok());assert_eq!((w,b),before);}
 #[test]fn missing_changed_or_foreign_decision_receipts_refuse(){for kind in ["missing","decision","receipt","world"]{let(mut w,b,intent,id)=prepared();eat(&mut w,&intent);match kind{"missing"=>{w["setting_history"]["events"].as_array_mut().unwrap().retain(|r|r["id"]!=id);},"decision"=>w["society"]["decisions"][s(&intent.decision["id"])]["accepted"]=json!(false),"receipt"=>{let row=w["setting_history"]["events"].as_array_mut().unwrap().iter_mut().find(|r|r["id"]==id).unwrap();row["subject"]=json!("other");},_=>w["setting_history"]["world"]=json!("foreign")};let before=w.clone();assert!(capture(&w,&b,&intent,id).is_err(),"{kind}");assert_eq!(w,before);}}
 #[test]fn post_choice_death_movement_new_claim_and_lost_contact_refuse(){for kind in ["child_died","all_dead","moved","claimed","listener_moved","listener_died"]{let(mut w,b,intent,id)=prepared();eat(&mut w,&intent);match kind{"child_died"=>w["society"]["people"]["recipient/child"]["alive"]=json!(false),"all_dead"=>{for who in ["recipient/adult","recipient/child"]{w["society"]["people"][who]["alive"]=json!(false);}},"moved"=>w["society"]["frontier"]["parties"]["recipient"]["chunk"]=json!([2,1]),"claimed"=>{w["society"]["labor"]["day"]=json!(11);w["society"]["labor"]["claims"]["recipient/adult"]=json!("other");},"listener_moved"=>w["society"]["frontier"]["parties"]["donor"]["chunk"]=json!([2,1]),_=>w["society"]["people"]["donor/adult"]["alive"]=json!(false)}let before=w.clone();let err=capture(&w,&b,&intent,id).unwrap_err();if ["child_died","all_dead"].contains(&kind){assert_eq!(err,Error::ChangedHousehold);}assert_eq!(w,before);}}
 #[test]fn stale_food_ledger_hunger_or_support_cannot_certify_a_meal(){for kind in ["food","ledger","hunger","support"]{let(mut w,b,intent,id)=prepared();eat(&mut w,&intent);match kind{"food"=>w["society"]["frontier"]["parties"]["recipient"]["food"]=json!(1),"ledger"=>w["society"]["frontier"]["parties"]["recipient"]["ledger"]["consumed_food"]=json!(1),"hunger"=>w["society"]["frontier"]["parties"]["recipient"]["hunger"]=json!(0),_=>w["society"]["people"]["recipient/child"]["reproductive"]["food"]["score"]=json!(99)};let before=w.clone();assert!(capture(&w,&b,&intent,id).is_err(),"{kind}");assert_eq!(w,before);}}
 #[test]fn native_runtime_transfer_keeps_raw_evidence_and_malformed_rosters_stay_fatal(){
  use crate::native_document::NativeDocument;
  let(mut w,b,intent,id)=prepared();eat(&mut w,&intent);let expected=capture(&w,&b,&intent,id).unwrap();let mut owner=NativeDocument::from_value(w.clone());assert_eq!(owner.with_world(|w|capture(w,&b,&intent,id)).unwrap().unwrap(),expected);
  for kind in ["duplicate","travel","bad_travel","retired"]{let mut bad=w.clone();match kind{
   "duplicate"=>bad["society"]["frontier"]["parties"]["recipient"]["household_members"].as_array_mut().unwrap().push(json!("recipient/adult")),
   "travel"=>bad["society"]["frontier"]["parties"]["recipient"]["travel"]=json!({"remaining":1}),
   "bad_travel"=>bad["society"]["frontier"]["parties"]["recipient"]["travel"]=json!("bad"),
   _=>bad["society"]["frontier"]["parties"]["recipient"]["status"]=json!("established")};
   let before=bad.clone();let expected=match kind{"travel"=>Error::Unavailable,"retired"=>Error::ChangedHousehold,_=>Error::Frame};assert_eq!(capture(&bad,&b,&intent,id),Err(expected));assert_eq!(bad,before);
  }
 }
 #[test]fn complete_native_owner_clone_reload_keep_the_same_prepared_evidence(){use crate::native_document::NativeDocument;let(mut w,b,intent,id)=prepared();eat(&mut w,&intent);crate::util::canonicalize_in_place(&mut w);let expected=capture(&w,&b,&intent,id).unwrap();let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();let before=serde_json::to_vec(&owner).unwrap();assert_eq!(owner.with_world(|w|capture(w,&b,&intent,id)).unwrap().unwrap(),expected);let mut cloned=owner.clone();assert_eq!(cloned.with_world(|w|capture(w,&b,&intent,id)).unwrap().unwrap(),expected);let mut reloaded=NativeDocument::read(before.as_slice()).unwrap();assert_eq!(reloaded.with_world(|w|capture(w,&b,&intent,id)).unwrap().unwrap(),expected);assert_eq!(serde_json::to_vec(&owner).unwrap(),before);}
}
