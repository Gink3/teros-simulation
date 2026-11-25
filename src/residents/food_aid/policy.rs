//! Explicit immutable policy activation. Configuration grants no food, consent,
//! work or decisions; absence never upgrades an existing world on load.
use super::{choices::Rules,offers::{self,Book,Opening},MODEL};
use crate::util::{s,i};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request{pub model:String,pub rules:Rules}
fn fail(reason:&str)->String{format!("food_aid_policy:{reason}")}
impl Request{
    pub fn new(rules:&Rules)->Result<Self,String>{rules.check()?;Ok(Self{model:MODEL.into(),rules:rules.clone()})}
    pub fn check(&self)->Result<(),String>{if self.model!=MODEL{return Err(fail("unknown_model"));}self.rules.check()}
    pub(super) fn check_quote(&self,t:&super::Terms,food:i64)->Result<(),String>{
        self.check()?;
        let donors=i64::try_from(t.donor_members.len()).map_err(|_|fail("population_overflow"))?;
        let recipients=i64::try_from(t.recipient_members.len()).map_err(|_|fail("population_overflow"))?;
        let buffer=donors.checked_mul(self.rules.retained_meals).ok_or_else(||fail("buffer_overflow"))?;
        let target=recipients.checked_mul(self.rules.offered_meals).ok_or_else(||fail("quantity_overflow"))?;
        if t.retained_meals!=self.rules.retained_meals||t.offered_day.checked_add(self.rules.offer_days)!=Some(t.expires_day)
            ||food<buffer||t.quantity!=(food-buffer).min(target)||t.quantity<=0{return Err(fail("quote_does_not_match_saved_rules"));}
        Ok(())
    }
    pub(super) fn check_opening(&self,opening:&Opening)->Result<(),String>{self.check_quote(&opening.evidence.terms,opening.meal.closing_food)}
}
pub const OPTION_KEYS:[&str;3]=["food-aid-offered-meals","food-aid-retained-meals","food-aid-offer-days"];
/// Explicit parameters only. Integer JSON and CLI strings share one parser.
pub fn rules_from_options(options:&Value)->Result<Rules,String>{
    let read=|name:&str|->Result<i64,String>{options.get(name).and_then(|v|v.as_i64().or_else(||v.as_str().and_then(|s|s.parse().ok())))
        .ok_or_else(||fail(&format!("choose_explicit_integer_{name}")))};
    let rules=Rules{offered_meals:read(OPTION_KEYS[0])?,retained_meals:read(OPTION_KEYS[1])?,offer_days:read(OPTION_KEYS[2])?};rules.check()?;Ok(rules)
}
pub fn generation_request(options:&Value)->Result<Option<Request>,String>{
    match options.get("food-aid").map_or(Some("legacy"),Value::as_str){
        Some("legacy")=>{
            if OPTION_KEYS.iter().any(|key|options.get(key).is_some()){return Err(fail("parameters_require_explicit_household_food_aid_v1"));}
            Ok(None)
        }
        Some(MODEL)=>Ok(Some(Request::new(&rules_from_options(options)?)?)),
        _=>Err(fail("choose_food-aid_legacy_or_household_food_aid_v1")),
    }
}
fn declared(world:&Value)->bool{
    world["generation_settings"].get("food_aid").is_some()||world["society"].get("food_aid").is_some()
        ||world["setting_history"].get("food_aid_model").is_some()
}
fn dependencies(world:&Value)->Result<(),String>{
    let state=&world["society"];let graph=&world["regional_graph"];
    if world["kind"]!="teros_setting_export"||s(&state["world"]).is_empty()||state["world"]!=graph["world"]
        ||state["world"]!=world["setting_history"]["world"]||graph["simulation_day"].as_i64().map_or(true,|d|d<0)
        ||state["reproduction"]["version"]!=1||state["frontier"]["survival"]["version"]!=2
        ||state["frontier"]["survival"]["meal_order"]!="chosen_foraging_before_meal"
        ||!super::super::survival::enabled(state,graph){return Err(fail("requires_current_world_and_meal_model"));}
    Ok(())
}
/// Cheap per-job metadata/dependency checks. Full physical/journal validation
/// remains in errors/checkpoint and the entered daily session, never a flag.
pub fn capability_errors(world:&Value)->Vec<String>{
    if !declared(world){return vec![];}
    let check=||->Result<(),String>{
        dependencies(world)?;
        let request:Request=serde_json::from_value(world["generation_settings"]["food_aid"].clone()).map_err(|_|fail("invalid_request"))?;request.check()?;
        let book=&world["society"]["food_aid"];let header=&world["setting_history"]["food_aid_model"];let accounts=&book["accounts"];
        let extra=usize::from(book.get("store_food").is_some());
        if book.as_object().map(|o|o.len())!=Some(8+extra)||!super::stores::metadata_valid(world)||book["version"]!=1||book["world"]!=world["society"]["world"]
            ||book["started_day"].as_i64().map_or(true,|d|d<0||d>i(&world["regional_graph"]["simulation_day"]))
            ||book["policy"]!=json!(request)||header["policy"]!=book["policy"]
            ||header.as_object().map(|o|o.len())!=Some(5+extra)||header["version"]!=1||header["world"]!=book["world"]||header["started_day"]!=book["started_day"]
            ||!header["accounts_sha256"].as_str().is_some_and(|h|h.len()==64&&h.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)))
            ||accounts["version"]!=1||accounts["world"]!=book["world"]||accounts["day"]!=book["started_day"]||!accounts["accounts"].is_object()
            ||["active","last_offer_day","transfers"].iter().any(|key|!book[key].is_object()){
            return Err(fail("missing_or_inconsistent_policy_book_or_declaration"));
        }
        Ok(())
    };
    check().err().into_iter().collect()
}
pub fn enabled(world:&Value)->bool{declared(world)&&capability_errors(world).is_empty()}
pub fn saved_rules(world:&Value)->Result<Option<Rules>,String>{
    if !declared(world){return Ok(None);}
    let bad=capability_errors(world);if !bad.is_empty(){return Err(bad.join("; "));}
    let request:Request=serde_json::from_value(world["generation_settings"]["food_aid"].clone()).map_err(|_|fail("invalid_request"))?;
    Ok(Some(request.rules))
}
/// Explicit completed boundary only. All fallible checks precede installation.
pub fn enable(world:&mut Value,rules:&Rules)->Result<(),String>{
    let request=Request::new(rules)?;
    if world["regional_graph"].get("day_work").is_some(){return Err(fail("partial_day_activation"));}
    if declared(world){
        let bad=capability_errors(world);if !bad.is_empty(){return Err(bad.join("; "));}
        if world["generation_settings"]["food_aid"]!=json!(request){return Err(fail("saved_rules_are_immutable"));}
        return errors(world).into_iter().next().map_or(Ok(()),Err);
    }
    dependencies(world)?;
    let mut book=Book::at_boundary(world).map_err(|e|fail(&format!("invalid_opening:{e:?}")))?;
    book.policy=Some(request.clone());let header=book.declaration();
    world["generation_settings"]["food_aid"]=json!(request);
    world["society"]["food_aid"]=json!(book);world["setting_history"]["food_aid_model"]=header;Ok(())
}
pub fn errors(world:&Value)->Vec<String>{
    if !declared(world){return vec![];}
    let bad=capability_errors(world);if !bad.is_empty(){return bad;}
    let observed=world["regional_graph"]["day_work"].get("day").and_then(Value::as_i64).unwrap_or_else(||i(&world["regional_graph"]["simulation_day"]));
    offers::read_book(world,observed).err().map(|e|fail(&format!("invalid_current_book:{e:?}"))).into_iter().collect()
}

/// Only an explicit pristine generated request can precede resident creation.
/// Existing or partially initialized worlds never receive policy repairs.
pub(crate) fn preflight_initialization(world:&Value,new_residents:bool)->Result<bool,String>{
    if !new_residents{super::ensure_execution_available(world)?;return Ok(false);}
    if !declared(world){return Ok(false);}
    let request:Request=serde_json::from_value(world["generation_settings"]["food_aid"].clone()).map_err(|_|fail("invalid_pristine_request"))?;request.check()?;
    if world["kind"]!="teros_setting_export"||world["initialization"]!="settlers"
        ||world["generation_settings"]["household_planning"]!=super::super::household_planning::MODEL
        ||world["society"].as_object().map_or(true,|o|!o.is_empty())
        ||world["regional_graph"]["simulation_day"]!=0||world["regional_graph"].get("day_work").is_some()
        ||world["setting_history"]!=crate::history::empty(s(&world["regional_graph"]["world"])){
        return Err(fail("requires_pristine_food_work_generation_envelope"));
    }
    Ok(true)
}
pub(crate) fn initialize_generated(world:&mut Value)->Result<(),String>{
    dependencies(world)?;
    let request:Request=serde_json::from_value(world["generation_settings"]["food_aid"].clone()).map_err(|_|fail("invalid_pristine_request"))?;request.check()?;
    let mut book=Book::requested_boundary(world).map_err(|e|fail(&format!("invalid_generated_opening:{e:?}")))?;
    book.policy=Some(request);let header=book.declaration();
    world["society"]["food_aid"]=json!(book);world["setting_history"]["food_aid_model"]=header;Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::residents::food_aid::choices::tests as choice;
    fn completed()->Value{
        let mut w=choice::world();w["kind"]=json!("teros_setting_export");
        w["society"].as_object_mut().unwrap().remove("food_aid");w["regional_graph"].as_object_mut().unwrap().remove("day_work");
        for h in ["donor","recipient"]{w["society"]["frontier"]["parties"][h]["last_day"]=json!(9);}
        w
    }
    fn active()->Value{let mut w=completed();enable(&mut w,&choice::rules()).unwrap();w}
    #[test]fn completed_activation_preserves_every_resource_actor_clock_and_history_row(){
        let mut w=completed();let old=w.clone();enable(&mut w,&choice::rules()).unwrap();assert!(errors(&w).is_empty());assert!(enabled(&w));
        let mut restored=w.clone();restored["society"].as_object_mut().unwrap().remove("food_aid");
        restored["setting_history"].as_object_mut().unwrap().remove("food_aid_model");restored.as_object_mut().unwrap().remove("generation_settings");
        assert_eq!(restored,old);let old=w.clone();enable(&mut w,&choice::rules()).unwrap();assert_eq!(w,old);
        let bytes=serde_json::to_vec(&w).unwrap();let loaded:Value=serde_json::from_slice(&bytes).unwrap();assert!(errors(&loaded).is_empty());
    }
    #[test]fn different_saved_rules_and_partial_activation_cannot_be_repaired_or_recalibrated(){
        let mut w=active();let old=w.clone();let r=Rules{offered_meals:3,retained_meals:2,offer_days:1};
        assert!(enable(&mut w,&r).unwrap_err().contains("immutable"));assert_eq!(w,old);
        w["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});let old=w.clone();
        assert!(enable(&mut w,&choice::rules()).unwrap_err().contains("partial_day"));assert_eq!(w,old);
    }
    #[test]fn missing_null_foreign_and_unknown_policy_parts_fail_before_job_or_direct_execution(){
        for kind in ["request","policy","header","accounts","request_null","policy_null","header_null","foreign","unknown","changed_rule","extra"]{
            let mut w=active();match kind{
                "request"=>{w["generation_settings"].as_object_mut().unwrap().remove("food_aid");}
                "policy"=>{w["society"]["food_aid"].as_object_mut().unwrap().remove("policy");}
                "header"=>{w["setting_history"].as_object_mut().unwrap().remove("food_aid_model");}
                "accounts"=>{w["society"]["food_aid"].as_object_mut().unwrap().remove("accounts");}
                "request_null"=>w["generation_settings"]["food_aid"]=Value::Null,
                "policy_null"=>w["society"]["food_aid"]["policy"]=Value::Null,
                "header_null"=>w["setting_history"]["food_aid_model"]=Value::Null,
                "foreign"=>w["society"]["food_aid"]["world"]=json!("foreign"),
                "unknown"=>w["generation_settings"]["food_aid"]["model"]=json!("future"),
                "changed_rule"=>w["generation_settings"]["food_aid"]["rules"]["offer_days"]=json!(2),
                _=>w["society"]["food_aid"]["unknown"]=json!(true),
            }
            let old=w.clone();assert!(!errors(&w).is_empty(),"{kind}");
            assert!(crate::scheduler::process_job(&mut w).is_err(),"{kind}");assert_eq!(w,old,"{kind}");
            assert!(crate::residents::frontier_day::advance(&mut w,10).is_err(),"{kind}");assert_eq!(w,old,"{kind}");
            assert!(enable(&mut w,&choice::rules()).is_err(),"{kind}");assert_eq!(w,old,"{kind}");
        }
    }
    #[test]fn draft_staging_and_old_meal_models_are_not_silently_activated(){
        let mut w=completed();w["society"]["frontier"]["survival"]["version"]=json!(1);let old=w.clone();assert!(enable(&mut w,&choice::rules()).is_err());assert_eq!(w,old);
        let mut w=choice::world();w["regional_graph"].as_object_mut().unwrap().remove("day_work");let old=w.clone();
        assert!(enable(&mut w,&choice::rules()).is_err());assert_eq!(w,old);
        let mut w=completed();w["generation_settings"]["food_aid"]=Value::Null;let old=w.clone();assert!(enable(&mut w,&choice::rules()).is_err());assert_eq!(w,old);
    }
    #[test]fn active_saved_rules_dispatch_the_real_direct_daily_kernel_and_cannot_drift(){
        let mut w=active();w["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});
        w["society"]["people"]["donor/adult"]["weights"]=json!({"food_aid_offer":1,"work":0,"wait":0,"travel":0,"construction":0,"settle":0});
        w["society"]["people"]["recipient/adult"]["weights"]=json!({"food_aid_accept":1,"work":0,"wait":0,"travel":0,"construction":0,"settle":0});
        let wrong=Rules{offered_meals:2,retained_meals:2,offer_days:1};let old=w.clone();
        assert!(offers::advance_frontier(&mut w,10,&wrong).unwrap_err().contains("immutable"));assert_eq!(w,old);
        crate::residents::frontier_day::advance(&mut w,10).unwrap();assert!(errors(&w).is_empty());
        assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],2);
        let old=w.clone();let book=offers::load(&w,10).unwrap();assert!(book.policy.is_some());assert!(book.active.is_empty());assert_eq!(w,old);
    }
    #[test]fn full_checkpoint_reading_binds_actual_accounts_and_digest_at_activation_boundary(){
        let mut w=active();w["society"]["frontier"]["parties"]["donor"]["food"]=json!(99);assert!(!errors(&w).is_empty());
        let mut w=active();w["society"]["food_aid"]["accounts"]["accounts"]["donor"]["food"]=json!(99);assert!(!errors(&w).is_empty());
        let mut w=active();w["setting_history"]["food_aid_model"]["accounts_sha256"]=json!("a".repeat(64));assert!(!errors(&w).is_empty());
    }
    #[test]fn saved_rules_are_checked_against_original_physical_quote_not_just_consistent_headers(){
        let request=Request::new(&choice::rules()).unwrap();let w=choice::opened();let book=offers::load(&w,10).unwrap();let opening=&book.active["donor"].opening;
        request.check_opening(opening).unwrap();
        for field in ["quantity","retained","expiry"]{let mut o=opening.clone();match field{
            "quantity"=>o.evidence.terms.quantity+=1,"retained"=>o.evidence.terms.retained_meals+=1,_=>o.evidence.terms.expires_day+=1,
        }assert!(request.check_opening(&o).is_err(),"{field}");}
    }
}
