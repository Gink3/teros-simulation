//! Small, unarmed resident border parties. Movement and meals are physical state.
use super::{decisions, records::*};
use crate::{
    actions, history,
    util::{array, i, s},
    Result,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
fn site_index(world: &Value, id: &str) -> Result<usize> {
    array(&world["regional_graph"]["sites"])
        .iter()
        .position(|p| p["id"] == id)
        .ok_or("Border site disappeared".into())
}
fn group_index(world: &Value, id: &str) -> Result<usize> {
    array(&world["regional_graph"]["groups"])
        .iter()
        .position(|p| p["id"] == id)
        .ok_or("Border party disappeared".into())
}
fn aid(world: &Value, exp: &Expedition, purpose: &str, day: i64) -> String {
    format!(
        "{}/neighbor/{}/{purpose}/day/{day}",
        s(&world["regional_graph"]["world"]),
        exp.id
    )
}
pub(super) fn snapshot(e: &Expedition) -> Value {
    json!({"id":e.id,"person":e.person,"household":e.household,"home":e.home,"target":e.target,"pair":e.pair,
    "departed_day":e.departed_day,"last_day":e.last_day,"stage":e.stage,"route":e.route,"legs":e.legs,"index":e.index,"remaining":e.remaining,
    "loaded":e.loaded,"stolen":e.stolen,"loot_remaining":e.loot_remaining,"returned_loot":e.returned_loot,"consumed":e.consumed,"spoiled":e.spoiled,"returned":e.returned,"closing":e.closing,"hunger":e.hunger,"cargo":e.cargo,"rules":e.rules,"opening_receipt":e.opening.receipt})
}
fn emit(
    world: &mut Value,
    e: &mut Expedition,
    kind: &str,
    detail: Value,
    day: i64,
    action: &str,
) -> Result<()> {
    e.last_day = day;
    let state = snapshot(e);
    let receipt = history::record(
        world,
        "group",
        kind,
        &e.id,
        json!({"action_id":action,"decision":e.opening.decision,"state":state,"detail":detail}),
        day,
        &format!("history/{}", e.opening.receipt),
        json!([]),
    );
    if receipt <= 0 {
        return Err("Could not retain border party state".into());
    }
    actions::complete_action(&mut world["regional_graph"], action, receipt);
    e.latest = Some(Event {
        receipt,
        action_id: action.into(),
        day,
        kind: kind.into(),
        state,
        detail,
    });
    Ok(())
}
fn route(
    world: &Value,
    model: &Value,
    home: &str,
    target: &str,
) -> Option<(Vec<String>, Vec<Value>, i64)> {
    let route = crate::economy::travel::path(&world["regional_graph"], home, target, model);
    if route.len() < 2 {
        return None;
    }
    let legs = crate::economy::travel::observations(&world["regional_graph"], &route, model);
    if legs.len() + 1 != route.len() {
        return None;
    }
    let duration = legs.iter().map(|r| i(&r["days"])).sum();
    Some((route, legs, duration))
}
pub(super) fn launch(
    world: &mut Value,
    state: &mut State,
    pair: &str,
    home: &Value,
    target: &Value,
    proof: &Proof,
    day: i64,
) -> Result<()> {
    let person = s(&proof.decision["actor_id"]);
    if array(&world["regional_graph"]["groups"]).len() >= 512
        || state
            .expeditions
            .values()
            .any(|e| e.person == person && !["returned", "dead"].contains(&e.stage.as_str()))
    {
        return Ok(());
    }
    let p = &world["society"]["people"][person];
    let household = s(&p["household_id"]).to_owned();
    if p["reproductive"]["pregnancy"]
        .as_object()
        .is_some_and(|p| !p.is_empty())
    {
        return Ok(());
    }
    let members = crate::residents::members(world, s(&home["id"]));
    let adults: Vec<_> = members
        .iter()
        .filter(|id| day - i(&world["society"]["people"][*id]["born_day"]) >= 18 * 365)
        .collect();
    if adults.len() < 2 {
        return Ok(());
    }
    let own = array(&world["society"]["frontier"]["parties"][&household]["household_members"]);
    if own.iter().any(|id| {
        world["society"]["people"][s(id)]["alive"] == true
            && day - i(&world["society"]["people"][s(id)]["born_day"]) < 18 * 365
    }) && !own.iter().any(|id| {
        s(id) != person
            && world["society"]["people"][s(id)]["alive"] == true
            && world["society"]["people"][s(id)]["location"] == home["id"]
            && day - i(&world["society"]["people"][s(id)]["born_day"]) >= 18 * 365
    }) {
        return Ok(());
    }
    let Some((path, legs, duration)) =
        route(world, &state.travel_model, s(&home["id"]), s(&target["id"]))
    else {
        return Ok(());
    };
    let loaded = duration * 2 + 4;
    let food = i(&home["food_reserve"]);
    let population = i(&home["population"]);
    if loaded > state.rules.ration_capacity
        || loaded > food / population.max(1)
        || food - loaded < (population - 1) * 4
    {
        return Ok(());
    }
    let seq = state.sequence + 1;
    let id = format!("border-party/{seq}");
    let mut expedition = Expedition {
        id: id.clone(),
        person: person.into(),
        person_name: s(&p["name"]).into(),
        household,
        home: s(&home["id"]).into(),
        target: s(&target["id"]).into(),
        pair: pair.into(),
        departed_day: day,
        last_day: day,
        stage: "outbound".into(),
        route: path.clone(),
        legs: legs.clone(),
        index: 0,
        remaining: i(&legs[0]["days"]),
        loaded,
        stolen: 0,
        loot_remaining: 0,
        returned_loot: 0,
        consumed: 0,
        spoiled: 0,
        returned: 0,
        closing: loaded,
        hunger: 0,
        cargo: json!({"batch":id,"departed_day":day}),
        rules: state.rules.clone(),
        opening: proof.clone(),
        departure: None,
        latest: None,
        battle: None,
    };
    let action = aid(world, &expedition, "departure", day);
    match actions::claim_action(&mut world["regional_graph"], &action, day) {
        Ok(()) => {}
        Err(e) if e == "action_capacity" => return Ok(()),
        Err(e) => return Err(e),
    }
    if !decisions::reserve(
        world,
        person,
        s(&home["id"]),
        day,
        &action,
        "border_departure",
    ) {
        return Ok(());
    }
    let index = site_index(world, s(&home["id"]))?;
    if world["regional_graph"]["sites"][index]["food_reserve"] != home["food_reserve"]
        || world["regional_graph"]["sites"][index]["population"] != home["population"]
    {
        return Err("Border departure inputs changed".into());
    }
    world["regional_graph"]["sites"][index]["population"] = json!(population - 1);
    world["regional_graph"]["sites"][index]["food_reserve"] = json!(food - loaded);
    world["regional_graph"]["sites"][index]["ledger_transferred"] =
        json!(i(&home["ledger_transferred"]) + loaded);
    crate::economy::food_support::record(
        &mut world["society"],
        s(&home["id"]),
        "exports",
        day,
        loaded,
    );
    world["society"]["people"][person]["location"] = json!(id);
    world["society"]["groups"][&id] =
        json!({"name":format!("{}'s border party",expedition.person_name),"border_expedition":id});
    world["regional_graph"]["groups"].as_array_mut().ok_or("Missing regional groups")?.push(json!({"id":id,"kind":"border_party","source":home["id"],"origin_controller":home["controller"],
        "raid_target":"","destination":target["id"],"location":home["id"],"route":path,"route_index":0,"population":1,"provisions":loaded,"provision_batches":{(id.clone()):loaded},
        "created_day":day,"last_step_day":day,"status":"traveling","growth_days":0}));
    state.sequence = seq;
    emit(
        world,
        &mut expedition,
        "border_departure",
        json!({"source":home["id"],"source_population_before":population,"source_population_after":population-1,"source_food_before":food,"source_food_after":food-loaded,
        "loaded":loaded,"route":path,"quoted_round_trip_days":duration*2,"guardian_retained":true,"ration_basis":"personal share, preserving four days for remaining residents"}),
        day,
        &action,
    )?;
    expedition.departure = expedition.latest.clone();
    state.expeditions.insert(id, expedition);
    Ok(())
}
fn returning(world: &mut Value, state: &State, e: &mut Expedition) -> Result<()> {
    let gi = group_index(world, &e.id)?;
    let here = s(&world["regional_graph"]["groups"][gi]["location"]).to_owned();
    if here == e.home {
        e.stage = "returning".into();
        e.route = vec![here];
        e.legs = vec![];
        e.index = 0;
        e.remaining = 0;
    } else if let Some((path, legs, _)) = route(world, &state.travel_model, &here, &e.home) {
        e.route = path.clone();
        e.legs = legs;
        e.index = 0;
        e.remaining = i(&e.legs[0]["days"]);
        world["regional_graph"]["groups"][gi]["route"] = json!(path);
        world["regional_graph"]["groups"][gi]["route_index"] = json!(0);
    } else {
        e.route = vec![here];
        e.legs = vec![];
        e.index = 0;
        e.remaining = 0;
    }
    e.stage = "returning".into();
    world["regional_graph"]["groups"][gi]["route"] = json!(e.route);
    world["regional_graph"]["groups"][gi]["route_index"] = json!(e.index);
    world["regional_graph"]["groups"][gi]["destination"] = json!(e.home);
    Ok(())
}
fn participant(world: &Value, id: &str) -> Value {
    let p = &world["society"]["people"][id];
    json!({(id):{"unit":format!("unarmed/{id}"),"evidence":{"vigor":p["genes"]["vigor"],"combat":p["skills"]["combat"]}}})
}
fn remove_person(world: &mut Value, id: &str, day: i64, cause: &str) -> Result<()> {
    if world["society"]["people"][id]["alive"] != true {
        return Ok(());
    }
    let location = s(&world["society"]["people"][id]["location"]).to_owned();
    world["society"]["people"][id]["alive"] = json!(false);
    world["society"]["people"][id]["died_day"] = json!(day);
    if let Ok(si) = site_index(world, &location) {
        world["regional_graph"]["sites"][si]["population"] =
            json!((i(&world["regional_graph"]["sites"][si]["population"]) - 1).max(0));
    } else if let Ok(gi) = group_index(world, &location) {
        world["regional_graph"]["groups"][gi]["population"] = json!(0);
        world["regional_graph"]["groups"][gi]["status"] = json!("dissolved");
    }
    history::record(
        world,
        "population",
        "border_casualty",
        id,
        json!({"person_id":id,"person_name":world["society"]["people"][id]["name"],"source":"actual border expedition or exchange"}),
        day,
        cause,
        json!([]),
    );
    crate::government::reconcile(world, day)?;
    Ok(())
}
pub(super) fn encounters(world: &mut Value, state: &mut State, day: i64) -> Result<()> {
    let ids: Vec<_> = state
        .expeditions
        .iter()
        .filter(|(_, e)| e.stage == "at_target")
        .map(|(id, _)| id.clone())
        .collect();
    for id in ids {
        let mut e = state.expeditions.remove(&id).unwrap();
        let gi = group_index(world, &id)?;
        if world["regional_graph"]["groups"][gi]["location"] != e.target {
            return Err("Border encounter is not at its target".into());
        }
        let guarded = world["society"]["militia"]["records"]
            .as_object()
            .is_some_and(|records| {
                records.values().any(|r| {
                    r["site"] == e.target
                        && r["status"] == "enlisted"
                        && i(&r["until_day"]) >= day
                        && i(&r["tool"]["uses"]) > 0
                        && world["society"]["people"][s(&r["person_id"])]["alive"] == true
                        && world["society"]["people"][s(&r["person_id"])]["location"] == e.target
                })
            });
        let person = &world["society"]["people"][&e.person];
        let options = BTreeMap::from([
            (
                "fight".into(),
                if guarded {
                    0
                } else {
                    decisions::weight(person, "neighbor_attack", "raid", 50)
                },
            ),
            (
                "withdraw".into(),
                decisions::weight(person, "neighbor_withdraw", "wait", 10).max(if guarded {
                    1
                } else {
                    0
                }),
            ),
        ]);
        let Some(attack) = decisions::choose(
            world,
            &e.person,
            &id,
            day,
            "border_attack",
            &id,
            options,
            json!({"target":e.target,"physically_present":true,"armed_guard_seen":guarded,"unarmed":true}),
        )?
        else {
            state.expeditions.insert(id, e);
            continue;
        };
        let action = aid(world, &e, "encounter", day);
        actions::claim_action(&mut world["regional_graph"], &action, day)?;
        let mut detail = json!({"attack":attack,"defense":null,"result":{"outcome":"withdrawn","casualties":[]},"stolen":0,"unarmed":true});
        let mut defense_people = json!({});
        if attack.decision["chosen"] == "fight"
            && decisions::reserve(world, &e.person, &id, day, &action, "border_attack")
        {
            let attack_people = participant(world, &e.person);
            if let Some(defender) = decisions::adults(world, &e.target, day, "border_defense")
                .first()
                .cloned()
            {
                let p = &world["society"]["people"][&defender];
                let opts = BTreeMap::from([
                    (
                        "fight".into(),
                        decisions::weight(p, "neighbor_defend", "raid", 50),
                    ),
                    (
                        "withdraw".into(),
                        decisions::weight(p, "neighbor_withdraw", "wait", 10),
                    ),
                ]);
                if let Some(defense) = decisions::choose(
                    world,
                    &defender,
                    &e.target,
                    day,
                    "border_defense",
                    &id,
                    opts,
                    json!({"incoming_group":id,"incoming_person":e.person,"witnessed_locally":true}),
                )? {
                    if defense.decision["chosen"] == "fight"
                        && decisions::reserve(
                            world,
                            &defender,
                            &e.target,
                            day,
                            &format!("{action}/defense"),
                            "border_defense",
                        )
                    {
                        defense_people = participant(world, &defender);
                    }
                    detail["defense"] = serde_json::to_value(defense).unwrap();
                }
            }
            let result = crate::conflict::clashes::outcome(
                &world["society"],
                &json!({"id":action,"rules":{"casualty_bps":e.rules.casualty_bps}}),
                &attack_people,
                &defense_people,
            );
            for person in array(&result["casualties"])
                .iter()
                .map(|p| s(p).to_owned())
                .collect::<Vec<_>>()
            {
                remove_person(world, &person, day, &format!("history/{}", attack.receipt))?;
            }
            if world["society"]["people"][&e.person]["alive"] == true
                && ["attacker_advantage", "opponent_evaded"].contains(&s(&result["outcome"]))
            {
                let si = site_index(world, &e.target)?;
                let quantity = (e.rules.ration_capacity - e.closing)
                    .max(0)
                    .min(3)
                    .min(i(&world["regional_graph"]["sites"][si]["food_reserve"]));
                world["regional_graph"]["sites"][si]["food_reserve"] =
                    json!(i(&world["regional_graph"]["sites"][si]["food_reserve"]) - quantity);
                world["regional_graph"]["sites"][si]["ledger_transferred"] = json!(
                    i(&world["regional_graph"]["sites"][si]["ledger_transferred"]) + quantity
                );
                crate::economy::food_support::record(
                    &mut world["society"],
                    &e.target,
                    "exports",
                    day,
                    quantity,
                );
                e.stolen += quantity;
                e.loot_remaining += quantity;
                e.closing += quantity;
                world["regional_graph"]["groups"][gi]["provisions"] = json!(e.closing);
                world["regional_graph"]["groups"][gi]["provision_batches"][&id] = json!(e.closing);
                detail["stolen"] = json!(quantity);
            }
            detail["result"] = result;
        }
        if world["society"]["people"][&e.person]["alive"] == true {
            returning(world, state, &mut e)?;
        } else {
            e.stage = "dead".into();
        }
        emit(world, &mut e, "border_encounter", detail, day, &action)?;
        e.battle = Some(serde_json::to_value(e.latest.as_ref().unwrap()).unwrap());
        state.expeditions.insert(id, e);
    }
    Ok(())
}
fn lost(e: &mut Expedition, quantity: i64) {
    let own = e.closing - e.loot_remaining;
    e.loot_remaining = (e.loot_remaining - (quantity - own).max(0)).max(0);
    e.closing -= quantity;
}
fn return_home(world: &mut Value, e: &mut Expedition, day: i64) -> Result<()> {
    let gi = group_index(world, &e.id)?;
    let si = site_index(world, &e.home)?;
    if !s(&world["regional_graph"]["sites"][si]["occupant_group"]).is_empty() {
        return Ok(());
    }
    world["society"]["people"][&e.person]["location"] = json!(e.home);
    world["regional_graph"]["sites"][si]["population"] =
        json!(i(&world["regional_graph"]["sites"][si]["population"]) + 1);
    world["regional_graph"]["sites"][si]["food_reserve"] =
        json!(i(&world["regional_graph"]["sites"][si]["food_reserve"]) + e.closing);
    world["regional_graph"]["sites"][si]["ledger_received"] =
        json!(i(&world["regional_graph"]["sites"][si]["ledger_received"]) + e.closing);
    crate::economy::food_support::record(
        &mut world["society"],
        &e.home,
        "returns",
        day,
        e.closing - e.loot_remaining,
    );
    crate::economy::food_support::record(
        &mut world["society"],
        &e.home,
        "delivered",
        day,
        e.loot_remaining,
    );
    e.returned += e.closing;
    e.returned_loot += e.loot_remaining;
    e.closing = 0;
    e.loot_remaining = 0;
    e.stage = "returned".into();
    world["regional_graph"]["groups"][gi]["provisions"] = json!(0);
    world["regional_graph"]["groups"][gi]["provision_batches"][&e.id] = json!(0);
    world["regional_graph"]["groups"][gi]["population"] = json!(0);
    world["regional_graph"]["groups"][gi]["status"] = json!("dissolved");
    Ok(())
}
pub(super) fn advance(world: &mut Value, state: &mut State, day: i64) -> Result<()> {
    let ids: Vec<_> = state.expeditions.keys().cloned().collect();
    for id in ids {
        let mut e = state.expeditions.remove(&id).unwrap();
        if e.stage == "returned" || (e.stage == "dead" && e.closing == 0) {
            state.expeditions.insert(id, e);
            continue;
        }
        let gi = group_index(world, &id)?;
        let action = aid(world, &e, "life", day);
        actions::claim_action(&mut world["regional_graph"], &action, day)?;
        let was_dead = e.stage == "dead";
        let spoiled = crate::economy::food_support::spoil_cargo(
            &mut world["regional_graph"]["groups"][gi],
            &mut e.cargo,
            day,
        );
        e.spoiled += spoiled;
        lost(&mut e, spoiled);
        let mut detail = json!({"spoiled":spoiled,"meal":0,"move":null});
        if e.stage != "dead" {
            let consumed = e.closing.min(1);
            e.consumed += consumed;
            lost(&mut e, consumed);
            world["regional_graph"]["groups"][gi]["provisions"] = json!(e.closing);
            world["regional_graph"]["groups"][gi]["provision_batches"][&id] = json!(e.closing);
            crate::residents::politics::meal(
                &mut world["society"],
                &id,
                day,
                1,
                consumed,
                &format!("history/{}", e.opening.receipt),
            );
            e.hunger = if consumed == 1 { 0 } else { e.hunger + 1 };
            detail["meal"] = json!(consumed);
            if e.hunger >= 3 {
                remove_person(
                    world,
                    &e.person,
                    day,
                    &format!("history/{}", e.opening.receipt),
                )?;
                e.stage = "dead".into();
            }
        }
        if ["outbound", "returning"].contains(&e.stage.as_str()) && day > e.departed_day {
            let here = s(&world["regional_graph"]["groups"][gi]["location"]).to_owned();
            if e.stage == "returning" && here == e.home {
                return_home(world, &mut e, day)?;
            } else {
                if e.index + 1 >= e.route.len() && e.stage == "returning" {
                    returning(world, state, &mut e)?;
                }
                if e.index + 1 < e.route.len() {
                    let from = e.route[e.index].clone();
                    let to = e.route[e.index + 1].clone();
                    let open = array(&world["regional_graph"]["roads"]).iter().any(|r| {
                        ((r["from"] == from && r["to"] == to)
                            || (r["from"] == to && r["to"] == from))
                            && i(&r["condition"]) > 0
                    });
                    if !open {
                        if e.stage == "outbound" {
                            returning(world, state, &mut e)?;
                        }
                        detail["move"] = json!({"outcome":"road_blocked","from":from,"to":to});
                    } else {
                        let person = &world["society"]["people"][&e.person];
                        let opts = BTreeMap::from([
                            (
                                "travel".into(),
                                decisions::weight(person, "neighbor_travel", "travel", 65),
                            ),
                            (
                                "wait".into(),
                                decisions::weight(person, "neighbor_wait", "wait", 10),
                            ),
                        ]);
                        if let Some(choice) = decisions::choose(
                            world,
                            &e.person,
                            &id,
                            day,
                            "border_travel",
                            &id,
                            opts,
                            json!({"from":from,"to":to,"remaining_days":e.remaining,"purpose":e.stage}),
                        )? {
                            if choice.decision["chosen"] == "travel"
                                && decisions::reserve(
                                    world,
                                    &e.person,
                                    &id,
                                    day,
                                    &action,
                                    "border_travel",
                                )
                            {
                                e.remaining -= 1;
                                if e.remaining <= 0 {
                                    e.index += 1;
                                    world["regional_graph"]["groups"][gi]["location"] = json!(to);
                                    world["regional_graph"]["groups"][gi]["route_index"] =
                                        json!(e.index);
                                    world["regional_graph"]["groups"][gi]["last_step_day"] =
                                        json!(day);
                                    crate::economy::commerce::record_traffic(
                                        world,
                                        "commerce",
                                        &from,
                                        &to,
                                        1,
                                        choice.receipt,
                                    );
                                    if e.index + 1 == e.route.len() {
                                        if e.stage == "outbound" {
                                            e.stage = "at_target".into();
                                            e.remaining = 0;
                                        } else {
                                            return_home(world, &mut e, day)?;
                                        }
                                    } else {
                                        e.remaining = i(&e.legs[e.index]["days"]);
                                    }
                                }
                            }
                            detail["move"] = serde_json::to_value(choice).unwrap();
                        }
                    }
                }
            }
        }
        let kind = if e.stage == "returned" {
            "border_return"
        } else if e.stage == "dead" && !was_dead {
            "border_death"
        } else {
            "border_day"
        };
        emit(world, &mut e, kind, detail, day, &action)?;
        state.expeditions.insert(id, e);
    }
    // Closed empty parties can leave the live graph; their people and durable
    // receipts remain. Keep a bounded recent detail window, never discard food.
    let mut closed: Vec<_> = state
        .expeditions
        .values()
        .filter(|e| ["returned", "dead"].contains(&e.stage.as_str()) && e.closing == 0)
        .map(|e| (e.last_day, e.id.clone()))
        .collect();
    closed.sort();
    let retired: Vec<_> = closed
        .into_iter()
        .take(state.expeditions.len().saturating_sub(64))
        .map(|(_, id)| id)
        .collect();
    for id in retired {
        state.expeditions.remove(&id);
        world["regional_graph"]["groups"]
            .as_array_mut()
            .unwrap()
            .retain(|g| g["id"] != id);
    }
    Ok(())
}
