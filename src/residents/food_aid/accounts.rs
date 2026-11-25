//! Read-only physical food accounting. An observed equation or caller-owned
//! baseline is not consent, provenance for every ledger increment, or activation.
use serde::{Deserialize,Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use crate::util::s;

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub world:String,pub household:String,pub name:String,pub food:i64,pub initial_food:i64,
    pub gathered_food:i64,pub harvested_food:i64,pub received_food:i64,
    pub consumed_food:i64,pub transferred_food:i64,pub aid_received_food:i64,pub aid_given_food:i64,
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baseline {pub version:u32,pub world:String,pub day:i64,pub accounts:BTreeMap<String,Account>}
fn fail(id:&str,reason:&str)->String {format!("household_food_account:{id}:{reason}")}
fn number(v:&Value,id:&str,field:&str)->Result<i64,String>{
    v.as_i64().filter(|n|*n>=0).ok_or_else(||fail(id,&format!("missing_negative_or_noninteger_{field}")))
}
fn read_received(ledger:&Value,id:&str)->Result<i64,String>{ledger.get("received_food").map_or(Ok(0),|v|number(v,id,"received_food"))}
impl Account {
    pub fn observe(state:&Value,id:&str)->Result<Self,String>{
        let p=&state["frontier"]["parties"][id];
        if s(&state["world"]).is_empty()||id.is_empty()||p["id"]!=id||!p["ledger"].is_object(){return Err(fail(id,"missing_or_foreign_party_ledger"));}
        if let Some(marker)=p["ledger"].get("store_aid_received_food"){
            let quantity=number(marker,id,"store_aid_received_food")?;
            if state["food_aid"].get("store_food").is_none()||read_received(&p["ledger"],id)?<quantity{return Err(fail(id,"undeclared_or_excess_store_aid_subset"));}
        }
        let read=|field:&str|->Result<i64,String>{match p["ledger"].get(field){None=>Ok(0),Some(v)=>number(v,id,field)}};
        Ok(Self{world:s(&state["world"]).into(),household:id.into(),name:s(&p["name"]).into(),food:number(&p["food"],id,"food")?,
            initial_food:number(&p["ledger"]["initial_food"],id,"initial_food")?,
            gathered_food:read("gathered_food")?,harvested_food:read("frontier_harvested_food")?,received_food:read("received_food")?,
            consumed_food:read("consumed_food")?,transferred_food:read("transferred_food")?,
            aid_received_food:read("aid_received_food")?,aid_given_food:read("aid_given_food")?})
    }
    fn check_shape(&self)->Result<(),String>{
        if self.world.is_empty()||self.household.is_empty()||[self.food,self.initial_food,self.gathered_food,self.harvested_food,self.received_food,
            self.consumed_food,self.transferred_food,self.aid_received_food,self.aid_given_food].iter().any(|n|*n<0){return Err(fail(&self.household,"invalid_observation"));}Ok(())
    }
    /// i128 avoids intermediate overflow for balanced, large cumulative ledgers.
    pub fn expected_lifetime_food(&self)->i128 {
        self.initial_food as i128+self.gathered_food as i128+self.harvested_food as i128+self.received_food as i128+self.aid_received_food as i128
            -self.consumed_food as i128-self.transferred_food as i128-self.aid_given_food as i128
    }
    pub fn unexplained_food(&self)->i128 {self.food as i128-self.expected_lifetime_food()}
    /// Compare finite physical flows from a caller-observed opening. This does
    /// not prove that the opening or every underlying counter is authentic.
    pub fn check_change(&self,opening:&Self)->Result<(),String>{
        self.check_shape()?;opening.check_shape()?;
        if self.world!=opening.world||self.household!=opening.household||self.initial_food!=opening.initial_food{return Err(fail(&self.household,"identity_or_initial_endowment_changed"));}
        let after=[self.gathered_food,self.harvested_food,self.received_food,self.consumed_food,self.transferred_food,self.aid_received_food,self.aid_given_food];
        let before=[opening.gathered_food,opening.harvested_food,opening.received_food,opening.consumed_food,opening.transferred_food,opening.aid_received_food,opening.aid_given_food];
        if after.iter().zip(before).any(|(a,b)|*a<b){return Err(fail(&self.household,"cumulative_counter_regressed"));}
        let expected=opening.food as i128+self.expected_lifetime_food()-opening.expected_lifetime_food();
        if expected!=self.food as i128{return Err(fail(&self.household,"unexplained_food_change"));}Ok(())
    }
}
fn frame(world:&Value)->Result<(String,i64),String>{
    let id=s(&world["society"]["world"]);
    let day=world["regional_graph"]["simulation_day"].as_i64().filter(|n|*n>=0).ok_or_else(||fail("","invalid_clock"))?;
    if id.is_empty()||world["regional_graph"]["world"]!=id||world["setting_history"]["world"]!=id
        || !world["society"]["frontier"]["parties"].is_object()||world["rust_execution"].get("error").is_some(){return Err(fail("","foreign_or_failed_world"));}
    Ok((id.into(),day))
}
impl Baseline {
    /// Observe an unopened boundary only. This grants no food and changes no
    /// declaration. Historic residuals remain explicit in the observed accounts.
    pub fn capture(world:&Value)->Result<Self,String>{
        let (id,day)=frame(world)?;
        if world["regional_graph"].get("day_work").is_some(){return Err(fail("","partial_day_baseline"));}
        let parties=world["society"]["frontier"]["parties"].as_object().unwrap();
        let mut accounts=BTreeMap::new();
        for (key,p)in parties{
            p["last_day"].as_i64().filter(|n|*n>=0&&*n<=day).ok_or_else(||fail(key,"future_or_invalid_party_clock"))?;
            accounts.insert(key.clone(),Account::observe(&world["society"],key)?);
        }
        Ok(Self{version:1,world:id,day,accounts})
    }
    /// Structural and lifetime-equation check for a proposed policy opening.
    /// Observation capture itself deliberately does not repair older residuals.
    pub(crate) fn check_opening(&self)->Result<(),String>{
        if self.version!=1||self.world.is_empty()||self.day<0{return Err(fail("","invalid_baseline"));}
        for(key,a)in &self.accounts{
            a.check_shape()?;
            if a.household!=*key||a.world!=self.world||a.unexplained_food()!=0{return Err(fail(key,"unbalanced_or_foreign_opening"));}
        }
        Ok(())
    }
    pub fn digest(&self)->String {
        use sha2::Digest;
        struct Hash(sha2::Sha256);
        impl std::io::Write for Hash{
            fn write(&mut self,bytes:&[u8])->std::io::Result<usize>{self.0.update(bytes);Ok(bytes.len())}
            fn flush(&mut self)->std::io::Result<()>{Ok(())}
        }
        let mut writer=Hash(sha2::Sha256::new());
        writer.0.update(b"teros-household-food-opening-v1");
        serde_json::to_writer(&mut writer,self).expect("Typed JSON account serializes");
        format!("{:x}",writer.0.finalize())
    }
    /// Verify the same population of recorded accounts against an observation.
    /// A future actual household creation needs its own funded opening receipt;
    /// the reader never silently incorporates a new or deleted account.
    pub fn check(&self,world:&Value)->Result<(),String>{
        let (id,day)=frame(world)?;
        if self.version!=1||self.world!=id||self.day<0||self.day>day{return Err(fail("","invalid_or_foreign_baseline"));}
        let parties=world["society"]["frontier"]["parties"].as_object().unwrap();
        if parties.len()!=self.accounts.len()||self.accounts.keys().any(|key|!parties.contains_key(key)){return Err(fail("","household_accounts_changed_without_funded_opening"));}
        for (key,opening)in &self.accounts{
            if opening.household!=*key||opening.world!=self.world{return Err(fail(key,"foreign_baseline_account"));}
            Account::observe(&world["society"],key)?.check_change(opening)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;use serde_json::json;
    fn fixture()->Value {
        json!({"society":{"world":"world","frontier":{"parties":{"h":{"id":"h","name":"Birch household","food":20,"last_day":10,
            "ledger":{"initial_food":25,"gathered_food":3,"consumed_food":8}}}}},"regional_graph":{"world":"world","simulation_day":10},"setting_history":crate::history::empty("world")})
    }
    #[test]fn captures_existing_physical_stock_without_grants_or_world_mutation(){
        let w=fixture();let old=w.clone();let b=Baseline::capture(&w).unwrap();assert_eq!(b.accounts["h"].unexplained_food(),0);assert!(b.check(&w).is_ok());assert_eq!(w,old);
        let restored:Baseline=serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();assert_eq!(b,restored);
    }
    #[test]fn all_existing_food_flows_and_gifts_balance_without_double_counting(){
        let mut w=fixture();let b=Baseline::capture(&w).unwrap();let p=&mut w["society"]["frontier"]["parties"]["h"];
        p["ledger"]["gathered_food"]=json!(7);p["ledger"]["frontier_harvested_food"]=json!(9);p["ledger"]["received_food"]=json!(5);
        p["ledger"]["consumed_food"]=json!(11);p["ledger"]["transferred_food"]=json!(6);p["ledger"]["aid_received_food"]=json!(4);p["ledger"]["aid_given_food"]=json!(2);
        p["food"]=json!(31);assert!(b.check(&w).is_ok());assert_eq!(Account::observe(&w["society"],"h").unwrap().unexplained_food(),0);
    }
    #[test]fn missing_counter_updates_and_free_inventory_are_detected(){
        let mut w=fixture();let b=Baseline::capture(&w).unwrap();w["society"]["frontier"]["parties"]["h"]["food"]=json!(21);assert!(b.check(&w).unwrap_err().contains("unexplained_food_change"));
        w["society"]["frontier"]["parties"]["h"]["food"]=json!(20);w["society"]["frontier"]["parties"]["h"]["ledger"]["aid_received_food"]=json!(1);assert!(b.check(&w).is_err());
    }
    #[test]fn counter_regression_and_changed_initial_endowment_are_not_rebaselined(){
        for field in ["gathered_food","consumed_food","initial_food"]{
            let mut w=fixture();let b=Baseline::capture(&w).unwrap();w["society"]["frontier"]["parties"]["h"]["ledger"][field]=json!(1);assert!(b.check(&w).is_err(),"{field}");
        }
    }
    #[test]fn historic_discrepancy_is_observed_not_silently_repaired(){
        let mut w=fixture();w["society"]["frontier"]["parties"]["h"]["food"]=json!(19);let old=w.clone();let b=Baseline::capture(&w).unwrap();assert_eq!(b.accounts["h"].unexplained_food(),-1);assert_eq!(w,old);
        assert!(b.check(&w).is_ok()); // Only subsequent flow is checked, not historic provenance.
    }
    #[test]fn foreign_partial_future_and_changed_account_populations_refuse(){
        let w=fixture();let b=Baseline::capture(&w).unwrap();
        let mut x=w.clone();x["regional_graph"]["day_work"]=json!({"day":11});assert!(Baseline::capture(&x).is_err());assert!(b.check(&x).is_ok());
        let mut x=w.clone();x["regional_graph"]["world"]=json!("other");assert!(b.check(&x).is_err());
        let mut x=w.clone();x["regional_graph"]["simulation_day"]=json!(9);assert!(b.check(&x).is_err());assert!(Baseline::capture(&x).is_err());
        let mut x=w.clone();x["society"]["frontier"]["parties"]["new"]=x["society"]["frontier"]["parties"]["h"].clone();assert!(b.check(&x).is_err());
        let mut x=w;x["society"]["frontier"]["parties"].as_object_mut().unwrap().clear();assert!(b.check(&x).is_err());
    }
    #[test]fn malformed_financial_fields_are_not_missing_zero_defaults(){
        for value in [json!(-1),json!(1.5),json!("3"),Value::Null]{
            let mut w=fixture();w["society"]["frontier"]["parties"]["h"]["ledger"]["received_food"]=value;assert!(Baseline::capture(&w).is_err());
        }
        let mut w=fixture();w["society"]["frontier"]["parties"]["h"]["ledger"].as_object_mut().unwrap().remove("initial_food");assert!(Baseline::capture(&w).is_err());
        let mut v=json!(Baseline::capture(&fixture()).unwrap());v["valid"]=json!(true);assert!(serde_json::from_value::<Baseline>(v).is_err());
    }
    #[test]fn identical_household_ids_in_different_worlds_are_not_a_shared_account(){
        let w=fixture();let opening=Account::observe(&w["society"],"h").unwrap();
        let mut other=w.clone();other["society"]["world"]=json!("other");let closing=Account::observe(&other["society"],"h").unwrap();
        assert_eq!(opening.food,closing.food);assert!(closing.check_change(&opening).is_err());
        let mut b=Baseline::capture(&w).unwrap();b.accounts.get_mut("h").unwrap().world="other".into();assert!(b.check(&w).is_err());
    }
    #[test]fn large_balanced_ledgers_do_not_overflow_intermediate_arithmetic(){
        let mut w=fixture();let p=&mut w["society"]["frontier"]["parties"]["h"];
        p["ledger"]=json!({"initial_food":i64::MAX,"gathered_food":i64::MAX,"consumed_food":i64::MAX});p["food"]=json!(i64::MAX);
        let b=Baseline::capture(&w).unwrap();assert_eq!(b.accounts["h"].unexplained_food(),0);assert!(b.check(&w).is_ok());
    }
}
