//! Private local opportunity preparation and a read-only bridge to the real
//! frontier weighted chooser. No policy activation, consent, stock or work is
//! created here; actual transactions independently recheck their authority.
use super::{Terms,Member,meal::BeforeMeal,offers::{self,Book}};
use crate::{util::{s,i},residents::food_context::LocalIndex};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};
fn fail(reason:&str)->String{format!("food_aid_choice:{reason}")}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {pub offered_meals:i64,pub retained_meals:i64,pub offer_days:i64}
impl Rules {
    pub fn check(&self)->Result<(),String>{
        if self.offered_meals<1||self.retained_meals<1||self.offer_days<0{return Err(fail("invalid_rules"));}Ok(())
    }
}
#[derive(Debug)]
pub(crate) struct Index {
    local:LocalIndex,world:String,day:i64,started_day:i64,
    incoming:BTreeMap<String,BTreeSet<String>>,donors:BTreeMap<String,String>,
}
impl Index {
    pub(crate) fn new(state:&Value,graph:&Value,book:&Book,day:i64)->Result<Self,String>{
        super::frame(state,graph,day).map_err(|_|fail("wrong_frontier_frame"))?;
        if book.world!=s(&state["world"])||book.started_day>=day||book.accounts.is_none(){return Err(fail("requires_anchored_book"));}
        let mut result=Self{local:LocalIndex::new(state,graph,day).map_err(|e|e.code().to_owned())?,
            world:book.world.clone(),day,started_day:book.started_day,incoming:BTreeMap::new(),donors:BTreeMap::new()};
        for donor in book.active.keys(){result.update_offer(book,donor);}
        crate::profiling::counts(||[("food_aid.choice.index_builds",1)]);Ok(result)
    }
    pub(crate) fn local(&self)->&LocalIndex{&self.local}
    pub(crate) fn update_party(&mut self,id:&str,party:&Value)->Result<(),String>{self.local.update_party(id,party).map_err(|e|e.code().to_owned())}
    pub(crate) fn update_offer(&mut self,book:&Book,donor:&str){
        if let Some(old)=self.donors.remove(donor){if let Some(rows)=self.incoming.get_mut(&old){rows.remove(donor);if rows.is_empty(){self.incoming.remove(&old);}}}
        if let Some(a)=book.active.get(donor){let recipient=a.opening.evidence.terms.recipient.clone();
            self.incoming.entry(recipient.clone()).or_default().insert(donor.into());self.donors.insert(donor.into(),recipient);
        }
    }
}
pub(crate) struct Query<'a>{pub index:&'a Index,pub book:&'a Book,pub rules:&'a Rules,pub requests:Option<super::requests::choices::Query<'a>>}
pub(crate) struct Opportunity {pub weight:i64,pub crew:Vec<String>,pub context:Value,pub priority:Value}
struct Contact {members:Vec<Member>,chunk:[i64;2]}
// Public encounter facts only. In particular, this function never reads the
// other household's food, hunger, fatigue, private inventory or personal weights.
fn visible(state:&Value,graph:&Value,id:&str,day:i64)->Result<Option<Contact>,String>{
    let p=&state["frontier"]["parties"][id];
    if p["id"]!=id{return Err(fail("invalid_contact"));}
    if !["searching","camped"].contains(&s(&p["status"])){return Ok(None);}
    if !p["travel"].as_object().ok_or_else(||fail("invalid_contact_travel"))?.is_empty(){return Ok(None);}
    let chunk:[i64;2]=serde_json::from_value(p["chunk"].clone()).map_err(|_|fail("invalid_contact_chunk"))?;
    let grid:[i64;2]=serde_json::from_value(graph["chunk_grid"].clone()).map_err(|_|fail("invalid_grid"))?;
    if(0..2).any(|n|chunk[n]<0||chunk[n]>=grid[n]){return Err(fail("invalid_contact_chunk"));}
    let mut members=Vec::new();
    for id in crate::residents::food_context::members(state,id).map_err(|e|e.code().to_owned())?{
        let p=&state["people"][&id];let born=p["born_day"].as_i64().filter(|n|day.checked_sub(*n).is_some_and(|age|age>=0)).ok_or_else(||fail("invalid_contact_birth"))?;
        if s(&p["name"]).is_empty(){return Err(fail("unnamed_contact"));}
        members.push(Member{id,name:s(&p["name"]).into(),born_day:born});
    }
    Ok((!members.is_empty()).then_some(Contact{members,chunk}))
}
fn selected<'a,T>(state:&Value,actor:&str,day:i64,kind:&str,rows:&'a [(String,T)])->Option<(&'a T,Value)>{
    if rows.is_empty(){return None;}
    let seed=i(&state["seed"]);let counter=i(&state["people"][actor]["decision_counter"]);
    let draw=crate::geography::roll(seed,actor,&format!("food-aid/{kind}/{day}/{counter}"),rows.len());
    crate::profiling::counts(||[("food_aid.choice.target_draws",1)]);
    Some((&rows[draw].1,json!({"rule":"sorted_local_contacts_v1","kind":kind,"seed":seed,"counter":counter,"draw":draw,
        "contacts":rows.iter().map(|(id,_)|id).collect::<Vec<_>>()})))
}
impl Query<'_>{
    pub(crate) fn offers(&self,state:&Value,graph:&Value,household:&str,actor:&str,patch:&Value,day:i64)->Result<BTreeMap<String,Opportunity>,String>{
        let _scope=crate::profiling::scope("food_aid.choice.opportunities");self.rules.check()?;
        if self.index.day!=day||self.index.world!=self.book.world||self.index.started_day!=self.book.started_day{return Err(fail("foreign_or_expired_query"));}
        let local=self.index.local.local_households(state,graph,day,household).map_err(|e|e.code().to_owned())?;
        let mut result=BTreeMap::new();
        // Valid ordinary travel/retirement removes local aid eligibility; it
        // does not invalidate the household's unrelated daily choices.
        let party=&state["frontier"]["parties"][household];
        if ["established","dissolved"].contains(&s(&party["status"]))
            ||party["travel"].as_object().is_some_and(|travel|!travel.is_empty()){return Ok(result);}
        let own=super::household(state,graph,household,day).map_err(|_|fail("invalid_own_household"))?;
        if super::speaker(state,&own,household,actor,day).is_err(){return Ok(result);}
        let before=BeforeMeal::observe(state,graph,household,day).map_err(|_|fail("missing_before_meal"))?;
        let count=i64::try_from(before.members.len()).map_err(|_|fail("overflow"))?;
        let after=before.carried_food.saturating_sub(count).max(0);
        let buffer=count.checked_mul(self.rules.retained_meals).ok_or_else(||fail("overflow"))?;
        let priority=crate::residents::survival::observe(state,graph,&state["frontier"]["parties"][household],patch,count,count,false);
        let mut add=|kind:&str,weight:i64,terms:&Terms,opening:Option<i64>,selection:Value,response:Option<super::requests::book::ResponseLink>|{
            let mut context=json!({"terms":terms,"before_meal":before,"opportunity_rule":self.rules,"selection":selection});
            if let Some(id)=opening{context["opening_journal"]=json!(id);}
            if let Some(link)=response{context["food_request_response"]=json!(link);}
            result.insert(kind.into(),Opportunity{weight,crew:vec![actor.into()],context,priority:priority.clone()});
        };
        if !self.book.active.contains_key(household)&&after>buffer{
            let surplus=after-buffer;let expires=day.checked_add(self.rules.offer_days).ok_or_else(||fail("overflow"))?;
            let mut candidates=Vec::new();let mut responses=Vec::new();
            let known=self.requests.as_ref().map(|q|q.unanswered(s(&state["world"]),actor,day)).transpose()?.unwrap_or_default();
            for id in &local{
                let Some(contact)=visible(state,graph,id,day)?else{continue;};
                let contacts=super::adults(&contact.members,day);if contacts.is_empty(){continue;}
                let capacity=i64::try_from(contact.members.len()).ok().and_then(|n|n.checked_mul(self.rules.offered_meals)).ok_or_else(||fail("overflow"))?;
                let terms=Terms{version:1,world:self.book.world.clone(),offered_day:day,expires_day:expires,donor:household.into(),recipient:id.clone(),
                    author:actor.into(),author_name:s(&state["people"][actor]["name"]).into(),donor_members:before.members.clone(),recipient_members:contact.members,
                    recipient_contacts:contacts,chunk:own.chunk,quantity:surplus.min(capacity),retained_meals:self.rules.retained_meals};
                terms.check_shape().map_err(|_|fail("invalid_public_terms"))?;
                for heard in &known{let n=&heard.publication.need;
                    if n.household==*id&&n.chunk==own.chunk&&terms.recipient_contacts.contains(&n.author){
                        responses.push((id.clone(),(terms.clone(),super::requests::book::ResponseLink::new(heard.clone()))));
                    }
                }
                candidates.push((id.clone(),terms));
            }
            if let Some((terms,selection))=selected(state,actor,day,"offer",&candidates){add("food_aid_offer",1,terms,None,selection,None);}
            if let Some(((terms,link),selection))=selected(state,actor,day,"request_response",&responses){
                add(super::requests::book::RESPOND,1,terms,None,selection,Some(link.clone()));
            }
        }
        let mut incoming=Vec::new();
        if let Some(donors)=self.index.incoming.get(household){for donor in donors{
            let Some(a)=self.book.active.get(donor)else{continue;};let t=&a.opening.evidence.terms;
            if t.recipient!=household||!t.recipient_contacts.iter().any(|id|id==actor)||day<t.offered_day||day>t.expires_day
                ||t.recipient_members!=before.members||t.chunk!=own.chunk{continue;}
            let Some(contact)=visible(state,graph,donor,day)?else{continue;};
            if contact.chunk!=own.chunk||contact.members!=t.donor_members{continue;}
            // A communicated offer is still only conditional consent. Donor
            // stock and current work are deliberately not inspected here.
            incoming.push((donor.clone(),(t.clone(),a.journal_id)));
        }}
        if let Some(((terms,opening),selection))=selected(state,actor,day,"accept",&incoming){
            add("food_aid_accept",if after<count{12}else if after<buffer{4}else{1},terms,Some(*opening),selection,None);
        }
        if let Some(a)=self.book.active.get(household){let t=&a.opening.evidence.terms;
            if t.author==actor&&day>t.offered_day&&day<=t.expires_day{
                let risk=after.checked_sub(t.quantity).map_or(true,|food|food<buffer)||before.members!=t.donor_members;
                add("food_aid_revoke",if risk{12}else{1},t,Some(a.journal_id),json!({"rule":"original_author_v1"}),None);
            }
        }
        if let Some(requests)=&self.requests{
            if let Some(offer)=requests.offer(state,graph,household,actor,patch,day)?{result.insert(super::requests::ACTION.into(),offer);}
            if let Some(offer)=requests.withdrawal(state,graph,household,actor,patch,day)?{result.insert(super::requests::retraction::ACTION.into(),offer);}
        }
        crate::profiling::counts(||[("food_aid.choice.local_contacts",local.len()as u64),("food_aid.choice.incoming_candidates",incoming.len()as u64)]);
        Ok(result)
    }
}
pub(crate) fn actor_weight(state:&Value,actor:&str,kind:&str)->Result<i64,String>{
    if kind==super::requests::ACTION{return super::requests::choices::actor_weight(state,actor);}
    if kind==super::requests::retraction::ACTION{return super::requests::choices::withdrawal_weight(state,actor);}
    if let Some(weight)=state["people"][actor]["weights"].get(kind){return weight.as_i64().filter(|n|*n>=0).ok_or_else(||fail("invalid_personal_weight"));}
    Ok(match kind{
        super::requests::book::RESPOND=>actor_weight(state,actor,"food_aid_offer")?,
        "food_aid_offer"=>i(&crate::residents::politics::preferences(state,actor)["redistribution"]).clamp(0,100),
        "food_aid_accept"=>i(&state["people"][actor]["weights"]["work"]).max(0),
        "food_aid_revoke"=>i(&state["people"][actor]["weights"]["wait"]).max(0),
        _=>return Err(fail("unknown_action")),
    })
}
/// Read-only actual weighted selection at an already entered frontier choice
/// boundary. This neither runs a simulation job nor enables the unfinished policy.
pub fn preview(world:&Value,household:&str,day:i64,rules:&Rules)->Result<Value,String>{
    preview_scoped(world,household,day,rules,None)
}
pub(super) fn preview_with_requests(world:&Value,household:&str,day:i64,rules:&Rules,requests:&super::requests::book::Book,request_rules:&super::requests::choices::Rules)->Result<Value,String>{
    preview_scoped(world,household,day,rules,Some((requests,request_rules)))
}
fn preview_scoped(world:&Value,household:&str,day:i64,rules:&Rules,requests:Option<(&super::requests::book::Book,&super::requests::choices::Rules)>)->Result<Value,String>{
    rules.check()?;let book=offers::load(world,day).map_err(|e|fail(&format!("invalid_book:{e:?}")))?;
    let state=&world["society"];let graph=&world["regional_graph"];
    let index=Index::new(state,graph,&book,day)?;let query=Query{index:&index,book:&book,rules,requests:requests.map(|(book,rules)|super::requests::choices::Query{index:index.local(),book,rules})};
    let own=super::household(state,graph,household,day).map_err(|_|fail("invalid_own_household"))?;
    let adults=super::adults(&own.members,day);let p=&state["frontier"]["parties"][household];
    let key=format!("{},{}",own.chunk[0],own.chunk[1]);let patch=&state["frontier"]["patches"][&key];
    if patch["last_day"]!=day{return Err(fail("prepare_current_habitat_before_choice"));}
    let mut forecast=p.clone();forecast["food"]=json!(own.food.saturating_sub(own.members.len()as i64).max(0));
    crate::residents::frontier_day::choose_with_aid_query(state,&world["regional_plan"],graph,&forecast,patch,
        own.members.len()as i64,&adults,day,&query)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn rules()->Rules{Rules{offered_meals:1,retained_meals:2,offer_days:1}}
    pub(crate) fn world()->Value{
        let(mut state,mut graph,_,_)=super::super::meal::tests::fixture();state["seed"]=json!(42);
        for h in ["donor","recipient"]{
            let p=&mut state["frontier"]["parties"][h];p["name"]=json!(format!("{h} household"));p["last_day"]=json!(9);
            p["ledger"]["initial_food"]=json!(if h=="donor"{25}else{0});p["ledger"]["consumed_food"]=json!(if h=="donor"{5}else{0});p["ledger"]["labor"]=json!(0);
            p["hunger"]=json!(0);p["known"]=json!({"1,1":{"observed_day":10,"viable":true,"water":true,"ruin":{}}});p["project"]=json!({});
            let a=format!("{h}/adult");state["people"][&a]["decision_counter"]=json!(0);
            state["people"][&a]["weights"]=json!({"work":10,"wait":10,"travel":10,"settle":10,"construction":10,"food_aid_offer":50,"food_aid_accept":50,"food_aid_revoke":50});
        }
        state["labor"]=json!({"day":9,"claims":{},"actions":{}});
        state["frontier"]["patches"]=json!({"1,1":{"food":30,"capacity":30,"rate":0,"timber":0,"last_day":10}});
        graph.as_object_mut().unwrap().remove("day_work");graph["sites"]=json!([]);graph["groups"]=json!([]);
        let mut w=json!({"society":state,"regional_graph":graph,"setting_history":crate::history::empty("world"),
            "regional_plan":{"chunk_grid":[4,4],"chunks":vec![json!({"biomes":["woodland"]});16]}});
        let book=Book::at_boundary(&w).unwrap();w["society"]["food_aid"]=json!(book);
        w["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});
        for h in ["donor","recipient"]{w["society"]["frontier"]["parties"][h]["last_day"]=json!(10);}
        w
    }
    fn quote(w:&Value,h:&str)->BTreeMap<String,Opportunity>{quote_day(w,h,10,&rules())}
    fn quote_day(w:&Value,h:&str,day:i64,r:&Rules)->BTreeMap<String,Opportunity>{
        let book=offers::load(w,day).unwrap();let st=&w["society"];let g=&w["regional_graph"];let index=Index::new(st,g,&book,day).unwrap();
        Query{index:&index,book:&book,rules:r,requests:None}.offers(st,g,h,&format!("{h}/adult"),&st["frontier"]["patches"]["1,1"],day).unwrap()
    }
    pub(crate) fn choose_only(w:&mut Value,h:&str,kind:&str)->Value{choose_only_at(w,h,kind,10,&rules())}
    pub(crate) fn choose_only_at(w:&mut Value,h:&str,kind:&str,day:i64,r:&Rules)->Value{
        w["society"]["people"][format!("{h}/adult")]["weights"]=json!({kind:1,"work":0,"wait":0,"travel":0,"construction":0,"settle":0});
        preview(w,h,day,r).unwrap()
    }
    pub(crate) fn remember_and_eat(w:&mut Value,h:&str,c:&Value)->String{remember_and_eat_at(w,h,c,10)}
    pub(crate) fn remember_and_eat_at(w:&mut Value,h:&str,c:&Value,day:i64)->String{
        let a=format!("world/frontier/{h}/day/{day}");let actor=s(&c["speaker"]);
        let mut d=json!({"id":a,"day":day,"action":c["chosen"],"chosen":c["chosen"],"accepted":true,"actor_id":actor,
            "actor_name":w["society"]["people"][actor]["name"],"group_id":h,"group_name":w["society"]["frontier"]["parties"][h]["name"],
            "member_ids":c["crew"],"options":c["weighted"],"food_aid_context":c["food_aid_context"],"survival_priority":c["survival_priority"]});
        if let Some(context)=c.get("food_request_context"){d["food_request_context"]=context.clone();}
        w["society"]["people"][actor]["decision_counter"]=json!(i(&w["society"]["people"][actor]["decision_counter"])+1);
        let graph=w["regional_graph"].clone();crate::residents::remember_decision(&mut w["society"],&d,&graph);
        let chunk=w["society"]["frontier"]["parties"][h]["chunk"].clone();
        crate::history::record(w,"decision",s(&c["chosen"]),h,json!({"action_id":a,"decision":d}),day,"frontier_needs",chunk);
        crate::residents::frontier_day::consume_meal_for_aid_test(w,h,day,&a);a
    }
    pub(crate) fn opened()->Value{opened_with_rules(&rules())}
    pub(crate) fn opened_with_rules(r:&Rules)->Value{
        let mut w=world();let c=choose_only_at(&mut w,"donor","food_aid_offer",10,r);assert_eq!(c["chosen"],"food_aid_offer");let a=remember_and_eat(&mut w,"donor",&c);
        let t:Terms=serde_json::from_value(c["food_aid_context"]["terms"].clone()).unwrap();
        crate::actions::claim_action(&mut w["regional_graph"],&a,10).unwrap();
        assert!(crate::residents::reserve_labor_in_state(&mut w["society"],10,&a,"food_aid_offer","donor",&["donor/adult".into()]));
        let id=crate::history::record(&mut w,"frontier","food_aid_offered","donor",json!({"action_id":a,"effects":{"outcome":"food_aid_offered","terms":t,"labor":1,"food_transferred":0}}),10,&format!("decision/{a}"),json!([1,1]));
        crate::actions::complete_action(&mut w["regional_graph"],&a,id);offers::publish_open(&mut w,&t,&a).unwrap();
        w["society"]["frontier"]["parties"]["donor"]["ledger"]["labor"]=json!(1);w["society"]["frontier"]["parties"]["donor"]["fatigue"]=json!(1);w
    }
    #[test]fn own_valid_travel_disables_aid_without_aborting_the_shared_chooser(){
        let mut w=world();w["society"]["frontier"]["parties"]["donor"]["travel"]=json!({"remaining":2});
        let book=offers::load(&w,10).unwrap();let state=&w["society"];let graph=&w["regional_graph"];
        let index=Index::new(state,graph,&book,10).unwrap();let r=rules();let query=Query{index:&index,book:&book,rules:&r,requests:None};
        assert!(query.offers(state,graph,"donor","donor/adult",&state["frontier"]["patches"]["1,1"],10).unwrap().is_empty());
        let choice=crate::residents::frontier_day::choose_with_aid_query(state,&w["regional_plan"],graph,&state["frontier"]["parties"]["donor"],
            &state["frontier"]["patches"]["1,1"],2,&["donor/adult".into()],10,&query).unwrap();
        assert!(!s(&choice["chosen"]).starts_with("food_aid_"));
    }
    #[test]fn local_offer_quotes_use_own_surplus_and_public_rosters_without_mutation(){
        let w=world();let old=w.clone();let offers=quote(&w,"donor");let offer=&offers["food_aid_offer"];let t:Terms=serde_json::from_value(offer.context["terms"].clone()).unwrap();
        assert_eq!((t.quantity,t.retained_meals,t.expires_day),(2,2,11));assert_eq!(t.recipient,"recipient");assert_eq!(offer.crew,vec!["donor/adult"]);assert_eq!(offer.priority["work_before_meal"],false);assert_eq!(w,old);
        assert!(quote(&w,"recipient").get("food_aid_offer").is_none());
    }
    #[test]fn changing_a_neighbors_private_food_and_need_does_not_rank_or_hide_them(){
        let w=world();let before=quote(&w,"donor")["food_aid_offer"].context.clone();let mut other=w.clone();
        other["society"]["frontier"]["parties"]["recipient"]["food"]=json!(9999);other["society"]["frontier"]["parties"]["recipient"]["hunger"]=json!(2);
        // Private helper opportunities do not read those fields. Public preview
        // separately requires a financially consistent world before any query.
        let st=&other["society"];let graph=&other["regional_graph"];
        let book=offers::load(&w,10).unwrap();let index=Index::new(st,graph,&book,10).unwrap();
        let after=Query{index:&index,book:&book,rules:&rules(),requests:None}.offers(st,graph,"donor","donor/adult",&st["frontier"]["patches"]["1,1"],10).unwrap();
        assert_eq!(after["food_aid_offer"].context,before);
    }
    #[test]fn a_communicated_offer_remains_uncertain_when_the_donor_spends_its_stock(){
        let r=Rules{offered_meals:7,retained_meals:2,offer_days:1};let mut w=opened_with_rules(&r);
        crate::residents::frontier_day::consume_meal_for_aid_test(&mut w,"recipient",10,"waiting_meal");
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);
        w["society"]["frontier"]["patches"]["1,1"]["last_day"]=json!(11);
        for h in ["donor","recipient"]{w["society"]["frontier"]["parties"][h]["last_day"]=json!(11);}
        let before=quote_day(&w,"recipient",11,&r)["food_aid_accept"].context.clone();
        // An actual next-day meal spends two donor food after the offer; its
        // recipient cannot see the changed private balance while choosing.
        crate::residents::frontier_day::consume_meal_for_aid_test(&mut w,"donor",11,"ordinary_meal");
        assert_eq!(quote_day(&w,"recipient",11,&r)["food_aid_accept"].context,before);
        let c=choose_only_at(&mut w,"recipient","food_aid_accept",11,&r);let a=remember_and_eat_at(&mut w,"recipient",&c,11);let old=w.clone();
        assert_eq!(offers::accept(&mut w,"donor",&a,11),Err(offers::Error::Refused(super::super::Refusal::Food)));assert_eq!(w,old);
    }
    #[test]fn the_actual_weighted_chooser_can_feed_real_meals_and_independent_transactions(){
        let mut w=opened();let c=choose_only(&mut w,"recipient","food_aid_accept");assert_eq!(c["chosen"],"food_aid_accept");
        assert_eq!(c["crew"],json!(["recipient/adult"]));let a=remember_and_eat(&mut w,"recipient",&c);
        offers::accept(&mut w,"donor",&a,10).unwrap();assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],2);
        assert_eq!(w["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],0);
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);
        w["society"]["frontier"]["parties"]["recipient"]["last_day"]=json!(11);
        crate::residents::frontier_day::consume_meal_for_aid_test(&mut w,"recipient",11,"later_meal");
        assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],0);
        assert_eq!(w["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],100);
        assert!(offers::load(&w,11).unwrap().accounts.as_ref().unwrap().check(&w).is_ok());
    }
    #[test]fn a_real_original_author_choice_can_withdraw_communicated_consent(){
        let mut w=opened();w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);
        w["society"]["frontier"]["patches"]["1,1"]["last_day"]=json!(11);
        for h in ["donor","recipient"]{w["society"]["frontier"]["parties"][h]["last_day"]=json!(11);}
        let c=choose_only_at(&mut w,"donor","food_aid_revoke",11,&rules());assert_eq!(c["chosen"],"food_aid_revoke");
        let a=remember_and_eat_at(&mut w,"donor",&c,11);offers::revoke(&mut w,"donor",&a,11).unwrap();
        let book=offers::load(&w,11).unwrap();assert!(book.active.is_empty());assert!(book.transfers.is_empty());
        assert_eq!(w["society"]["frontier"]["parties"]["donor"]["food"],16);assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],0);
    }
    #[test]fn invalid_rules_weights_and_quantity_overflow_refuse_without_mutation(){
        let w=world();let old=w.clone();
        for r in [Rules{offered_meals:0,retained_meals:2,offer_days:1},Rules{offered_meals:1,retained_meals:0,offer_days:1},
            Rules{offered_meals:1,retained_meals:2,offer_days:-1},Rules{offered_meals:i64::MAX,retained_meals:2,offer_days:1},
            Rules{offered_meals:1,retained_meals:2,offer_days:i64::MAX}]{assert!(preview(&w,"donor",10,&r).is_err());assert_eq!(w,old);}
        let mut w=w;w["society"]["people"]["donor/adult"]["weights"]["food_aid_offer"]=json!(1.5);let old=w.clone();
        assert!(preview(&w,"donor",10,&rules()).is_err());assert_eq!(w,old);
    }
    #[test]fn ordinary_actions_and_personal_zero_weights_remain_real_alternatives(){
        let mut w=world();let mut chosen=BTreeSet::new();let original=w.clone();
        for counter in 0..32{w["society"]["people"]["donor/adult"]["decision_counter"]=json!(counter);let old=w.clone();chosen.insert(s(&preview(&w,"donor",10,&rules()).unwrap()["chosen"]).to_owned());assert_eq!(w,old);}
        assert!(chosen.contains("food_aid_offer"));assert!(chosen.iter().any(|k|k!="food_aid_offer"));
        let mut w=original;w["society"]["people"]["donor/adult"]["weights"]["food_aid_offer"]=json!(0);
        assert_eq!(preview(&w,"donor",10,&rules()).unwrap()["weighted"]["food_aid_offer"],0);
        w["society"]["people"]["donor/adult"]["weights"].as_object_mut().unwrap().remove("food_aid_offer");
        w["society"]["people"]["donor/adult"]["politics"]["profile"]=json!("sharing");w["society"]["politics"]["profiles"]["sharing"]["preferences"]["redistribution"]=json!(90);
        assert_eq!(preview(&w,"donor",10,&rules()).unwrap()["weighted"]["food_aid_offer"],90);
    }
    #[test]fn held_workers_travel_and_remote_households_do_not_create_proxy_offers(){
        for kind in ["claimed","rest","travel","remote","no_adults"]{
            let mut w=world();match kind{
                "claimed"=>w["society"]["labor"]=json!({"day":10,"claims":{"donor/adult":"other"},"actions":{}}),
                "rest"=>w["society"]["frontier"]["parties"]["donor"]["fatigue"]=json!(6),
                "travel"=>w["society"]["frontier"]["parties"]["recipient"]["travel"]=json!({"remaining":2}),
                "remote"=>w["society"]["frontier"]["parties"]["recipient"]["chunk"]=json!([3,3]),
                _=>w["society"]["people"]["recipient/adult"]["alive"]=json!(false),
            }
            assert!(quote(&w,"donor").get("food_aid_offer").is_none(),"{kind}");
        }
    }
    #[test]fn indices_are_local_expiring_and_refresh_identities_without_caching_stock(){
        let mut w=world();let book=offers::load(&w,10).unwrap();
        let mut state=w["society"].take();let graph=w["regional_graph"].take();let graph=&graph;let st=&mut state;
        let mut index=Index::new(st,graph,&book,10).unwrap();st["frontier"]["parties"]["recipient"]["chunk"]=json!([3,3]);index.update_party("recipient",&st["frontier"]["parties"]["recipient"]).unwrap();
        let q=Query{index:&index,book:&book,rules:&rules(),requests:None};assert!(q.offers(st,graph,"donor","donor/adult",&st["frontier"]["patches"]["1,1"],10).unwrap().is_empty());
        let clone=st.clone();assert!(q.offers(&clone,graph,"donor","donor/adult",&clone["frontier"]["patches"]["1,1"],10).is_err());
        assert!(q.offers(st,graph,"donor","donor/adult",&st["frontier"]["patches"]["1,1"],11).is_err());
    }
    #[test]fn legacy_choose_stays_unchanged_and_unfinished_execution_still_refuses(){
        let mut w=world();let p=w["society"]["frontier"]["parties"]["donor"].clone();let patch=w["society"]["frontier"]["patches"]["1,1"].clone();
        let old=crate::residents::frontier_day::choose(&w["society"],&w["regional_plan"],&w["regional_graph"],&p,&patch,2,&["donor/adult".into()],10).unwrap();
        w["society"].as_object_mut().unwrap().remove("food_aid");
        assert_eq!(crate::residents::frontier_day::choose(&w["society"],&w["regional_plan"],&w["regional_graph"],&p,&patch,2,&["donor/adult".into()],10).unwrap(),old);
        assert!(old.get("food_aid_context").is_none());let mut staged=world();let before=staged.clone();assert!(crate::scheduler::process_job(&mut staged).is_err());assert_eq!(staged,before);
        assert!(crate::residents::frontier_day::advance(&mut staged,10).is_err());assert_eq!(staged,before);
    }
}
