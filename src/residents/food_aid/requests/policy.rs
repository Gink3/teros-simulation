//! Explicit immutable request-policy metadata and whole-world book ownership.
//! Absence preserves old behavior. No activation creates a choice, food or work.
use super::{book::{self,Baseline,Book},choices::Rules};
use crate::util::{s,i};
use serde::{Serialize,Deserialize};
use serde_json::{json,Value};
pub const MODEL:&str=book::MODEL;
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request{pub model:String,pub rules:Rules}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration{version:u32,model:String,world:String,baseline:Baseline,policy:Request}
fn fail(reason:&str)->String{format!("food_requests_policy:{reason}")}
impl Request{
    pub fn new(rules:&Rules)->Result<Self,String>{rules.check()?;Ok(Self{model:MODEL.into(),rules:rules.clone()})}
    pub fn check(&self)->Result<(),String>{if self.model!=MODEL{return Err(fail("unknown_model"));}self.rules.check()}
}
pub const OPTION_KEYS:[&str;1]=["food-request-days"];
pub const CONTACT_OPTION:&str="food-request-contacts";
pub fn rules_from_options(options:&Value)->Result<Rules,String>{
    let value=options.get(OPTION_KEYS[0]).and_then(|v|v.as_i64().or_else(||v.as_str().and_then(|v|v.parse().ok())))
        .ok_or_else(||fail("choose_explicit_integer_food-request-days"))?;
    let mut rules=Rules::local(value);
    if let Some(raw)=options.get(CONTACT_OPTION){rules.contact_scope=Some(serde_json::from_value(raw.clone()).map_err(|_|fail("unknown_contact_scope"))?);}
    rules.check()?;Ok(rules)
}
pub fn generation_request(options:&Value)->Result<Option<Request>,String>{
    match options.get("food-requests").map_or(Some("legacy"),Value::as_str){
        Some("legacy")=>{if OPTION_KEYS.iter().any(|k|options.get(k).is_some())||options.get(CONTACT_OPTION).is_some(){return Err(fail("parameters_require_explicit_model"));}Ok(None)},
        Some(MODEL)=>Ok(Some(Request::new(&rules_from_options(options)?)?)),
        _=>Err(fail("choose_food-requests_legacy_or_household_food_requests_v1")),
    }
}
fn declared(world:&Value)->bool{
    world["generation_settings"].get("food_requests").is_some()||world["society"].get("food_requests").is_some()
        ||world["setting_history"].get("food_requests_model").is_some()
}
fn dependencies(world:&Value)->Result<(),String>{
    if world["kind"]!="teros_setting_export"||!super::super::policy::enabled(world){return Err(fail("requires_enabled_household_food_aid_v1"));}Ok(())
}
fn declaration(history:&Value,now:i64)->Result<Declaration,String>{
    let d:Declaration=serde_json::from_value(history["food_requests_model"].clone()).map_err(|_|fail("invalid_history_declaration"))?;
    d.policy.check()?;let b=&d.baseline;
    if d.version!=1||d.model!=MODEL||d.world.is_empty()||history["world"]!=d.world||b.version!=1||b.world!=d.world
        ||b.day<0||b.day>now/crate::DAY||b.sequence<0||history["sequence"].as_i64().map_or(true,|n|n<b.sequence){return Err(fail("foreign_or_future_baseline"));}Ok(d)
}
pub(crate) fn proof_context(history:&Value)->Option<Value>{
    history.get("food_requests_model").map(|r|json!({"food_aid":history.get("food_aid_model"),"food_requests":r}))
}
pub(crate) fn declaration_valid(history:&Value,now:i64)->bool{
    history.get("food_requests_model").is_none()||declaration(history,now).is_ok()
}
pub(crate) fn event_declared(row:&Value,history:&Value)->bool{
    if history.get("food_requests_model").is_none(){return true;}
    if row["data"].get("household_food_requests").is_none()&&!book::is_response_row(row)&&!book::is_response_attempt(row){return true;}
    let Some(at)=row["at"].as_i64()else{return false;};let Ok(d)=declaration(history,at)else{return false;};
    d.baseline.day.checked_mul(crate::DAY).is_some_and(|start|at>start)&&row["id"].as_i64().is_some_and(|id|id>d.baseline.sequence)
}
/// Cheap per-job schema/dependency checks. Full historical book/rule replay
/// remains independent in checkpoint validation and the entered daily pass.
pub fn capability_errors(world:&Value)->Vec<String>{
    if !declared(world){return vec![];}
    let check=||->Result<(),String>{
        dependencies(world)?;
        let request:Request=serde_json::from_value(world["generation_settings"]["food_requests"].clone()).map_err(|_|fail("missing_or_invalid_request"))?;request.check()?;
        let graph=&world["regional_graph"];let stored=&world["society"]["food_requests"];
        let now=graph["day_work"].get("day").and_then(Value::as_i64).unwrap_or_else(||i(&graph["simulation_day"]));
        let d=declaration(&world["setting_history"],now.checked_mul(crate::DAY).ok_or_else(||fail("clock_overflow"))?)?;
        if graph["simulation_day"].as_i64().map_or(true,|completed|d.baseline.day>completed)
            ||d.policy!=request||d.world!=s(&world["society"]["world"])||graph["world"]!=d.world
            ||stored["baseline"]!=json!(d.baseline)||stored["last_day"].as_i64().map_or(true,|n|n<d.baseline.day||n>now)
            ||stored["last_sequence"].as_i64().map_or(true,|n|n<d.baseline.sequence||n>i(&world["setting_history"]["sequence"]))
            ||["active","last_request_day"].iter().any(|k|!stored[k].is_object())
            ||["heard","offered"].iter().any(|k|stored.get(k).is_some_and(|v|!v.is_object()))
            ||stored.as_object().map_or(true,|o|o.keys().any(|k|!["baseline","last_sequence","last_day","active","last_request_day","heard","offered"].contains(&k.as_str()))){return Err(fail("inconsistent_policy_book_or_declaration"));}
        Ok(())
    };check().err().into_iter().collect()
}
pub fn saved_rules(world:&Value)->Result<Option<Rules>,String>{
    if !declared(world){return Ok(None);}
    let bad=capability_errors(world);if !bad.is_empty(){return Err(bad.join("; "));}
    let request:Request=serde_json::from_value(world["generation_settings"]["food_requests"].clone()).map_err(|_|fail("invalid_request"))?;Ok(Some(request.rules))
}
pub fn enabled(world:&Value)->bool{declared(world)&&capability_errors(world).is_empty()}
fn validate_book(world:&Value,book:&Book,rules:&Rules)->Result<(),String>{
    let observed=world["regional_graph"]["day_work"].get("day").and_then(Value::as_i64).unwrap_or_else(||i(&world["regional_graph"]["simulation_day"]));
    rules.check()?;book.public_needs(world,observed).map(|_|()).map_err(|e|fail(&format!("invalid_book:{e:?}")))
}
pub fn errors(world:&Value)->Vec<String>{
    if !declared(world){return vec![];}
    let bad=capability_errors(world);if !bad.is_empty(){return bad;}
    let check=||->Result<(),String>{
        let rules=saved_rules(world)?.ok_or_else(||fail("missing_request"))?;
        let book:Book=serde_json::from_value(world["society"]["food_requests"].clone()).map_err(|_|fail("invalid_book"))?;
        validate_book(world,&book,&rules)
    };check().err().into_iter().collect()
}
pub fn summary(world:&Value)->Option<Value>{
    if !declared(world){return None;}
    let errors=errors(world);if !errors.is_empty(){return Some(json!({"request":world["generation_settings"]["food_requests"],"errors":errors}));}
    let stored=&world["society"]["food_requests"];let day=world["regional_graph"]["day_work"].get("day").and_then(Value::as_i64).unwrap_or_else(||i(&world["regional_graph"]["simulation_day"]));
    let active=stored["active"].as_object().map_or(0,|m|m.values().filter(|v|i(&v["opening"]["need"]["expires_day"])>=day).count());
    let hearings=stored["heard"].as_object().map_or(0,|m|m.values().filter_map(Value::as_object).flat_map(|m|m.values()).filter(|v|i(&v["communication"]["publication"]["need"]["expires_day"])>=day).count());
    let offered=stored["offered"].as_object().map_or(0,|m|m.values().filter(|v|i(&v["heard"]["publication"]["need"]["expires_day"])>=day).count());
    let mut summary=json!({"request":world["generation_settings"]["food_requests"],"baseline":stored["baseline"],"active_requests":active,"recorded_hearings":hearings,"response_offers_made":offered});
    if super::super::stores::policy::enabled(world){summary["store_responses"]=super::super::stores::summary(world).unwrap_or_else(|e|json!({"error":format!("{e:?}")}));}Some(summary)
}
fn install(world:&mut Value,request:&Request)->Result<(),String>{
    dependencies(world)?;
    let baseline=Baseline::observe(world).map_err(|e|fail(&format!("opening:{e:?}")))?;
    let book=Book::empty(baseline.clone()).map_err(|e|fail(&format!("opening:{e:?}")))?;
    validate_book(world,&book,&request.rules)?;
    let declaration=Declaration{version:1,model:MODEL.into(),world:baseline.world.clone(),baseline,policy:request.clone()};
    world["generation_settings"]["food_requests"]=json!(request);world["society"]["food_requests"]=json!(book);world["setting_history"]["food_requests_model"]=json!(declaration);Ok(())
}
pub fn enable(world:&mut Value,rules:&Rules)->Result<(),String>{
    let request=Request::new(rules)?;
    if world["regional_graph"].get("day_work").is_some(){return Err(fail("partial_day_activation"));}
    if declared(world){
        let bad=capability_errors(world);if !bad.is_empty(){return Err(bad.join("; "));}
        if world["generation_settings"]["food_requests"]!=json!(request){return Err(fail("saved_rules_are_immutable"));}
        return errors(world).into_iter().next().map_or(Ok(()),Err);
    }
    install(world,&request)
}
pub(crate) fn preflight_initialization(world:&Value,new_residents:bool)->Result<bool,String>{
    if !new_residents{let bad=capability_errors(world);if !bad.is_empty(){return Err(bad.join("; "));}return Ok(false);}
    if !declared(world){return Ok(false);}
    let request:Request=serde_json::from_value(world["generation_settings"]["food_requests"].clone()).map_err(|_|fail("invalid_pristine_request"))?;request.check()?;
    let aid:super::super::policy::Request=serde_json::from_value(world["generation_settings"]["food_aid"].clone()).map_err(|_|fail("requires_explicit_food_aid_request"))?;aid.check()?;
    if world["kind"]!="teros_setting_export"||world["initialization"]!="settlers"||world["society"].as_object().map_or(true,|o|!o.is_empty())
        ||world["regional_graph"]["simulation_day"]!=0||world["regional_graph"].get("day_work").is_some()
        ||world["setting_history"]!=crate::history::empty(s(&world["regional_graph"]["world"])){
        return Err(fail("requires_pristine_generation_request"));
    }Ok(true)
}
pub(crate) fn initialize_generated(world:&mut Value)->Result<(),String>{
    let request:Request=serde_json::from_value(world["generation_settings"]["food_requests"].clone()).map_err(|_|fail("invalid_pristine_request"))?;request.check()?;install(world,&request)
}
/// Persist the typed book back into the current whole world on success AND
/// failure. The caller still serializes/clones only the complete native owner.
pub(crate) fn advance(world:&mut Value,day:i64,rules:&Rules)->Result<(),String>{
    let bad=capability_errors(world);if !bad.is_empty(){return Err(bad.join("; "));}
    let stored=world["society"]["food_requests"].clone();
    let mut book:Book=serde_json::from_value(stored).map_err(|_|fail("invalid_book"))?;
    let aid=super::super::policy::saved_rules(world)?.ok_or_else(||fail("missing_aid"))?;
    let result=super::super::offers::advance_frontier_with_requests(world,day,&aid,&mut book,rules);
    world["society"]["food_requests"]=json!(book);
    if let Err(error)=&result{world["rust_execution"]["error"]=json!(error);}
    result
}

#[cfg(test)]pub(in crate::residents::food_aid::requests) mod tests{
    use super::*;
    use crate::residents::food_aid::{policy as aid_policy,choices::tests as aid};
    fn completed()->Value{
        let mut w=aid::world();w["kind"]=json!("teros_setting_export");w["society"].as_object_mut().unwrap().remove("food_aid");w["regional_graph"].as_object_mut().unwrap().remove("day_work");
        for h in ["donor","recipient"]{w["society"]["frontier"]["parties"][h]["last_day"]=json!(9);}
        aid_policy::enable(&mut w,&aid::rules()).unwrap();w
    }
    fn rules()->Rules{Rules::local(1)}
    fn active()->Value{let mut w=completed();enable(&mut w,&rules()).unwrap();w}
    fn run(w:&mut Value,day:i64){w["regional_graph"]["simulation_day"]=json!(day-1);w["regional_graph"]["day_work"]=json!({"version":15,"day":day,"stage":20});crate::residents::frontier_day::advance(w,day).unwrap();}
    pub(in crate::residents::food_aid::requests) fn configured()->Value{
        let mut w=active();w["society"]["people"]["donor/adult"]["weights"]=json!({"food_aid_respond":1,"food_aid_offer":0,"work":0,"wait":0,"travel":0,"settle":0,"construction":0,"food_aid_revoke":0,"food_aid_accept":0});
        w["society"]["people"]["recipient/adult"]["weights"]=json!({super::super::ACTION:1,"food_aid_accept":1,"food_aid_offer":0,"work":0,"wait":0,"travel":0,"settle":0,"construction":0,"food_aid_revoke":0});w
    }
    #[test]fn explicit_activation_preserves_every_world_field_except_request_metadata(){
        let mut w=completed();let old=w.clone();enable(&mut w,&rules()).unwrap();assert!(enabled(&w));assert!(errors(&w).is_empty());let active=w.clone();
        w["society"].as_object_mut().unwrap().remove("food_requests");w["setting_history"].as_object_mut().unwrap().remove("food_requests_model");w["generation_settings"].as_object_mut().unwrap().remove("food_requests");assert_eq!(w,old);
        let mut w=active;let before=w.clone();enable(&mut w,&rules()).unwrap();assert_eq!(w,before);
        assert!(enable(&mut w,&Rules::local(2)).is_err());assert_eq!(w,before);
        w["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});let before=w.clone();assert!(enable(&mut w,&rules()).is_err());assert_eq!(w,before);
    }
    #[test]fn missing_null_foreign_or_incomplete_declarations_fail_before_job_mutations(){
        for kind in ["settings","book","header","null","foreign","unknown_model","changed_rules","extra","future"]{
            let mut w=active();match kind{
                "settings"=>{w["generation_settings"].as_object_mut().unwrap().remove("food_requests");},
                "book"=>{w["society"].as_object_mut().unwrap().remove("food_requests");},
                "header"=>{w["setting_history"].as_object_mut().unwrap().remove("food_requests_model");},
                "null"=>w["society"]["food_requests"]=Value::Null,
                "foreign"=>w["society"]["food_requests"]["baseline"]["world"]=json!("other"),
                "unknown_model"=>w["generation_settings"]["food_requests"]["model"]=json!("future"),
                "changed_rules"=>w["generation_settings"]["food_requests"]["rules"]["request_days"]=json!(2),
                "extra"=>w["society"]["food_requests"]["validated"]=json!(true),
                _=>w["setting_history"]["food_requests_model"]["baseline"]["day"]=json!(10),
            }
            let old=w.clone();assert!(!errors(&w).is_empty(),"{kind}");assert!(crate::scheduler::process_job(&mut w).is_err(),"{kind}");assert_eq!(w,old);
            assert!(crate::residents::frontier_day::advance(&mut w,10).is_err(),"{kind}");assert_eq!(w,old);assert!(enable(&mut w,&rules()).is_err(),"{kind}");assert_eq!(w,old);
        }
    }
    #[test]fn pending_day_cannot_authorize_a_backdated_activation_baseline(){
        let mut w=active();w["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});
        w["setting_history"]["food_requests_model"]["baseline"]["day"]=json!(10);
        w["society"]["food_requests"]["baseline"]["day"]=json!(10);w["society"]["food_requests"]["last_day"]=json!(10);
        let before=w.clone();assert!(!capability_errors(&w).is_empty());assert!(crate::scheduler::process_job(&mut w).is_err());assert_eq!(w,before);
    }
    #[test]fn warmed_archive_proofs_are_bound_to_the_exact_request_declaration(){
        use crate::{native_document::NativeDocument,validation_profile::{Report,Phase},util::array};
        use crate::residents::food_aid::offers;
        let mut w=configured();run(&mut w,10);
        let arc=&mut w["setting_history"]["chronicle"];let mut rows=Vec::new();
        for block in array(&arc["blocks"]){rows.extend(crate::codec::decode(block,64).unwrap());}rows.extend(array(&arc["tail"]).iter().cloned());
        assert!(rows.iter().any(|r|r["kind"]=="food_requested"));
        arc["blocks"]=json!([]);arc["tail"]=json!([]);arc["tail_bytes"]=json!(0);arc["index"]=json!({});
        for(position,row)in rows.iter().enumerate(){arc["blocks"].as_array_mut().unwrap().push(crate::codec::pack(&[row.clone()]).unwrap());arc["index"][row["id"].as_i64().unwrap().to_string()]=json!(position);}
        let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();
        owner.with_world(|w|offers::load(w,10)).unwrap().unwrap();
        let mut report=Report::new(true);owner.with_world(|w|report.measure(Phase::Checkpoint,||offers::load(w,10))).unwrap().unwrap().unwrap();
        assert!(i(&report.finish()["phases"]["checkpoint"]["counters"]["archive.reused_blocks"])>0);
        owner.with_world(|w|w["setting_history"]["food_requests_model"]["baseline"]["day"]=json!(10)).unwrap();
        assert!(owner.with_world(|w|offers::load(w,10)).unwrap().is_err());
        let ordinary=serde_json::to_value(&owner).unwrap();assert!(offers::load(&ordinary,10).is_err());
    }
    #[test]fn saved_policy_routes_real_frontier_requests_responses_and_persisted_book(){
        let mut w=configured();run(&mut w,10);assert!(errors(&w).is_empty());
        run(&mut w,11);assert!(errors(&w).is_empty());assert_eq!(w["society"]["food_requests"]["offered"].as_object().unwrap().len(),1);
        assert_eq!(w["society"]["frontier"]["parties"]["recipient"]["food"],2);
        let mut w:Value=serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();run(&mut w,12);assert!(errors(&w).is_empty());assert!(w["society"]["food_requests"].get("offered").is_none());
        assert_eq!(w["society"]["people"]["recipient/adult"]["reproductive"]["food"]["score"],100);
    }
    #[test]fn actual_historical_quotes_reject_consistently_rewritten_rule_headers(){
        let mut w=configured();run(&mut w,10);
        w["generation_settings"]["food_requests"]["rules"]["request_days"]=json!(2);w["setting_history"]["food_requests_model"]["policy"]=w["generation_settings"]["food_requests"].clone();
        assert!(capability_errors(&w).is_empty());assert!(!errors(&w).is_empty());let counter=w["society"]["people"]["donor/adult"]["decision_counter"].clone();
        w["regional_graph"]["simulation_day"]=json!(10);w["regional_graph"]["day_work"]["day"]=json!(11);
        assert!(crate::residents::frontier_day::advance(&mut w,11).is_err());assert_eq!(w["society"]["people"]["donor/adult"]["decision_counter"],counter);
    }
    fn options()->Value{json!({"seed":42,"scope":"region","width":8,"height":8,"width-km":512,"biome":"forest","initialization":"settlers","settler-parties":16,"arrival-layout":"clustered","food-support":"catchment","founding-households":"varied_v1","founding-spacing":"local_claims_v1","founding-communities":"cofounding_v4","frontier-farming":"household_v1","household-planning":"food_work_v1","food-aid":"household_food_aid_v1","food-aid-offered-meals":1,"food-aid-retained-meals":2,"food-aid-offer-days":1})}
    #[test]fn explicit_generation_changes_only_policy_metadata_and_resumes_without_upgrades(){
        let mut old=crate::geography::generate(&options()).unwrap();let mut opts=options();opts["food-requests"]=json!(MODEL);opts["food-request-days"]=json!(1);let mut new=crate::geography::generate(&opts).unwrap();
        let mut stripped=new.clone();stripped["generation_settings"].as_object_mut().unwrap().remove("food_requests");assert_eq!(stripped,old);
        crate::scheduler::initialize(&mut old).unwrap();crate::scheduler::initialize(&mut new).unwrap();assert!(errors(&new).is_empty());
        let mut stripped=new.clone();stripped["generation_settings"].as_object_mut().unwrap().remove("food_requests");stripped["setting_history"].as_object_mut().unwrap().remove("food_requests_model");stripped["society"].as_object_mut().unwrap().remove("food_requests");assert_eq!(stripped,old);
        let before=new.clone();crate::scheduler::initialize(&mut new).unwrap();assert_eq!(new,before);
        let before=old.clone();assert!(errors(&old).is_empty());assert_eq!(saved_rules(&old).unwrap(),None);assert_eq!(old,before);
    }
    #[test]fn generation_parameters_and_dependencies_are_explicit_not_defaulted(){
        for (selector,days) in [("future",json!(1)),("legacy",json!(1)),(MODEL,json!(0)),(MODEL,json!(1.5)),(MODEL,Value::Null)]{
            let mut o=options();o["food-requests"]=json!(selector);o["food-request-days"]=days;let before=o.clone();assert!(crate::geography::generate(&o).is_err());assert_eq!(o,before);
        }
        let mut o=options();o["food-requests"]=json!(MODEL);o["food-request-days"]=json!(1);o["food-aid"]=json!("legacy");for k in crate::residents::food_aid::policy::OPTION_KEYS{o.as_object_mut().unwrap().remove(k);}assert!(crate::geography::generate(&o).is_err());
    }
    // Controlled two-household encounter; public residents are not owners of
    // the site's private food. The source frontier pass still selects, eats,
    // spends speaker work and publishes the addressed request itself.
    fn civic_rules()->Rules{Rules{request_days:1,contact_scope:Some(super::super::choices::ContactScope::SettlementResidentsV1)}}
    fn civic_world(active:bool)->Value{
        let mut w=completed();
        w["society"]["frontier"]["parties"]["donor"]["status"]=json!("established");
        w["society"]["frontier"]["parties"]["donor"]["settlement_id"]=json!("town");
        for id in ["donor/adult","donor/child"]{w["society"]["people"][id]["location"]=json!("town");}
        w["regional_graph"]["sites"]=json!([{"id":"town","kind":"settlement","status":"active","name":"Town","chunk":[1,1],"owner_household":"","population":2,"food_reserve":8}]);
        w["society"]["people"]["recipient/adult"]["weights"]=json!({super::super::ACTION:1,"food_aid_accept":0,"food_aid_offer":0,"work":0,"wait":0,"travel":0,"settle":0,"construction":0,"food_aid_revoke":0});
        enable(&mut w,&if active{civic_rules()}else{rules()}).unwrap();w
    }
    #[test]fn civic_contact_scope_is_explicit_strict_and_immutable(){
        let old=Rules::local(1);assert_eq!(json!(old),json!({"request_days":1}));
        assert!(serde_json::from_value::<Rules>(json!({"request_days":1,"contact_scope":"future"})).is_err());
        let legacy=civic_world(false);let before=legacy.clone();let mut changed=legacy;
        assert!(enable(&mut changed,&civic_rules()).is_err());assert_eq!(changed,before);
        let active=civic_world(true);assert!(errors(&active).is_empty());
        assert_eq!(active["setting_history"]["food_requests_model"]["policy"]["rules"]["contact_scope"],"settlement_residents_v1");
        let mut partial=active.clone();partial["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":1});
        let before=partial.clone();assert!(enable(&mut partial,&civic_rules()).is_err());assert_eq!(partial,before);
        assert!(generation_request(&json!({"food-request-contacts":"settlement_residents_v1"})).is_err());
        assert!(rules_from_options(&json!({"food-request-days":1,"food-request-contacts":"future"})).is_err());
        assert_eq!(rules_from_options(&json!({"food-request-days":1,"food-request-contacts":"settlement_residents_v1"})).unwrap(),civic_rules());
    }
    #[test]fn civic_contact_reads_public_presence_without_private_store_rights_or_stock(){
        use super::super::communication::{observe,CIVIC_RULE,Error};
        let mut legacy=civic_world(false);legacy["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});
        assert_eq!(observe(&legacy,"recipient","recipient/adult","donor/adult",10),Err(Error::Unavailable));
        let mut w=civic_world(true);w["regional_graph"]["day_work"]=json!({"version":15,"day":10,"stage":20});
        let old=w.clone();let contact=observe(&w,"recipient","recipient/adult","donor/adult",10).unwrap();assert_eq!(w,old);assert_eq!(contact.rule,CIVIC_RULE);
        w["regional_graph"]["sites"][0]["food_reserve"]=json!(999999);
        w["society"]["frontier"]["parties"]["donor"]["food"]=json!(999999);
        w["society"]["frontier"]["parties"]["donor"]["fatigue"]=json!(999999);
        w["society"]["people"]["donor/adult"]["weights"]=json!({"private":-999});
        w["society"]["labor"]["day"]=json!(10);w["society"]["labor"]["claims"]["donor/adult"]=json!("busy");
        let before=w.clone();assert_eq!(observe(&w,"recipient","recipient/adult","donor/adult",10).unwrap(),contact);assert_eq!(w,before);
        for kind in ["dead","child","away","foreign_roster","ruined","other_chunk"]{
            let mut changed=w.clone();match kind{
                "dead"=>changed["society"]["people"]["donor/adult"]["alive"]=json!(false),
                "child"=>changed["society"]["people"]["donor/adult"]["born_day"]=json!(0),
                "away"=>changed["society"]["people"]["donor/adult"]["location"]=json!("elsewhere"),
                "foreign_roster"=>changed["society"]["frontier"]["parties"]["donor"]["household_members"]=json!(["donor/child"]),
                "ruined"=>changed["regional_graph"]["sites"][0]["status"]=json!("ruined"),
                _=>changed["regional_graph"]["sites"][0]["chunk"]=json!([2,1]),
            }
            let before=changed.clone();assert!(observe(&changed,"recipient","recipient/adult","donor/adult",10).is_err(),"{kind}");assert_eq!(changed,before);
        }
    }
    #[test]fn civic_request_is_selected_paid_heard_and_replayed_without_food_transfer(){
        use super::super::{book::Book,communication::CIVIC_RULE};
        use crate::native_document::NativeDocument;
        let mut w=civic_world(true);let initial_food=w["regional_graph"]["sites"][0]["food_reserve"].clone();
        let listener_counter=w["society"]["people"]["donor/adult"]["decision_counter"].clone();run(&mut w,10);
        assert!(errors(&w).is_empty());let d=&w["society"]["decisions"]["world/frontier/recipient/day/10"];
        assert_eq!(d["chosen"],super::super::ACTION);assert_eq!(d["food_request_context"]["contact"]["rule"],CIVIC_RULE);
        assert_eq!(d["food_request_context"]["selection"]["contacts"],json!(["donor/adult"]));
        assert_eq!(w["regional_graph"]["sites"][0]["food_reserve"],initial_food);
        assert_eq!(w["society"]["people"]["donor/adult"]["decision_counter"],listener_counter);
        let book:Book=serde_json::from_value(w["society"]["food_requests"].clone()).unwrap();
        let heard=book.known_needs(&w,"donor/adult",10).unwrap();assert_eq!(heard.len(),1);
        assert!(book.known_needs(&w,"donor/child",10).unwrap().is_empty());
        assert_eq!(w["society"]["labor"]["claims"]["recipient/adult"],"world/frontier/recipient/day/10");
        let mut owner=NativeDocument::read(serde_json::to_vec(&w).unwrap().as_slice()).unwrap();
        assert!(owner.with_world(|w|errors(w)).unwrap().is_empty());
        assert_eq!(owner.with_world(|w|book.known_needs(w,"donor/adult",10)).unwrap().unwrap(),heard);
        // Removing activation consistently from both headers cannot validate
        // historical civic contacts as legacy messages.
        for field in ["generation_settings","setting_history"]{
            let rules=if field=="generation_settings"{&mut w[field]["food_requests"]["rules"]}else{&mut w[field]["food_requests_model"]["policy"]["rules"]};
            rules.as_object_mut().unwrap().remove("contact_scope");
        }
        assert!(!errors(&w).is_empty());
    }

    #[test]fn civic_request_can_be_withdrawn_to_its_original_settled_listener(){
        use super::super::{book::Book,retraction};
        let mut w=civic_world(true);run(&mut w,10);
        w["society"]["people"]["recipient/adult"]["weights"][super::super::ACTION]=json!(0);
        w["society"]["people"]["recipient/adult"]["weights"][retraction::ACTION]=json!(1);
        let food=w["regional_graph"]["sites"][0]["food_reserve"].clone();run(&mut w,11);
        assert_eq!(w["society"]["decisions"]["world/frontier/recipient/day/11"]["chosen"],retraction::ACTION);
        assert!(errors(&w).is_empty());let b:Book=serde_json::from_value(w["society"]["food_requests"].clone()).unwrap();
        assert!(b.public_needs(&w,11).unwrap().is_empty());assert!(b.known_needs(&w,"donor/adult",11).unwrap().is_empty());
        assert_eq!(w["regional_graph"]["sites"][0]["food_reserve"],food);
        assert_eq!(w["society"]["labor"]["claims"]["recipient/adult"],"world/frontier/recipient/day/11");
    }

}
