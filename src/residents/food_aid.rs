//! Conditional aid terms and current-state arithmetic only. No publication,
//! consent, action authorization, stock mutation, labor claim or RNG happens here.
//! A future transaction must bind BOTH actual decisions and fresh facts; callers
//! cannot turn these draft terms or returned balances into an authority token.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use crate::{residents::{members_in_state, worker_available_in_state}, util::s};
use std::collections::BTreeSet;
#[path = "food_aid/evidence.rs"]
pub mod evidence;
#[path = "food_aid/meal.rs"]
pub mod meal;
#[path = "food_aid/offers.rs"]
pub mod offers;
#[path = "food_aid/stores.rs"]
pub mod stores;
#[path = "food_aid/accounts.rs"]
pub mod accounts;
#[path = "food_aid/choices.rs"]
pub mod choices;
#[path = "food_aid/policy.rs"]
pub mod policy;
#[path = "food_aid/requests.rs"]
pub mod requests;
pub const MODEL: &str = "household_food_aid_v1";
pub(crate) fn ensure_execution_available(world:&Value)->crate::Result<()> {
    let bad=policy::capability_errors(world);
    if !bad.is_empty(){
        if world["society"]["food_aid"]["policy"].is_null(){return Err("Household food aid execution is not integrated".into());}
        return Err(bad.join("; "));
    }
    let bad=requests::policy::capability_errors(world);
    if !bad.is_empty(){return Err(bad.join("; "));}Ok(())
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal { Frame, Household, Roster, Actor, Locality, Travel, Rest, Labor, Terms, Expired, Food, Overflow }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member { pub id: String, pub name: String, pub born_day: i64 }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    pub version: u32, pub world: String, pub offered_day: i64, pub expires_day: i64,
    pub donor: String, pub recipient: String, pub author: String, pub author_name: String,
    pub donor_members: Vec<Member>, pub recipient_members: Vec<Member>,
    pub recipient_contacts: Vec<String>, pub chunk: [i64; 2],
    pub quantity: i64, pub retained_meals: i64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Balances {
    pub day: i64, pub donor_before: i64, pub donor_after: i64,
    pub recipient_before: i64, pub recipient_after: i64, pub donor_buffer: i64,
}
struct Household { members: Vec<Member>, chunk: [i64; 2], food: i64, fatigue: i64 }
fn n(v: &Value) -> Result<i64, Refusal> { v.as_i64().filter(|n| *n >= 0).ok_or(Refusal::Household) }
fn frame(state: &Value, graph: &Value, day: i64) -> Result<(), Refusal> {
    if s(&state["world"]).is_empty() || state["world"] != graph["world"] || day < 1
        || graph["simulation_day"].as_i64() != day.checked_sub(1)
        || graph["day_work"]["day"].as_i64() != Some(day) || graph["day_work"]["stage"] != 20
        || state["labor"].get("day").is_some_and(|v| v.as_i64().map_or(true, |n| n < 0 || n > day)) {
        return Err(Refusal::Frame);
    }
    Ok(())
}
fn household(state: &Value, graph: &Value, id: &str, day: i64) -> Result<Household, Refusal> {
    let p=&state["frontier"]["parties"][id];
    if id.is_empty() || p["id"] != id || !["searching","camped"].contains(&s(&p["status"]))
        || n(&p["last_day"])? > day { return Err(Refusal::Household); }
    if !p["travel"].as_object().ok_or(Refusal::Travel)?.is_empty() { return Err(Refusal::Travel); }
    let chunk: [i64;2]=serde_json::from_value(p["chunk"].clone()).map_err(|_|Refusal::Locality)?;
    let grid: [i64;2]=serde_json::from_value(graph["chunk_grid"].clone()).map_err(|_|Refusal::Locality)?;
    if (0..2).any(|i| grid[i]<=0 || chunk[i]<0 || chunk[i]>=grid[i]) { return Err(Refusal::Locality); }
    let mut seen=BTreeSet::new();
    for row in p["household_members"].as_array().ok_or(Refusal::Roster)? {
        let id=row.as_str().filter(|v|!v.is_empty()).ok_or(Refusal::Roster)?;
        let person=&state["people"][id];
        if !seen.insert(id) || person["id"]!=id || person["household_id"]!=p["id"] || !person["alive"].is_boolean() {
            return Err(Refusal::Roster);
        }
    }
    let mut members=Vec::new();
    for id in members_in_state(state,s(&p["id"])) {
        let person=&state["people"][&id];
        let born=person["born_day"].as_i64().ok_or(Refusal::Roster)?;
        if day.checked_sub(born).filter(|n|*n>=0).is_none() || s(&person["name"]).is_empty() { return Err(Refusal::Roster); }
        members.push(Member{id,name:s(&person["name"]).into(),born_day:born});
    }
    let fatigue=n(&p["fatigue"])?; if members.is_empty() || fatigue>6 { return Err(Refusal::Household); }
    Ok(Household{members,chunk,food:n(&p["food"])?,fatigue})
}
fn adults(members: &[Member], day: i64) -> Vec<String> {
    members.iter().filter(|m|day.checked_sub(m.born_day).is_some_and(|n|n>=16*365)).map(|m|m.id.clone()).collect()
}
fn speaker(state: &Value, h: &Household, household: &str, actor: &str, day: i64) -> Result<(), Refusal> {
    if !adults(&h.members,day).iter().any(|id|id==actor) { return Err(Refusal::Actor); }
    if h.fatigue==6 { return Err(Refusal::Rest); }
    if !worker_available_in_state(state,actor,household,day,"food_aid") { return Err(Refusal::Labor); }
    Ok(())
}
fn balances(t: &Terms, donor: &Household, recipient: &Household, day: i64) -> Result<Balances, Refusal> {
    let buffer=i64::try_from(donor.members.len()).ok().and_then(|n|n.checked_mul(t.retained_meals)).ok_or(Refusal::Overflow)?;
    let after=donor.food.checked_sub(t.quantity).filter(|n|*n>=buffer).ok_or(Refusal::Food)?;
    let received=recipient.food.checked_add(t.quantity).ok_or(Refusal::Overflow)?;
    Ok(Balances{day,donor_before:donor.food,donor_after:after,recipient_before:recipient.food,recipient_after:received,donor_buffer:buffer})
}
impl Terms {
    pub fn check_shape(&self) -> Result<(), Refusal> {
        let valid_members=|rows:&[Member]| !rows.is_empty() && rows.iter().all(|m|!m.id.is_empty() && !m.name.is_empty()
            && self.offered_day.checked_sub(m.born_day).is_some_and(|age|age>=0))
            && rows.windows(2).all(|w|w[0].id<w[1].id);
        if self.version!=1 || self.world.is_empty() || self.offered_day<1 || self.expires_day<self.offered_day
            || self.donor.is_empty() || self.recipient.is_empty() || self.donor==self.recipient
            || self.quantity<=0 || self.retained_meals<1 || self.chunk.iter().any(|n|*n<0)
            || !valid_members(&self.donor_members) || !valid_members(&self.recipient_members)
            || !self.donor_members.iter().any(|m|m.id==self.author && m.name==self.author_name
                && self.offered_day.checked_sub(m.born_day).is_some_and(|age|age>=16*365))
            || self.recipient_contacts.is_empty() || self.recipient_contacts!=adults(&self.recipient_members,self.offered_day)
            || self.donor_members.iter().any(|m|self.recipient_members.iter().any(|r|m.id==r.id)) {
            return Err(Refusal::Terms);
        }
        Ok(())
    }
    fn current_households(&self,state:&Value,graph:&Value,day:i64)->Result<(Household,Household),Refusal> {
        self.check_shape()?;frame(state,graph,day)?;
        if self.world!=s(&state["world"]) {return Err(Refusal::Frame);}
        if day<self.offered_day || day>self.expires_day {return Err(Refusal::Expired);}
        let donor=household(state,graph,&self.donor,day)?;let recipient=household(state,graph,&self.recipient,day)?;
        if donor.chunk!=self.chunk || recipient.chunk!=self.chunk {return Err(Refusal::Locality);}
        if donor.members!=self.donor_members || recipient.members!=self.recipient_members {return Err(Refusal::Roster);}
        Ok((donor,recipient))
    }
    /// Current prospective facts only. Does not prove publication, consent,
    /// expiry/revocation book status, previous meals or either actual decision.
    pub fn recheck(&self, state: &Value, graph: &Value, actor: &str, day: i64) -> Result<Balances, Refusal> {
        let (donor,recipient)=self.current_households(state,graph,day)?;
        if !self.recipient_contacts.iter().any(|id|id==actor) { return Err(Refusal::Actor); }
        speaker(state,&recipient,&self.recipient,actor,day)?;
        balances(self,&donor,&recipient,day)
    }
}
/// Prepare named conditional terms from a local current frame. This does not
/// declare anybody's willingness or create an offer; a real choice is still needed.
pub fn draft(state: &Value, graph: &Value, donor: &str, recipient: &str, author: &str,
    day: i64, quantity: i64, retained_meals: i64, expires_day: i64) -> Result<Terms, Refusal> {
    frame(state,graph,day)?;
    let a=household(state,graph,donor,day)?; let b=household(state,graph,recipient,day)?;
    speaker(state,&a,donor,author,day)?;
    if a.chunk!=b.chunk { return Err(Refusal::Locality); }
    let t=Terms{version:1,world:s(&state["world"]).into(),offered_day:day,expires_day,
        donor:donor.into(),recipient:recipient.into(),author:author.into(),author_name:s(&state["people"][author]["name"]).into(),
        recipient_contacts:adults(&b.members,day),donor_members:a.members.clone(),recipient_members:b.members.clone(),
        chunk:a.chunk,quantity,retained_meals};
    t.check_shape()?;balances(&t,&a,&b,day)?;Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*; use serde_json::json;
    pub(super) fn fixture()->(Value,Value) {
        let mut s=json!({"world":"world","people":{},"frontier":{"parties":{}},"labor":{"day":10,"claims":{}}});
        for h in ["donor","recipient"] {
            let ids=vec![format!("{h}/adult"),format!("{h}/child")];
            for (j,id)in ids.iter().enumerate() { s["people"][id]=json!({"id":id,"name":id,"alive":true,"household_id":h,"location":h,"born_day":if j==0{-8000}else{-1000}}); }
            s["frontier"]["parties"][h]=json!({"id":h,"status":"camped","last_day":10,"travel":{},"chunk":[1,1],"food":if h=="donor"{20}else{0},"fatigue":0,"household_members":ids});
        }
        (s,json!({"world":"world","simulation_day":9,"chunk_grid":[4,4],"day_work":{"day":10,"stage":20}}))
    }
    fn terms(s:&Value,g:&Value)->Terms { draft(s,g,"donor","recipient","donor/adult",10,4,2,11).unwrap() }
    #[test]fn draft_and_fresh_balances_are_named_finite_and_read_only() {
        let(s,g)=fixture();let before=(s.clone(),g.clone());let t=terms(&s,&g);let b=t.recheck(&s,&g,"recipient/adult",10).unwrap();
        assert_eq!((b.donor_before,b.donor_after,b.recipient_before,b.recipient_after,b.donor_buffer),(20,16,0,4,4));
        assert_eq!(t.author_name,"donor/adult");assert_eq!((s,g),before);
    }
    #[test]fn conditional_stock_changes_recheck_without_escrow_or_partial_fulfillment() {
        let(mut s,g)=fixture();let t=terms(&s,&g);s["frontier"]["parties"]["donor"]["food"]=json!(10);
        assert_eq!(t.recheck(&s,&g,"recipient/adult",10).unwrap().donor_after,6);
        s["frontier"]["parties"]["donor"]["food"]=json!(7);
        assert_eq!(t.recheck(&s,&g,"recipient/adult",10),Err(Refusal::Food));
    }
    #[test]fn outside_granaries_and_future_cargo_cannot_fund_a_gift() {
        let(mut s,g)=fixture();s["sites"]["town"]=json!({"food_reserve":9999});s["commerce"]=json!({"incoming_food":9999});
        s["frontier"]["parties"]["donor"]["food"]=json!(3);
        assert_eq!(draft(&s,&g,"donor","recipient","donor/adult",10,4,2,11),Err(Refusal::Food));
    }
    #[test]fn movement_travel_and_foreign_worlds_invalidate_current_facts() {
        let(s,g)=fixture();let t=terms(&s,&g);
        let mut w=s.clone();w["frontier"]["parties"]["recipient"]["chunk"]=json!([2,1]);assert_eq!(t.recheck(&w,&g,"recipient/adult",10),Err(Refusal::Locality));
        let mut w=s.clone();w["frontier"]["parties"]["donor"]["travel"]=json!({"remaining":1});assert_eq!(t.recheck(&w,&g,"recipient/adult",10),Err(Refusal::Travel));
        let mut graph=g;graph["world"]=json!("foreign");assert_eq!(t.recheck(&s,&graph,"recipient/adult",10),Err(Refusal::Frame));
    }
    #[test]fn death_new_dependents_and_renamed_people_do_not_inherit_old_terms() {
        let(s,g)=fixture();let t=terms(&s,&g);
        let mut w=s.clone();w["people"]["donor/adult"]["alive"]=json!(false);assert_eq!(t.recheck(&w,&g,"recipient/adult",10),Err(Refusal::Roster));
        let mut w=s.clone();w["people"]["new"]=json!({"id":"new","name":"New","household_id":"donor","location":"donor","alive":true,"born_day":10});w["frontier"]["parties"]["donor"]["household_members"].as_array_mut().unwrap().push(json!("new"));assert_eq!(t.recheck(&w,&g,"recipient/adult",10),Err(Refusal::Roster));
        let mut w=s;w["people"]["recipient/adult"]["name"]=json!("Other");assert_eq!(t.recheck(&w,&g,"recipient/adult",10),Err(Refusal::Roster));
    }
    #[test]fn children_claimed_workers_and_required_rest_cannot_accept() {
        let(mut s,g)=fixture();let t=terms(&s,&g);assert_eq!(t.recheck(&s,&g,"recipient/child",10),Err(Refusal::Actor));
        s["labor"]["claims"]["recipient/adult"]=json!({"action_id":"already"});assert_eq!(t.recheck(&s,&g,"recipient/adult",10),Err(Refusal::Labor));
        s["labor"]["claims"]=json!({});s["frontier"]["parties"]["recipient"]["fatigue"]=json!(6);assert_eq!(t.recheck(&s,&g,"recipient/adult",10),Err(Refusal::Rest));
    }
    #[test]fn held_service_and_future_work_clocks_remain_binding() {
        let(mut s,g)=fixture();let t=terms(&s,&g);s["militia"]=json!({"assignments":{"recipient/adult":"lease"},"records":{"lease":{"status":"enlisted"}}});assert_eq!(t.recheck(&s,&g,"recipient/adult",10),Err(Refusal::Labor));
        s["militia"]=Value::Null;s["labor"]["day"]=json!(11);assert_eq!(t.recheck(&s,&g,"recipient/adult",10),Err(Refusal::Frame));
    }
    #[test]fn expiry_is_checked_on_the_actual_action_day() {
        let(s,mut g)=fixture();let t=terms(&s,&g);g["simulation_day"]=json!(11);g["day_work"]["day"]=json!(12);assert_eq!(t.recheck(&s,&g,"recipient/adult",12),Err(Refusal::Expired));
        g["day_work"]["stage"]=json!(19);assert_eq!(t.recheck(&s,&g,"recipient/adult",12),Err(Refusal::Frame));
    }
    #[test]fn malformed_or_substituted_terms_are_not_a_consent_token() {
        let(s,g)=fixture();let mut t=terms(&s,&g);t.donor_members.reverse();assert_eq!(t.check_shape(),Err(Refusal::Terms));
        let mut v=serde_json::to_value(terms(&s,&g)).unwrap();v["already_valid"]=json!(true);assert!(serde_json::from_value::<Terms>(v).is_err());
        let mut t=terms(&s,&g);t.author_name="Other".into();assert_eq!(t.check_shape(),Err(Refusal::Terms));
    }
    #[test]fn arithmetic_overflow_and_duplicate_rosters_refuse_without_mutation() {
        let(mut s,g)=fixture();let t=terms(&s,&g);s["frontier"]["parties"]["recipient"]["food"]=json!(i64::MAX);let before=s.clone();assert_eq!(t.recheck(&s,&g,"recipient/adult",10),Err(Refusal::Overflow));assert_eq!(s,before);
        let(mut s,g)=fixture();s["frontier"]["parties"]["donor"]["household_members"]=json!(["donor/adult","donor/adult"]);assert_eq!(draft(&s,&g,"donor","recipient","donor/adult",10,4,2,11),Err(Refusal::Roster));
        let(s,g)=fixture();assert_eq!(draft(&s,&g,"donor","recipient","donor/adult",10,4,i64::MAX,11),Err(Refusal::Overflow));
    }
}
