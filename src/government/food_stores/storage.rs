//! Physical capacity shared by public holdings and private settlement stores.
use super::*;
pub const MODEL:&str="municipal_shared_storage_v1";
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub struct Activation{model:String,pub(super) started_day:i64,pub(super) after_sequence:i64}
impl Activation{
    pub(super) fn check(&self)->Result<(),Error>{if self.model!=MODEL||self.started_day<0||self.after_sequence<0{return Err(Error::Proof);}Ok(())}
    fn capture(w:&Value)->Result<Self,Error>{Ok(Self{model:MODEL.into(),started_day:day(w)?,after_sequence:number(&w["setting_history"]["sequence"])?})}
}
pub(super) fn current(w:&Value)->Result<Option<Activation>,Error>{
    let Some(raw)=w["setting_history"]["municipal_food_grants_model"].get(FIELD)else{return Ok(None);};
    let d:Declaration=serde_json::from_value(raw.clone()).map_err(|_|Error::Proof)?;
    if let Some(a)=&d.storage{a.check()?;if a.started_day<d.started_day||a.started_day>day(w)?||a.after_sequence>number(&w["setting_history"]["sequence"])?{return Err(Error::Proof);}}Ok(d.storage)
}
pub(super) fn preview(w:&Value)->Result<Option<Activation>,Error>{
    if w["setting_history"]["municipal_food_grants_model"].get(FIELD).is_none(){return Ok(Some(Activation::capture(w)?));}current(w)
}
pub(super) fn expected(h:&Value,id:i64,at:i64)->Result<Option<Activation>,Error>{
    let d:Declaration=serde_json::from_value(h["municipal_food_grants_model"][FIELD].clone()).map_err(|_|Error::Proof)?;
    let Some(a)=d.storage else{return Ok(None);};a.check()?;if id<=a.after_sequence{return Ok(None);}if a.started_day.checked_mul(crate::DAY).map_or(true,|n|n>at){return Err(Error::Proof);}Ok(Some(a))
}
/// Explicit upgrade of older funded worlds, at a completed-day boundary only.
/// Existing food, labor, decisions and historical receipts remain unchanged.
pub fn enable(w:&mut Value)->Result<(),Error>{
    if w["regional_graph"].get("day_work").is_some(){return Err(Error::Frame);}load(w)?;if current(w)?.is_some(){return Ok(());}
    if w["setting_history"]["municipal_food_grants_model"].get(FIELD).is_none(){return Err(Error::Unavailable);}
    let a=Activation::capture(w)?;w["setting_history"]["municipal_food_grants_model"][FIELD]["storage"]=json!(a);load(w).map_err(|e|poison(w,e))?;Ok(())
}
pub(crate) fn preflight(w:&Value)->Result<(),String>{
    let h=&w["setting_history"];
    if h["municipal_food_grants_model"].get(FIELD).is_none(){return Ok(());}
    let d=day(w).map_err(|e|format!("Invalid public food clock: {e:?}"))?;
    let at=d.checked_mul(crate::DAY).ok_or("Public food clock overflow")?;
    if !declaration_valid(h,at)||h["world"]!=w["regional_graph"]["world"]||h["world"]!=w["society"]["world"]{return Err("Unsupported or foreign public food declaration".into());}
    current(w).map_err(|e|format!("Invalid public storage declaration: {e:?}"))?;Ok(())
}

/// Rebuild only under the exclusive, address-stable subsistence pass. Never
/// persist an asserted validated index or reuse it across public/resume calls.
pub(crate) fn totals(w:&Value)->Result<Option<BTreeMap<String,i64>>,String>{
    if current(w).map_err(|e|format!("Public storage declaration: {e:?}"))?.is_none(){return Ok(None);}
    let _scope=crate::profiling::scope("public_food.storage_index");let b=load(w).map_err(|e|format!("Public storage replay: {e:?}"))?;let mut out=BTreeMap::<String,i64>::new();
    for p in b.pools.values(){let n=out.entry(p.location.clone()).or_default();*n=n.checked_add(p.food).ok_or("Public storage total overflow")?;}Ok(Some(out))
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(tag="rule",rename_all="snake_case",deny_unknown_fields)]
pub(super) enum Capacity{Housing{places:i64},Legacy{population:i64,private_food:i64,public_food:i64}}
impl Capacity{
    pub(super) fn limit(&self)->Result<i64,Error>{match self{
        Self::Housing{places}=>places.checked_mul(90).filter(|n|*n>=0).ok_or(Error::Overflow),
        Self::Legacy{population,private_food,public_food}=>{if [*population,*private_food,*public_food].iter().any(|n|*n<0){return Err(Error::Proof);}Ok(population.checked_mul(450).ok_or(Error::Overflow)?.max(private_food.checked_add(*public_food).ok_or(Error::Overflow)?))},
    }}
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub(super) struct Step{activation:Activation,capacity:Capacity,earlier_public:i64}
impl Step{
    pub(super) fn activation(&self)->&Activation{&self.activation}
    pub(super) fn apply(&self,before:&Pool,d:i64)->Result<Pool,Error>{
        self.activation.check()?;if self.activation.started_day>d||self.earlier_public<0{return Err(Error::Proof);}let capacity=self.capacity.limit()?.saturating_sub(self.earlier_public).max(0);let mut p=before.decay(d)?;let overflow=(p.food-capacity).max(0);p.food-=overflow;p.spoiled=p.spoiled.checked_add(overflow).ok_or(Error::Overflow)?;if p.food==0{p.remainder=0;}p.check()?;Ok(p)
    }
    pub(super) fn recheck(&self,w:&Value,location:&str,d:i64,already:i64)->Result<(),Error>{
        if self.earlier_public!=already{return Err(Error::Proof);}
        // Housing cannot change between actual day open and subsistence. Later
        // construction may legitimately change today's current capacity.
        if day(w)?==d&&w["regional_graph"]["day_work"]["stage"].as_i64().is_some_and(|n|n<=8){if let Capacity::Housing{places}=&self.capacity{if town(w,location)?["housing_capacity"]!=*places{return Err(Error::Source);}}}Ok(())
    }
}
pub(super) fn step(w:&Value,b:&Book,p:&Pool,d:i64,earlier:i64)->Result<Option<Step>,Error>{
    let Some(activation)=current(w)?else{return Ok(None);};let t=town(w,&p.location)?;
    let capacity=if crate::economy::food_support::enabled(&w["society"]){Capacity::Housing{places:number(&t["housing_capacity"])?}}else{
        let mut total=0_i64;for pool in b.pools.values().filter(|pool|pool.location==p.location){total=total.checked_add(pool.food).ok_or(Error::Overflow)?;}
        Capacity::Legacy{population:number(&t["population"])? ,private_food:number(&t["food_reserve"])? ,public_food:total}
    };let step=Step{activation,capacity,earlier_public:earlier};step.apply(p,d)?;Ok(Some(step))
}

#[cfg(test)]#[path="storage/tests.rs"]mod tests;
