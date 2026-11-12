//! Resident-reported neighborhood tensions, voluntary relocation and finite border expeditions.
mod decisions;
mod expeditions;
mod records;
mod validation;
use crate::{
    util::{array, i, s},
    Result,
};
use records::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub fn enabled(state: &Value) -> bool {
    state.get("neighborhoods").is_some()
}
pub fn enable(world: &mut Value) -> Result<()> {
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Enable neighborhood friction only at a completed-day boundary".into());
    }
    if enabled(&world["society"]) {
        let errors = validation::errors(world);
        return if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        };
    }
    if !world["society"]["people"].is_object() {
        return Err("Initialize residents before neighborhood friction".into());
    }
    let day = i(&world["regional_graph"]["simulation_day"]);
    world["society"]["neighborhoods"] = serde_json::to_value(State {
        version: 1,
        enabled_day: day,
        prepared_day: day,
        travel_day: day,
        sequence: 0,
        rules: Rules::default(),
        travel_model: crate::economy::travel::policy(&world["regional_plan"], day, false),
        pairs: BTreeMap::new(),
        offers: BTreeMap::new(),
        expeditions: BTreeMap::new(),
    })
    .unwrap();
    Ok(())
}
fn with_state(
    world: &mut Value,
    f: impl FnOnce(&mut Value, &mut State) -> Result<()>,
) -> Result<()> {
    if !enabled(&world["society"]) {
        return Ok(());
    }
    let raw = world["society"]["neighborhoods"].take();
    let mut state: State = match serde_json::from_value(raw.clone()) {
        Ok(v) => v,
        Err(e) => {
            world["society"]["neighborhoods"] = raw;
            return Err(format!("Invalid neighborhood state: {e}"));
        }
    };
    let result = f(world, &mut state);
    world["society"]["neighborhoods"] = serde_json::to_value(state).unwrap();
    result
}
fn pair_key(a: &str, b: &str) -> String {
    serde_json::to_string(&[a, b]).unwrap()
}
fn identity(key: &str) -> String {
    crate::codec::digest(key.as_bytes())[..20].to_owned()
}
fn tie(world: &Value, actor: &str, home: &Value, target: &Value, report: &Value) -> bool {
    let observer = s(&report["observer_id"]);
    let contact = &world["society"]["organizations"]["contacts"][actor][observer];
    let acquainted = contact.is_object()
        || crate::util::array(&world["society"]["people"][actor]["caregiver_ids"])
            .iter()
            .any(|id| id == observer);
    if acquainted {
        let kin = crate::residents::reproduction::kinship(&world["society"], actor, observer);
        if kin["close_relative"] == true
            || !crate::util::array(&kin["shared_grandparents"]).is_empty()
        {
            return true;
        }
    }
    let own = s(&home["controller"]);
    let known = s(&report["controller"]);
    if !own.is_empty() && !known.is_empty() {
        return own == known;
    }
    world["society"]["frontier"]["parties"]
        .as_object()
        .is_some_and(|parties| {
            parties.values().any(|party| {
                party["status"] == "established"
                    && party["settlement_id"] == home["id"]
                    && crate::residents::communities::related_host(&world["society"], party, target)
            })
        })
}
fn value_factor(person: &Value, axis: &str) -> i64 {
    let value = &person["politics"]["learned"]["axes"][axis];
    if !value.is_object() {
        return 10_000;
    }
    10_000 + (i(&value["position"]) - 5000) * i(&value["importance"]) / 10_000
}
fn options(person: &Value, context: &Value) -> BTreeMap<String, i64> {
    let coexist = decisions::weight(person, "neighbor_coexist", "wait", 10)
        * 4
        * value_factor(person, "peace")
        / 10_000;
    let confront =
        if context["related"] == true && person["weights"].get("neighbor_confront").is_none() {
            0
        } else {
            person["weights"]
                .get("neighbor_confront")
                .map(crate::util::i)
                .unwrap_or_else(|| decisions::weight(person, "raid", "raid", 50) / 4)
                * (if context["scarcity"] == true { 2 } else { 1 })
                * value_factor(person, "force")
                / 10_000
        };
    let migrate = if context["can_offer"] == true {
        decisions::weight(person, "neighbor_migrate", "migration", 60)
    } else {
        0
    };
    BTreeMap::from([
        ("coexist".into(), coexist),
        ("confront".into(), confront),
        ("migrate".into(), migrate),
    ])
}
pub fn prepare(world: &mut Value, day: i64) -> Result<()> {
    let _profile_scope = crate::profiling::scope("neighborhoods.prepare");
    with_state(world, |world, state| {
        if state.prepared_day >= day {
            return Ok(());
        }
        state.offers.retain(|_, offer| offer.expires >= day);
        expeditions::encounters(world, state, day)?;
        let mut residents = decisions::ReviewResidents::new(world);
        let sites: Vec<Value> = array(&world["regional_graph"]["sites"])
            .iter()
            .filter(|site| site["kind"] == "settlement")
            .cloned()
            .collect();
        let positions: BTreeMap<(i64, i64), usize> = sites
            .iter()
            .enumerate()
            .map(|(n, p)| ((i(&p["chunk"][0]), i(&p["chunk"][1])), n))
            .collect();
        for home in &sites {
            for dx in -state.rules.radius_chunks..=state.rules.radius_chunks {
                for dy in -state.rules.radius_chunks..=state.rules.radius_chunks {
                    if dx.abs() + dy.abs() == 0 || dx.abs() + dy.abs() > state.rules.radius_chunks {
                        continue;
                    }
                    let Some(index) =
                        positions.get(&(i(&home["chunk"][0]) + dx, i(&home["chunk"][1]) + dy))
                    else {
                        continue;
                    };
                    let target = &sites[*index];
                    let a = s(&home["id"]);
                    let b = s(&target["id"]);
                    if a >= b {
                        continue;
                    }
                    let key = pair_key(a, b);
                    if state
                        .pairs
                        .get(&key)
                        .is_some_and(|p| day - p.last_day < state.rules.review_days)
                    {
                        continue;
                    }
                    let heat = state.pairs.get(&key).map_or(0, |p| p.heat);
                    let mut candidates = Vec::new();
                    for (source, dest) in [(home, target), (target, home)] {
                        for actor in
                            residents.adults(world, s(&source["id"]), day, "neighbor_review")
                        {
                            let report = crate::economy::knowledge::for_members(
                                &world["society"],
                                &[actor.clone()],
                                s(&dest["id"]),
                                day,
                            );
                            if report["occupied"] != true
                                || ["abandoned", "ruined"].contains(&s(&report["status"]))
                            {
                                continue;
                            }
                            let related = tie(world, &actor, source, dest, &report);
                            if related
                                && heat == 0
                                && world["society"]["people"][&actor]["weights"]
                                    .get("neighbor_confront")
                                    .is_none()
                            {
                                continue;
                            }
                            candidates.push((actor, source.clone(), dest.clone(), report, related));
                        }
                    }
                    if candidates.is_empty() {
                        continue;
                    }
                    let choice = crate::geography::roll(
                        i(&world["society"]["seed"]),
                        &key,
                        &format!("resident/{day}"),
                        candidates.len(),
                    );
                    let (actor, source, dest, report, related) = &candidates[choice];
                    let source =
                        crate::util::find(&world["regional_graph"]["sites"], s(&source["id"]))
                            .cloned()
                            .ok_or("Neighborhood home disappeared")?;
                    let dest = crate::util::find(&world["regional_graph"]["sites"], s(&dest["id"]))
                        .cloned()
                        .ok_or("Neighborhood target disappeared")?;
                    let person = &world["society"]["people"][actor];
                    let household = s(&person["household_id"]).to_owned();
                    let party = &world["society"]["frontier"]["parties"][&household];
                    let adjacent = (i(&source["chunk"][0]) - i(&dest["chunk"][0])).abs()
                        + (i(&source["chunk"][1]) - i(&dest["chunk"][1])).abs()
                        == 1;
                    let can_offer = adjacent
                        && party["status"] == "established"
                        && party["settlement_id"] == source["id"]
                        && dest["id"].as_str() < source["id"].as_str()
                        && report["housing_status"] == "space"
                        && ["adequate", "surplus"].contains(&s(&report["food_status"]));
                    let context = json!({"pair":[a,b],"home":source["id"],"target":dest["id"],"information":report,"related":related,
                    "home_population":source["population"],"home_food":source["food_reserve"],"home_housing":source["housing_capacity"],
                    "scarcity":i(&source["food_reserve"])<i(&source["population"])*7 || i(&source["population"])>=i(&source["housing_capacity"]),"can_offer":can_offer,
                    "value_inputs":person["politics"]["learned"]["axes"],"heat_before":heat,"review_rules":state.rules,"basis":"known neighboring settlement and local needs; no automatic territorial change"});
                    let options = options(person, &context);
                    let Some(proof) = decisions::choose(
                        world,
                        actor,
                        s(&source["id"]),
                        day,
                        "neighbor_review",
                        &identity(&key),
                        options,
                        context,
                    )?
                    else {
                        continue;
                    };
                    let chosen = s(&proof.decision["chosen"]);
                    let after = match chosen {
                        "confront" => (heat + state.rules.confrontation_heat).min(100),
                        "coexist" | "migrate" => (heat - state.rules.coexist_cooling).max(0),
                        _ => heat,
                    };
                    state.pairs.insert(
                        key.clone(),
                        Pair {
                            a: a.into(),
                            b: b.into(),
                            heat: after,
                            last_day: day,
                            latest: Review {
                                proof: proof.clone(),
                                heat_before: heat,
                                heat_after: after,
                                rules: state.rules.clone(),
                            },
                        },
                    );
                    if chosen == "migrate" && can_offer {
                        state.offers.insert(
                            household.clone(),
                            Offer {
                                household,
                                home: s(&source["id"]).into(),
                                target: s(&dest["id"]).into(),
                                day,
                                expires: day + 60,
                                proof: proof.clone(),
                            },
                        );
                    }
                    if chosen == "confront" && after >= state.rules.violence_threshold {
                        expeditions::launch(world, state, &key, &source, &dest, &proof, day)?;
                        residents.after_launch(world, actor, s(&source["id"]));
                    }
                }
            }
        }
        state.prepared_day = day;
        Ok(())
    })
}
pub fn travel(world: &mut Value, day: i64) -> Result<()> {
    with_state(world, |world, state| {
        if state.travel_day >= day {
            return Ok(());
        }
        expeditions::advance(world, state, day)?;
        state.travel_day = day;
        Ok(())
    })
}
pub fn relocation(
    state: &Value,
    graph: &Value,
    party: &Value,
    home: &Value,
    day: i64,
) -> Option<Value> {
    let offer = &state["neighborhoods"]["offers"][s(&party["id"])];
    if !offer.is_object()
        || i(&offer["expires"]) < day
        || offer["home"] != home["id"]
        || party["status"] != "established"
    {
        return None;
    }
    let target = array(&graph["sites"])
        .iter()
        .find(|s| s["id"] == offer["target"])?;
    if (i(&target["chunk"][0]) - i(&home["chunk"][0])).abs()
        + (i(&target["chunk"][1]) - i(&home["chunk"][1])).abs()
        != 1
    {
        return None;
    }
    let roster: Vec<_> = array(&party["household_members"])
        .iter()
        .map(|id| s(id).to_owned())
        .collect();
    let report = crate::economy::knowledge::for_members(state, &roster, s(&target["id"]), day);
    if report["occupied"] != true
        || report["housing_status"] != "space"
        || !["adequate", "surplus"].contains(&s(&report["food_status"]))
    {
        return None;
    }
    Some(
        json!({"target":target["chunk"],"site":target["id"],"information":report,"offer":offer,
        "reason":"neighborhood pressure and a known host opportunity"}),
    )
}
pub use validation::errors;
