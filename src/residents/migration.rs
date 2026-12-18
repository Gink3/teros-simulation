//! Unanimous household departure preparation and settlement withdrawal.
use super::{assets, integer, members, strv};
use serde_json::{json, Value};

fn relocation_opportunity(
    state: &Value,
    graph: &Value,
    party: &Value,
    home: &Value,
    day: i64,
) -> Option<Value> {
    if home["food_ecology"]["living"] == true {
        if let Some(intent) = opportunities::choice(state, graph, party, home, day) {
            return Some(intent);
        }
    }
    super::communities::consolidation(state, graph, party, home, day)
        .or_else(|| super::neighborhoods::relocation(state, graph, party, home, day))
}
fn pressure(site: &Value) -> String {
    let population = integer(&site["population"], 0);
    if population <= 0 {
        return String::new();
    }
    if integer(&site["housing_capacity"], 0) < population {
        return "insufficient housing".into();
    }
    if integer(&site["stress_days"], 0) >= 3 || integer(&site["condition"], 0) <= 20 {
        return "settlement distress".into();
    }
    if integer(&site["forage_rate"], 0) < population
        && integer(&site["forage_stock"], 0) + integer(&site["food_reserve"], 0) <= population * 14
        && integer(&site["food_reserve"], 0) < population * 4
    {
        return "local food supply running out".into();
    }
    String::new()
}
fn neighbors(plan: &Value, chunk: &Value) -> Vec<Value> {
    let (x, y) = (integer(&chunk[0], 0), integer(&chunk[1], 0));
    let cols = integer(&plan["chunk_grid"][0], 0);
    let rows = integer(&plan["chunk_grid"][1], 0);
    let mut out = vec![];
    for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
        let (nx, ny) = (x + dx, y + dy);
        let nx = if cols > 0 && crate::geography::wraps(plan) {
            nx.rem_euclid(cols)
        } else {
            nx
        };
        if nx < 0 || ny < 0 || nx >= cols || ny >= rows {
            continue;
        }
        let sector = &plan["chunks"][(ny * cols + nx) as usize];
        let impassable = if crate::geography::living(plan) {
            crate::geography::watershed::blocked(sector)
        } else {
            crate::util::array(&sector["biomes"])
                .iter()
                .any(|b| b == "ocean")
        };
        if !impassable {
            out.push(json!([nx, ny]));
        }
    }
    out
}
// Only a surveyed vacant neighbor can receive an outward charter.
fn charter(
    plan: &Value,
    graph: &Value,
    party: &Value,
    site: &Value,
    packs: &[Value],
) -> Option<Value> {
    let n = integer(&site["population"], 0);
    if n < 12
        || !matches!(strv(&site["status"]), "stable" | "growing")
        || integer(&site["food_reserve"], 0) < n * 7
        || site.get("overlord").is_some()
        || crate::util::array(&party["household_members"]).len() as i64 > n / 3
        || !crate::geography::living(plan)
    {
        return None;
    }
    neighbors(plan, &site["chunk"])
        .into_iter()
        .filter(|q| {
            let k = format!("{},{}", q[0], q[1]);
            party["known"][&k]["viable"] == true
                && !crate::util::array(&graph["sites"])
                    .iter()
                    .any(|v| v["kind"] == "settlement" && v["chunk"] == *q)
        })
        // Score the surveyed harvest, fresh water and construction stock.
        // A known infestation on the crossing can outweigh fertile soil.
        .max_by_key(|q| {
            let f = &party["known"][format!("{},{}", q[0], q[1])];
            let danger = crate::campaign::charters::danger(packs, q);
            integer(&f["food_rate"], 0) * 10
                + integer(&f["timber"], 0).min(24)
                + if f["water"] == true { 60 } else { 0 }
                - danger * 12
        })
}
fn target(plan: &Value, party: &Value) -> Value {
    let mut best = f64::NEG_INFINITY;
    let mut result = json!([]);
    for q in neighbors(plan, &party["chunk"]) {
        let k = format!("{},{}", q[0], q[1]);
        let known = &party["known"][&k];
        if !known.is_object() {
            continue;
        }
        let score = known["score"].as_f64().unwrap_or(0.0);
        if score > best {
            best = score;
            result = q;
        }
    }
    result
}
fn remember(state: &mut Value, d: Value) {
    let id = strv(&d["id"]).to_owned();
    if !state["decisions"].is_object() {
        state["decisions"] = json!({});
    }
    if !state["decision_order"].is_array() {
        state["decision_order"] = json!([]);
    }
    state["decisions"][&id] = d;
    state["decision_order"]
        .as_array_mut()
        .unwrap()
        .push(json!(id));
    while state["decision_order"].as_array().unwrap().len() > 2048 {
        let dropped = state["decision_order"].as_array_mut().unwrap().remove(0);
        if let Some(k) = dropped.as_str() {
            state["decisions"].as_object_mut().unwrap().remove(k);
        }
    }
}
fn record_decision(
    world: &mut Value,
    state: &mut Value,
    graph: &mut Value,
    decision: &Value,
    day: i64,
    chunk: Value,
) {
    std::mem::swap(&mut world["society"], state);
    std::mem::swap(&mut world["regional_graph"], graph);
    crate::history::record(
        world,
        if decision["consolidation"]["model"] == "reported_host_v1" {
            "migration"
        } else {
            "decision"
        },
        strv(&decision["chosen"]),
        strv(&decision["group_id"]),
        json!({"action_id":decision["id"],"decision":decision}),
        day,
        "household_review",
        chunk,
    );
    std::mem::swap(&mut world["regional_graph"], graph);
    std::mem::swap(&mut world["society"], state);
}
pub fn prepare(world: &mut Value, day: i64) -> Result<(), String> {
    if !world["society"]["frontier"].is_object() {
        return Ok(());
    }
    let mut state = world["society"].take();
    let mut graph = world["regional_graph"].take();
    if integer(&graph["simulation_day"], -2) != day - 1
        || integer(&state["frontier"]["labor_claims"]["day"], -1) == day
    {
        world["society"] = state;
        world["regional_graph"] = graph;
        return Ok(());
    }
    if integer(&state["labor"]["day"], -1) > day {
        world["society"] = state;
        world["regional_graph"] = graph;
        return Ok(());
    }
    if integer(&state["labor"]["day"], -1) < day || !state["labor"].is_object() {
        state["labor"] = json!({"version":1,"day":day,"claims":{},"actions":{}})
    }
    state["frontier"]["pending_departures"] = json!({});
    state["frontier"]["labor_claims"] = json!({"day":day,"people":{}});
    let mut ids: Vec<String> = state["frontier"]["parties"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    ids.sort();
    let mut sponsored = std::collections::BTreeSet::new();
    let corridors: std::collections::BTreeSet<_> = world["regional_armies"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .filter(|a| a["stage"] == "siege" && a["order"] == "evacuate")
        .map(|a| strv(&a["target"]).to_owned())
        .collect();
    for id in ids {
        let party = state["frontier"]["parties"][&id].clone();
        let evacuation = corridors.contains(strv(&party["settlement_id"]));
        if party["status"] != "established"
            || !evacuation
                && day - integer(&party["review_day"], integer(&party["last_day"], 0)) < 7
        {
            continue;
        }
        state["frontier"]["parties"][&id]["review_day"] = json!(day);
        let home = strv(&party["settlement_id"]);
        let site = graph["sites"]
            .as_array()
            .and_then(|a| a.iter().find(|s| strv(&s["id"]) == home))
            .cloned()
            .unwrap_or(Value::Null);
        let opportunity = relocation_opportunity(&state, &graph, &party, &site, day);
        let mut why = opportunity
            .as_ref()
            .map(|p| strv(&p["reason"]).to_owned())
            .unwrap_or_else(|| pressure(&site));
        if evacuation {
            why = "siege evacuation".to_owned();
        }
        if why.is_empty()
            && site["occupied_day"]
                .as_i64()
                .is_some_and(|start| (0..30).contains(&(day - start)))
        {
            why = "flee occupation".to_owned();
        }
        let expansion = if why.is_empty() && !sponsored.contains(home) {
            charter(
                &world["regional_plan"],
                &graph,
                &party,
                &site,
                crate::util::array(&world["infestations"]["packs"]),
            )
            .filter(|_| crate::campaign::districts::can_spare(&state, &site, &party, day))
        } else {
            None
        };
        if expansion.is_some() {
            why = "found a satellite settlement".into();
        }
        if site.is_null() || why.is_empty() {
            continue;
        }
        let roster: Vec<String> = party["household_members"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| {
                let p = &state["people"][strv(v)];
                (p["alive"] == true && strv(&p["location"]) == home).then(|| strv(v).to_owned())
            })
            .collect();
        let alive = party["household_members"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| state["people"][strv(v)]["alive"] == true)
            .count();
        if roster.is_empty() || roster.len() != alive {
            continue;
        }
        let adults: Vec<String> = roster
            .iter()
            .filter(|p| day - integer(&state["people"][*p]["born_day"], day) >= 16 * 365)
            .cloned()
            .collect();
        if adults.is_empty() {
            continue;
        }
        let target = opportunity
            .as_ref()
            .map(|p| p["target"].clone())
            .or(expansion.clone())
            .unwrap_or_else(|| target(&world["regional_plan"], &party));
        let mut target_ok = target.as_array().is_some_and(|a| !a.is_empty());
        if crate::geography::living(&world["regional_plan"]) && target_ok {
            let count = roster.len() as i64;
            let days = opportunity
                .as_ref()
                .and_then(|offer| offer["route"]["days"].as_i64())
                .unwrap_or_else(|| ordinary_duration(&world["regional_plan"]));
            target_ok = days <= 11
                && opportunities::provisions(&site, count) + integer(&party["food"], 0)
                    >= opportunities::required(count, days);
        }
        let action_id = format!(
            "{}/household-departure/{id}/day/{day}",
            strv(&graph["world"])
        );
        let mut votes = vec![];
        let mut accepted = target_ok;
        for pid in &adults {
            let person = state["people"][pid].clone();
            let leave = integer(&person["weights"]["migration"], 0).max(0);
            let stay = integer(&person["weights"]["wait"], 10).max(0);
            let counter = integer(&person["decision_counter"], 0);
            let draw = crate::geography::roll(
                integer(&state["seed"], 0),
                pid,
                &format!("{action_id}/{counter}"),
                (leave + stay).max(1) as usize,
            );
            let yes = leave > 0 && target_ok && (draw as i64) < leave;
            state["people"][pid]["decision_counter"] = json!(counter + 1);
            accepted &= yes;
            votes.push(json!({"person_id":pid,"person_name":person["name"],"chosen":if yes{"leave"}else{"stay"},"weights":{"leave":leave,"stay":stay}}));
        }

        let actor = state["people"][&adults[0]].clone();
        let mut d = json!({"id":action_id,"day":day,"action":"household_departure","accepted":accepted,"actor_id":adults[0],"actor_name":actor["name"],"group_id":id,"group_name":party["name"],"member_ids":roster,"adult_ids":adults,"rule":"unanimous adult agreement","options":{"leave":1,"stay":1},"chosen":if accepted{"leave"}else{"stay"},"reason":why,"votes":votes,"home":home,"known_target":target,"known_food":site["food_reserve"],"known_forage":site["forage_stock"],"known_forage_rate":site["forage_rate"],"known_population":site["population"],"known_housing":site["housing_capacity"],"known_condition":site["condition"]});
        if let Some(q) = expansion.as_ref() {
            let f = &party["known"][format!("{},{}", q[0], q[1])];
            d["survey"] = json!({"water":f["water"],"food_rate":f["food_rate"],"timber":f["timber"],"danger":crate::campaign::charters::danger(crate::util::array(&world["infestations"]["packs"]),q),"observed_day":f["observed_day"]});
        }
        if let Some(opportunity) = opportunity {
            if opportunity["model"] == "reported_host_v1" {
                d["known_stress_days"] = site["stress_days"].clone();
            }
            d["consolidation"] = opportunity;
        }
        remember(&mut state, d.clone());
        record_decision(
            world,
            &mut state,
            &mut graph,
            &d,
            day,
            site["chunk"].clone(),
        );
        if !accepted {
            continue;
        }
        if !super::reserve_labor_in_state(
            &mut state,
            day,
            &action_id,
            "household_packing",
            home,
            &adults,
        ) {
            continue;
        }
        if expansion.is_some() {
            sponsored.insert(home.to_owned());
        }
        let owned = assets::account(&state, home, &id);
        state["frontier"]["pending_departures"][&id] = json!({"action_id":action_id,"home":home,"members":roster,"adults":adults,"target":target,"assets":owned,"decision":d});
        for pid in &adults {
            state["frontier"]["labor_claims"]["people"][pid] = json!(action_id);
        }
    }
    world["society"] = state;
    world["regional_graph"] = graph;
    Ok(())
}
pub fn execute(world: &mut Value, day: i64) -> Result<(), String> {
    if !world["society"]["frontier"]["pending_departures"].is_object() {
        return Ok(());
    }
    let mut ids: Vec<String> = world["society"]["frontier"]["pending_departures"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    ids.sort();
    for id in ids {
        let proposal = world["society"]["frontier"]["pending_departures"][&id].clone();
        let result = commit(world, &id, &proposal, day);
        let cause = format!("decision/{}", strv(&proposal["action_id"]));
        let chunk = world["society"]["frontier"]["parties"][&id]["chunk"].clone();
        let mut details = json!({"action_id":proposal["action_id"],"effects":result});
        if crate::geography::living(&world["regional_plan"]) {
            details["decision"] = proposal["decision"].clone();
        }
        let receipt = crate::history::record(
            world,
            "household",
            strv(&result["outcome"]),
            &id,
            details,
            day,
            &cause,
            chunk,
        );
        if strv(&result["outcome"]) == "departed" {
            crate::actions::complete_action(
                &mut world["regional_graph"],
                strv(&proposal["action_id"]),
                receipt,
            );
        }
    }
    world["society"]["frontier"]["pending_departures"] = json!({});
    Ok(())
}

/// Validate the retained consent and reserved labor while a household departure is pending.
pub fn pending_errors(state: &Value, graph: &Value) -> Vec<String> {
    let Some(pending) = state["frontier"]["pending_departures"].as_object() else {
        return vec![];
    };
    if pending.is_empty() {
        return vec![];
    }
    let work = &graph["day_work"];
    if !work.is_object() || !crate::util::whole(&work["stage"], 1, 8) {
        return vec!["Household approval has no unfinished regional day".into()];
    }
    let day = integer(&work["day"], -1);
    let claims = &state["frontier"]["labor_claims"];
    if integer(&claims["day"], -1) != day || !claims["people"].is_object() || pending.len() > 128 {
        return vec!["Invalid pending household labor".into()];
    }
    for (id, p) in pending {
        if !state["frontier"]["parties"][id].is_object()
            || !p.is_object()
            || p.as_object().map_or(0, |m| m.len()) != 7
            || ![
                "action_id",
                "home",
                "members",
                "adults",
                "target",
                "assets",
                "decision",
            ]
            .iter()
            .all(|k| p.get(k).is_some())
        {
            return vec!["Invalid pending household departure".into()];
        }
        let action = format!(
            "{}/household-departure/{id}/day/{day}",
            strv(&graph["world"])
        );
        if strv(&p["action_id"]) != action
            || !p["home"].is_string()
            || !p["members"]
                .as_array()
                .is_some_and(|a| !a.is_empty() && a.len() <= 100000)
            || !p["adults"].as_array().is_some_and(|a| {
                !a.is_empty() && a.len() <= p["members"].as_array().map_or(0, |m| m.len())
            })
            || !p["target"].as_array().is_some_and(|a| {
                a.len() == 2
                    && crate::util::whole(&a[0], 0, integer(&graph["chunk_grid"][0], 0) - 1)
                    && crate::util::whole(&a[1], 0, integer(&graph["chunk_grid"][1], 0) - 1)
            })
        {
            return vec!["Invalid pending household inputs".into()];
        }
        if !p["assets"].as_object().is_some_and(|m| m.len() == 3)
            || !["axe", "timber", "tool_uses"]
                .iter()
                .all(|k| crate::util::whole(&p["assets"][*k], 0, 100_000_000))
        {
            return vec!["Invalid pending household property".into()];
        }
        let d = &p["decision"];
        if d.get("consolidation").is_some() {
            let party = &state["frontier"]["parties"][id];
            let home = crate::util::array(&graph["sites"])
                .iter()
                .find(|site| site["id"] == p["home"]);
            // Daily production/consumption can advance before the packing job.
            // Replay from the same observations, then recheck stocks at commit.
            if home
                .and_then(|home| {
                    if d["consolidation"]["model"] != "reported_host_v1" {
                        return relocation_opportunity(state, graph, party, home, day);
                    }
                    let mut opening = home.clone();
                    for (key, field) in [
                        ("food_reserve", "known_food"),
                        ("population", "known_population"),
                        ("forage_stock", "known_forage"),
                        ("condition", "known_condition"),
                        ("housing_capacity", "known_housing"),
                        ("stress_days", "known_stress_days"),
                    ] {
                        opening[key] = d[field].clone();
                    }
                    relocation_opportunity(state, graph, party, &opening, day)
                })
                .as_ref()
                != d.get("consolidation")
            {
                return vec!["Pending household consolidation lost its known host evidence".into()];
            }
        }

        let adults = crate::util::array(&p["adults"]);
        let members = crate::util::array(&p["members"]);
        if !d.is_object()
            || !crate::chronicle::decision_proof(d, day * crate::DAY)
            || !state["people"][strv(&adults[0])].is_object()
            || strv(&d["id"]) != action
            || strv(&d["action"]) != "household_departure"
            || strv(&d["chosen"]) != "leave"
            || strv(&d["actor_id"]) != strv(&adults[0])
            || strv(&d["actor_name"]) != strv(&state["people"][strv(&adults[0])]["name"])
            || strv(&d["group_name"]) != strv(&state["frontier"]["parties"][id]["name"])
        {
            return vec!["Invalid retained household decision".into()];
        }
        if state["decisions"]
            .get(&action)
            .is_some_and(|saved| !crate::util::same(saved, d))
        {
            return vec!["Pending household decision disagrees with retained consent".into()];
        }
        if d["accepted"] != true
            || integer(&d["day"], -1) != day
            || strv(&d["group_id"]) != id
            || strv(&d["home"]) != strv(&p["home"])
            || !crate::util::same(&d["member_ids"], &p["members"])
            || !crate::util::same(&d["adult_ids"], &p["adults"])
            || !crate::util::same(&d["known_target"], &p["target"])
            || !d["votes"]
                .as_array()
                .is_some_and(|a| a.len() == adults.len())
        {
            return vec!["Household packing has no recorded consent".into()];
        }
        let mut seen = std::collections::BTreeSet::new();
        for member in members {
            if !member.is_string()
                || !state["people"].get(strv(member)).is_some()
                || !seen.insert(strv(member).to_owned())
            {
                return vec!["Invalid departing household roster".into()];
            }
        }
        seen.clear();
        for (ix, adult) in adults.iter().enumerate() {
            let aid = strv(adult);
            let vote = &d["votes"][ix];
            if !adult.is_string()
                || !members.iter().any(|m| strv(m) == aid)
                || !seen.insert(aid.to_owned())
                || day - integer(&state["people"][aid]["born_day"], day) < 16 * 365
                || strv(&claims["people"][aid]) != action
                || strv(&state["labor"]["claims"][aid]) != action
                || strv(&vote["person_id"]) != aid
                || strv(&vote["chosen"]) != "leave"
                || strv(&vote["person_name"]) != strv(&state["people"][aid]["name"])
                || !crate::util::whole(&vote["weights"]["leave"], 1, 1_000_000)
                || !crate::util::whole(&vote["weights"]["stay"], 0, 1_000_000)
            {
                return vec!["Invalid pending household consent/labor".into()];
            }
        }
    }
    vec![]
}
fn ordinary_duration(plan: &Value) -> i64 {
    let width = plan["climate"]["width_km"].as_f64().unwrap_or(256.0);
    let cols = integer(&plan["chunk_grid"][0], 1).max(1) as f64;
    (width / cols / 25.0).ceil().max(1.0) as i64
}

fn commit(world: &mut Value, id: &str, p: &Value, day: i64) -> Value {
    if integer(&world["regional_graph"]["simulation_day"], -2) != day - 1 {
        return json!({"outcome":"stale_frontier"});
    }
    let home = strv(&p["home"]);
    let party = world["society"]["frontier"]["parties"][id].clone();
    let Some(si) = world["regional_graph"]["sites"]
        .as_array()
        .and_then(|a| a.iter().position(|s| strv(&s["id"]) == home))
    else {
        return json!({"outcome":"invalid_departure"});
    };
    let site = world["regional_graph"]["sites"][si].clone();
    let decision = &world["society"]["decisions"][strv(&p["action_id"])];
    if decision.get("consolidation").is_some()
        && relocation_opportunity(
            &world["society"],
            &world["regional_graph"],
            &party,
            &site,
            day,
        )
        .as_ref()
            != decision.get("consolidation")
    {
        return json!({"outcome":"stale_consolidation_evidence"});
    }

    let current_roster: Vec<String> = party["household_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let pid = strv(v);
            (world["society"]["people"][pid]["alive"] == true
                && strv(&world["society"]["people"][pid]["location"]) == home)
                .then(|| pid.to_owned())
        })
        .collect();
    let proposed_roster: Vec<String> = p["members"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| strv(v).to_owned())
        .collect();
    if party["status"] != "established"
        || strv(&party["settlement_id"]) != home
        || decision["accepted"] != true
        || strv(&decision["id"]) != strv(&p["action_id"])
        || integer(&decision["day"], -1) != day
        || strv(&decision["action"]) != "household_departure"
        || strv(&decision["home"]) != home
        || decision["member_ids"] != p["members"]
        || decision["adult_ids"] != p["adults"]
        || decision["known_target"] != p["target"]
        || current_roster != proposed_roster
        || assets::account(&world["society"], &home, id) != p["assets"]
    {
        return json!({"outcome":"stale_inputs"});
    }
    let site_roster = members(world, &home);
    if site_roster.len() as i64 != integer(&site["population"], 0)
        || world["society"]["sites"].get(&home).is_none()
    {
        return json!({"outcome":"inconsistent_source"});
    }
    let adults: Vec<String> = p["adults"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| strv(v).to_owned())
        .collect();
    if integer(&world["society"]["labor"]["day"], -1) != day
        || adults.iter().any(|pid| {
            strv(&world["society"]["labor"]["claims"][pid]) != strv(&p["action_id"])
                || strv(&world["society"]["frontier"]["labor_claims"]["people"][pid])
                    != strv(&p["action_id"])
        })
    {
        return json!({"outcome":"unreserved_labor"});
    }
    let staying: Vec<String> = site_roster
        .iter()
        .filter(|pid| !proposed_roster.contains(pid))
        .cloned()
        .collect();
    let staying_adults = staying
        .iter()
        .filter(|pid| day - integer(&world["society"]["people"][*pid]["born_day"], day) >= 16 * 365)
        .count();
    let staying_children = staying.len() - staying_adults;
    if staying_children > 0 && staying_adults == 0 {
        return json!({"outcome":"dependent_care_unresolved"});
    }
    let meal = site["food_action_window"].as_array().and_then(|a| a.last());
    if meal.map_or(true, |m| integer(&m["day"], -1) != day) {
        return json!({"outcome":"subsistence_pending"});
    }
    let target = p["target"].clone();
    let living = crate::geography::living(&world["regional_plan"]);
    if living && !crate::util::same(decision, &p["decision"]) {
        return json!({"outcome":"stale_inputs"});
    }
    let intent = &p["decision"]["consolidation"];
    let reported = living && intent["model"] == "reported_host_v1";
    let travel_days = if reported {
        integer(&intent["route"]["days"], 0)
    } else {
        ordinary_duration(&world["regional_plan"])
    };
    let count = proposed_roster.len() as i64;
    let provisions = if living {
        let supply = opportunities::provisions(&site, count);
        if !(1..=11).contains(&travel_days)
            || supply + integer(&party["food"], 0) < opportunities::required(count, travel_days)
        {
            return json!({"outcome":"insufficient_travel_provisions"});
        }
        supply.min((count * (travel_days + 6)).min(count * 14))
    } else {
        (count * 7).min(
            (integer(&site["food_reserve"], 0) - (integer(&site["population"], 0) - count) * 4)
                .max(0),
        )
    };
    if !reported
        && !neighbors(&world["regional_plan"], &site["chunk"])
            .iter()
            .any(|q| *q == target)
    {
        return json!({"outcome":"blocked_route"});
    }
    if crate::actions::claim_action(&mut world["regional_graph"], strv(&p["action_id"]), day)
        .is_err()
    {
        return json!({"outcome":"duplicate_action"});
    }
    let roster: Vec<String> = p["members"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| strv(v).to_owned())
        .collect();
    let stock = assets::withdraw(&mut world["society"], &home, id);
    let remaining = integer(&site["population"], 0) - roster.len() as i64;
    world["regional_graph"]["sites"][si]["food_reserve"] =
        json!(integer(&site["food_reserve"], 0) - provisions);
    world["regional_graph"]["sites"][si]["ledger_transferred"] =
        json!(integer(&site["ledger_transferred"], 0) + provisions);
    world["regional_graph"]["sites"][si]["population"] = json!(remaining);
    for pid in &roster {
        world["society"]["people"][pid]["location"] = json!(id);
    }
    {
        let r = &mut world["society"]["frontier"]["parties"][id];
        if !r["journey_history"].is_array() {
            r["journey_history"] = json!([]);
        }
        r["journey_history"].as_array_mut().unwrap().push(json!({"home":home,"departed_day":day,"leader":p["decision"]["actor_id"],"reason":p["decision"]["reason"],"target":target,"survey":p["decision"]["survey"],"project":party["project"],"members":roster,"action_id":p["action_id"]}));
        if reported {
            r["journey_history"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap()["opportunity"] = intent.clone();
        }
        r["journey"] = json!(integer(&party["journey"], 0) + 1);
        r["food"] = json!(integer(&party["food"], 0) + provisions);
        r["timber"] = json!(integer(&party["timber"], 0) + integer(&stock["timber"], 0));
        r["tools"] = json!({"axe":stock["axe"]});
        r["tool_uses"] = stock["tool_uses"].clone();
        for (f, v) in [
            ("received_food", provisions),
            ("received_timber", integer(&stock["timber"], 0)),
            ("received_axe", integer(&stock["axe"], 0)),
            ("received_tool_uses", integer(&stock["tool_uses"], 0)),
        ] {
            r["ledger"][f] = json!(integer(&party["ledger"][f], 0) + v);
        }
        r["ledger"]["labor"] = json!(
            integer(&party["ledger"]["labor"], 0)
                + p["adults"].as_array().map_or(0, |a| a.len() as i64)
        );
        r["project"] = json!({"reserved_timber":0,"labor":0,"completed":false});
        r["status"] = json!("searching");
        r["last_day"] = json!(day);
        r["review_day"] = json!(day);
        r["camp_day"] = json!(-1);
        r["chunk"] = site["chunk"].clone();
        r["avoid_chunk"] = site["chunk"].clone();
        r["avoid_until"] = json!(day + 14);
        r["fatigue"] = json!(1);
        let meal = site["food_action_window"].as_array().and_then(|a| a.last());
        r["hunger"] = json!(if meal
            .is_some_and(|m| integer(&m["food_consumed"], 0) < integer(&m["population"], 0))
        {
            1
        } else {
            0
        });
        r["travel"] = json!({"target":target,"remaining_days":travel_days});
    }
    if !world["regional_graph"]["sites"][si]["occupancy_history"].is_array() {
        world["regional_graph"]["sites"][si]["occupancy_history"] = json!([]);
    }
    world["regional_graph"]["sites"][si]["occupancy_history"].as_array_mut().unwrap().push(json!({"day":day,"kind":"household_departure","household_id":id,"members":roster,"action_id":p["action_id"]}));
    json!({"outcome":"departed","source":home,"source_name":site["name"],"people":roster,"food":provisions,"assets":stock,"target":target,"travel_days":travel_days,"source_population":remaining})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn satellite_requires_known_free_land_and_surplus() {
        let plan = json!({"chunk_grid":[2,1],"climate":{"landscape":"living_v3"},"chunks":[{},{"biomes":["woodland"],"dry_cells":8}]});
        let p = json!({"known":{"1,0":{"viable":true}}});
        let mut t = json!({"chunk":[0,0],"population":16,"status":"stable","food_reserve":120});
        assert_eq!(charter(&plan, &json!({}), &p, &t, &[]), Some(json!([1, 0])));
        assert!(charter(
            &plan,
            &json!({"sites":[{"chunk":[1,0],"kind":"settlement"}]}),
            &p,
            &t,
            &[]
        )
        .is_none());
        t["food_reserve"] = json!(1);
        assert!(charter(&plan, &json!({}), &p, &t, &[]).is_none());
    }
    #[test]
    fn charter_avoids_infested_crossing() {
        let plan = json!({"chunk_grid":[3,1],"climate":{"landscape":"living_v3"},"chunks":vec![json!({"biomes":["woodland"],"dry_cells":8});3]});
        let p = json!({"known":{"0,0":{"viable":true,"water":true,"food_rate":6},"2,0":{"viable":true,"water":true,"food_rate":5}}});
        let t = json!({"chunk":[1,0],"population":16,"status":"stable","food_reserve":120});
        assert_eq!(charter(&plan, &json!({}), &p, &t, &[]), Some(json!([0, 0])));
        assert_eq!(
            charter(
                &plan,
                &json!({}),
                &p,
                &t,
                &[json!({"chunk":[0,0],"population":4,"species":"troll"})]
            ),
            Some(json!([2, 0]))
        );
    }
    #[test]
    fn migration_pressure_uses_actual_housing_stress_condition_and_food_buffer() {
        let mut site = json!({"population":8,"housing_capacity":8,"stress_days":0,"condition":75,"forage_rate":8,"forage_stock":200,"food_reserve":50});
        assert_eq!(pressure(&site), "");
        site["housing_capacity"] = json!(7);
        assert_eq!(pressure(&site), "insufficient housing");
        site["housing_capacity"] = json!(8);
        site["stress_days"] = json!(3);
        assert_eq!(pressure(&site), "settlement distress");
        site["stress_days"] = json!(0);
        site["condition"] = json!(20);
        assert_eq!(pressure(&site), "settlement distress");
        site["condition"] = json!(75);
        site["forage_rate"] = json!(7);
        site["forage_stock"] = json!(0);
        site["food_reserve"] = json!(31);
        assert_eq!(pressure(&site), "local food supply running out");
    }
    #[test]
    fn household_migration_destinations_are_adjacent_non_ocean_chunks() {
        let plan = json!({"chunk_grid":[3,1],"chunks":[{"biomes":["grassland"]},{"biomes":["grassland"]},{"biomes":["ocean"]}]});
        assert_eq!(neighbors(&plan, &json!([0, 0])), vec![json!([1, 0])]);
        assert_eq!(neighbors(&plan, &json!([1, 0])), vec![json!([0, 0])]);
    }
}

mod opportunities;

/// Favor an application at the intended destination. Never add actions that
/// failed the local roster, reserve, host consent or capacity checks.
pub(super) fn prioritize_admission(party: &Value, day: i64, options: &mut Value) {
    let Some(trip) = crate::util::array(&party["journey_history"]).last() else {
        return;
    };
    let intent = &trip["opportunity"];
    if intent["model"] != "reported_host_v1"
        || party["chunk"] != intent["target"]
        || day > integer(&trip["departed_day"], 0) + integer(&intent["route"]["days"], 0) + 7
    {
        return;
    }
    for key in [
        "survey",
        "seek_admission",
        "enter_settlement",
        "wait_admission",
        "help_build",
    ] {
        if let Some(weight) = options.get_mut(key) {
            *weight = json!(integer(weight, 0).max(150));
        }
    }
}
