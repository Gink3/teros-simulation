//! Explicit experimental recovery policy. Current needs revise the actual
//! actor's existing weights; ordinary actions and meals remain authoritative.
pub mod trace;
use super::{household_planning, recovery_intention::journal::Journal, recovery_review::{self,Review}};
use crate::util::{i,s,whole};
use serde::Deserialize;
use serde_json::{json,Value};
pub use recovery_review::MODEL;

fn failure(reason:&str)->String {format!("recovery_planning:{reason}")}
pub fn enabled(state:&Value)->bool {state["frontier"].get("recovery_planning").is_some()}
fn scale(v:&Value)->Option<i64> {
    super::food_context::integer(v).filter(|n|[16,64,256].contains(n))
}
pub fn requested(danger_scale:i64)->Result<Value,String> {
    if ![16,64,256].contains(&danger_scale){return Err(failure("choose_explicit_scale_16_64_256"));}
    Ok(json!({"model":MODEL,"danger_scale":danger_scale}))
}
fn request_valid(v:&Value)->bool {
    v.as_object().is_some_and(|m|m.len()==2)&&v["model"]==MODEL&&scale(&v["danger_scale"]).is_some()
}
fn declared(world:&Value)->bool {
    enabled(&world["society"])||world["generation_settings"].get("recovery_planning").is_some()
        ||world["setting_history"].get("recovery_model").is_some()
}
pub fn capability_errors(world:&Value)->Vec<String> {
    if !declared(world){return vec![];}
    let st=&world["society"];let row=&st["frontier"]["recovery_planning"];
    let request=&world["generation_settings"]["recovery_planning"];
    let j=&row["journal"];
    if !enabled(st)||!request_valid(request)||row.as_object().map_or(0,|m|m.len())!=4
        ||row["version"]!=1||scale(&row["danger_scale"])!=scale(&request["danger_scale"])
        ||!whole(&row["enabled_day"],0,i(&world["regional_graph"]["simulation_day"]))
        ||world["setting_history"]["recovery_model"]!=MODEL
        ||!household_planning::enabled(st)||!household_planning::capability_errors(world).is_empty()
        ||st["frontier"]["survival"]["meal_order"]!="chosen_foraging_before_meal"
        ||j["format_version"]!=1||j["book"]["format_version"]!=1||j["book"]["world"]!=st["world"]
        ||!j["book"]["active"].is_object()||!j["book"]["last_opened"].is_object()||!j["heads"].is_object()
    {return vec![failure("invalid_or_missing_policy_dependency_or_journal")];}
    vec![]
}

/// Completed boundaries only; an existing world's saved factor cannot silently
/// change. Loading, null markers and missing current state are never repaired.
pub fn enable(world:&mut Value,danger_scale:i64)->Result<(),String> {
    let request=requested(danger_scale)?;
    if world["regional_graph"].get("day_work").is_some(){return Err(failure("partial_day_activation"));}
    if declared(world) {
        let bad=capability_errors(world);
        if !bad.is_empty(){return Err(bad.join("; "));}
        if world["generation_settings"]["recovery_planning"]!=request{return Err(failure("saved_calibration_is_immutable"));}
        return Ok(());
    }
    install(world,request)
}
fn install(world:&mut Value,request:Value)->Result<(),String> {
    let bad=household_planning::capability_errors(world);
    if !household_planning::enabled(&world["society"])||!bad.is_empty()
        ||world["society"]["frontier"]["survival"]["meal_order"]!="chosen_foraging_before_meal"
        ||world["setting_history"].get("recovery_model").is_some()
    {return Err(failure("requires_valid_food_work_and_current_meal_model"));}
    let j=Journal::new(s(&world["society"]["world"]));j.check()?;
    world["society"]["frontier"]["recovery_planning"]=json!({"version":1,
        "enabled_day":world["regional_graph"]["simulation_day"],"danger_scale":request["danger_scale"],"journal":j});
    world["generation_settings"]["recovery_planning"]=request;
    world["setting_history"]["recovery_model"]=json!(MODEL);
    Ok(())
}
pub(crate) fn preflight_initialization(world:&Value,new_residents:bool)->Result<bool,String> {
    if !declared(world){return Ok(false);}
    if !new_residents {
        let bad=capability_errors(world);return if bad.is_empty(){Ok(false)}else{Err(bad.join("; "))};
    }
    if !request_valid(&world["generation_settings"]["recovery_planning"])
        ||world["generation_settings"]["household_planning"]!=household_planning::MODEL
        ||world["society"].as_object().map_or(true,|m|!m.is_empty())
        ||world["kind"]!="teros_setting_export"||world["initialization"]!="settlers"
        ||world["regional_graph"]["simulation_day"]!=0||world["regional_graph"].get("day_work").is_some()
        ||world["setting_history"]!=crate::history::empty(s(&world["regional_graph"]["world"]))
    {return Err(failure("requires_pristine_generation_envelope"));}
    Ok(true)
}
pub(crate) fn initialize_generated(world:&mut Value)->Result<(),String> {
    let request=world["generation_settings"]["recovery_planning"].clone();
    if !request_valid(&request)||enabled(&world["society"]){return Err(failure("invalid_initial_boundary"));}
    install(world,request)
}
pub fn errors(world:&Value)->Vec<String> {
    let bad=capability_errors(world);if !bad.is_empty(){return bad;}
    if !declared(world) {
        return if world["society"]["decisions"].as_object().is_some_and(|m|m.values().any(|d|d.get("recovery_review").is_some())){
            vec![failure("retained_review_without_policy")]}else{vec![]};
    }
    let _scope=crate::validation_profile::scope("recovery.policy.validate");
    let j=match Journal::deserialize(&world["society"]["frontier"]["recovery_planning"]["journal"]){
        Ok(j)=>j,Err(_)=>return vec![failure("invalid_current_journal")],
    };
    if let Err(e)=j.check_against_history(world){return vec![e];}
    if let Some(e)=trace::tree_error(&world["society"]["decisions"],Some(&world["society"])){return vec![e];}
    vec![]
}

/// One owned current book per atomic frontier job, never one full book clone
/// for each deciding household. No older census/world value is exported here.
pub(crate) struct Session {pub journal:Journal,pub danger_scale:i64}
fn hint(plan:&super::recovery_intention::Intention)->Value {
    json!({"id":plan.id,"revision":plan.revision,"author_id":plan.origin.author_id,
        "author_name":plan.origin.author_name,"source_action":plan.origin.decision["id"],
        "conditional_recovery_day":plan.candidate_recovery_day})
}
impl Session {
    pub fn load(state:&Value)->Result<Option<Self>,String> {
        if !enabled(state){return Ok(None);}
        let row=&state["frontier"]["recovery_planning"];
        let j=Journal::deserialize(&row["journal"]).map_err(|_|failure("invalid_current_journal"))?;
        j.check()?;
        Ok(Some(Self{journal:j,danger_scale:scale(&row["danger_scale"]).ok_or_else(||failure("invalid_scale"))?}))
    }
    pub fn store(&self,state:&mut Value)->Result<(),String> {
        state["frontier"]["recovery_planning"]["journal"]=serde_json::to_value(&self.journal).map_err(|e|e.to_string())?;Ok(())
    }
    pub fn before_action(&mut self,world:&mut Value,decision:&Value)->Result<(),String> {
        let h=s(&decision["group_id"]);
        if !self.journal.book.active.contains_key(h){
            return if decision.get("recovery_intention").is_none(){Ok(())}else{Err(failure("foreign_intention_hint"))};
        }
        if decision["recovery_intention"]!=hint(&self.journal.book.active[h]){return Err(failure("intention_hint_changed"));}
        let review:Review=serde_json::from_value(decision["recovery_review"].clone()).map_err(|_|failure("missing_actual_review"))?;
        let rev=self.journal.book.active[h].revision;
        self.journal.publish_review(world,h,&review,decision,rev)?;Ok(())
    }
    pub fn after_action(&mut self,world:&mut Value,decision:&Value,effects:&Value)->Result<(),String> {
        let h=s(&decision["group_id"]);let kind=s(&decision["chosen"]);let day=i(&decision["day"]);
        if !self.journal.book.active.contains_key(h) {
            if household_planning::investment(kind)&&decision["food_planning"]["reviewed"][kind].get("retained_weight").is_some()
                &&i(&effects["labor"])>0&&(["cofounding_shelter_work","cofounding_shelter_completed"].contains(&s(&effects["outcome"]))||effects["outcome"]==kind)
            {self.journal.publish_open(world,s(&decision["id"]),day)?;}
            return Ok(());
        }
        // Additional work is retained under the existing food-recovery goal;
        // its named review and ordinary work receipt remain in history. It
        // neither replaces the author nor extends the conditional window.
        if !["forage","frontier_farm_harvest","rest"].contains(&kind)||effects["outcome"]!=kind{return Ok(());}
        let plan=&self.journal.book.active[h];let r=&plan.latest_transition.as_ref().ok_or_else(||failure("missing_current_transition"))?.review;
        let party=&world["society"]["frontier"]["parties"][h];
        if i(&party["hunger"])!=0||super::food_context::members(&world["society"],h).map_err(|e|format!("{e:?}"))?!=r.observation.current_members{return Ok(());}
        let full=r.observation.current_members.iter().all(|id|{
            let m=&world["society"]["people"][id]["reproductive"]["food"];
            m["day"]==day&&m["score"]==100&&m["received"].as_f64()==Some(1.0)
        });
        if full {let rev=plan.revision;self.journal.publish_completion(world,h,decision,rev)?;}
        Ok(())
    }
}

pub(crate) fn prepare_choice(state:&Value,plan:&Value,graph:&Value,household:&str,actor:&str,day:i64,
    weighted:&Value,session:Option<&Session>)->Result<Option<(Review,Option<Value>)>,String>
{
    if !enabled(state){return Ok(None);}
    let local;
    let session=match session {Some(s)=>s,None=>{local=Session::load(state)?.ok_or_else(||failure("missing_session"))?;&local}};
    let _scope=crate::profiling::scope("recovery.choice");
    let review=recovery_review::prepare(state,plan,graph,household,actor,day,weighted,session.danger_scale)
        .map_err(|e|failure(&format!("current_observation_{e:?}")))?;
    let hint=session.journal.book.active.get(household).map(hint);
    Ok(Some((review,hint)))
}
