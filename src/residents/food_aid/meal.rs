//! Read-only source meal-boundary consistency. Neither witness authorizes aid,
//! creates food, feeds anybody or replaces durable whole-history validation.
use super::{Member,Refusal};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::collections::BTreeMap;
use crate::util::s;

#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Error { Context(Refusal), Model, Observation, Decision, Food, Ledger, Support, DeathBoundary, Overflow }
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeforeMeal {
    pub version:u32,pub world:String,pub household:String,pub day:i64,pub members:Vec<Member>,
    pub carried_food:i64,pub consumed_ledger:i64,pub underfed_days:i64,pub fatigue:i64,
    pub previous_support:BTreeMap<String,Value>,
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PostMeal {
    pub before:BeforeMeal,pub decision_id:String,pub actor_id:String,pub actor_name:String,
    pub consumed:i64,pub closing_food:i64,pub closing_consumed_ledger:i64,pub closing_hunger:i64,
    pub support:BTreeMap<String,Value>,
}
fn supported(state:&Value,graph:&Value)->bool {
    state["reproduction"]["version"]==1 && state["frontier"]["survival"]["version"]==2
        && state["frontier"]["survival"]["meal_order"]=="chosen_foraging_before_meal"
        && crate::residents::survival::enabled(state,graph)
}
fn nonnegative(v:&Value)->Result<i64,Error> {v.as_i64().filter(|n|*n>=0).ok_or(Error::Observation)}
fn prior_fraction(v:&Value,day:i64)->Result<f64,Error> {
    if v.is_null(){return Ok(0.0);}
    let when=v["day"].as_i64().filter(|n|*n>=0&&*n<=day).ok_or(Error::Support)?;
    let fraction=v["received"].as_f64().filter(|n|n.is_finite()&&(0.0..=1.0).contains(n)).ok_or(Error::Support)?;
    if v["score"].as_i64()!=Some((fraction*100.0).round()as i64) || s(&v["cause"]).is_empty() || s(&v["location"]).is_empty(){return Err(Error::Support);}
    Ok(if when==day{fraction}else{0.0})
}
impl BeforeMeal {
    pub fn check_shape(&self)->Result<(),Error> {
        if self.version!=1 || self.world.is_empty() || self.household.is_empty() || self.day<1
            || self.carried_food<0 || self.consumed_ledger<0 || self.underfed_days<0 || !(0..=6).contains(&self.fatigue) || self.members.is_empty()
            || !self.members.windows(2).all(|w|w[0].id<w[1].id)
            || !self.members.iter().all(|m|!m.id.is_empty()&&!m.name.is_empty()&&self.day.checked_sub(m.born_day).is_some_and(|n|n>=0))
            || self.previous_support.keys().cloned().collect::<Vec<_>>()!=self.members.iter().map(|m|m.id.clone()).collect::<Vec<_>>() {return Err(Error::Observation);}
        for v in self.previous_support.values(){prior_fraction(v,self.day)?;}
        Ok(())
    }
    pub fn observe(state:&Value,graph:&Value,household:&str,day:i64)->Result<Self,Error> {
        super::frame(state,graph,day).map_err(Error::Context)?;
        if !supported(state,graph){return Err(Error::Model);}
        let h=super::household(state,graph,household,day).map_err(Error::Context)?;
        let p=&state["frontier"]["parties"][household];if p["last_day"]!=day{return Err(Error::Observation);}
        let previous_support=h.members.iter().map(|m|(m.id.clone(),state["people"][&m.id]["reproductive"]["food"].clone())).collect();
        let out=Self{version:1,world:s(&state["world"]).into(),household:household.into(),day,members:h.members,carried_food:h.food,
            consumed_ledger:nonnegative(&p["ledger"]["consumed_food"])?,underfed_days:nonnegative(&p["hunger"])?,fatigue:h.fatigue,previous_support};
        out.check_shape()?;Ok(out)
    }
    fn expected(&self)->Result<(i64,i64,i64,i64,BTreeMap<String,Value>),Error> {
        self.check_shape()?;let population=i64::try_from(self.members.len()).map_err(|_|Error::Overflow)?;
        let consumed=self.carried_food.min(population);let closing=self.carried_food-consumed;
        let ledger=self.consumed_ledger.checked_add(consumed).ok_or(Error::Overflow)?;
        let hunger=if consumed==population{0}else{self.underfed_days.checked_add(1).ok_or(Error::Overflow)?};
        // The ordinary source kills a member at this boundary. An unchanged
        // premeal roster cannot certify acceptance or retroactively rescue them.
        if hunger>=3{return Err(Error::DeathBoundary);}
        let mut support=BTreeMap::new();
        for (id,previous)in &self.previous_support {
            let received=((prior_fraction(previous,self.day)?+consumed as f64/population as f64).min(1.0)*1e12).round()/1e12;
            support.insert(id.clone(),json!({"day":self.day,"received":received,"score":(received*100.0).round()as i64,
                "cause":format!("frontier_subsistence/{}/day/{}",self.household,self.day),"location":self.household}));
        }
        Ok((consumed,closing,ledger,hunger,support))
    }
}
impl PostMeal {
    /// Historical arithmetic only, not current stock/consent or archive proof.
    pub fn check_retained(&self)->Result<(),Error> {
        let expected=self.before.expected()?;
        if self.decision_id!=format!("{}/frontier/{}/day/{}",self.before.world,self.before.household,self.before.day)
            || !self.before.members.iter().any(|m|m.id==self.actor_id&&m.name==self.actor_name
                &&self.before.day.checked_sub(m.born_day).is_some_and(|n|n>=16*365)){return Err(Error::Decision);}
        if (self.consumed,self.closing_food,self.closing_consumed_ledger,self.closing_hunger)!=(expected.0,expected.1,expected.2,expected.3)
            || crate::util::canonical(&json!(self.support))!=crate::util::canonical(&json!(expected.4)){return Err(Error::Observation);}
        Ok(())
    }
    /// Capture immediately after the source meal and before any aid effect.
    /// The ordinary runtime must still bind the actual choice, work and book.
    pub fn capture(state:&Value,graph:&Value,action:&str,before:&BeforeMeal)->Result<Self,Error> {
        before.check_shape()?;super::frame(state,graph,before.day).map_err(Error::Context)?;
        if state["world"]!=before.world || !supported(state,graph){return Err(Error::Model);}
        let h=super::household(state,graph,&before.household,before.day).map_err(Error::Context)?;
        if h.members!=before.members{return Err(Error::Context(Refusal::Roster));}
        let d=&state["decisions"][action];
        if d["id"]!=action || d["day"]!=before.day || d["accepted"]!=true || d["group_id"]!=before.household
            || !["food_aid_offer","food_aid_accept","food_aid_revoke",super::requests::book::RESPOND].contains(&s(&d["chosen"]))
            || d["action"]!=d["chosen"] || d["member_ids"]!=json!([d["actor_id"]])
            || crate::util::canonical(&d["food_aid_context"]["before_meal"])!=crate::util::canonical(&json!(before)){return Err(Error::Decision);}
        let priority=&d["survival_priority"];let population=i64::try_from(before.members.len()).map_err(|_|Error::Overflow)?;
        if !crate::residents::survival::decision_errors(priority).is_empty() || priority["day"]!=before.day
            || priority["people"]!=population || priority["meal_due"]!=population || priority["carried_food"]!=before.carried_food
            || priority["underfed_days"]!=before.underfed_days || priority["fatigue"]!=before.fatigue || priority["work_before_meal"]!=false{return Err(Error::Decision);}
        let(consumed,closing,ledger,hunger,support)=before.expected()?;
        if h.food!=closing{return Err(Error::Food);}
        if h.fatigue!=before.fatigue{return Err(Error::Observation);}
        let p=&state["frontier"]["parties"][&before.household];
        if p["last_day"]!=before.day || p["ledger"]["consumed_food"]!=ledger || p["hunger"]!=hunger{return Err(Error::Ledger);}
        for(id,food)in &support {if crate::util::canonical(&state["people"][id]["reproductive"]["food"])!=crate::util::canonical(food){return Err(Error::Support);}}
        let out=Self{before:before.clone(),decision_id:action.into(),actor_id:s(&d["actor_id"]).into(),actor_name:s(&d["actor_name"]).into(),
            consumed,closing_food:closing,closing_consumed_ledger:ledger,closing_hunger:hunger,support};out.check_retained()?;Ok(out)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn fixture()->(Value,Value,BeforeMeal,Value) {
        let(mut state,mut graph)=super::super::tests::fixture();state["reproduction"]=json!({"version":1});
        state["frontier"]["survival"]=json!({"version":2,"meal_order":"chosen_foraging_before_meal","wild_food_access":"common"});graph["day_work"]["version"]=json!(15);
        state["frontier"]["parties"]["donor"]["ledger"]=json!({"consumed_food":5});state["frontier"]["parties"]["donor"]["hunger"]=json!(0);
        let before=BeforeMeal::observe(&state,&graph,"donor",10).unwrap();let priority=crate::residents::survival::observe(&state,&graph,&state["frontier"]["parties"]["donor"],&Value::Null,2,2,false);
        let decision=json!({"id":"world/frontier/donor/day/10","day":10,"action":"food_aid_offer","chosen":"food_aid_offer","accepted":true,
            "actor_id":"donor/adult","actor_name":"donor/adult","group_id":"donor","member_ids":["donor/adult"],
            "survival_priority":priority,"food_aid_context":{"before_meal":before}});
        (state,graph,before,decision)
    }
    // Declared meal-boundary fixture. Physical debits model consume_meal's
    // equations; the public reproduction observer writes actual support rows.
    // This is NOT a source-generated aid choice or a complete scheduler test.
    pub(crate) fn apply(state:&mut Value,graph:&Value,b:&BeforeMeal,d:&Value) {
        let n=b.members.len()as i64;let eaten=b.carried_food.min(n);
        state["frontier"]["parties"][&b.household]["food"]=json!(b.carried_food-eaten);
        state["frontier"]["parties"][&b.household]["ledger"]["consumed_food"]=json!(b.consumed_ledger+eaten);
        state["frontier"]["parties"][&b.household]["hunger"]=json!(if eaten==n{0}else{b.underfed_days+1});
        crate::residents::reproduction::meal(state,&b.household,b.day,eaten,n,&format!("frontier_subsistence/{}/day/{}",b.household,b.day));
        crate::residents::remember_decision(state,d,graph);
    }
    #[test]fn full_source_equations_and_public_support_capture_without_mutation() {
        let(mut s,g,b,d)=fixture();apply(&mut s,&g,&b,&d);let old=s.clone();let p=PostMeal::capture(&s,&g,sup(&d),&b).unwrap();
        assert_eq!((p.consumed,p.closing_food,p.closing_consumed_ledger,p.closing_hunger),(2,18,7,0));assert_eq!(s,old);
        let restored:PostMeal=serde_json::from_value(serde_json::to_value(p).unwrap()).unwrap();assert!(restored.check_retained().is_ok());
    }
    fn sup(d:&Value)->&str{s(&d["id"])}
    #[test]fn a_recorded_choice_without_its_meal_cannot_skip_the_debit() {
        let(mut s,g,b,d)=fixture();crate::residents::remember_decision(&mut s,&d,&g);
        assert_eq!(PostMeal::capture(&s,&g,sup(&d),&b),Err(Error::Food));
        apply(&mut s,&g,&b,&d);s["frontier"]["parties"]["donor"]["ledger"]["consumed_food"]=json!(5);
        assert_eq!(PostMeal::capture(&s,&g,sup(&d),&b),Err(Error::Ledger));
    }
    #[test]fn zero_meal_is_recorded_and_later_stock_never_retroactively_feeds_it() {
        let(mut s,g,_,mut d)=fixture();s["frontier"]["parties"]["donor"]["food"]=json!(0);s["frontier"]["parties"]["donor"]["hunger"]=json!(1);
        let b=BeforeMeal::observe(&s,&g,"donor",10).unwrap();refresh(&s,&g,&b,&mut d);apply(&mut s,&g,&b,&d);let p=PostMeal::capture(&s,&g,sup(&d),&b).unwrap();
        assert_eq!((p.consumed,p.closing_hunger),(0,2));assert_eq!(p.support["donor/adult"]["received"],0.0);
        s["frontier"]["parties"]["donor"]["food"]=json!(4);assert_eq!(PostMeal::capture(&s,&g,sup(&d),&b),Err(Error::Food));assert!(p.check_retained().is_ok());
    }
    fn refresh(s:&Value,g:&Value,b:&BeforeMeal,d:&mut Value) {
        d["food_aid_context"]["before_meal"]=json!(b);d["survival_priority"]=crate::residents::survival::observe(s,g,&s["frontier"]["parties"][&b.household],&Value::Null,b.members.len()as i64,b.members.len()as i64,false);
    }
    #[test]fn accumulated_support_is_not_confused_with_this_meals_physical_quantity() {
        let(mut s,g,_,mut d)=fixture();s["frontier"]["parties"]["donor"]["food"]=json!(1);
        crate::residents::reproduction::meal(&mut s,"donor",10,1,2,"earlier-meal");
        let b=BeforeMeal::observe(&s,&g,"donor",10).unwrap();refresh(&s,&g,&b,&mut d);apply(&mut s,&g,&b,&d);let p=PostMeal::capture(&s,&g,sup(&d),&b).unwrap();
        assert_eq!((p.consumed,p.closing_hunger),(1,1));assert_eq!(p.support["donor/adult"]["received"],1.0);
    }
    #[test]fn changed_rosters_and_wrong_actor_or_phase_cannot_reuse_a_meal() {
        let(mut s,mut g,b,d)=fixture();apply(&mut s,&g,&b,&d);let mut bad=s.clone();bad["people"]["donor/child"]["location"]=json!("elsewhere");
        assert!(matches!(PostMeal::capture(&bad,&g,sup(&d),&b),Err(Error::Context(Refusal::Roster))));
        bad=s.clone();bad["decisions"][sup(&d)]["actor_id"]=json!("recipient/adult");assert_eq!(PostMeal::capture(&bad,&g,sup(&d),&b),Err(Error::Decision));
        bad=s.clone();bad["frontier"]["survival"]["version"]=json!(1);assert_eq!(BeforeMeal::observe(&bad,&g,"donor",10),Err(Error::Model));assert_eq!(PostMeal::capture(&bad,&g,sup(&d),&b),Err(Error::Model));
        g["day_work"]["stage"]=json!(19);assert_eq!(PostMeal::capture(&s,&g,sup(&d),&b),Err(Error::Context(Refusal::Frame)));
    }
    #[test]fn forged_support_and_unknown_authority_flags_are_rejected() {
        let(mut s,g,b,d)=fixture();apply(&mut s,&g,&b,&d);s["people"]["donor/adult"]["reproductive"]["food"]["cause"]=json!("unrelated");
        assert_eq!(PostMeal::capture(&s,&g,sup(&d),&b),Err(Error::Support));
        let mut value=serde_json::to_value(b).unwrap();value["already_fed"]=json!(true);assert!(serde_json::from_value::<BeforeMeal>(value).is_err());
        let(mut s,g,b,d)=fixture();apply(&mut s,&g,&b,&d);s["frontier"]["parties"]["donor"]["fatigue"]=json!(1);assert_eq!(PostMeal::capture(&s,&g,sup(&d),&b),Err(Error::Observation));
    }
    #[test]fn third_short_meal_cannot_certify_an_unchanged_predeath_roster() {
        let(mut s,g,_,mut d)=fixture();s["frontier"]["parties"]["donor"]["food"]=json!(0);s["frontier"]["parties"]["donor"]["hunger"]=json!(2);
        let b=BeforeMeal::observe(&s,&g,"donor",10).unwrap();refresh(&s,&g,&b,&mut d);apply(&mut s,&g,&b,&d);
        assert_eq!(PostMeal::capture(&s,&g,sup(&d),&b),Err(Error::DeathBoundary));
    }
}
