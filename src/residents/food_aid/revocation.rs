//! An original donor withdraws conditional consent through a real later action.
//! No stock, target availability, transfer totals or recipient work is required.
use super::*;

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revocation {
    pub opening_journal:i64,pub decision_receipt:i64,pub terms:Terms,
    pub decision:Value,pub meal:PostMeal,pub work:Value,pub chunk:[i64;2],
    pub labor_before:i64,pub labor_after:i64,pub fatigue_after:i64,
}
impl Revocation {
    pub(super) fn check(&self)->Result<(),Error>{
        let t=&self.terms;let d=&self.decision;let m=&self.meal;let day=m.before.day;
        t.check_shape().map_err(Error::Refused)?;m.check_retained().map_err(|_|Error::Meal)?;
        let original=t.donor_members.iter().find(|p|p.id==t.author).ok_or(Error::Proof)?;
        if self.opening_journal<=0 || self.decision_receipt<=self.opening_journal || day<=t.offered_day || day>t.expires_day
            || m.before.world!=t.world || m.before.household!=t.donor || m.actor_id!=t.author
            || !m.before.members.iter().any(|p|p.id==t.author&&p.born_day==original.born_day)
            || self.chunk.iter().any(|n|*n<0) || m.decision_id!=d["id"] || d["day"]!=day
            || d["actor_id"]!=m.actor_id || d["actor_name"]!=m.actor_name || d["group_id"]!=t.donor
            || s(&d["group_name"]).is_empty() || d["member_ids"]!=json!([m.actor_id])
            || d["action"]!="food_aid_revoke" || d["chosen"]!="food_aid_revoke" || d["accepted"]!=true
            || !d["options"].as_object().is_some_and(|o|!o.is_empty()&&o.iter().all(|(k,v)|!k.is_empty()&&v.as_i64().is_some_and(|n|n>=0)))
            || !d["options"]["food_aid_revoke"].as_i64().is_some_and(|n|n>0)
            || d["food_aid_context"]["terms"]!=json!(t) || d["food_aid_context"]["opening_journal"]!=self.opening_journal
            || canonical(&d["food_aid_context"]["before_meal"])!=canonical(&json!(m.before)){return Err(Error::Decision);}
        let p=&d["survival_priority"];
        if !crate::residents::survival::decision_errors(p).is_empty() || p["day"]!=day
            || p["people"]!=m.before.members.len() || p["meal_due"]!=m.before.members.len()
            || p["carried_food"]!=m.before.carried_food || p["fatigue"]!=m.before.fatigue
            || p["underfed_days"]!=m.before.underfed_days || p["work_before_meal"]!=false{return Err(Error::Meal);}
        if self.work!=json!({"kind":"food_aid_revoke","location":t.donor,"workers":[m.actor_id]})
            || self.labor_before<0 || self.labor_before.checked_add(1)!=Some(self.labor_after)
            || m.before.fatigue>=6 || self.fatigue_after!=(m.before.fatigue+1).min(6){return Err(Error::Work);}
        Ok(())
    }
}
fn decision_matches(row:&Value,r:&Revocation)->bool {
    row["id"]==r.decision_receipt && row["domain"]=="decision" && row["kind"]=="food_aid_revoke"
        && row["subject"]==r.terms.donor && row["at"].as_i64()==r.meal.before.day.checked_mul(crate::DAY)
        && row["data"]["action_id"]==r.decision["id"] && canonical(&row["data"]["decision"])==canonical(&r.decision)
}
pub(super) fn check_source(history:&Value,r:&Revocation)->Result<(),Error>{
    if !decision_matches(&durable_row(history,r.decision_receipt)?,r){return Err(Error::Proof);}Ok(())
}
impl Book {
    pub(super) fn withdraw(&mut self,r:&Revocation)->Result<(),Error>{
        self.check_withdrawal(r)?;self.commit_withdrawal(r);Ok(())
    }
    fn check_withdrawal(&self,r:&Revocation)->Result<(),Error>{
        r.check()?;let a=self.active.get(&r.terms.donor).ok_or(Error::Unknown)?;
        if a.journal_id!=r.opening_journal || a.opening.evidence.terms!=r.terms{return Err(Error::Proof);}
        Ok(())
    }
    fn commit_withdrawal(&mut self,r:&Revocation){
        self.active.remove(&r.terms.donor);
    }
}
/// Only the original living author may withdraw this offer. The recipient may
/// have moved or died and the quote may be unaffordable; none prevents withdrawal.
pub fn revoke(world:&mut Value,donor:&str,action:&str,day:i64)->Result<i64,Error>{
    let mut book=load(world,day)?;
    let id=revoke_in(world,&mut book,donor,action,day)?;
    world["society"]["food_aid"]=json!(book);Ok(id)
}
pub(super) fn revoke_in(world:&mut Value,book:&mut Book,donor:&str,action:&str,day:i64)->Result<i64,Error>{
    let a=book.active.get(donor).ok_or(Error::Unknown)?;
    let terms=a.opening.evidence.terms.clone();let opening_journal=a.journal_id;
    if day>terms.expires_day{return Err(Error::Refused(super::super::Refusal::Expired));}
    if day<=terms.offered_day{return Err(Error::Refused(super::super::Refusal::Labor));}
    let state=&world["society"];let graph=&world["regional_graph"];
    let h=super::super::household(state,graph,donor,day).map_err(Error::Refused)?;
    super::super::speaker(state,&h,donor,&terms.author,day).map_err(Error::Refused)?;
    let decision=state["decisions"][action].clone();
    if decision["id"]!=action || decision["actor_id"]!=terms.author || decision["group_name"]!=state["frontier"]["parties"][donor]["name"]{return Err(Error::Decision);}
    let before:BeforeMeal=serde_json::from_value(decision["food_aid_context"]["before_meal"].clone()).map_err(|_|Error::Meal)?;
    let meal=PostMeal::capture(state,graph,action,&before).map_err(|_|Error::Meal)?;
    if state["labor"]["day"]==day && (!state["labor"]["claims"].is_object()||!state["labor"]["actions"].is_object()
        ||state["labor"]["actions"].get(action).is_some()){return Err(Error::Work);}
    let labor_before=state["frontier"]["parties"][donor]["ledger"]["labor"].as_i64().filter(|n|*n>=0).ok_or(Error::Work)?;
    let labor_after=labor_before.checked_add(1).ok_or(Error::Overflow)?;let fatigue_after=(meal.before.fatigue+1).min(6);
    let decision_receipt=array(&world["setting_history"]["events"]).iter().rev().find(|r|
        r["domain"]=="decision" && r["data"]["action_id"]==action).map(|r|i(&r["id"])).ok_or(Error::Decision)?;
    let r=Revocation{opening_journal,decision_receipt,work:json!({"kind":"food_aid_revoke","location":donor,"workers":[terms.author]}),
        terms,decision,meal,chunk:h.chunk,labor_before,labor_after,fatigue_after};
    let r:Revocation=serde_json::from_value(canonical(&json!(r))).map_err(|_|Error::Proof)?;r.check()?;
    let recorded=array(&world["setting_history"]["events"]).iter().find(|e|e["id"]==decision_receipt).ok_or(Error::Decision)?;
    if !decision_matches(recorded,&r){return Err(Error::Decision);}
    book.check_withdrawal(&r)?;transactions::lease_available(graph,action,day)?;
    let next=world["setting_history"]["sequence"].as_i64().and_then(|n|n.checked_add(1)).ok_or(Error::Overflow)?;
    transactions::claim_work(world,action,day,"food_aid_revoke",donor,&r.terms.author)?;
    let envelope=Envelope{version:1,world:book.world.clone(),change:Change::Revoke(r.clone())};
    let id=crate::history::record(world,"household_aid","food_aid_revoked",donor,
        json!({"action_id":action,"household_food_aid":MODEL,"aid_event":envelope}),day,&format!("history/{decision_receipt}"),json!(r.chunk));
    if id!=next{return Err(Error::History);}
    let party=&mut world["society"]["frontier"]["parties"][donor];party["ledger"]["labor"]=json!(r.labor_after);party["fatigue"]=json!(r.fatigue_after);
    book.commit_withdrawal(&r);
    crate::actions::complete_action(&mut world["regional_graph"],action,id);Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    // Controlled same-source helper equations and declared choices, not natural
    // weighted scheduler execution. Real history/labor/action APIs are used.
    fn prepared(kind:&str)->(Value,Terms,String){
        let(mut w,t,a)=super::super::tests::fixture();let opening=publish_open(&mut w,&t,&a).unwrap();
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);
        let p=&mut w["society"]["frontier"]["parties"]["donor"];
        p["last_day"]=json!(11);p["ledger"]["labor"]=json!(1);p["fatigue"]=json!(1);
        match kind{
            "short_food"=>w["society"]["frontier"]["parties"]["donor"]["food"]=json!(0),
            "moved_recipient"=>w["society"]["frontier"]["parties"]["recipient"]["chunk"]=json!([3,3]),
            "dead_recipient"=>w["society"]["people"]["recipient/adult"]["alive"]=json!(false),
            "moved_donor"=>w["society"]["frontier"]["parties"]["donor"]["chunk"]=json!([2,2]),
            "renamed_author"=>w["society"]["people"]["donor/adult"]["name"]=json!("Rowan"),
            "new_dependent"|"other_adult"=>{
                let id=if kind=="new_dependent"{"donor/baby"}else{"donor/other"};
                w["society"]["people"][id]=json!({"id":id,"name":id,"alive":true,"born_day":if kind=="new_dependent"{11}else{-7000},"household_id":"donor","location":"donor"});
                w["society"]["frontier"]["parties"]["donor"]["household_members"].as_array_mut().unwrap().push(json!(id));
            }
            _=>{}
        }
        let before=BeforeMeal::observe(&w["society"],&w["regional_graph"],"donor",11).unwrap();
        let count=before.members.len()as i64;
        let priority=crate::residents::survival::observe(&w["society"],&w["regional_graph"],&w["society"]["frontier"]["parties"]["donor"],&Value::Null,count,count,false);
        let d=json!({"id":"world/frontier/donor/day/11","day":11,"action":"food_aid_revoke","chosen":"food_aid_revoke","accepted":true,
            "actor_id":t.author,"actor_name":w["society"]["people"][&t.author]["name"],"group_id":"donor","group_name":"Alder household","member_ids":[t.author],
            "options":{"food_aid_revoke":8,"rest":3},"survival_priority":priority,
            "food_aid_context":{"terms":t,"opening_journal":opening,"before_meal":before}});
        crate::history::record(&mut w,"decision","food_aid_revoke","donor",json!({"action_id":d["id"],"decision":d}),11,"frontier_needs",json!([1,1]));
        let graph=w["regional_graph"].clone();crate::residents::food_aid::meal::tests::apply(&mut w["society"],&graph,&before,&d);
        (w,t,s(&d["id"]).into())
    }
    #[test]fn shared_revocation_core_preserves_book_on_refusal_and_matches_cold_commit(){
        let(mut warm,t,a)=prepared("");warm["regional_graph"]["action_day"]=json!(11);let mut cold=warm.clone();
        let mut book=load(&warm,11).unwrap();let original=book.clone();
        warm["regional_graph"]["committed_actions"][&a]=json!(0);let refused=warm.clone();
        assert_eq!(revoke_in(&mut warm,&mut book,&t.donor,&a,11),Err(Error::Action("duplicate_action".into())));
        assert_eq!(warm,refused);assert_eq!(book,original);
        warm["regional_graph"]["committed_actions"].as_object_mut().unwrap().remove(&a);
        let id=revoke_in(&mut warm,&mut book,&t.donor,&a,11).unwrap();
        assert_eq!(warm["society"]["food_aid"],json!(original));warm["society"]["food_aid"]=json!(book);
        assert_eq!(id,revoke(&mut cold,&t.donor,&a,11).unwrap());assert_eq!(warm,cold);
        assert_eq!(load(&warm,11).unwrap(),book);
    }
    #[test]fn original_author_withdraws_with_real_work_and_no_food_or_recipient_cost(){
        let(mut w,t,a)=prepared("");let donor_food=w["society"]["frontier"]["parties"][&t.donor]["food"].clone();
        let recipient=w["society"]["frontier"]["parties"][&t.recipient].clone();let support=w["society"]["people"][&t.author]["reproductive"]["food"].clone();
        let id=revoke(&mut w,&t.donor,&a,11).unwrap();let book=load(&w,11).unwrap();assert!(book.active.is_empty());assert!(book.transfers.is_empty());
        assert_eq!(book.last_offer_day[&t.donor],10);assert_eq!(w["society"]["frontier"]["parties"][&t.donor]["food"],donor_food);
        assert_eq!(w["society"]["frontier"]["parties"][&t.recipient],recipient);assert_eq!(w["society"]["people"][&t.author]["reproductive"]["food"],support);
        assert_eq!(w["society"]["frontier"]["parties"][&t.donor]["ledger"]["labor"],2);assert_eq!(w["society"]["frontier"]["parties"][&t.donor]["fatigue"],2);
        assert_eq!(w["society"]["labor"]["claims"].as_object().unwrap().len(),1);assert_eq!(w["society"]["labor"]["claims"][&t.author],a);
        assert_eq!(w["regional_graph"]["committed_actions"][&a],id);
    }
    #[test]fn loss_of_food_or_recipient_availability_does_not_prevent_withdrawal(){
        for kind in ["short_food","moved_recipient","dead_recipient","moved_donor","new_dependent","renamed_author"]{
            let(mut w,t,a)=prepared(kind);let food=(w["society"]["frontier"]["parties"][&t.donor]["food"].clone(),w["society"]["frontier"]["parties"][&t.recipient]["food"].clone());
            revoke(&mut w,&t.donor,&a,11).unwrap();assert!(load(&w,11).unwrap().active.is_empty(),"{kind}");
            assert_eq!((w["society"]["frontier"]["parties"][&t.donor]["food"].clone(),w["society"]["frontier"]["parties"][&t.recipient]["food"].clone()),food,"{kind}");
        }
    }
    #[test]fn withdrawn_offer_cannot_be_accepted_revoked_twice_or_expired_again(){
        let(mut w,t,a)=prepared("");revoke(&mut w,&t.donor,&a,11).unwrap();let old=w.clone();
        assert_eq!(accept(&mut w,&t.donor,"later_acceptance",11),Err(Error::Unknown));assert_eq!(w,old);
        assert_eq!(revoke(&mut w,&t.donor,&a,11),Err(Error::Unknown));assert_eq!(w,old);
        assert_eq!(expire(&mut w,&t.donor,11),Err(Error::Unknown));assert_eq!(w,old);
    }
    #[test]fn an_eligible_different_adult_cannot_withdraw_the_original_authors_consent(){
        let(mut w,t,a)=prepared("other_adult");let d=&mut w["society"]["decisions"][&a];
        d["actor_id"]=json!("donor/other");d["actor_name"]=json!("donor/other");d["member_ids"]=json!(["donor/other"]);let d=d.clone();
        for row in w["setting_history"]["events"].as_array_mut().unwrap(){if row["domain"]=="decision"{row["data"]["decision"]=d.clone();}}
        let old=w.clone();assert_eq!(revoke(&mut w,&t.donor,&a,11),Err(Error::Decision));assert_eq!(w,old);
    }
    #[test]fn dead_claimed_resting_or_replaced_authors_cannot_generate_withdrawals(){
        for kind in ["dead","claimed","rest","birth_changed","work_conflict","labor_overflow"]{
            let(mut w,t,a)=prepared("");match kind{
                "dead"=>w["society"]["people"][&t.author]["alive"]=json!(false),
                "claimed"=>w["society"]["labor"]=json!({"day":11,"claims":{t.author.clone():"other"},"actions":{}}),
                "rest"=>w["society"]["frontier"]["parties"][&t.donor]["fatigue"]=json!(6),
                "birth_changed"=>w["society"]["people"][&t.author]["born_day"]=json!(-7999),
                "labor_overflow"=>w["society"]["frontier"]["parties"][&t.donor]["ledger"]["labor"]=json!(i64::MAX),
                _=>w["society"]["labor"]=json!({"day":11,"claims":{},"actions":{a.clone():{"kind":"other"}}}),
            }
            let old=w.clone();assert!(revoke(&mut w,&t.donor,&a,11).is_err(),"{kind}");assert_eq!(w,old,"{kind}");
        }
    }
    #[test]fn declined_or_unpublished_decisions_and_wrong_terms_cannot_revoke(){
        for kind in ["declined","option_zero","wrong_opening","wrong_terms","unpublished","source_changed"]{
            let(mut w,t,a)=prepared("");match kind{
                "declined"=>w["society"]["decisions"][&a]["accepted"]=json!(false),
                "option_zero"=>w["society"]["decisions"][&a]["options"]["food_aid_revoke"]=json!(0),
                "wrong_opening"=>w["society"]["decisions"][&a]["food_aid_context"]["opening_journal"]=json!(999),
                "wrong_terms"=>w["society"]["decisions"][&a]["food_aid_context"]["terms"]["quantity"]=json!(1),
                "unpublished"=>w["setting_history"]["events"].as_array_mut().unwrap().retain(|r|r["domain"]!="decision"),
                _=>{let r=w["setting_history"]["events"].as_array_mut().unwrap().iter_mut().find(|r|r["domain"]=="decision").unwrap();r["data"]["decision"]["options"]["rest"]=json!(9);}
            }
            let old=w.clone();assert!(revoke(&mut w,&t.donor,&a,11).is_err(),"{kind}");assert_eq!(w,old,"{kind}");
        }
    }
    #[test]fn the_offer_day_and_expired_deadline_do_not_allow_an_extra_donor_action(){
        let(mut w,t,a)=super::super::tests::fixture();publish_open(&mut w,&t,&a).unwrap();let old=w.clone();
        assert_eq!(revoke(&mut w,&t.donor,"second_action",10),Err(Error::Refused(super::super::super::Refusal::Labor)));assert_eq!(w,old);
        let(mut w,t,a)=prepared("");w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);let old=w.clone();
        assert_eq!(revoke(&mut w,&t.donor,&a,12),Err(Error::Refused(super::super::super::Refusal::Expired)));assert_eq!(w,old);
        expire(&mut w,&t.donor,12).unwrap();assert!(load(&w,12).unwrap().active.is_empty());
    }
    #[test]fn lease_conflicts_refuse_before_publication_or_cost(){
        for kind in ["duplicate","capacity","future_clock","bad_index"]{
            let(mut w,t,a)=prepared("");w["regional_graph"]["action_day"]=json!(11);w["regional_graph"]["committed_actions"]=json!({});
            match kind{
                "duplicate"=>w["regional_graph"]["committed_actions"][&a]=json!(0),
                "capacity"=>w["regional_graph"]["committed_actions"]=Value::Object((0..crate::actions::MAX_ACTION_RECEIPTS).map(|n|(format!("lease/{n}"),json!(0))).collect()),
                "future_clock"=>w["regional_graph"]["action_day"]=json!(12),
                _=>w["regional_graph"]["committed_actions"]=json!([]),
            }
            let old=w.clone();assert!(revoke(&mut w,&t.donor,&a,11).is_err(),"{kind}");assert_eq!(w,old,"{kind}");
        }
    }
    #[test]fn cold_compressed_history_retains_the_actual_named_revocation(){
        let(mut w,t,a)=prepared("");revoke(&mut w,&t.donor,&a,11).unwrap();let expected=load(&w,11).unwrap();
        let rows=crate::chronicle::rows(&w["setting_history"]).unwrap();assert!(rows.len()<=64);
        for floating in [false,true]{
            let mut cold=w.clone();let arc=&mut cold["setting_history"]["chronicle"];
            arc["blocks"]=json!([crate::codec::pack(&rows).unwrap()]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});
            for row in &rows{arc["index"][i(&row["id"]).to_string()]=if floating{json!(0.0)}else{json!(0)};}
            cold["setting_history"]["events"]=json!([]);cold["society"]["decisions"]=json!({});cold["society"]["labor"]=json!({"day":11,"claims":{},"actions":{}});
            let mut restored:Value=serde_json::from_slice(&serde_json::to_vec(&cold).unwrap()).unwrap();assert_eq!(load(&restored,11).unwrap(),expected);
            let old=restored.clone();assert_eq!(accept(&mut restored,&t.donor,"stale_acceptance",11),Err(Error::Unknown));assert_eq!(restored,old);
        }
    }
    #[test]fn reopening_after_withdrawal_requires_new_named_offer_work(){
        let(mut w,old_terms,old_action)=prepared("");revoke(&mut w,&old_terms.donor,&old_action,11).unwrap();
        w["regional_graph"]["simulation_day"]=json!(11);w["regional_graph"]["day_work"]["day"]=json!(12);
        w["society"]["frontier"]["parties"]["donor"]["last_day"]=json!(12);
        let terms=crate::residents::food_aid::draft(&w["society"],&w["regional_graph"],"donor","recipient",&old_terms.author,12,4,2,13).unwrap();
        let before=BeforeMeal::observe(&w["society"],&w["regional_graph"],"donor",12).unwrap();
        let priority=crate::residents::survival::observe(&w["society"],&w["regional_graph"],&w["society"]["frontier"]["parties"]["donor"],&Value::Null,2,2,false);
        let action="world/frontier/donor/day/12";
        let d=json!({"id":action,"day":12,"action":"food_aid_offer","chosen":"food_aid_offer","accepted":true,
            "actor_id":terms.author,"actor_name":terms.author_name,"group_id":"donor","group_name":"Alder household","member_ids":[terms.author],
            "options":{"food_aid_offer":8,"rest":3},"survival_priority":priority,"food_aid_context":{"terms":terms,"before_meal":before}});
        let graph=w["regional_graph"].clone();crate::residents::food_aid::meal::tests::apply(&mut w["society"],&graph,&before,&d);
        let no_work=w.clone();assert_eq!(publish_open(&mut w,&terms,action),Err(Error::Proof));assert_eq!(w,no_work);
        assert!(crate::residents::reserve_labor_in_state(&mut w["society"],12,action,"food_aid_offer","donor",&[terms.author.clone()]));
        crate::actions::claim_action(&mut w["regional_graph"],action,12).unwrap();
        let work=crate::history::record(&mut w,"frontier","food_aid_offered","donor",json!({"action_id":action,"effects":{"outcome":"food_aid_offered","terms":terms,"labor":1,"food_transferred":0}}),12,&format!("decision/{action}"),json!([1,1]));
        crate::actions::complete_action(&mut w["regional_graph"],action,work);
        let id=publish_open(&mut w,&terms,action).unwrap();let book=load(&w,12).unwrap();
        assert_eq!(book.active["donor"].journal_id,id);assert_eq!(book.active["donor"].opening.evidence.terms,terms);assert_eq!(book.last_offer_day["donor"],12);
        assert!(book.transfers.is_empty());let old=w.clone();assert!(revoke(&mut w,"donor",&old_action,12).is_err());assert_eq!(w,old);
    }
    #[test]fn an_old_active_book_cannot_resurrect_withdrawn_consent(){
        let(mut w,t,a)=prepared("");let active=w["society"]["food_aid"].clone();revoke(&mut w,&t.donor,&a,11).unwrap();w["society"]["food_aid"]=active;
        assert_eq!(load(&w,11),Err(Error::Book));
    }
}
