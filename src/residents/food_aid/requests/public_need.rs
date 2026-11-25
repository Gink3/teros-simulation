//! Minimal communicated-payload preparation. This projection alone is NOT a
//! published message, proof of delivery, donor knowledge or a transfer right.
use super::meal::{MealEvidence,Error};
use serde::{Serialize,Deserialize};

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicNeed {
    pub version:u32,
    pub world:String,
    pub decision_id:String,
    pub household:String,
    pub household_name:String,
    pub author:String,
    pub author_name:String,
    pub observed_day:i64,
    pub expires_day:i64,
    pub chunk:[i64;2],
    pub quantity:i64,
}
impl PublicNeed {
    /// Scalar message consistency only. It proves neither publication nor
    /// communication, identity authority, consent or available food.
    pub fn check_shape(&self)->Result<(),Error>{
        if self.version!=1||self.world.is_empty()||self.household.is_empty()||self.household_name.is_empty()
            ||self.author.is_empty()||self.author_name.is_empty()||self.observed_day<1||self.expires_day<self.observed_day
            ||self.quantity<=0||self.chunk.iter().any(|n|*n<0)
            ||self.decision_id!=format!("{}/frontier/{}/day/{}",self.world,self.household,self.observed_day){return Err(Error::Intent);}Ok(())
    }

    /// Derive the explicit message fields from checked historical evidence;
    /// retain the complete private validation payload elsewhere. The eventual
    /// book must still prove actual publication, communication and currentness.
    pub fn prepare(evidence:&MealEvidence)->Result<Self,Error>{
        evidence.check_retained()?;
        let r=&evidence.intent.request;
        Ok(Self{version:1,world:r.world.clone(),decision_id:evidence.meal.decision_id.clone(),
            household:r.household.clone(),household_name:r.household_name.clone(),
            author:r.author.clone(),author_name:r.author_name.clone(),observed_day:r.observed_day,
            expires_day:r.expires_day,chunk:r.chunk,quantity:r.quantity})
    }
    pub fn check_against(&self,evidence:&MealEvidence)->Result<(),Error>{
        if *self!=Self::prepare(evidence)?{return Err(Error::Intent);}Ok(())
    }
}
#[cfg(test)]mod tests{
    use super::*;
    use serde_json::json;
    #[test]fn payload_contains_only_explicit_message_fields_and_no_validation_authority(){
        let(mut world,intent,receipt)=super::super::meal::tests::prepared();
        super::super::meal::tests::eat(&mut world);
        let evidence=super::super::meal::capture(&world,&intent,receipt).unwrap();
        let payload=PublicNeed::prepare(&evidence).unwrap();let data=json!(payload);
        assert_eq!(data.as_object().unwrap().len(),11);
        for key in ["before_meal","food","carried_food","ledger","support","members","decision_receipt","decision","validated"]{assert!(data.get(key).is_none(),"{key}");}
        assert_eq!(payload.quantity,1);assert!(payload.check_against(&evidence).is_ok());
        let restored:PublicNeed=serde_json::from_value(data.clone()).unwrap();assert_eq!(restored,payload);
        let mut forged=data;forged["validated"]=json!(true);assert!(serde_json::from_value::<PublicNeed>(forged).is_err());
    }
    #[test]fn different_private_account_histories_produce_the_same_public_need(){
        let mut observations=Vec::new();
        for prior in [0,8]{
            let(mut world,intent,receipt)=super::super::meal::tests::prepared_with_ledger(prior);
            super::super::meal::tests::eat(&mut world);
            let evidence=super::super::meal::capture(&world,&intent,receipt).unwrap();
            observations.push((evidence.intent.request.before_meal.consumed_ledger,PublicNeed::prepare(&evidence).unwrap()));
        }
        assert_ne!(observations[0].0,observations[1].0);assert_eq!(observations[0].1,observations[1].1);
    }
    #[test]fn altered_message_does_not_inherit_the_original_evidence(){
        let(mut world,intent,receipt)=super::super::meal::tests::prepared();super::super::meal::tests::eat(&mut world);
        let evidence=super::super::meal::capture(&world,&intent,receipt).unwrap();let payload=PublicNeed::prepare(&evidence).unwrap();
        for key in ["quantity","author","expiry","location","decision"]{
            let mut forged=payload.clone();match key{"quantity"=>forged.quantity+=1,"author"=>forged.author="other".into(),"expiry"=>forged.expires_day+=1,"location"=>forged.chunk=[2,1],_=>forged.decision_id="other".into()};
            assert!(forged.check_against(&evidence).is_err(),"{key}");
        }
    }
}
