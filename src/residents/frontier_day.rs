//! Source-faithful frontier patch regeneration, option generation and named choice.
use super::{frontier, integer, ruins, strv, survival};
use serde_json::{json, Map, Value};

fn key(chunk: &Value) -> String {
    format!("{},{}", chunk[0], chunk[1])
}
fn neighbors(plan: &Value, chunk: &Value) -> Vec<Value> {
    let x = integer(&chunk[0], 0);
    let y = integer(&chunk[1], 0);
    let cols = integer(&plan["chunk_grid"][0], 0);
    let rows = integer(&plan["chunk_grid"][1], 0);
    let mut out = vec![];
    for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
        let (nx, ny) = (x + dx, y + dy);
        if nx < 0 || ny < 0 || nx >= cols || ny >= rows {
            continue;
        }
        let biomes = &plan["chunks"][(ny * cols + nx) as usize]["biomes"];
        if !biomes
            .as_array()
            .is_some_and(|a| a.iter().any(|b| strv(b) == "ocean"))
        {
            out.push(json!([nx, ny]));
        }
    }
    out
}
pub fn patch(state: &mut Value, plan: &Value, chunk: &Value, day: i64, graph: &Value) -> Value {
    let id = key(chunk);
    if state["frontier"]["patches"].get(&id).is_none() {
        let x = integer(&chunk[0], 0) as usize;
        let y = integer(&chunk[1], 0) as usize;
        let mut facts = frontier::facts(plan, x, y);
        if ruins::site_index(graph, chunk).is_some() {
            facts["food_rate"] = json!(0);
            facts["timber"] = json!(0);
        } else if crate::economy::food_support::enabled(state) {
            let ecology = crate::economy::food_support::ecology(plan, x as i64, y as i64);
            facts["food_rate"] = ecology["renewal_rate"].clone();
        }
        let rate = integer(&facts["food_rate"], 0);
        let timber = integer(&facts["timber"], 0);
        let opening = rate * 20;
        state["frontier"]["patches"][&id] = json!({"food":opening,"capacity":opening,"timber":timber,"rate":rate,"last_day":day,"opening_food":opening,"opening_timber":timber,"regrown":0,"gathered_food":0,"gathered_timber":0});
    }
    let p = &mut state["frontier"]["patches"][&id];
    let regrown = (integer(&p["capacity"], 0) - integer(&p["food"], 0))
        .max(0)
        .min((day - integer(&p["last_day"], day)).max(0) * integer(&p["rate"], 0));
    p["food"] = json!(integer(&p["food"], 0) + regrown);
    p["regrown"] = json!(integer(&p["regrown"], 0) + regrown);
    p["last_day"] = json!(day);
    p.clone()
}
fn capable(state: &Value, workers: &[String], action: &str) -> Vec<String> {
    let skill = match action {
        "forage" => "foraging",
        "timber" => "woodcutting",
        "build" => "building",
        _ => return workers.to_vec(),
    };
    workers
        .iter()
        .filter(|id| integer(&state["people"][*id]["skills"][skill], 0) >= 1)
        .cloned()
        .collect()
}
fn occupied(state: &Value, graph: &Value, chunk: &Value, self_id: &str) -> bool {
    if graph["sites"].as_array().is_some_and(|sites| {
        sites.iter().any(|s| {
            s["kind"] == "settlement"
                && s["chunk"] == *chunk
                && strv(&s["frontier_claim"]) != self_id
        })
    }) {
        return true;
    }
    state["frontier"]["parties"]
        .as_object()
        .is_some_and(|parties| {
            parties
                .values()
                .any(|p| p["id"] != self_id && p["status"] == "camped" && p["chunk"] == *chunk)
        })
}
fn quote_timber(party: &Value) -> i64 {
    integer(&party["project"]["required_timber"], 4)
}
fn quote_labor(party: &Value) -> i64 {
    integer(&party["project"]["required_labor"], 8)
}
pub fn options(
    state: &Value,
    plan: &Value,
    graph: &Value,
    party: &Value,
    patch: &Value,
    population: i64,
    workers: &[String],
) -> Result<Value, String> {
    let mut o = json!({"rest":1});
    let chunk = &party["chunk"];
    let at = key(chunk);
    let known = &party["known"];
    let food = ruins::food_available(state, graph, party, patch);
    if food > 0
        && integer(&party["fatigue"], 0) < 6
        && !capable(state, workers, "forage").is_empty()
    {
        o["forage"] = json!(if integer(&party["food"], 0) < population * 3 {
            30
        } else {
            2
        });
    }
    if integer(&party["fatigue"], 0) >= 4 {
        o["rest"] = json!(20);
    }
    if party["travel"].as_object().is_some_and(|x| !x.is_empty()) {
        if integer(&party["fatigue"], 0) < 6 {
            o["travel"] = json!(20);
        }
        return Ok(o);
    }
    if known.get(&at).is_none() && integer(&party["fatigue"], 0) < 6 {
        o["survey"] = json!(30);
        return Ok(o);
    }
    if integer(&party["fatigue"], 0) < 6
        && integer(&party["last_day"], 0) - integer(&known[&at]["observed_day"], 0) >= 7
    {
        o["survey"] = json!(3);
    }
    if party["status"] == "camped" {
        if party.get("arrival_group").is_some() && occupied(state, graph, chunk, strv(&party["id"]))
        {
            o["abandon"] = json!(60);
            return Ok(o);
        }
        let site_id = strv(&party["project"]["site_id"]);
        let site = graph["sites"]
            .as_array()
            .and_then(|sites| sites.iter().find(|s| strv(&s["id"]) == site_id));
        let uses_ruin = !site_id.is_empty();
        let valid = !uses_ruin || ruins::project_valid(state, graph, party, population);
        let tool = integer(&party["tools"]["axe"], 0) > 0 && integer(&party["tool_uses"], 0) > 0;
        let wood = ruins::timber_available(state, graph, party, patch);
        if !valid {
            if site.is_some_and(|s| ruins::eligible(state, graph, party, s)) {
                o["reassess"] = json!(30);
            }
            o["abandon"] = json!(10);
            return Ok(o);
        }
        if integer(&party["project"]["reserved_timber"], 0) == 0
            && integer(&party["timber"], 0) < quote_timber(party)
            && wood > 0
            && tool
            && integer(&party["fatigue"], 0) < 6
            && !capable(state, workers, "timber").is_empty()
        {
            o["timber"] = json!(20);
        }
        if (integer(&party["timber"], 0) >= quote_timber(party)
            || integer(&party["project"]["reserved_timber"], 0) == quote_timber(party))
            && tool
            && integer(&party["fatigue"], 0) < 6
            && !capable(state, workers, "build").is_empty()
        {
            o["build"] = json!(25);
        }
        if !tool
            || (wood <= 0
                && integer(&party["timber"], 0) + integer(&party["project"]["reserved_timber"], 0)
                    < quote_timber(party))
            || (integer(&party["food"], 0) < population && food < population)
        {
            o["abandon"] = json!(10);
        }
        return Ok(o);
    }
    if party.get("arrival_group").is_some() {
        if let Some(site_idx) = ruins::site_index(graph, chunk) {
            let site = &graph["sites"][site_idx];
            if known[&at]["ruin"]["id"] != site["id"] && integer(&party["fatigue"], 0) < 6 {
                o["survey"] = json!(40);
            }
        }
    }
    if admission_available(state, graph, party) {
        return Err("frontier admission requests remain unported".into());
    }
    let avoid = &party["avoid_chunk"];
    let avoiding = avoid.as_array().is_some_and(|a| {
        a.len() == 2
            && *avoid == *chunk
            && integer(&party["last_day"], 0) < integer(&party["avoid_until"], 0)
    });
    if !avoiding {
        if known[&at]["viable"] == true && !occupied(state, graph, chunk, strv(&party["id"])) {
            o["claim"] = json!(20);
        }
        let site = ruins::site_index(graph, chunk).map(|i| &graph["sites"][i]);
        if !known[&at]["ruin"].is_null()
            && site.is_some_and(|s| ruins::eligible(state, graph, party, s))
            && known[&at]["water"] == true
        {
            o["claim_ruin"] = json!(24);
        }
    }
    if party.get("arrival_group").is_some() {
        let pending = &state["admissions"]["pending"][strv(&party["id"])];
        if !pending.is_null() {
            return Err(
                "frontier admission follow-through requires household_admissions port".into(),
            );
        }
        if let Some(site_idx) = ruins::site_index(graph, chunk) {
            let host = &graph["sites"][site_idx];
            if integer(&host["population"], 0) > 0 && integer(&party["hunger"], 0) < 2 {
                let owner = &state["frontier"]["parties"][strv(&host["owner_household"])];
                if owner["arrival_group"] == party["arrival_group"] {
                    o["rest"] = json!(integer(&o["rest"], 1).max(40));
                }
            }
        }
    }
    if integer(&party["fatigue"], 0) < 6 && !neighbors(plan, chunk).is_empty() {
        let same = party.get("arrival_group").is_some()
            && state["frontier"]["parties"]
                .as_object()
                .is_some_and(|parties| {
                    parties.values().any(|other| {
                        other["id"] != party["id"]
                            && other["arrival_group"] == party["arrival_group"]
                            && other["chunk"] == party["chunk"]
                            && other["status"] != "dissolved"
                    })
                });
        o["explore"] = json!(if same { 1 } else { 4 });
    }
    Ok(o)
}

fn admission_available(state: &Value, graph: &Value, party: &Value) -> bool {
    if !state["admissions"].is_object() || crate::util::i(&graph["day_work"]["version"]) < 7 {
        return false;
    }
    let id = strv(&party["id"]);
    let day = integer(&party["last_day"], 0);
    let at = key(&party["chunk"]);
    if !state["admissions"]["pending"][id].is_null()
        || party["status"] != "searching"
        || party["travel"].as_object().is_some_and(|m| !m.is_empty())
        || integer(&party["project"]["reserved_timber"], 0) > 0
        || integer(&party["project"]["labor"], 0) > 0
        || state["admissions"]["records"]
            .as_object()
            .map_or(0, |m| m.len())
            >= 256
        || day - integer(&party["admission_review_day"], -1000) < 7
    {
        return false;
    }
    let Some(si) = ruins::site_index(graph, &party["chunk"]) else {
        return false;
    };
    let site = &graph["sites"][si];
    if state["frontier"]["parties"][id]["known"][&at]["ruin"]["id"] != site["id"]
        || ["abandoned", "ruined"].contains(&strv(&site["status"]))
        || integer(&site["population"], 0) < 1
    {
        return false;
    }
    let roster = members(state, id);
    if roster.is_empty()
        || roster
            .iter()
            .any(|p| strv(&state["people"][p]["location"]) != id)
        || !roster
            .iter()
            .any(|p| day - integer(&state["people"][p]["born_day"], day) >= 16 * 365)
    {
        return false;
    }
    let mut has_host = false;
    if let Some(parties) = state["frontier"]["parties"].as_object() {
        for (hid, h) in parties {
            if h["status"] != "established" || strv(&h["settlement_id"]) != strv(&site["id"]) {
                continue;
            }
            let local = members(state, strv(&site["id"]));
            let own = h["household_members"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|pid| local.iter().any(|x| x == strv(pid)));
            if !own {
                continue;
            }
            if local.iter().any(|pid| {
                h["household_members"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| strv(x) == pid))
                    && day - integer(&state["people"][pid]["born_day"], day) >= 18 * 365
            }) {
                has_host = true;
                break;
            }
            let _ = hid;
        }
    }
    has_host
        && integer(&site["food_reserve"], 0) + integer(&party["food"], 0)
            >= (integer(&site["population"], 0) + roster.len() as i64) * 4
}
pub fn choose(
    state: &Value,
    plan: &Value,
    graph: &Value,
    party: &Value,
    patch: &Value,
    population: i64,
    adults: &[String],
    day: i64,
) -> Result<Value, String> {
    if adults.is_empty() {
        return Err("frontier choice requires an adult".into());
    }
    let opts = survival::prioritize(
        state,
        party,
        population,
        &options(state, plan, graph, party, patch, population, adults)?,
    );
    let seed = integer(&state["seed"], 0);
    let pid = strv(&party["id"]);
    let speaker =
        adults[crate::geography::roll(seed, pid, &format!("speaker/{day}"), adults.len())].clone();
    let actor = &state["people"][&speaker];
    let mut weighted = Map::new();
    let mut total = 0i64;
    let mut names: Vec<_> = opts
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    names.sort();
    for option in names {
        let category = match option.as_str() {
            "explore" | "travel" | "survey" | "abandon" => "travel",
            "claim" => "settle",
            "build" | "reassess" => "construction",
            "timber" | "forage" => "work",
            "rest" => "wait",
            "claim_ruin" => "reuse",
            "seek_admission" | "enter_settlement" => "settlement_join",
            "wait_admission" => "wait",
            _ => "work",
        };
        let fallback = if ["reuse", "settlement_join"].contains(&category) {
            integer(&actor["weights"]["settle"], 0)
        } else {
            0
        };
        let weight =
            integer(&actor["weights"][category], fallback).max(0) * integer(&opts[&option], 0);
        total += weight;
        weighted.insert(option, json!(weight));
    }
    let mut chosen = "rest".to_owned();
    if total > 0 {
        let counter = integer(&actor["decision_counter"], 0);
        let mut draw = crate::geography::roll(
            seed,
            &speaker,
            &format!("frontier/{day}/{counter}"),
            total as usize,
        ) as i64;
        for (action, w) in &weighted {
            draw -= integer(w, 0);
            if draw < 0 {
                chosen = action.clone();
                break;
            }
        }
    }
    Ok(
        json!({"speaker":speaker,"chosen":chosen,"crew":capable(state,adults,&chosen),"weighted":weighted}),
    )
}

/// Advance the mobile founding households for one source scheduler day.
/// Each household has its own finite patch, stores, labor, and action receipt.
pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if !world["society"]["frontier"]["parties"].is_object() {
        return Ok(());
    }
    let plan = world["regional_plan"].clone();
    let mut state = world["society"].take();
    let mut graph = world["regional_graph"].take();
    let result = advance_owned(world, &mut state, &plan, &mut graph, day);
    world["society"] = state;
    world["regional_graph"] = graph;
    result
}

fn advance_owned(
    history_world: &mut Value,
    state: &mut Value,
    plan: &Value,
    graph: &mut Value,
    day: i64,
) -> Result<(), String> {
    let mut ids: Vec<String> = state["frontier"]["parties"]
        .as_object()
        .map(|p| p.keys().cloned().collect())
        .unwrap_or_default();
    ids.sort();
    for id in ids {
        let party0 = state["frontier"]["parties"][&id].clone();
        if integer(&party0["last_day"], 0) >= day
            || ["established", "dissolved"].contains(&strv(&party0["status"]))
        {
            continue;
        }
        let roster = members(state, &id);
        state["frontier"]["parties"][&id]["last_day"] = json!(day);
        if roster.is_empty() {
            state["frontier"]["parties"][&id]["status"] = json!("dissolved");
            continue;
        }
        let adults: Vec<String> = roster
            .iter()
            .filter(|pid| day - integer(&state["people"][*pid]["born_day"], day) >= 16 * 365)
            .cloned()
            .collect();
        let survival_on = survival::enabled(state, graph);
        if !survival_on {
            consume_meal(
                history_world,
                state,
                graph,
                &id,
                day,
                None,
                &party0["chunk"],
            );
        }
        if adults.is_empty() {
            if survival_on {
                consume_meal(
                    history_world,
                    state,
                    graph,
                    &id,
                    day,
                    None,
                    &party0["chunk"],
                );
            }
            continue;
        }
        let chunk = party0["chunk"].clone();
        let patch = patch(state, plan, &chunk, day, graph);
        let mut forecast = party0.clone();
        if survival_on {
            forecast["food"] = json!(integer(&party0["food"], 0)
                .saturating_sub(roster.len() as i64)
                .max(0));
        }
        let choice = choose(
            state,
            plan,
            graph,
            if survival_on { &forecast } else { &party0 },
            &patch,
            roster.len() as i64,
            &adults,
            day,
        )?;
        let action_id = format!("{}/frontier/{}/day/{day}", strv(&graph["world"]), id);
        let speaker = strv(&choice["speaker"]).to_owned();
        let action = strv(&choice["chosen"]).to_owned();
        state["people"][&speaker]["decision_counter"] =
            json!(integer(&state["people"][&speaker]["decision_counter"], 0) + 1);
        let mut decision = json!({"id":action_id,"day":day,"action":action,"accepted":true,"actor_id":speaker,"actor_name":state["people"][&speaker]["name"],"group_id":id,"group_name":party0["name"],"member_ids":choice["crew"],"options":choice["weighted"],"chosen":action,"reason":"known sites, food need, fatigue, tools and finite work inputs","known":party0["known"],"choice_rule":"sorted_string_actions_v1"});
        if survival_on {
            let mut observed_party = party0.clone();
            observed_party["last_day"] = json!(day);
            decision["frontier_needs"] = survival::observe(
                state,
                graph,
                &observed_party,
                &patch,
                roster.len() as i64,
                roster.len() as i64,
                action == "forage",
            );
        }
        state["decisions"][&action_id] = decision.clone();
        let cause = format!("decision/{action_id}");
        std::mem::swap(&mut history_world["society"], state);
        std::mem::swap(&mut history_world["regional_graph"], graph);
        crate::history::record(
            history_world,
            "decision",
            &action,
            &id,
            json!({"action_id":action_id,"decision":decision}),
            day,
            &cause,
            chunk.clone(),
        );
        std::mem::swap(&mut history_world["regional_graph"], graph);
        std::mem::swap(&mut history_world["society"], state);
        if survival_on && action != "forage" {
            consume_meal(
                history_world,
                state,
                graph,
                &id,
                day,
                Some(&action_id),
                &chunk,
            );
        }
        let effects = execute(
            state,
            plan,
            graph,
            &id,
            &action,
            &choice["crew"],
            &patch,
            day,
            &action_id,
        )?;
        if survival_on && action == "forage" {
            record_effect(
                history_world,
                state,
                graph,
                &id,
                &action_id,
                &effects,
                day,
                &cause,
                &chunk,
            );
            consume_meal(
                history_world,
                state,
                graph,
                &id,
                day,
                Some(&action_id),
                &chunk,
            );
        } else {
            record_effect(
                history_world,
                state,
                graph,
                &id,
                &action_id,
                &effects,
                day,
                &cause,
                &chunk,
            );
        }
    }
    Ok(())
}

fn record_effect(
    world: &mut Value,
    state: &mut Value,
    graph: &mut Value,
    subject: &str,
    action_id: &str,
    effects: &Value,
    day: i64,
    cause: &str,
    chunk: &Value,
) {
    std::mem::swap(&mut world["society"], state);
    std::mem::swap(&mut world["regional_graph"], graph);
    let receipt = crate::history::record(
        world,
        "frontier",
        strv(&effects["outcome"]),
        subject,
        json!({"action_id":action_id,"effects":effects}),
        day,
        cause,
        chunk.clone(),
    );
    crate::actions::complete_action(&mut world["regional_graph"], action_id, receipt);
    std::mem::swap(&mut world["regional_graph"], graph);
    std::mem::swap(&mut world["society"], state);
}

fn consume_meal(
    history_world: &mut Value,
    state: &mut Value,
    graph: &mut Value,
    id: &str,
    day: i64,
    action_id: Option<&str>,
    chunk: &Value,
) {
    let living = members(state, id);
    if living.is_empty() {
        return;
    }
    let opening = integer(&state["frontier"]["parties"][id]["food"], 0);
    let consumed = opening.min(living.len() as i64);
    state["frontier"]["parties"][id]["food"] = json!(opening - consumed);
    state["frontier"]["parties"][id]["ledger"]["consumed_food"] = json!(
        integer(
            &state["frontier"]["parties"][id]["ledger"]["consumed_food"],
            0
        ) + consumed
    );
    super::politics::meal(
        state,
        id,
        day,
        consumed,
        living.len() as i64,
        &format!("frontier_subsistence/{id}/day/{day}"),
    );
    let hunger = if consumed < living.len() as i64 {
        integer(&state["frontier"]["parties"][id]["hunger"], 0) + 1
    } else {
        0
    };
    state["frontier"]["parties"][id]["hunger"] = json!(hunger);
    if hunger < 3 {
        return;
    }
    let victim = living.last().unwrap().clone();
    let mut data = json!({"person_id":victim,"person_name":state["people"][&victim]["name"],"reason":"three underfed days"});
    let cause = if let Some(action) = action_id {
        data["action_id"] = json!(action);
        data["meal"] = json!({"needed":living.len(),"opening_food":opening,"consumed":consumed,"closing_food":opening-consumed});
        format!("decision/{action}")
    } else {
        "frontier_subsistence".to_owned()
    };
    state["people"][&victim]["alive"] = json!(false);
    state["people"][&victim]["died_day"] = json!(day);
    std::mem::swap(&mut history_world["society"], state);
    std::mem::swap(&mut history_world["regional_graph"], graph);
    crate::history::record(
        history_world,
        "population",
        "frontier_starvation",
        id,
        data,
        day,
        &cause,
        chunk.clone(),
    );
    std::mem::swap(&mut history_world["regional_graph"], graph);
    std::mem::swap(&mut history_world["society"], state);
}

fn members(state: &Value, location: &str) -> Vec<String> {
    state["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
        .filter_map(|(id, p)| {
            (p["alive"] == true && strv(&p["location"]) == location).then_some(id.clone())
        })
        .collect()
}

fn forget_distant(memory: &mut Value, center: &Value, limit: usize) {
    let cx = integer(&center[0], 0);
    let cy = integer(&center[1], 0);
    while memory.as_object().is_some_and(|m| m.len() > limit) {
        let mut farthest: Option<(i64, String)> = None;
        for id in memory.as_object().into_iter().flat_map(|m| m.keys()) {
            let mut parts = id.split(',');
            let (Some(x), Some(y)) = (
                parts.next().and_then(|x| x.parse::<i64>().ok()),
                parts.next().and_then(|y| y.parse::<i64>().ok()),
            ) else {
                continue;
            };
            let distance = (x - cx).pow(2) + (y - cy).pow(2);
            if farthest
                .as_ref()
                .map_or(true, |(d, k)| distance > *d || distance == *d && id > k)
            {
                farthest = Some((distance, id.clone()));
            }
        }
        let Some((_, id)) = farthest else { break };
        if let Some(object) = memory.as_object_mut() {
            object.remove(&id);
        }
    }
}

fn execute(
    state: &mut Value,
    plan: &Value,
    graph: &mut Value,
    id: &str,
    action: &str,
    crew: &Value,
    patch: &Value,
    day: i64,
    action_id: &str,
) -> Result<Value, String> {
    let workers: Vec<String> = crew
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| strv(v).to_owned())
        .collect();
    let party = state["frontier"]["parties"][id].clone();
    let roster = members(state, id);
    let count = roster.len() as i64;
    let k = key(&party["chunk"]);
    let mut effects = json!({"outcome":action,"labor":0});
    crate::actions::claim_action(graph, action_id, day).map_err(|e| e.to_string())?;
    if action == "rest" {
        state["frontier"]["parties"][id]["fatigue"] =
            json!(integer(&party["fatigue"], 0).saturating_sub(2).max(0));
        return Ok(effects);
    }
    if ["seek_admission", "enter_settlement", "wait_admission"].contains(&action) {
        return Err("frontier admissions follow-through remains unported".into());
    }
    if survival::enabled(state, graph)
        && !super::reserve_labor_in_state(
            state,
            day,
            action_id,
            &format!("frontier_{action}"),
            id,
            &workers,
        )
    {
        return Err("workers_unavailable".into());
    }
    state["frontier"]["parties"][id]["fatigue"] = json!((integer(&party["fatigue"], 0) + 1).min(6));
    state["frontier"]["parties"][id]["ledger"]["labor"] =
        json!(integer(&party["ledger"]["labor"], 0) + workers.len() as i64);
    effects["labor"] = json!(workers.len());
    match action {
        "forage" => {
            let r = ruins::take_food(
                state,
                graph,
                id,
                workers.len() as i64
                    * if crate::economy::food_support::enabled(state) {
                        4
                    } else {
                        3
                    },
            );
            let n = integer(&r["quantity"], 0);
            state["frontier"]["parties"][id]["food"] = json!(integer(&party["food"], 0) + n);
            state["frontier"]["parties"][id]["ledger"]["gathered_food"] =
                json!(integer(&party["ledger"]["gathered_food"], 0) + n);
            effects["food"] = json!(n);
            effects["source"] = r["source"].clone();
        }
        "timber" => {
            let r = ruins::take_timber(state, graph, id, workers.len() as i64);
            let n = integer(&r["quantity"], 0);
            state["frontier"]["parties"][id]["timber"] = json!(integer(&party["timber"], 0) + n);
            state["frontier"]["parties"][id]["ledger"]["gathered_timber"] =
                json!(integer(&party["ledger"]["gathered_timber"], 0) + n);
            effects["timber"] = json!(n);
            effects["source"] = r["source"].clone();
        }
        "survey" => {
            let mut qs = vec![party["chunk"].clone()];
            qs.extend(neighbors(plan, &party["chunk"]));
            for q in &qs {
                let x = integer(&q[0], 0);
                let y = integer(&q[1], 0);
                let facts = frontier::facts(plan, x.max(0) as usize, y.max(0) as usize);
                let mut f = facts;
                f["observed_day"] = json!(day);
                f["ruin"] = ruins::observed(graph, q);
                let qk = key(q);
                state["frontier"]["parties"][id]["known"][&qk] = f;
            }
            state["frontier"]["parties"][id]["visited"][&k] = json!(true);
            forget_distant(
                &mut state["frontier"]["parties"][id]["known"],
                &party["chunk"],
                128,
            );
            forget_distant(
                &mut state["frontier"]["parties"][id]["visited"],
                &party["chunk"],
                256,
            );
            effects["inspected"] = json!(qs.len());
        }
        "claim" => {
            state["frontier"]["parties"][id]["status"] = json!("camped");
            state["frontier"]["parties"][id]["camp_day"] = json!(day);
            effects["outcome"] = json!("camp_established");
        }
        "claim_ruin" => {
            effects = ruins::claim(state, graph, id, day)?;
        }
        "reassess" => {
            let i = ruins::site_index(graph, &party["chunk"]).ok_or("ruin site missing")?;
            effects = ruins::reassess(
                &mut state["frontier"]["parties"][id],
                &graph["sites"][i],
                count,
            );
        }
        "abandon" => {
            effects = ruins::abandon(state, graph, id, day);
        }
        "explore" => {
            let ns = neighbors(plan, &party["chunk"]);
            let mut target: Option<Value> = None;
            let mut best = f64::NEG_INFINITY;
            for candidate in ns {
                let candidate_key = key(&candidate);
                let known = &party["known"][&candidate_key];
                let mut score = if party["visited"].get(&candidate_key).is_some() {
                    -100.0
                } else {
                    known["score"].as_f64().unwrap_or(0.0) + 40.0
                };
                if ["abandoned", "ruined"].contains(&strv(&known["ruin"]["status"])) {
                    score += 50.0;
                }
                if score > best {
                    best = score;
                    target = Some(candidate);
                }
            }
            if let Some(target) = target {
                let km = plan["climate"]["width_km"].as_f64().unwrap_or(256.0)
                    / integer(&plan["chunk_grid"][0], 1).max(1) as f64;
                let days = (km / 25.0).ceil().max(1.0) as i64;
                state["frontier"]["parties"][id]["travel"] =
                    json!({"target":target,"remaining_days":days});
                effects["target"] = target.clone();
                effects["travel_days"] = json!(days);
            }
        }
        "travel" => {
            let rem = integer(&party["travel"]["remaining_days"], 1) - 1;
            state["frontier"]["parties"][id]["ledger"]["travel_days"] =
                json!(integer(&party["ledger"]["travel_days"], 0) + 1);
            if rem <= 0 {
                state["frontier"]["parties"][id]["chunk"] = party["travel"]["target"].clone();
                state["frontier"]["parties"][id]["travel"] = json!({});
                effects["outcome"] = json!("arrived");
            } else {
                state["frontier"]["parties"][id]["travel"]["remaining_days"] = json!(rem);
            }
        }
        "build" => {
            if integer(&party["project"]["reserved_timber"], 0) == 0 {
                let need = quote_timber(&party);
                state["frontier"]["parties"][id]["timber"] =
                    json!(integer(&party["timber"], 0) - need);
                state["frontier"]["parties"][id]["project"]["reserved_timber"] = json!(need);
            }
            let need = quote_labor(&party);
            let labor = (workers.len() as i64).min(need - integer(&party["project"]["labor"], 0));
            state["frontier"]["parties"][id]["project"]["labor"] =
                json!(integer(&party["project"]["labor"], 0) + labor);
            state["frontier"]["parties"][id]["tool_uses"] =
                json!(integer(&party["tool_uses"], 0).saturating_sub(1));
            state["frontier"]["parties"][id]["ledger"]["tool_uses"] =
                json!(integer(&party["ledger"]["tool_uses"], 0) + 1);
            state["frontier"]["parties"][id]["ledger"]["construction_timber"] = json!(
                integer(&party["ledger"]["construction_timber"], 0)
                    + if integer(&party["project"]["reserved_timber"], 0) == 0 {
                        quote_timber(&party)
                    } else {
                        0
                    }
            );
            effects["construction_labor"] = json!(labor);
            if integer(&state["frontier"]["parties"][id]["project"]["labor"], 0) >= need {
                let roster = members(state, id);
                let site_id;
                let site_name;
                if !strv(&party["project"]["site_id"]).is_empty() {
                    let completed = ruins::complete(state, graph, id, &roster, day, action_id)?;
                    site_id = strv(&completed["site_id"]).to_owned();
                    site_name = completed["site_name"].clone();
                    effects = completed;
                } else {
                    let x = integer(&party["chunk"][0], 0) as usize;
                    let y = integer(&party["chunk"][1], 0) as usize;
                    let chunk =
                        &plan["chunks"][y * integer(&plan["chunk_grid"][0], 1) as usize + x];
                    let theme = crate::geography::names::theme(&json!({"biomes":chunk["biomes"]}));
                    let candidate = crate::geography::names::settlement(
                        integer(&state["seed"], 0),
                        &format!("settlement/{k}"),
                        theme,
                    );
                    let mut used = std::collections::BTreeSet::new();
                    for row in graph["sites"].as_array().into_iter().flatten() {
                        if let Some(n) = row["name"].as_str() {
                            used.insert(n.to_owned());
                        }
                    }
                    let name = crate::geography::names::unique(&candidate, &mut used);
                    let mut site = crate::geography::regional_graph::settlement_record(
                        plan,
                        x,
                        y,
                        roster.len() as i64,
                        &name,
                    );
                    site["founding_day"] = json!(day);
                    site["founder_ids"] = json!(roster);
                    site["structures"] = json!([{"kind":"lean_to","capacity":roster.len(),"labor":need,"timber":quote_timber(&party)}]);
                    site["food_workers"] = json!(roster.len());
                    site["food_reserve"] = json!(integer(&party["food"], 0));
                    if crate::economy::food_support::enabled(state) {
                        site["food_ecology"] =
                            crate::economy::food_support::ecology(plan, x as i64, y as i64);
                    }
                    site["forage_stock"] = patch["food"].clone();
                    site["forage_capacity"] = patch["capacity"].clone();
                    site["forage_rate"] = patch["rate"].clone();
                    site["forage_last_day"] = json!(day);
                    state["frontier"]["patches"][&k]["transferred_food"] = patch["food"].clone();
                    state["frontier"]["patches"][&k]["food"] = json!(0);
                    state["frontier"]["patches"][&k]["capacity"] = json!(0);
                    state["frontier"]["patches"][&k]["rate"] = json!(0);
                    state["frontier"]["patches"][&k]["transferred_timber"] =
                        patch["timber"].clone();
                    site_id = strv(&site["id"]).to_owned();
                    site_name = site["name"].clone();
                    state["sites"][&site_id] = json!({"name":site_name,"theme":theme,"tools":party["tools"],"tool_uses":party["tool_uses"],"timber":party["timber"],"founding_day":day,"standing_timber":patch["timber"]});
                    state["frontier"]["patches"][&k]["timber"] = json!(0);
                    graph["sites"]
                        .as_array_mut()
                        .ok_or("regional sites must be an array")?
                        .push(site);
                    effects = json!({"outcome":"settlement_founded","site_id":site_id,"site_name":site_name,"founder_ids":roster,"labor":workers.len()});
                }
                let party_now = state["frontier"]["parties"][id].clone();
                super::assets::deposit(state, &site_id, &party_now);
                for pid in &roster {
                    state["people"][pid]["location"] = json!(site_id);
                }
                let transferred_axe = integer(&party_now["tools"]["axe"], 0);
                let transferred_uses = integer(&party_now["tool_uses"], 0);
                let transferred_timber = integer(&party_now["timber"], 0);
                let transferred_food = integer(&party_now["food"], 0);
                let p = &mut state["frontier"]["parties"][id];
                p["ledger"]["transferred_axe"] =
                    json!(integer(&p["ledger"]["transferred_axe"], 0) + transferred_axe);
                p["ledger"]["transferred_tool_uses"] =
                    json!(integer(&p["ledger"]["transferred_tool_uses"], 0) + transferred_uses);
                p["ledger"]["transferred_timber"] =
                    json!(integer(&p["ledger"]["transferred_timber"], 0) + transferred_timber);
                p["ledger"]["transferred_food"] =
                    json!(integer(&p["ledger"]["transferred_food"], 0) + transferred_food);
                p["ledger"]["construction_timber"] =
                    json!(integer(&p["ledger"]["construction_timber"], 0) + 0);
                p["tools"] = json!({});
                p["tool_uses"] = json!(0);
                p["timber"] = json!(0);
                p["food"] = json!(0);
                p["project"]["reserved_timber"] = json!(0);
                p["project"]["completed"] = json!(true);
                p["status"] = json!("established");
                p["settlement_id"] = json!(site_id);
                p["review_day"] = json!(day);
                let _ = site_name;
            }
        }
        _ => return Err(format!("frontier action {action} remains unported")),
    }
    Ok(effects)
}
