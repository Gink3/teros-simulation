//! Read-only request withdrawal preparation and exact saved-choice binding.
//! No chooser, paid work, withdrawal receipt or message/book mutation is installed.
#[path="retraction_meal.rs"]
pub mod meal;
use crate::{residents::{self,food_aid::{meal::BeforeMeal,requests::{book::{Book,PublishedNeed},communication::{self,Contact,HeardNeed}}}},util::{canonical,s}};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
pub const ACTION:&str="food_request_revoke";
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error{Book,Inactive,Authority,Unavailable,Meal(crate::residents::food_aid::meal::Error),Contact(communication::Error),Shape,Decision}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft{
 pub version:u32,pub publication:PublishedNeed,pub heard:HeardNeed,pub before_meal:BeforeMeal,
 pub household_name:String,pub author_name:String,pub contact:Contact,
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent{pub draft:Draft,pub decision:Value}
impl Draft{
 pub fn check_shape(&self)->Result<(),Error>{
  self.publication.need.check_shape().map_err(|_|Error::Shape)?;self.heard.check_shape().map_err(|_|Error::Shape)?;
  self.before_meal.check_shape().map_err(|_|Error::Shape)?;self.contact.check_shape().map_err(|_|Error::Shape)?;
  let n=&self.publication.need;let b=&self.before_meal;let c=&self.contact;
  if self.version!=1||self.publication.receipt<=0||self.heard.publication!=self.publication||b.world!=n.world||b.household!=n.household
   ||b.day<n.observed_day||b.day>n.expires_day||b.fatigue>=6||self.household_name.is_empty()||self.author_name.is_empty()
   ||!b.members.iter().any(|m|m.id==n.author&&m.name==self.author_name&&b.day.checked_sub(m.born_day).is_some_and(|age|age>=16*365))
   ||c.world!=n.world||c.day!=b.day||c.household==n.household||c.member.id!=self.heard.listener{return Err(Error::Shape);}Ok(())
 }
 pub fn recheck(&self,world:&Value,book:&Book)->Result<(),Error>{
  self.check_shape()?;
  let actual=observe(world,book,&self.publication.need.household,&self.publication.need.author,self.publication.receipt,&self.heard.listener,self.before_meal.day)?;
  if actual!=*self{return Err(Error::Unavailable);}Ok(())
 }
}
/// A caller supplies the original known addressee, never a guessed wealthy donor.
/// Active publication and individual knowledge are reconstructed by the real book.
pub fn observe(world:&Value,book:&Book,household:&str,author:&str,publication:i64,listener:&str,day:i64)->Result<Draft,Error>{
 let published=book.public_needs(world,day).map_err(|_|Error::Book)?.into_iter().find(|p|p.receipt==publication).ok_or(Error::Inactive)?;
 if published.need.household!=household||published.need.author!=author{return Err(Error::Authority);}
 let heard=book.known_needs(world,listener,day).map_err(|_|Error::Book)?.into_iter().find(|h|h.publication==published).ok_or(Error::Authority)?;
 let rules=super::policy::saved_rules(world).map_err(|_|Error::Book)?;
 observe_known(&world["society"],&world["regional_graph"],published,heard,day,rules.as_ref().and_then(|r|r.contact_scope.as_ref()))
}
/// Exclusive-pass preparation from an already validated book view.
pub(in crate::residents::food_aid::requests) fn observe_known(state:&Value,graph:&Value,published:PublishedNeed,heard:HeardNeed,day:i64,scope:Option<&super::choices::ContactScope>)->Result<Draft,Error>{
 let household=&published.need.household;let author=&published.need.author;let listener=&heard.listener;
 let contact=communication::observe_in_scope(state,graph,household,author,listener,day,scope).map_err(Error::Contact)?;
 let before_meal=BeforeMeal::observe(state,graph,household,day).map_err(Error::Meal)?;
 if before_meal.fatigue>=6||!residents::worker_available_in_state(state,author,household,day,"food_request"){return Err(Error::Unavailable);}
 let household_name=s(&state["frontier"]["parties"][household]["name"]).into();let author_name=s(&state["people"][author]["name"]).into();
 let draft=Draft{version:1,publication:published,heard,before_meal,household_name,author_name,contact};draft.check_shape()?;Ok(draft)
}
impl Intent{
 pub fn check_retained(&self)->Result<(),Error>{
  self.draft.check_shape()?;let d=&self.decision;let q=&self.draft;let n=&q.publication.need;let day=q.before_meal.day;
  if d["id"]!=format!("{}/frontier/{}/day/{day}",n.world,n.household)||d["day"]!=day||d["accepted"]!=true||d["action"]!=ACTION||d["chosen"]!=ACTION
   ||d["actor_id"]!=n.author||d["actor_name"]!=q.author_name||d["group_id"]!=n.household||d["group_name"]!=q.household_name||d["member_ids"]!=json!([n.author])
   ||!d["options"].as_object().is_some_and(|o|!o.is_empty()&&o.iter().all(|(k,v)|!k.is_empty()&&v.as_i64().is_some_and(|n|n>=0)))
   ||!d["options"][ACTION].as_i64().is_some_and(|n|n>0)||canonical(&d["food_request_retraction"])!=canonical(&json!(q)){return Err(Error::Decision);}Ok(())
 }
}
pub fn bind(world:&Value,book:&Book,draft:&Draft,action:&str)->Result<Intent,Error>{
 draft.recheck(world,book)?;let decision=&world["society"]["decisions"][action];if decision["id"]!=action{return Err(Error::Decision);}
 let intent=Intent{draft:draft.clone(),decision:decision.clone()};intent.check_retained()?;Ok(intent)
}

#[cfg(test)]pub(in crate::residents::food_aid::requests) mod tests{
 use super::*;
 use crate::residents::food_aid::{self,offers,requests::{self,choices::Rules,book::Baseline}};
 fn rules()->food_aid::choices::Rules{food_aid::choices::Rules{offered_meals:1,retained_meals:2,offer_days:1}}
 // A controlled entered component fixture, not a whole generated-world run.
 pub(in crate::residents::food_aid::requests) fn ready(funded:bool)->(Value,Book,i64){
  use crate::residents::food_aid::choices::tests as aid;
  let mut w=aid::world();w["regional_graph"].as_object_mut().unwrap().remove("day_work");
  for household in ["donor","recipient"]{w["society"]["frontier"]["parties"][household]["last_day"]=json!(9);}
  w["society"]["people"]["recipient/adult"]["weights"]=json!({requests::ACTION:1,"food_aid_accept":1,"food_aid_offer":0,"work":0,"wait":0,"travel":0,"settle":0,"construction":0,"food_aid_revoke":0});
  w["society"]["people"]["donor/adult"]["weights"]=json!({"food_aid_respond":if funded{1}else{0},"food_aid_offer":0,"work":0,"wait":1,"travel":0,"settle":0,"construction":0,"food_aid_revoke":0,"food_aid_accept":0});
  let mut book=Book::empty(Baseline::observe(&w).unwrap()).unwrap();
  w["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});offers::advance_frontier_with_requests(&mut w,10,&rules(),&mut book,&Rules::local(3)).unwrap();
  let publication=book.public_needs(&w,10).unwrap()[0].receipt;
  if funded{w["society"]["people"]["donor/adult"]["weights"]["wait"]=json!(0);w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);offers::advance_frontier_with_requests(&mut w,11,&rules(),&mut book,&Rules::local(3)).unwrap();}
  let day=if funded{12}else{11};w["regional_graph"]["simulation_day"]=json!(day-1);w["regional_graph"]["day_work"]["day"]=json!(day);w["society"]["frontier"]["parties"]["recipient"]["last_day"]=json!(day);(w,book,publication)
 }
 fn quote(w:&Value,b:&Book,p:i64)->Result<Draft,Error>{observe(w,b,"recipient","recipient/adult",p,"donor/adult",w["regional_graph"]["day_work"]["day"].as_i64().unwrap())}
 #[test]fn fresh_requester_can_prepare_a_retraction_without_changing_anything(){let(w,b,p)=ready(false);let old=(w.clone(),b.clone());let d=quote(&w,&b,p).unwrap();assert_eq!(d.heard.listener,"donor/adult");assert!(d.recheck(&w,&b).is_ok());assert_eq!((w,b),old);}
 #[test]fn actual_received_food_does_not_erase_an_offer_transfer_or_message(){let(w,b,p)=ready(true);let old=(w.clone(),b.clone());let d=quote(&w,&b,p).unwrap();assert_eq!(d.before_meal.carried_food,2);assert_eq!(d.before_meal.members.len(),2);let aid=offers::load(&w,12).unwrap();assert_eq!(aid.transfers["recipient"].received,2);assert_eq!((w,b),old);}
 #[test]fn other_people_and_uninformed_bystanders_cannot_inherit_the_request(){let(w,b,p)=ready(false);for(h,a,l)in [("donor","donor/adult","recipient/adult"),("recipient","recipient/child","donor/adult"),("recipient","recipient/adult","donor/child")]{let old=w.clone();assert!(observe(&w,&b,h,a,p,l,11).is_err());assert_eq!(w,old);}}
 #[test]fn missing_expired_or_forged_books_cannot_authorize_observation(){let(mut w,b,p)=ready(false);assert_eq!(quote(&w,&b,p+1000),Err(Error::Inactive));w["regional_graph"]["simulation_day"]=json!(13);w["regional_graph"]["day_work"]["day"]=json!(14);assert_eq!(quote(&w,&b,p),Err(Error::Inactive));let(mut w,b,p)=ready(false);w["setting_history"]["world"]=json!("foreign");assert_eq!(quote(&w,&b,p),Err(Error::Book));let(w,b,p)=ready(false);let mut bad=json!(b);bad["active"]=json!({});let bad:Book=serde_json::from_value(bad).unwrap();assert_eq!(quote(&w,&bad,p),Err(Error::Book));}
 #[test]fn current_life_travel_fatigue_and_work_are_rechecked(){for kind in ["dead","travel","moved","rest","work"]{let(mut w,b,p)=ready(false);match kind{"dead"=>w["society"]["people"]["recipient/adult"]["alive"]=json!(false),"travel"=>w["society"]["frontier"]["parties"]["donor"]["travel"]=json!({"remaining":1}),"moved"=>w["society"]["frontier"]["parties"]["donor"]["chunk"]=json!([2,1]),"rest"=>w["society"]["frontier"]["parties"]["recipient"]["fatigue"]=json!(6),_=>{w["society"]["labor"]["day"]=json!(11);w["society"]["labor"]["claims"]["recipient/adult"]=json!("other");}}let old=w.clone();assert!(quote(&w,&b,p).is_err(),"{kind}");assert_eq!(w,old);}}
 #[test]fn draft_does_not_inspect_listener_private_resources_or_preferences(){let(mut w,b,p)=ready(false);let old=quote(&w,&b,p).unwrap();w["society"]["frontier"]["parties"]["donor"]["food"]=json!(99999);w["society"]["frontier"]["parties"]["donor"]["hunger"]=json!(2);w["society"]["frontier"]["parties"]["donor"]["fatigue"]=json!(6);w["society"]["people"]["donor/adult"]["weights"]=json!({"private":0});assert_eq!(quote(&w,&b,p).unwrap(),old);}
 #[test]fn unavailable_contacts_stay_distinct_from_corrupt_frames_and_meal_models(){
  for kind in ["travel","bad_travel","bad_frame","bad_food","bad_model"]{
   let(mut w,b,p)=ready(false);let expected=match kind{
    "travel"=>{w["society"]["frontier"]["parties"]["donor"]["travel"]=json!({"remaining":1});Error::Contact(communication::Error::Unavailable)},
    "bad_travel"=>{w["society"]["frontier"]["parties"]["donor"]["travel"]=json!("bad");Error::Contact(communication::Error::Frame)},
    "bad_frame"=>{w["regional_graph"]["day_work"]["stage"]=json!(19);Error::Contact(communication::Error::Frame)},
    "bad_food"=>{w["society"]["frontier"]["parties"]["recipient"]["food"]=json!(-1);Error::Meal(food_aid::meal::Error::Context(food_aid::Refusal::Household))},
    _=>{w["society"]["reproduction"]["version"]=json!(2);Error::Meal(food_aid::meal::Error::Model)}
   };let before=w.clone();assert_eq!(quote(&w,&b,p),Err(expected),"{kind}");assert_eq!(w,before);
  }
 }
 #[test]fn binding_requires_the_saved_exact_positive_named_choice(){let(mut w,b,p)=ready(false);let d=quote(&w,&b,p).unwrap();let id="world/frontier/recipient/day/11";w["society"]["decisions"][id]=json!({"id":id,"day":11,"accepted":true,"chosen":ACTION,"action":ACTION,"actor_id":"recipient/adult","actor_name":d.author_name,"group_id":"recipient","group_name":d.household_name,"member_ids":["recipient/adult"],"options":{ACTION:1,"rest":1},"food_request_retraction":d,"future":{"kept":true}});let before=w.clone();let intent=bind(&w,&b,&d,id).unwrap();assert_eq!(intent.decision["future"]["kept"],true);assert_eq!(w,before);w["society"]["decisions"][id]["options"][ACTION]=json!(0);assert_eq!(bind(&w,&b,&d,id),Err(Error::Decision));let mut bad=json!(d);bad["valid"]=json!(true);assert!(serde_json::from_value::<Draft>(bad).is_err());}
}
