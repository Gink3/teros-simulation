//! Read-only checks for retained household planning observations. No resource
//! quote, cached eligibility or archive proof is authority to execute work.
use crate::{residents::{food_context::Facts,food_budget::Forecast},util::{i,s}};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection { seed:i64, counter:i64 }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trace {
    model:String,
    reviewed:BTreeMap<String,Value>,
    facts:Option<Facts>,
    forecast:Option<Forecast>,
    format_version:Option<i64>,
    selection:Option<Selection>,
}
fn failure(reason:&str)->String {format!("household_planning:trace_{reason}")}
fn whole(value:&Value)->Option<i64> {value.as_i64().filter(|n|*n>=0)}
fn ids(rows:&[String])->bool {
    rows.iter().all(|id|!id.is_empty()) && rows.iter().collect::<BTreeSet<_>>().len()==rows.len()
}
fn refusal(reason:&str)->bool {
    ["invalid_food_budget","stale_local_food_observation","investment_worker_fatigued",
        "no_local_food_recovery_crew","underfed_before_food_recovery","local_food_recovery_insufficient",
        "food_budget_overflow","food_context_world_mismatch","food_context_wrong_day",
        "food_context_foreign_or_expired_index","food_context_household_unavailable",
        "food_context_invalid_household","food_context_invalid_roster","food_context_invalid_person",
        "food_context_missing_local_observation","food_context_invalid_local_observation",
        "food_context_occupied_habitat","food_context_future_workday","food_context_overflow"].contains(&reason)
}

/// Older experimental traces without a format/selection remain readable. Their
/// conditional arithmetic is checked, but missing historical counters are never
/// manufactured. New format1 traces must independently replay their weighted draw.
pub fn decision_error(decision:&Value)->Option<String> {
    let value=decision.get("food_planning")?;
    let _scope=crate::validation_profile::scope("household_planning.validate_quote");
    let trace:Trace=match serde_json::from_value(value.clone()) {
        Ok(trace)=>trace,Err(_)=>return Some(failure("invalid_shape")),
    };
    if trace.model!=super::MODEL || trace.reviewed.is_empty()
        || !["actor_id","actor_name","group_id","group_name","action","chosen","id"].iter()
            .all(|key|decision[*key].as_str().is_some_and(|id|!id.is_empty()))
        || decision["accepted"]!=true || decision["chosen"]!=decision["action"]
        || whole(&decision["day"]).map_or(true,|day|day>1_000_000) || !decision["options"].is_object()
    {return Some(failure("missing_named_decision"));}
    if let Some(version)=trace.format_version {
        if version!=1 || trace.selection.is_none(){return Some(failure("unsupported_format_or_missing_selection"));}
    } else if trace.selection.is_some(){return Some(failure("unversioned_selection"));}
    if let Some(selection)=&trace.selection {
        if !(0..=i32::MAX as i64).contains(&selection.seed) || selection.counter<0 {
            return Some(failure("invalid_selection_inputs"));
        }
        let weights=decision["options"].as_object().unwrap();let mut total=0i64;
        for (kind,weight) in weights {
            let Some(weight)=whole(weight) else{return Some(failure("invalid_weight"));};
            if kind.is_empty(){return Some(failure("invalid_weight"));}
            let Some(next)=total.checked_add(weight) else{return Some(failure("weight_overflow"));};total=next;
        }
        let mut chosen="rest";
        if total>0 {
            let mut draw=crate::geography::roll(selection.seed,s(&decision["actor_id"]),
                &format!("frontier/{}/{}",i(&decision["day"]),selection.counter),total as usize) as i64;
            for (kind,weight) in weights {draw-=i(weight);if draw<0 {chosen=kind;break;}}
        }
        if decision["chosen"]!=chosen{return Some(failure("weighted_selection_changed"));}
    }
    let chosen=s(&decision["chosen"]);let mut selected_retained=false;
    for (kind,review) in &trace.reviewed {
        if !super::investment(kind) || review.as_object().map_or(0,|r|r.len())!=1 {
            return Some(failure("invalid_review"));
        }
        if let Some(weight)=review.get("retained_weight") {
            let expected=if kind.starts_with("frontier_farm_"){240}else{25};
            if weight.as_i64()!=Some(expected) || whole(&decision["options"][kind]).map_or(true,|w|w%expected!=0) {
                return Some(failure("retained_weight_changed"));
            }
            if kind==chosen {selected_retained=true;}
        } else if review.get("refusal").and_then(Value::as_str).map_or(true,|r|!refusal(r))
            || decision["options"].get(kind).is_some()
        {return Some(failure("invalid_refusal"));}
    }
    if !selected_retained {
        return if trace.facts.is_none() && trace.forecast.is_none() {None}
            else {Some(failure("unchosen_full_quote"))};
    }
    let (Some(facts),Some(forecast))=(trace.facts,trace.forecast) else{return Some(failure("missing_selected_quote"));};
    if facts.household!=s(&decision["group_id"]) || facts.input.day!=i(&decision["day"])
        || !ids(&facts.current_members) || !ids(&facts.recovery_foragers)
        || facts.current_members.len() as i64!=facts.input.meal_demand[0]
        || facts.recovery_foragers.iter().any(|id|!facts.current_members.contains(id))
        || (facts.recovery_foragers.len() as i64).checked_mul(4)!=Some(facts.input.own_foraging_capacity)
    {return Some(failure("household_or_recovery_crew_changed"));}
    let mut competitors=BTreeSet::new();let mut withdrawals=[0i64;3];
    for other in &facts.competitors {
        if other.household.is_empty() || other.household==facts.household || !competitors.insert(&other.household) {
            return Some(failure("duplicate_or_foreign_competition"));
        }
        for n in 0..3 {
            if other.possible_withdrawals[n]<0{return Some(failure("invalid_competition"));}
            let Some(sum)=withdrawals[n].checked_add(other.possible_withdrawals[n]) else{return Some(failure("competition_overflow"));};withdrawals[n]=sum;
        }
    }
    if withdrawals!=facts.input.other_withdrawals{return Some(failure("competition_changed"));}
    let crew=match decision["member_ids"].as_array() {
        Some(rows)=>rows.iter().map(|id|id.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>(),None=>None,
    };
    let Some(crew)=crew else{return Some(failure("invalid_work_crew"));};
    if crew.is_empty() || crew.len()>8 || !ids(&crew) || !crew.iter().any(|id|id==s(&decision["actor_id"]))
        || crew.iter().any(|id|!facts.current_members.contains(id))
        || (chosen.starts_with("frontier_farm_") && crew!=vec![s(&decision["actor_id"]).to_owned()])
        || whole(&decision["options"][chosen]).map_or(true,|w|w==0)
    {return Some(failure("foreign_or_unselected_worker"));}
    let needs=&decision["frontier_needs"];
    if !crate::residents::survival::decision_errors(needs).is_empty()
        || i(&needs["day"])!=facts.input.day || i(&needs["people"])!=facts.input.meal_demand[0]
        || i(&needs["meal_due"])!=facts.input.meal_demand[0] || needs["work_before_meal"]!=false
        || i(&needs["carried_food"])!=facts.input.carried_food
        || i(&needs["underfed_days"])!=facts.input.underfed_days || i(&needs["fatigue"])!=facts.input.fatigue
        || i(&needs["accessible_wild_food"])!=facts.input.habitat_food
    {return Some(failure("meal_observation_changed"));}
    match facts.forecast() {
        Ok(actual) if actual==forecast=>None,
        _=>Some(failure("forecast_changed_or_unaffordable")),
    }
}

pub fn tree_error(value:&Value)->Option<String> { walk(value,None,None) }

pub(crate) fn tree_error_at(value:&Value,day:i64,seed:Option<i64>)->Option<String> {
    walk(value,Some(day),seed)
}

fn walk(value:&Value,day:Option<i64>,seed:Option<i64>)->Option<String> {
    if let Some(rows)=value.as_object() {
        if rows.contains_key("food_planning") && rows.contains_key("actor_id") {
            let id=s(&value["id"]).chars().take(160).collect::<String>();
            if let Some(error)=decision_error(value){return Some(format!("{error} in {id}"));}
            if day.is_some_and(|day|i(&value["day"])>day) {return Some(format!("{} in {id}",failure("future_day")));}
            if let Some(seed)=seed {
                if value["food_planning"].get("selection").is_some()
                    && value["food_planning"]["selection"]["seed"]!=seed
                {return Some(format!("{} in {id}",failure("world_seed_changed")));}
            }
        }
        for row in rows.values(){if let Some(error)=walk(row,day,seed){return Some(error);}}
    } else if let Some(rows)=value.as_array() {
        for row in rows {if let Some(error)=walk(row,day,seed){return Some(error);}}
    }
    None
}

pub fn event_valid(event:&Value)->bool {
    let data=&event["data"];
    if let Some(marker)=data.get("household_planning") {
        if marker!=super::MODEL || s(&data["attribution"]["actor_id"]).is_empty()
            || s(&data["attribution"]["actor_name"]).is_empty() || s(&data["decision_id"]).is_empty()
        {return false;}
    }
    tree_error_at(data,i(&event["at"])/crate::DAY,None).is_none()
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn context_checks_future_days_and_a_recorded_foreign_seed() {
        let d=json!({"id":"d","actor_id":"a","actor_name":"Ada","group_id":"h","group_name":"House",
            "action":"rest","chosen":"rest","accepted":true,"day":101,"options":{"rest":1},
            "food_planning":{"model":super::super::MODEL,"format_version":1,"selection":{"seed":42,"counter":0},
                "reviewed":{"frontier_farm_prepare":{"refusal":"local_food_recovery_insufficient"}}}});
        assert!(tree_error_at(&d,101,Some(42)).is_none());
        assert!(tree_error_at(&d,100,Some(42)).unwrap().contains("future_day"));
        assert!(tree_error_at(&d,101,Some(43)).unwrap().contains("world_seed_changed"));
    }
}
