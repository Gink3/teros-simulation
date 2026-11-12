use super::{expeditions, records::*};
use crate::{
    util::{array, i, s, same, whole},
    Result,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
fn rules(r: &Rules) -> bool {
    r.review_days >= 1
        && r.review_days <= 1_000_000
        && (1..=16).contains(&r.radius_chunks)
        && (1..=100).contains(&r.confrontation_heat)
        && (1..=100).contains(&r.coexist_cooling)
        && (1..=100).contains(&r.violence_threshold)
        && (0..=10000).contains(&r.casualty_bps)
        && (1..=1000).contains(&r.ration_capacity)
}
fn proof(world: &Value, p: &Proof, requests: &mut BTreeSet<i64>) -> Result<()> {
    let d = &p.decision;
    let day = i(&d["day"]);
    let now = i(&world["regional_graph"]["simulation_day"]);
    if !crate::chronicle::decision_proof(d, now * crate::DAY)
        || p.receipt <= 0
        || day > now
        || !whole(&json!(p.counter), 0, 1_000_000_000)
        || world["society"]["people"].get(s(&d["actor_id"])).is_none()
        || i(&world["society"]["people"][s(&d["actor_id"])]["decision_counter"]) <= p.counter
    {
        return Err("Invalid neighborhood decision identity or date".into());
    }
    let weights = d["options"]
        .as_object()
        .ok_or("Missing neighborhood choice weights")?;
    if weights.is_empty() || weights.len() > 4 || weights.values().any(|v| !whole(v, 0, 8_000_000))
    {
        return Err("Invalid neighborhood choice weights".into());
    }
    let total: i64 = weights.values().map(i).sum();
    if total <= 0 {
        return Err("Empty neighborhood choice".into());
    }
    let roll = crate::geography::roll(
        i(&world["society"]["seed"]),
        s(&d["actor_id"]),
        &format!("{}/{}", s(&d["id"]), p.counter),
        total as usize,
    ) as i64;
    let mut at = roll;
    let mut chosen = "wait";
    for (key, w) in weights {
        at -= i(w);
        if at < 0 {
            chosen = key;
            break;
        }
    }
    if roll != p.roll || d["chosen"] != chosen || d["accepted"] != (chosen != "wait") {
        return Err("Neighborhood choice differs from its stable draw".into());
    }
    requests.insert(p.receipt);
    Ok(())
}
fn event(e: &Event, now: i64, requests: &mut BTreeSet<i64>) -> Result<()> {
    if e.receipt <= 0
        || e.action_id.is_empty()
        || !(0..=now).contains(&e.day)
        || ![
            "border_departure",
            "border_encounter",
            "border_day",
            "border_return",
            "border_death",
        ]
        .contains(&e.kind.as_str())
    {
        return Err("Invalid border state receipt".into());
    }
    requests.insert(e.receipt);
    Ok(())
}
fn archive(world: &Value, ids: &BTreeSet<i64>) -> Result<BTreeMap<i64, Value>> {
    let history = &world["setting_history"];
    let blocks = array(&history["chronicle"]["blocks"]);
    let mut needed: BTreeMap<usize, Vec<i64>> = BTreeMap::new();
    for id in ids {
        let block = history["chronicle"]["index"][id.to_string()]
            .as_u64()
            .ok_or("Neighborhood receipt is not in durable history")? as usize;
        if block > blocks.len() {
            return Err("Neighborhood history block is missing".into());
        }
        needed.entry(block).or_default().push(*id);
    }
    let mut result = BTreeMap::new();
    for (block, ids) in needed {
        let decoded;
        let rows = if block < blocks.len() {
            decoded = crate::codec::decode(&blocks[block], 64)?;
            decoded.as_slice()
        } else {
            array(&history["chronicle"]["tail"])
        };
        for id in ids {
            let row = rows
                .iter()
                .find(|r| r["id"] == id)
                .ok_or("Neighborhood receipt disappeared")?;
            result.insert(id, row.clone());
        }
    }
    Ok(result)
}
fn bind_proof(p: &Proof, rows: &BTreeMap<i64, Value>) -> Result<()> {
    let row = rows.get(&p.receipt).ok_or("Missing neighborhood proof")?;
    if row["domain"] != "conflict"
        || row["kind"] != "neighborhood_choice"
        || row["at"] != i(&p.decision["day"]) * crate::DAY
        || !same(&row["data"]["decision"], &p.decision)
        || !same(&row["data"]["context"], &p.context)
        || row["data"]["counter"] != p.counter
        || row["data"]["roll"] != p.roll
    {
        return Err("Neighborhood decision differs from durable history".into());
    }
    Ok(())
}
fn bind_event(e: &Event, rows: &BTreeMap<i64, Value>) -> Result<()> {
    let row = rows.get(&e.receipt).ok_or("Missing border receipt")?;
    if row["domain"] != "group"
        || row["kind"] != e.kind
        || row["at"] != e.day * crate::DAY
        || row["data"]["action_id"] != e.action_id
        || !same(&row["data"]["state"], &e.state)
        || !same(&row["data"]["detail"], &e.detail)
    {
        return Err("Border state differs from durable history".into());
    }
    Ok(())
}
pub fn errors(world: &Value) -> Vec<String> {
    let raw = world["society"].get("neighborhoods");
    if raw.is_none() {
        return if world["generation_settings"]["social_friction"] == "neighbors_v1"
            || array(&world["regional_graph"]["groups"])
                .iter()
                .any(|g| g["kind"] == "border_party")
        {
            vec!["World lost its neighborhood policy".into()]
        } else {
            vec![]
        };
    }
    let result = (|| -> Result<()> {
        let state: State = serde_json::from_value(raw.unwrap().clone())
            .map_err(|e| format!("Invalid neighborhood state: {e}"))?;
        let now = i(&world["regional_graph"]["simulation_day"]);
        if state.version != 1
            || !rules(&state.rules)
            || !(0..=now).contains(&state.enabled_day)
            || !(state.enabled_day..=now).contains(&state.prepared_day)
            || !(state.enabled_day..=state.prepared_day).contains(&state.travel_day)
            || state.sequence < 0
            || state.sequence > 100_000_000
            || !same(
                &state.travel_model,
                &crate::economy::travel::policy(&world["regional_plan"], state.enabled_day, false),
            )
        {
            return Err("Invalid neighborhood policy or calendar".into());
        }
        if let Some(work) = world["regional_graph"].get("day_work") {
            if state.prepared_day != i(&work["day"])
                || state.travel_day
                    != if i(&work["stage"]) >= 15 {
                        i(&work["day"])
                    } else {
                        i(&work["day"]) - 1
                    }
            {
                return Err("Neighborhood progress differs from day cursor".into());
            }
        } else if state.prepared_day != now || state.travel_day != now {
            return Err("Neighborhood day did not finish".into());
        }
        let sites: BTreeSet<_> = array(&world["regional_graph"]["sites"])
            .iter()
            .map(|site| s(&site["id"]))
            .collect();
        let mut receipts = BTreeSet::new();
        let mut proofs = Vec::<Proof>::new();
        let mut events = Vec::<Event>::new();
        for (key, pair) in &state.pairs {
            if pair.a >= pair.b
                || *key != super::pair_key(&pair.a, &pair.b)
                || !sites.contains(pair.a.as_str())
                || !sites.contains(pair.b.as_str())
                || !(0..=100).contains(&pair.heat)
                || pair.last_day != i(&pair.latest.proof.decision["day"])
                || !rules(&pair.latest.rules)
                || pair.latest.proof.context["pair"] != json!([pair.a, pair.b])
                || pair.latest.proof.context["heat_before"] != pair.latest.heat_before
                || !same(
                    &pair.latest.proof.context["review_rules"],
                    &serde_json::to_value(&pair.latest.rules).unwrap(),
                )
            {
                return Err("Invalid neighborhood pair or review inputs".into());
            }
            let expected = match s(&pair.latest.proof.decision["chosen"]) {
                "confront" => {
                    (pair.latest.heat_before + pair.latest.rules.confrontation_heat).min(100)
                }
                "coexist" | "migrate" => {
                    (pair.latest.heat_before - pair.latest.rules.coexist_cooling).max(0)
                }
                _ => return Err("Unknown neighborhood review outcome".into()),
            };
            if pair.latest.heat_after != expected
                || pair.heat != expected
                || !(0..=100).contains(&pair.latest.heat_before)
            {
                return Err("Neighborhood heat has no chosen cause".into());
            }
            proof(world, &pair.latest.proof, &mut receipts)?;
            proofs.push(pair.latest.proof.clone());
        }
        for (household, offer) in &state.offers {
            if household != &offer.household
                || offer.day != i(&offer.proof.decision["day"])
                || offer.expires != offer.day + 60
                || offer.proof.decision["chosen"] != "migrate"
                || offer.proof.context["can_offer"] != true
                || offer.proof.context["home"] != offer.home
                || offer.proof.context["target"] != offer.target
                || !sites.contains(offer.home.as_str())
                || !sites.contains(offer.target.as_str())
                || world["society"]["frontier"]["parties"]
                    .get(household)
                    .is_none()
            {
                return Err("Invalid neighborhood relocation offer".into());
            }
            proof(world, &offer.proof, &mut receipts)?;
            proofs.push(offer.proof.clone());
        }
        for (id, e) in &state.expeditions {
            if *id != e.id
                || !rules(&e.rules)
                || !sites.contains(e.home.as_str())
                || !sites.contains(e.target.as_str())
                || e.home == e.target
                || !(state.enabled_day..=now).contains(&e.departed_day)
                || !(e.departed_day..=now).contains(&e.last_day)
                || !["outbound", "at_target", "returning", "returned", "dead"]
                    .contains(&e.stage.as_str())
                || [
                    e.loaded,
                    e.stolen,
                    e.loot_remaining,
                    e.returned_loot,
                    e.consumed,
                    e.spoiled,
                    e.returned,
                    e.closing,
                    e.hunger,
                    e.remaining,
                ]
                .iter()
                .any(|v| *v < 0)
                || e.loaded > e.rules.ration_capacity
                || e.closing > e.rules.ration_capacity
                || e.loot_remaining > e.closing
                || e.returned_loot > e.returned
                || e.loaded + e.stolen - e.consumed - e.spoiled - e.returned != e.closing
                || e.stolen < e.loot_remaining + e.returned_loot
                || e.route.is_empty()
                || e.route.len() > 32
                || e.legs.len() + 1 != e.route.len()
                || e.index >= e.route.len()
                || world["society"]["people"].get(&e.person).is_none()
                || e.opening.decision["actor_id"] != e.person
                || e.opening.decision["chosen"] != "confront"
                || !state.pairs.contains_key(&e.pair)
            {
                return Err("Invalid border party identity or finite ledger".into());
            }
            if e.opening.context["home"] != e.home
                || e.opening.context["target"] != e.target
                || e.opening.decision["group_id"] != e.home
                || e.opening.decision["day"] != e.departed_day
                || i(&e.opening.context["heat_before"]) + e.rules.confrontation_heat
                    < e.rules.violence_threshold
                || !same(
                    &e.opening.context["review_rules"],
                    &serde_json::to_value(&e.rules).unwrap(),
                )
            {
                return Err("Border deployment has no qualifying resident decision".into());
            }
            let departure = e
                .departure
                .as_ref()
                .ok_or("Border party lost departure evidence")?;
            event(departure, now, &mut receipts)?;
            let original = &departure.state;
            let days: i64 = array(&original["legs"])
                .iter()
                .map(|leg| i(&leg["days"]))
                .sum();
            if departure.kind != "border_departure"
                || departure.day != e.departed_day
                || original["loaded"] != e.loaded
                || original["route"][0] != e.home
                || array(&original["route"]).last() != Some(&json!(e.target))
                || e.loaded != days * 2 + 4
                || departure.detail["source_food_before"] != e.opening.context["home_food"]
                || departure.detail["source_population_before"]
                    != e.opening.context["home_population"]
                || e.loaded
                    > i(&departure.detail["source_food_before"])
                        / i(&departure.detail["source_population_before"]).max(1)
                || i(&departure.detail["source_food_after"])
                    != i(&departure.detail["source_food_before"]) - e.loaded
                || i(&departure.detail["source_population_after"])
                    != i(&departure.detail["source_population_before"]) - 1
                || i(&departure.detail["source_food_after"])
                    < i(&departure.detail["source_population_after"]) * 4
            {
                return Err("Border departure did not fund a finite return journey".into());
            }
            for (n, leg) in e.legs.iter().enumerate() {
                let road = crate::util::find(&world["regional_graph"]["roads"], s(&leg["id"]))
                    .ok_or("Border journey lost its road")?;
                if leg.as_object().map_or(0, |m| m.len()) != 6
                    || leg["from"] != e.route[n]
                    || leg["to"] != e.route[n + 1]
                    || !whole(&leg["condition"], 1, 100)
                    || !whole(&leg["metres"], 0, 100_000_000_000)
                    || i(&leg["days"])
                        != crate::economy::travel::days(
                            i(&leg["metres"]),
                            i(&leg["condition"]),
                            &state.travel_model,
                        )
                    || !((road["from"] == leg["from"] && road["to"] == leg["to"])
                        || (road["from"] == leg["to"] && road["to"] == leg["from"]))
                {
                    return Err("Invalid border route quotation".into());
                }
            }
            if e.remaining > e.legs.get(e.index).map_or(0, |leg| i(&leg["days"]))
                || (e.index + 1 < e.route.len() && e.remaining < 1)
            {
                return Err("Invalid border journey clock".into());
            }
            events.push(departure.clone());
            proof(world, &e.opening, &mut receipts)?;
            proofs.push(e.opening.clone());
            let latest = e
                .latest
                .as_ref()
                .ok_or("Border party has no state receipt")?;
            event(latest, now, &mut receipts)?;
            if latest.day != e.last_day || !same(&latest.state, &expeditions::snapshot(e)) {
                return Err("Border state differs from its last receipt".into());
            }
            events.push(latest.clone());
            if let Some(battle) = &e.battle {
                let battle: Event = serde_json::from_value(battle.clone())
                    .map_err(|_| "Invalid retained border encounter")?;
                event(&battle, now, &mut receipts)?;
                let attack: Proof = serde_json::from_value(battle.detail["attack"].clone())
                    .map_err(|_| "Invalid border attack choice")?;
                proof(world, &attack, &mut receipts)?;
                proofs.push(attack);
                if !battle.detail["defense"].is_null() {
                    let defense: Proof = serde_json::from_value(battle.detail["defense"].clone())
                        .map_err(|_| "Invalid border defense choice")?;
                    proof(world, &defense, &mut receipts)?;
                    proofs.push(defense);
                }
                let result = &battle.detail["result"];
                if result["outcome"] != "withdrawn" {
                    let expected = crate::conflict::clashes::outcome(
                        &world["society"],
                        &json!({"id":battle.action_id,"rules":{"casualty_bps":e.rules.casualty_bps}}),
                        &result["attacking"],
                        &result["defending"],
                    );
                    if !same(result, &expected) {
                        return Err(
                            "Border exchange differs from its participants and rolls".into()
                        );
                    }
                }
                events.push(battle);
            }
            let group = crate::util::find(&world["regional_graph"]["groups"], id)
                .ok_or("Border party lost its live graph row")?;
            let active = !["returned", "dead"].contains(&e.stage.as_str());
            if group["kind"] != "border_party"
                || group["source"] != e.home
                || i(&group["provisions"]) != e.closing
                || i(&group["provision_batches"][id]) != e.closing
                || i(&group["population"]) != if active { 1 } else { 0 }
                || (active
                    && (world["society"]["people"][&e.person]["alive"] != true
                        || world["society"]["people"][&e.person]["location"] != *id))
            {
                return Err("Border party census or supplies differ from its record".into());
            }
            if active
                && (group["route"] != json!(e.route)
                    || i(&group["route_index"]) != e.index as i64
                    || group["location"] != e.route[e.index])
            {
                return Err("Border party moved without its route".into());
            }
        }
        if array(&world["regional_graph"]["groups"])
            .iter()
            .any(|g| g["kind"] == "border_party" && !state.expeditions.contains_key(s(&g["id"])))
        {
            return Err("Border party has no expedition record".into());
        }
        let rows = archive(world, &receipts)?;
        for p in &proofs {
            bind_proof(p, &rows)?;
        }
        for e in &events {
            bind_event(e, &rows)?;
        }
        for (key, p) in world["society"]["people"]
            .as_object()
            .ok_or("Missing residents")?
        {
            for weight in [
                "neighbor_coexist",
                "neighbor_confront",
                "neighbor_migrate",
                "neighbor_attack",
                "neighbor_defend",
                "neighbor_withdraw",
                "neighbor_travel",
                "neighbor_wait",
            ] {
                if p["weights"]
                    .get(weight)
                    .is_some_and(|v| !whole(v, 0, 1_000_000))
                {
                    return Err(format!("Invalid neighborhood weight for {key}"));
                }
            }
        }
        Ok(())
    })();
    result.err().into_iter().collect()
}
