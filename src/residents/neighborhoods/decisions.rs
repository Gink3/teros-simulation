use super::records::Proof;
use crate::{
    actions, history,
    util::{array, i, s},
    Result,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn adults(world: &Value, place: &str, day: i64, kind: &str) -> Vec<String> {
    crate::residents::available_workers_for_kind(world, place, day, kind)
        .into_iter()
        .filter(|id| {
            let p = &world["society"]["people"][id];
            day - i(&p["born_day"]) >= 18 * 365
                && world["society"]["embodiment"]["records"][id]["mode"] != "local"
        })
        .collect()
}
pub(super) fn weight(person: &Value, key: &str, fallback: &str, default: i64) -> i64 {
    person["weights"]
        .get(key)
        .or_else(|| person["weights"].get(fallback))
        .map(i)
        .unwrap_or(default)
        .clamp(0, 1_000_000)
}
pub(super) fn choose(
    world: &mut Value,
    actor: &str,
    place: &str,
    day: i64,
    purpose: &str,
    identity: &str,
    options: BTreeMap<String, i64>,
    context: Value,
) -> Result<Option<Proof>> {
    let person = &world["society"]["people"][actor];
    if person["alive"] != true
        || person["location"] != place
        || day - i(&person["born_day"]) < 18 * 365
    {
        return Ok(None);
    }
    let total: i64 = options.values().sum();
    if total <= 0 {
        return Ok(None);
    }
    let counter = i(&person["decision_counter"]);
    let action = format!(
        "{}/neighbor/{purpose}/{identity}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let roll = crate::geography::roll(
        i(&world["society"]["seed"]),
        actor,
        &format!("{action}/{counter}"),
        total as usize,
    ) as i64;
    let mut cursor = roll;
    let mut chosen = "wait".to_owned();
    for (key, weight) in &options {
        cursor -= weight;
        if cursor < 0 {
            chosen = key.clone();
            break;
        }
    }
    let decision = json!({"id":action,"day":day,"action":purpose,"accepted":chosen!="wait","actor_id":actor,"actor_name":person["name"],
        "group_id":place,"group_name":world["society"]["sites"][place].get("name").or_else(||world["society"]["groups"][place].get("name")).cloned().unwrap_or(json!(place)),
        "member_ids":[actor],"options":options,"chosen":chosen,"reason":"weighted response to actual known neighborhood conditions"});
    match actions::claim_action(&mut world["regional_graph"], &action, day) {
        Ok(()) => {}
        Err(e) if e == "action_capacity" => return Ok(None),
        Err(e) => return Err(e),
    }
    world["society"]["people"][actor]["decision_counter"] = json!(counter + 1);
    world["society"]["decisions"][&action] = decision.clone();
    world["society"]["decision_order"]
        .as_array_mut()
        .ok_or("Missing decision order")?
        .push(json!(action));
    while array(&world["society"]["decision_order"]).len()
        > actions::receipt_limit(&world["regional_graph"])
    {
        let old = world["society"]["decision_order"]
            .as_array_mut()
            .unwrap()
            .remove(0);
        world["society"]["decisions"]
            .as_object_mut()
            .unwrap()
            .remove(s(&old));
    }
    let receipt = history::record(
        world,
        "conflict",
        "neighborhood_choice",
        place,
        json!({"decision":decision,"context":context,"counter":counter,"roll":roll}),
        day,
        "observed_neighborhood",
        json!([]),
    );
    if receipt <= 0 {
        return Err("Could not retain neighborhood choice".into());
    }
    actions::complete_action(&mut world["regional_graph"], &action, receipt);
    Ok(Some(Proof {
        receipt,
        decision,
        context,
        counter,
        roll,
    }))
}
pub(super) fn reserve(
    world: &mut Value,
    actor: &str,
    place: &str,
    day: i64,
    id: &str,
    kind: &str,
) -> bool {
    crate::residents::reserve_labor_in_state(
        &mut world["society"],
        day,
        id,
        kind,
        place,
        &[actor.to_owned()],
    )
}
