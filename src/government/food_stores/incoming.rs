//! Receiving accounts for a future approved public-food delivery transaction.
//! Observation and arithmetic confer no authority, knowledge, work or food.
use super::*;
use crate::residents::food_aid::accounts::Account as HouseholdAccount;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag="kind", rename_all="snake_case", deny_unknown_fields)]
pub(super) enum Incoming {
    Settlement { site:String, members:Vec<Member>, chunk:[i64;2], day:i64,
        food:i64, population:i64, period:i64, opening:i64, harvested:i64,
        received:i64, consumed:i64, spoiled:i64, transferred:i64, public_received:i64 },
    Household { account:HouseholdAccount, members:Vec<Member>, chunk:[i64;2],
        day:i64, fatigue:i64, labor:i64, public_received:i64 },
}
fn member(w:&Value,id:&str)->Result<Member,Error>{
    let p=&w["society"]["people"][id];
    if p["id"]!=id||p["alive"]!=true||s(&p["name"]).is_empty(){return Err(Error::Unavailable);}
    Ok(Member{id:id.into(),name:s(&p["name"]).into(),born_day:p["born_day"].as_i64().ok_or(Error::Proof)?})
}
impl Incoming {
    pub(super) fn observe(w:&Value,b:&food_grants::Beneficiary,d:i64)->Result<Self,Error>{
        if day(w)?!=d||member(w,&b.person.id)?!=b.person
            ||w["society"]["people"][&b.person.id]["household_id"]!=b.household
            ||w["society"]["people"][&b.person.id]["location"]!=b.location
            ||d.checked_sub(b.person.born_day).map_or(true,|age|age<16*365){return Err(Error::Unavailable);}
        let chunk=food_grants::chunk(w,&b.location).map_err(|_|Error::Unavailable)?;
        let mut members=Vec::new();
        if let Ok(t)=town(w,&b.location){
            if t["kind"]!="settlement"||["ruined","abandoned"].contains(&s(&t["status"])){return Err(Error::Unavailable);}
            for(id,p)in w["society"]["people"].as_object().ok_or(Error::Frame)?{
                if p["alive"]==true&&p["location"]==b.location{members.push(member(w,id)?);}
            }
            members.sort_by(|a,b|a.id.cmp(&b.id));
            let a=Self::Settlement{site:b.location.clone(),members,chunk,day:d,
                food:number(&t["food_reserve"])? ,population:number(&t["population"])? ,period:number(&t["ledger_period"])? ,
                opening:number(&t["ledger_opening_reserve"])? ,harvested:number(&t["ledger_harvested"])? ,received:count(t,"ledger_received")? ,
                consumed:number(&t["ledger_consumed"])? ,spoiled:number(&t["ledger_spoiled"])? ,transferred:number(&t["ledger_transferred"])? ,public_received:count(t,"public_food_received")?};
            a.check()?;Ok(a)
        }else{
            let p=&w["society"]["frontier"]["parties"][&b.household];
            if p["id"]!=b.household||b.location!=b.household||!["searching","camped"].contains(&s(&p["status"]))
                ||!p["travel"].as_object().is_some_and(|m|m.is_empty())
                ||p["last_day"].as_i64().map_or(true,|n|n<0||n>d){return Err(Error::Unavailable);}
            let mut seen=BTreeSet::new();
            for id in p["household_members"].as_array().ok_or(Error::Proof)?{
                let id=id.as_str().filter(|id|!id.is_empty()).ok_or(Error::Proof)?;
                if !seen.insert(id){return Err(Error::Proof);}
                let person=&w["society"]["people"][id];if person["id"]!=id||!person["alive"].is_boolean(){return Err(Error::Proof);}if person["alive"]!=true{continue;}
                if person["household_id"]!=b.household||person["location"]!=b.location{return Err(Error::Unavailable);}
                members.push(member(w,id)?);
            }
            // The persisted party list may not silently omit another living member.
            if w["society"]["people"].as_object().ok_or(Error::Frame)?.iter().any(|(id,p)|p["alive"]==true&&p["household_id"]==b.household&&!seen.contains(id.as_str())){return Err(Error::Proof);}
            members.sort_by(|a,b|a.id.cmp(&b.id));
            let account=HouseholdAccount::observe(&w["society"],&b.household).map_err(|_|Error::Proof)?;
            let a=Self::Household{account,members,chunk,day:d,fatigue:number(&p["fatigue"])? ,labor:count(&p["ledger"],"labor")? ,public_received:count(&p["ledger"],"public_food_received")?};
            a.check()?;Ok(a)
        }
    }
    pub(super) fn check(&self)->Result<(),Error>{
        let (members,d)=match self{Self::Settlement{members,day,..}|Self::Household{members,day,..}=>(members,*day)};
        if d<1||members.is_empty()||members.windows(2).any(|p|p[0].id>=p[1].id)
            ||members.iter().any(|p|p.id.is_empty()||p.name.is_empty()||d.checked_sub(p.born_day).map_or(true,|age|age<0)){return Err(Error::Proof);}
        match self{
            Self::Settlement{site,food,population,period,opening,harvested,received,consumed,spoiled,transferred,public_received,..}=>{
                if site.is_empty()||*population!=members.len() as i64||*period!=(d-1).div_euclid(30)
                    ||[*food,*population,*opening,*harvested,*received,*consumed,*spoiled,*transferred,*public_received].iter().any(|n|*n<0)
                    ||*opening as i128+*harvested as i128+*received as i128-*consumed as i128-*spoiled as i128-*transferred as i128!=*food as i128{return Err(Error::Proof);}
            },
            Self::Household{account,fatigue,labor,public_received,..}=>{
                account.check_change(account).map_err(|_|Error::Proof)?;
                if account.unexplained_food()!=0||!(0..=6).contains(fatigue)||*labor<0||*public_received<0||*public_received>account.received_food{return Err(Error::Proof);}
            },
        }Ok(())
    }
    pub(super) fn key(&self)->String{match self{Self::Settlement{site,..}=>format!("settlement/{site}"),Self::Household{account,..}=>format!("household/{}",account.household)}}
    pub(super) fn received(&self)->i64{match self{Self::Settlement{public_received,..}|Self::Household{public_received,..}=>*public_received}}
    pub(super) fn chunk(&self)->[i64;2]{match self{Self::Settlement{chunk,..}|Self::Household{chunk,..}=>*chunk}}
    /// The enclosing transaction must independently prove consent, available
    /// public stock, current allowance, locality, capacity and actual work.
    pub(super) fn credited(&self,q:i64)->Result<Self,Error>{
        self.check()?;if q<0{return Err(Error::Proof);}let mut after=self.clone();
        match &mut after{
            Self::Settlement{food,received,public_received,..}=>{
                *food=food.checked_add(q).ok_or(Error::Overflow)?;*received=received.checked_add(q).ok_or(Error::Overflow)?;*public_received=public_received.checked_add(q).ok_or(Error::Overflow)?;
            },
            Self::Household{account,fatigue,labor,public_received,..}=>{
                if *fatigue>=6{return Err(Error::Unavailable);}*fatigue+=1;*labor=labor.checked_add(1).ok_or(Error::Overflow)?;
                account.food=account.food.checked_add(q).ok_or(Error::Overflow)?;account.received_food=account.received_food.checked_add(q).ok_or(Error::Overflow)?;
                *public_received=public_received.checked_add(q).ok_or(Error::Overflow)?;
                if let Self::Household{account:before,..}=self{account.check_change(before).map_err(|_|Error::Proof)?;}
            },
        }after.check()?;Ok(after)
    }
    pub(super) fn write(&self,w:&mut Value)->Result<(),Error>{
        self.check()?;
        match self{
            Self::Settlement{site,food,received,public_received,..}=>{
                let n=array(&w["regional_graph"]["sites"]).iter().position(|t|t["id"]==*site).ok_or(Error::Unavailable)?;
                let t=&mut w["regional_graph"]["sites"][n];t["food_reserve"]=json!(food);t["ledger_received"]=json!(received);
                if *public_received>0{t["public_food_received"]=json!(public_received);}
            },
            Self::Household{account,fatigue,labor,public_received,..}=>{
                let p=w["society"]["frontier"]["parties"].get_mut(&account.household).ok_or(Error::Unavailable)?;
                p["food"]=json!(account.food);p["ledger"]["received_food"]=json!(account.received_food);p["fatigue"]=json!(fatigue);p["ledger"]["labor"]=json!(labor);
                if *public_received>0{p["ledger"]["public_food_received"]=json!(public_received);}
            },
        }Ok(())
    }
}
#[cfg(test)]mod tests{
    use super::*;
    fn source()->(Value,food_grants::Beneficiary){
        let(w,site,actor)=super::super::tests::funded();
        let b=food_grants::Beneficiary{person:member(&w,&actor).unwrap(),household:s(&w["society"]["people"][&actor]["household_id"]).into(),location:site};(w,b)
    }
    #[test]fn actual_settlement_account_can_receive_a_conserved_finite_flow(){
        let(mut w,b)=source();let before=w.clone();let a=Incoming::observe(&w,&b,day(&w).unwrap()).unwrap();assert_eq!(w,before);
        let book=load(&w).unwrap();let pool=book.pools.values().next().unwrap();let mut debit=pool.clone();debit.food-=3;debit.released+=3;debit.remainder=0;debit.check().unwrap();
        let credited=a.credited(3).unwrap();assert_eq!(credited.received(),3);credited.write(&mut w).unwrap();
        let old=town(&before,&b.location).unwrap();let new=town(&w,&b.location).unwrap();assert_eq!(number(&new["food_reserve"]).unwrap()+debit.food,number(&old["food_reserve"]).unwrap()+pool.food);assert_eq!(number(&new["ledger_received"]).unwrap(),number(&old["ledger_received"]).unwrap()+3);
        assert_eq!(w["society"]["people"],before["society"]["people"]);assert_eq!(w["setting_history"],before["setting_history"]);
        // This primitive is deliberately not a receipt or permission.
        w["society"]["institutions"]["food_stores"][&debit.polity]=json!(debit);assert!(load(&w).is_err());
    }
    #[test]fn changed_people_and_food_equations_refuse_without_rewriting_the_source(){
        let(w,b)=source();
        for change in ["death","location","food","population"]{let mut bad=w.clone();match change{
            "death"=>bad["society"]["people"][&b.person.id]["alive"]=json!(false),
            "location"=>bad["society"]["people"][&b.person.id]["location"]=json!("elsewhere"),
            _=>{let n=array(&bad["regional_graph"]["sites"]).iter().position(|t|t["id"]==b.location).unwrap();let key=if change=="food"{"food_reserve"}else{"population"};let value=number(&bad["regional_graph"]["sites"][n][key]).unwrap();bad["regional_graph"]["sites"][n][key]=json!(value+1);},
        }let before=bad.clone();assert!(Incoming::observe(&bad,&b,day(&bad).unwrap()).is_err(),"{change}");assert_eq!(bad,before);}
    }
    #[test]fn arithmetic_refuses_negative_and_overflowed_arrivals_without_mutation(){
        let(w,b)=source();let a=Incoming::observe(&w,&b,day(&w).unwrap()).unwrap();let before=a.clone();assert_eq!(a.credited(-1),Err(Error::Proof));assert_eq!(a.credited(i64::MAX),Err(Error::Overflow));assert_eq!(a,before);
    }
    #[test]fn actual_frontier_account_receives_food_and_effort_without_meal_credit(){
        let opts=json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,"biome":"forest","initialization":"settlers","settler-parties":16,"arrival-layout":"clustered","food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1","founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1","food-aid":"household_food_aid_v1","food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1});
        let mut w=crate::geography::generate(&opts).unwrap();crate::scheduler::initialize(&mut w).unwrap();crate::scheduler::process_job(&mut w).unwrap();
        let d=day(&w).unwrap();let mut found=None;
        for(id,p)in w["society"]["people"].as_object().unwrap(){
            if p["alive"]!=true||p["location"]!=p["household_id"]{continue;}
            let Ok(person)=member(&w,id)else{continue};let b=food_grants::Beneficiary{person,household:s(&p["household_id"]).into(),location:s(&p["location"]).into()};
            if let Ok(a)=Incoming::observe(&w,&b,d){if matches!(a,Incoming::Household{fatigue:0..=5,..}){found=Some(a);break;}}
        }
        let a=found.expect("source civic fixture has an actual eligible frontier household");let after=a.credited(3).unwrap();
        match (&a,&after){(Incoming::Household{account:before,fatigue:f,labor:l,..},Incoming::Household{account,fatigue,labor,public_received,..})=>{
            assert_eq!(account.food,before.food+3);assert_eq!(account.received_food,before.received_food+3);assert_eq!(*fatigue,*f+1);assert_eq!(*labor,*l+1);assert_eq!(*public_received,3);assert_eq!(account.consumed_food,before.consumed_food);account.check_change(before).unwrap();
        },_=>panic!("not a frontier receiver")}
    }
}
