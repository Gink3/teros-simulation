use super::records::Proof;
use crate::{
    actions, history,
    util::{array, i, s},
    Result,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn adults(world: &Value, place: &str, day: i64, kind: &str) -> Vec<String> {
    adult_candidates(
        world,
        crate::residents::available_workers_for_kind(world, place, day, kind),
        day,
    )
}

fn adult_candidates(world: &Value, workers: Vec<String>, day: i64) -> Vec<String> {
    workers
        .into_iter()
        .filter(|id| {
            let p = &world["society"]["people"][id];
            day - i(&p["born_day"]) >= 18 * 365
                && world["society"]["embodiment"]["records"][id]["mode"] != "local"
        })
        .collect()
}

/// Complete physical identities for one neighborhood preparation pass, created
/// after encounters have resolved deaths and returns. Launches only move the
/// selected actor; refresh that identity immediately after each launch. Never
/// retain eligibility or this index across a job/save boundary.
pub(super) struct ReviewResidents {
    locations: BTreeMap<String, Vec<String>>,
}

impl ReviewResidents {
    pub(super) fn new(world: &Value) -> Self {
        let _profile_scope = crate::profiling::scope("neighborhoods.index_locations");
        let mut locations: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, person) in world["society"]["people"].as_object().into_iter().flatten() {
            locations
                .entry(s(&person["location"]).to_owned())
                .or_default()
                .push(id.clone());
        }
        for ids in locations.values_mut() {
            ids.sort();
        }
        Self { locations }
    }

    pub(super) fn adults(&self, world: &Value, place: &str, day: i64, kind: &str) -> Vec<String> {
        let _profile_scope = crate::profiling::scope("neighborhoods.review_adults");
        let state = &world["society"];
        let physical = self.locations.get(place).map(Vec::as_slice).unwrap_or(&[]);
        let workers = crate::residents::members_from_physical_roster(state, place, physical)
            .into_iter()
            .filter(|id| crate::residents::worker_available_in_state(state, id, place, day, kind))
            .collect();
        adult_candidates(world, workers, day)
    }

    pub(super) fn after_launch(&mut self, world: &Value, actor: &str, source: &str) {
        let Some(person) = world["society"]["people"].get(actor) else {
            return;
        };
        let destination = s(&person["location"]);
        if destination == source {
            return;
        }
        if let Some(ids) = self.locations.get_mut(source) {
            ids.retain(|id| id != actor);
        }
        let ids = self.locations.entry(destination.to_owned()).or_default();
        match ids.binary_search_by(|id| id.as_str().cmp(actor)) {
            Ok(_) => {}
            Err(index) => ids.insert(index, actor.to_owned()),
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn compare(index: &ReviewResidents, world: &Value) {
        for place in ["town", "family", "away", "", "unknown", "new-border-group"] {
            for day in [0, 4, 5, 365] {
                for kind in ["neighbor_review", "border_defense", "militia_duty"] {
                    assert_eq!(
                        index.adults(world, place, day, kind),
                        adults(world, place, day, kind),
                        "{place} {day} {kind}"
                    );
                }
            }
        }
    }

    #[test]
    fn review_index_rechecks_authority_age_workday_life_and_embodiment() {
        let mut w = json!({"society":{"people":{
            "a":{"id":"different-inner-id","alive":true,"location":"town","born_day":-7300},
            "b":{"alive":true,"location":"family","born_day":-7300},
            "visitor":{"alive":true,"location":"family","born_day":-7300},
            "child":{"alive":true,"location":"town","born_day":-5000},
            "boundary":{"alive":true,"location":"town","born_day":-6570},
            "dead":{"alive":false,"location":"town","born_day":-7300},
            "unknown-location":{"alive":true,"born_day":-7300}},
            "frontier":{"parties":{"family":{"household_members":["b","b","missing","dead"]}}}}});
        let index = ReviewResidents::new(&w);
        compare(&index, &w);
        assert_eq!(index.adults(&w, "family", 4, "neighbor_review"), ["b", "b"]);
        assert_eq!(
            index.adults(&w, "town", 4, "neighbor_review"),
            ["a", "boundary"]
        );
        w["society"]["labor"] = json!({"day":4,"claims":{"a":"other-job"}});
        compare(&index, &w);
        w["society"]["labor"]["day"] = json!(5);
        compare(&index, &w);
        w["society"]["labor"]["day"] = json!(3);
        w["society"]["militia"] = json!({"assignments":{"b":"unit/b"},"records":{"unit/b":{"person_id":"b","status":"enlisted"}}});
        compare(&index, &w);
        w["society"]["frontier"]["parties"]["family"]["household_members"] =
            json!(["visitor", "visitor"]);
        w["society"]["embodiment"]["records"]["visitor"]["mode"] = json!("local");
        w["society"]["people"]["dead"]["alive"] = json!(true);
        w["society"]["people"]["a"]["born_day"] = json!(-5000);
        compare(&index, &w);
        assert!(index.adults(&w, "family", 4, "neighbor_review").is_empty());
    }

    #[test]
    fn review_index_tracks_departures_arrivals_and_rebuilds_after_saves() {
        let mut w = json!({"society":{"people":{
            "a":{"alive":true,"location":"town","born_day":-7300},
            "b":{"alive":true,"location":"away","born_day":-7300}}}});
        let mut index = ReviewResidents::new(&w);
        compare(&index, &w);
        index.after_launch(&w, "a", "town"); // refused launch changes nothing
        compare(&index, &w);
        for (actor, from, to) in [
            ("a", "town", "new-border-group"),
            ("b", "away", "town"),
            ("a", "new-border-group", "town"),
        ] {
            w["society"]["people"][actor]["location"] = json!(to);
            index.after_launch(&w, actor, from);
            index.after_launch(&w, actor, from); // refresh is idempotent
            compare(&index, &w);
        }
        w = serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
        w["society"]["people"]["newborn"] = json!({"alive":true,"location":"town","born_day":4});
        w["society"]["people"]["arrival"] =
            json!({"alive":true,"location":"town","born_day":-7300});
        compare(&ReviewResidents::new(&w), &w);
    }
}
