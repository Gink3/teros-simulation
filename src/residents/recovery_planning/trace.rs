//! Retained current-choice checks, separate from action permissions.
use super::{failure,MODEL};
use crate::{residents::recovery_review::Review,util::s};
use serde_json::Value;

pub fn contains_review(value:&Value)->bool {
    match value {
        Value::Object(m)=>m.contains_key("recovery_review")||m.values().any(contains_review),
        Value::Array(a)=>a.iter().any(contains_review),_=>false,
    }
}
pub fn tree_error(value:&Value,state:Option<&Value>)->Option<String> {
    match value {
        Value::Object(m)=>{
            if let Some(raw)=m.get("recovery_review") {
                let review:Review=match serde_json::from_value(raw.clone()) {
                    Ok(r)=>r,Err(_)=>return Some(failure("invalid_retained_review_shape")),
                };
                let check=state.map_or_else(||review.check_decision(value),|st|review.check_in_world(st,value));
                if check.is_err(){return Some(failure("invalid_retained_named_review"));}
                match value.get("recovery_policy") {
                    Some(meta)=>{
                        if meta.as_object().map_or(0,|m|m.len())!=3||meta["version"]!=1
                            ||!crate::util::whole(&meta["enabled_day"],0,crate::util::i(&value["day"]))
                            ||meta["danger_scale"]!=review.appraisal.danger_scale
                        {return Some(failure("invalid_saved_review_policy"));}
                        if let Some(st)=state {
                            let active=&st["frontier"]["recovery_planning"];
                            if active["danger_scale"]!=meta["danger_scale"]||active["enabled_day"]!=meta["enabled_day"]{
                                return Some(failure("retained_policy_changed"));
                            }
                        }
                    }
                    None if state.is_some_and(super::enabled)=>return Some(failure("missing_retained_policy")),
                    None=>{},
                }
            }
            for v in m.values(){if let Some(e)=tree_error(v,state){return Some(e);}}
        }
        Value::Array(a)=>for v in a {if let Some(e)=tree_error(v,state){return Some(e);}},
        _=>{},
    }
    None
}
pub fn marked(row:&Value)->bool {row["data"].get("recovery_choice").is_some()}
pub fn event_valid(row:&Value)->bool {
    let data=&row["data"];
    // Inspect the actual retained decision stores, not every legacy payload.
    // A journal envelope is new opt-in data and can carry nested decisions.
    let has=if marked(row){contains_review(data)}else{data.get("recovery_review").is_some()||data["decision"].get("recovery_review").is_some()
        ||data["archive_evidence"]["decisions"].as_object().is_some_and(|m|m.values().any(|d|d.get("recovery_review").is_some()))
        ||(super::super::recovery_intention::journal::marked(row)&&contains_review(data))};
    if !marked(row)&&!has{return true;}
    if row["data"]["recovery_choice"]!=MODEL||s(&row["data"]["decision_id"]).is_empty()
        ||s(&row["data"]["attribution"]["actor_id"]).is_empty()
        ||s(&row["data"]["attribution"]["actor_name"]).is_empty()
    {return false;}
    if data.get("archive_evidence").is_some()&&!has{return false;}
    let _scope=crate::validation_profile::scope("recovery.choice.validate");
    tree_error(&row["data"],None).is_none()
}
