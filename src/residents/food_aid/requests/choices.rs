//! Local request opportunities for the existing personal weighted chooser.
//! Observation creates no work, publication, recipient knowledge or response.
use super::{book::Book,communication::{self,Contact},ACTION};
use crate::{residents::{food_aid::choices::Opportunity,food_context::LocalIndex},util::{s,i}};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use std::collections::BTreeMap;
fn fail(reason:&str)->String{format!("food_request_choice:{reason}")}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules{
    pub request_days:i64,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub contact_scope:Option<ContactScope>,
}
/// Opt-in public encounters; this grants no food rights or automatic response.
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub enum ContactScope{#[serde(rename="settlement_residents_v1")]SettlementResidentsV1}
impl Rules{pub fn local(request_days:i64)->Self{Self{request_days,contact_scope:None}}}
impl Rules{pub fn check(&self)->Result<(),String>{if self.request_days<1{return Err(fail("request_days_must_be_positive"));}Ok(())}}
pub(crate) struct Query<'a>{pub index:&'a LocalIndex,pub book:&'a Book,pub rules:&'a Rules}
impl Query<'_>{
    pub(crate) fn unanswered(&self,world:&str,actor:&str,day:i64)->Result<Vec<super::communication::HeardNeed>,String>{
        self.rules.check()?;self.book.unanswered(world,actor,day).map_err(|e|fail(&format!("knowledge:{e:?}")))
    }
    pub(crate) fn withdrawal(&self,state:&Value,graph:&Value,household:&str,actor:&str,patch:&Value,day:i64)->Result<Option<Opportunity>,String>{
        if withdrawal_weight(state,actor)?==0{return Ok(None);}
        let Some((publication,heard))=self.book.withdrawal_view(s(&state["world"]),household,actor,day).map_err(|e|fail(&format!("withdrawal_book:{e:?}")))?else{return Ok(None);};
        let draft=match super::retraction::observe_known(state,graph,publication,heard,day,self.rules.contact_scope.as_ref()){
            Ok(draft)=>draft,
            Err(super::retraction::Error::Unavailable|super::retraction::Error::Contact(communication::Error::Unavailable)|super::retraction::Error::Meal(super::super::meal::Error::Context(super::super::Refusal::Rest|super::super::Refusal::Labor|super::super::Refusal::Actor)))=>return Ok(None),
            Err(e)=>return Err(fail(&format!("withdrawal_observation:{e:?}"))),
        };
        let population=i64::try_from(draft.before_meal.members.len()).map_err(|_|fail("population_overflow"))?;
        let priority=crate::residents::survival::observe(state,graph,&state["frontier"]["parties"][household],patch,population,population,false);
        Ok(Some(Opportunity{weight:1,crew:vec![actor.into()],context:json!(draft),priority}))
    }
    pub(crate) fn offer(&self,state:&Value,graph:&Value,household:&str,actor:&str,patch:&Value,day:i64)->Result<Option<Opportunity>,String>{
        let _profile=crate::profiling::scope("food_request.choice.opportunity");self.rules.check()?;
        if !self.book.may_request(s(&state["world"]),household,day).map_err(|e|fail(&format!("book:{e:?}")))?{return Ok(None);}
        let party=&state["frontier"]["parties"][household];
        if ["established","dissolved"].contains(&s(&party["status"]))||party["travel"].as_object().is_some_and(|t|!t.is_empty()){return Ok(None);}
        let expires=day.checked_add(self.rules.request_days).ok_or_else(||fail("expiry_overflow"))?;
        let request=match super::draft(state,graph,household,actor,day,expires){
            Ok(r)=>r,
            Err(super::Error::NoDeficit|super::Error::Context(super::super::Refusal::Rest|super::super::Refusal::Labor|super::super::Refusal::Actor))=>return Ok(None),
            Err(e)=>return Err(fail(&format!("own_need:{e:?}"))),
        };
        let local=self.index.local_households(state,graph,day,household).map_err(|e|fail(e.code()))?;
        let mut contacts=BTreeMap::<String,Contact>::new();
        for other in &local{
            for listener in crate::residents::food_context::members(state,other).map_err(|e|fail(e.code()))?{
                match communication::observe_in_scope(state,graph,household,actor,&listener,day,self.rules.contact_scope.as_ref()){
                    Ok(c)=>{if contacts.insert(listener,c).is_some(){return Err(fail("duplicate_contact"));}},
                    Err(communication::Error::Unavailable)=>{},Err(e)=>return Err(fail(&format!("contact:{e:?}"))),
                }
            }
        }
        if self.rules.contact_scope.is_some(){
            for id in self.index.local_settlements(state,graph,day,household).map_err(|e|fail(e.code()))?{
                for listener in crate::government::citizens(state,graph,&id,day){
                    match communication::observe_in_scope(state,graph,household,actor,&listener,day,self.rules.contact_scope.as_ref()){
                        Ok(c)=>{if contacts.insert(listener,c).is_some(){return Err(fail("duplicate_civic_contact"));}},
                        Err(communication::Error::Unavailable)=>{},Err(e)=>return Err(fail(&format!("civic_contact:{e:?}"))),
                    }
                }
            }
        }else if state["food_aid"]["store_food"]["automatic"]["model"]==crate::residents::food_aid::stores::policy::MODEL{
            for id in self.index.local_settlements(state,graph,day,household).map_err(|e|fail(e.code()))?{
                let site=crate::util::array(&graph["sites"]).iter().find(|t|t["id"]==id).ok_or_else(||fail("missing_local_site"))?;
                let owner=s(&site["owner_household"]);if owner.is_empty(){continue;}
                let roster=state["frontier"]["parties"][owner]["household_members"].as_array().ok_or_else(||fail("invalid_store_roster"))?;
                for raw in roster{let listener=raw.as_str().filter(|id|!id.is_empty()).ok_or_else(||fail("invalid_store_member"))?.to_owned();
                    if state["people"][&listener]["household_id"]!=owner{return Err(fail("foreign_store_member"));}
                    match communication::observe_in_scope(state,graph,household,actor,&listener,day,self.rules.contact_scope.as_ref()){Ok(c)=>{if contacts.insert(listener,c).is_some(){return Err(fail("duplicate_store_contact"));}},Err(communication::Error::Unavailable)=>{},Err(e)=>return Err(fail(&format!("store_contact:{e:?}")))}
                }
            }
        }
        if contacts.is_empty(){return Ok(None);}
        let seed=state["seed"].as_i64().ok_or_else(||fail("invalid_seed"))?;
        let counter=state["people"][actor]["decision_counter"].as_i64().filter(|n|*n>=0).ok_or_else(||fail("invalid_counter"))?;
        let draw=crate::geography::roll(seed,actor,&format!("food-request/contact/{day}/{counter}"),contacts.len());
        let contact=contacts.values().nth(draw).expect("Bounded contact draw");
        let population=i64::try_from(request.before_meal.members.len()).map_err(|_|fail("population_overflow"))?;
        let priority=crate::residents::survival::observe(state,graph,party,patch,population,population,false);
        crate::profiling::counts(||[("food_request.choice.local_households",local.len()as u64),("food_request.choice.contact_candidates",contacts.len()as u64),("food_request.choice.contact_draws",1)]);
        Ok(Some(Opportunity{weight:if request.before_meal.underfed_days>0{12}else{4},crew:vec![actor.into()],
            context:json!({"request":request,"contact":contact,"opportunity_rule":self.rules,"selection":{"rule":if self.rules.contact_scope.is_some(){"sorted_local_adults_and_settlement_residents_v1"}else if state["food_aid"]["store_food"]["automatic"]["model"]==crate::residents::food_aid::stores::policy::MODEL{"sorted_local_adults_and_store_owners_v1"}else{"sorted_local_adults_v1"},"seed":seed,"counter":counter,"draw":draw,"contacts":contacts.keys().collect::<Vec<_>>()}}),priority}))
    }
}
/// Missing weights keep saved worlds' action sets and random draws unchanged.
pub(crate) fn withdrawal_weight(state:&Value,actor:&str)->Result<i64,String>{
    state["people"][actor]["weights"].get(super::retraction::ACTION).map_or(Ok(0),|v|v.as_i64().filter(|n|*n>=0).ok_or_else(||fail("invalid_withdrawal_weight")))
}
pub(crate) fn actor_weight(state:&Value,actor:&str)->Result<i64,String>{
    if let Some(weight)=state["people"][actor]["weights"].get(ACTION){return weight.as_i64().filter(|n|*n>=0).ok_or_else(||fail("invalid_personal_weight"));}
    Ok(i(&state["people"][actor]["weights"]["work"]).max(0))
}
/// Cold read-only bridge to the actual shared frontier chooser. The complete
/// caller-owned book is checked against this world before local queries. No
/// scheduler/CLI/policy is installed and no decision counter is advanced.
pub fn preview(world:&Value,household:&str,day:i64,book:&Book,rules:&Rules,aid_rules:&super::super::choices::Rules)->Result<Value,String>{
    rules.check()?;book.public_needs(world,day).map_err(|e|fail(&format!("book:{e:?}")))?;
    super::super::choices::preview_with_requests(world,household,day,aid_rules,book,rules)
}

#[cfg(test)]pub(super) mod tests{
    use super::*;
    use super::super::book::Baseline;
    use crate::residents::food_aid::choices::tests as aid;
    pub(in crate::residents::food_aid::requests) fn fixture()->(Value,Book){
        let mut w=aid::world();
        w["society"]["people"]["recipient/adult"]["weights"]=json!({ACTION:1,"work":0,"wait":0,"travel":0,"settle":0,"construction":0,"food_aid_offer":0,"food_aid_accept":0,"food_aid_revoke":0});
        w["society"]["people"]["donor/adult"]["weights"]=json!({ACTION:0,"work":0,"wait":1,"travel":0,"settle":0,"construction":0,"food_aid_offer":0,"food_aid_accept":0,"food_aid_revoke":0});
        let book=Book::empty(Baseline{version:1,world:"world".into(),day:9,sequence:0}).unwrap();(w,book)
    }
    pub(in crate::residents::food_aid::requests) fn rules()->Rules{Rules::local(1)}
    fn quote(w:&Value,book:&Book)->Option<Opportunity>{
        let st=&w["society"];let graph=&w["regional_graph"];let index=LocalIndex::new(st,graph,10).unwrap();
        Query{index:&index,book,rules:&rules()}.offer(st,graph,"recipient","recipient/adult",&st["frontier"]["patches"]["1,1"],10).unwrap()
    }
    #[test]fn real_shared_chooser_retains_target_and_own_deficit_without_mutation(){
        let(w,book)=fixture();let before=w.clone();let c=preview(&w,"recipient",10,&book,&rules(),&aid::rules()).unwrap();
        assert_eq!(c["chosen"],ACTION);assert_eq!(c["crew"],json!(["recipient/adult"]));assert_eq!(c["weighted"][ACTION],4);
        assert_eq!(c["food_request_context"]["request"]["quantity"],2);assert_eq!(c["food_request_context"]["contact"]["member"]["id"],"donor/adult");
        assert!(c.get("food_aid_context").is_none());assert_eq!(w,before);
    }
    #[test]fn personal_weights_allow_requests_or_other_actions_and_zero_declines(){
        let(mut w,book)=fixture();w["society"]["people"]["recipient/adult"]["weights"]["wait"]=json!(1);
        let mut chosen=std::collections::BTreeSet::new();
        for counter in 0..64{w["society"]["people"]["recipient/adult"]["decision_counter"]=json!(counter);let before=w.clone();
            let c=preview(&w,"recipient",10,&book,&rules(),&aid::rules()).unwrap();chosen.insert(s(&c["chosen"]).to_owned());assert_eq!(w,before);}
        assert!(chosen.contains(ACTION));assert!(chosen.iter().any(|s|s!=ACTION));
        w["society"]["people"]["recipient/adult"]["weights"][ACTION]=json!(0);
        let c=preview(&w,"recipient",10,&book,&rules(),&aid::rules()).unwrap();assert_eq!(c["weighted"][ACTION],0);assert_ne!(c["chosen"],ACTION);
        w["society"]["people"]["recipient/adult"]["weights"][ACTION]=json!(-1);let before=w.clone();assert!(preview(&w,"recipient",10,&book,&rules(),&aid::rules()).is_err());assert_eq!(w,before);
    }
    #[test]fn local_contact_quotes_ignore_private_neighbor_stock_need_and_work(){
        let(mut w,book)=fixture();let original=quote(&w,&book).unwrap().context;
        w["society"]["frontier"]["parties"]["donor"]["food"]=json!(999999);w["society"]["frontier"]["parties"]["donor"]["hunger"]=json!(99);w["society"]["frontier"]["parties"]["donor"]["fatigue"]=json!(99);
        w["society"]["people"]["donor/adult"]["weights"]=json!({"charity":0});w["society"]["labor"]["day"]=json!(10);w["society"]["labor"]["claims"]["donor/adult"]=json!("working");
        let before=w.clone();assert_eq!(quote(&w,&book).unwrap().context,original);assert_eq!(w,before);
        w["society"]["frontier"]["parties"]["donor"]["chunk"]=json!([2,1]);assert!(quote(&w,&book).is_none());
    }
    #[test]fn missing_need_contact_or_available_speaker_does_not_create_an_opportunity(){
        for kind in ["fed","rest","claimed","no_contact","child_contact","travel"]{
            let(mut w,book)=fixture();match kind{
                "fed"=>w["society"]["frontier"]["parties"]["recipient"]["food"]=json!(2),
                "rest"=>w["society"]["frontier"]["parties"]["recipient"]["fatigue"]=json!(6),
                "claimed"=>{w["society"]["labor"]["day"]=json!(10);w["society"]["labor"]["claims"]["recipient/adult"]=json!("working");},
                "no_contact"=>w["society"]["people"]["donor/adult"]["alive"]=json!(false),
                "child_contact"=>w["society"]["people"]["donor/adult"]["born_day"]=json!(0),
                _=>w["society"]["frontier"]["parties"]["recipient"]["travel"]=json!({"remaining":1}),
            }
            let before=w.clone();assert!(quote(&w,&book).is_none(),"{kind}");assert_eq!(w,before);
        }
    }
    #[test]fn disabled_queries_ignore_new_weights_and_invalid_rules_or_foreign_books_fail(){
        let(mut w,book)=fixture();let original=crate::residents::food_aid::choices::preview(&w,"recipient",10,&aid::rules()).unwrap();
        w["society"]["people"]["recipient/adult"]["weights"][ACTION]=json!("invalid");assert_eq!(crate::residents::food_aid::choices::preview(&w,"recipient",10,&aid::rules()).unwrap(),original);
        let before=w.clone();assert!(preview(&w,"recipient",10,&book,&Rules::local(0),&aid::rules()).is_err());assert_eq!(w,before);
        let mut other=w.clone();other["setting_history"]["world"]=json!("other");assert!(preview(&other,"recipient",10,&book,&rules(),&aid::rules()).is_err());
    }
}
