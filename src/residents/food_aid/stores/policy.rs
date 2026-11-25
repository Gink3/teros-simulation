//! Explicit automatic response activation; no activation creates food or work.
use super::*;
pub const MODEL:&str="settlement_food_responses_v1";
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]#[serde(deny_unknown_fields)]
pub(super) struct Activation{pub model:String,pub started_day:i64,pub sequence:i64}
impl Activation{
    pub(super) fn valid(&self,history:&Value,now:i64)->bool{self.model==MODEL&&self.started_day>=0&&self.started_day<=now/crate::DAY&&self.sequence>=0&&history["sequence"].as_i64().is_some_and(|n|n>=self.sequence)}
}
pub fn enabled(world:&Value)->bool{world["society"]["food_aid"][FIELD]["automatic"]["model"]==MODEL}
pub(crate) fn metadata_valid(world:&Value)->bool{
    let automatic=&world["society"]["food_aid"][FIELD]["automatic"];
    if automatic.is_null(){return world["generation_settings"].get("store_food_responses").is_none();}
    automatic["started_day"].as_i64().zip(world["regional_graph"]["simulation_day"].as_i64()).is_some_and(|(start,completed)|start>=0&&start<=completed)
        &&world["generation_settings"]["store_food_responses"]==json!({"model":MODEL})&&world["generation_settings"]["food_requests"]["model"]==super::super::requests::policy::MODEL
}
pub fn capability_errors(world:&Value)->Vec<String>{
    if world["generation_settings"].get("store_food_responses").is_none()&&!enabled(world){return vec![];}
    if !enabled(world)||!super::metadata_valid(world)||!super::super::requests::policy::enabled(world){return vec!["store_food_responses:inconsistent_policy_or_dependencies".into()];}vec![]
}
pub(crate) fn generation_request(options:&Value)->Result<bool,String>{
    match options.get("store-food-responses").map_or(Some("legacy"),Value::as_str){Some("legacy")=>Ok(false),Some(MODEL)=>Ok(true),_=>Err(format!("Choose --store-food-responses=legacy or {MODEL}"))}
}
pub fn enable(world:&mut Value)->Result<(),String>{
    if world["regional_graph"].get("day_work").is_some(){return Err("Enable store food responses at a completed-day boundary".into());}
    if enabled(world){let errors=capability_errors(world);if !errors.is_empty(){return Err(errors.join("; "));}return load(world).map(|_|()).map_err(|e|format!("Store food responses: {e:?}"));}
    if world["generation_settings"].get("store_food_responses").is_some(){return Err("Incomplete store food response activation".into());}
    if !super::super::requests::policy::enabled(world){return Err("Store food responses require enabled food requests and aid".into());}
    let errors=super::super::requests::policy::errors(world);if !errors.is_empty(){return Err(errors.join("; "));}
    let r=read(world).map_err(|e|format!("Store food opening: {e:?}"))?;let d=day(world).map_err(|e|format!("Store food clock: {e:?}"))?;
    let sequence=world["setting_history"]["sequence"].as_i64().filter(|n|*n>=0).ok_or("Invalid store food history cursor")?;
    let mut aid=r.aid;let a=Activation{model:MODEL.into(),started_day:d,sequence};
    let decl=aid.store_food.get_or_insert(Declaration{version:1,model:super::MODEL.into(),mode:"explicit".into(),world:s(&world["society"]["world"]).into(),started_day:d,first_sequence:0,automatic:None});decl.automatic=Some(a);
    world["generation_settings"]["store_food_responses"]=json!({"model":MODEL});world["setting_history"]["food_aid_model"]=aid.declaration();world["society"]["food_aid"]=json!(aid);Ok(())
}
pub(crate) fn preflight_initialization(world:&Value,new:bool)->Result<bool,String>{
    if !new{let e=capability_errors(world);return if e.is_empty(){Ok(false)}else{Err(e.join("; "))};}
    let Some(v)=world["generation_settings"].get("store_food_responses")else{return Ok(false);};
    if *v!=json!({"model":MODEL})||world["generation_settings"]["food_requests"]["model"]!=super::super::requests::policy::MODEL||world["generation_settings"]["food_aid"]["model"]!=super::super::MODEL{return Err("Pristine store responses require explicit requests and aid".into());}Ok(true)
}
pub(crate) fn initialize_generated(world:&mut Value)->Result<(),String>{
    // Runs after aid initialization and before the dependent request book.
    let mut aid:super::super::offers::Book=serde_json::from_value(world["society"]["food_aid"].clone()).map_err(|_|"Invalid pristine aid book")?;
    let d=day(world).map_err(|_|"Invalid pristine store clock")?;let sequence=world["setting_history"]["sequence"].as_i64().ok_or("Invalid pristine history")?;
    aid.store_food=Some(Declaration{version:1,model:super::MODEL.into(),mode:"explicit".into(),world:s(&world["society"]["world"]).into(),started_day:d,first_sequence:0,automatic:Some(Activation{model:MODEL.into(),started_day:d,sequence})});
    world["setting_history"]["food_aid_model"]=aid.declaration();world["society"]["food_aid"]=json!(aid);Ok(())
}
/// Use existing personal dispositions only in the explicitly enabled model.
/// Explicit per-action overrides always win, including zero or invalid values.
pub(super) fn weight(world:&Value,p:&Value,kind:&str,choice:&str)->Value{
    if let Some(v)=p["weights"].get(format!("store_food_{kind}_{choice}")){return v.clone();}
    if !enabled(world){return json!(0);}
    let fallback=match(kind,choice){("offer","offer")=>"contribute",("offer","keep")=>"family",("reply","accept")=>"work",("reply","decline")=>"wait",("revoke","keep")=>"family",_=>return json!(0)};
    p["weights"].get(fallback).cloned().unwrap_or(json!(0))
}
pub(crate) fn advance(world:&mut Value,day:i64)->Result<(),String>{
    let errors=capability_errors(world);if !errors.is_empty(){return Err(errors.join("; "));}if !enabled(world){return Ok(());}
    super::pass::advance(world,day).map_err(|e|{world["rust_execution"]["error"]=json!(format!("Store food response pass: {e:?}"));format!("Store food response pass: {e:?}")})
}
