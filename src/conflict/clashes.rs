//! Named orders and finite, casualty-bearing local clashes.
use serde_json::{json, Value};

pub const LIMIT: usize = 256;
pub const CREW: usize = 32;

pub fn choice(actor: &Value, proposal: &Value, base: i64) -> i64 {
    let fallback = if crate::util::s(&proposal["kind"]) == "clash_order" {
        base / 10
    } else {
        base
    };
    actor["weights"]
        .get(crate::util::s(&proposal["kind"]))
        .map(crate::util::i)
        .unwrap_or(fallback)
        .max(0)
}

pub fn initialize(world: &mut Value, day: i64) -> Result<(), String> {
    let society = world.get_mut("society").ok_or("world has no society")?;
    if society["militia"].is_object() && society.get("clashes").is_none() {
        society["clashes"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"records":{},"rules":{"casualty_bps":2500},"origin":"named local hostile orders; no earlier battles inferred"});
    }
    Ok(())
}

pub fn strength(participants: &Value) -> i64 {
    crate::util::object(participants)
        .into_iter()
        .flat_map(|m| m.values())
        .map(|e| {
            let evidence = e.get("evidence").unwrap_or(e);
            25 + (crate::util::i(&evidence["vigor"][0]) + crate::util::i(&evidence["vigor"][1])) / 4
                + crate::util::i(&evidence["combat"]).min(10) * 3
        })
        .sum()
}

pub fn outcome(state: &Value, row: &Value, attack: &Value, defend: &Value) -> Value {
    let mut result = json!({"attacking":attack,"defending":defend,"casualties":[],"spent":[],"rolls":{},"outcome":if attack.as_object().map_or(true,|m|m.is_empty()){"no_attack"}else if defend.as_object().map_or(true,|m|m.is_empty()){"opponent_evaded"}else{"exchange"}});
    if attack.as_object().map_or(true, |m| m.is_empty())
        || defend.as_object().map_or(true, |m| m.is_empty())
    {
        return result;
    }
    let mut casualties = Vec::<String>::new();
    let mut spent = Vec::<String>::new();
    for side in ["attacking", "defending"] {
        let roster = result[side].clone();
        let mut people = crate::util::object(&roster)
            .into_iter()
            .flat_map(|m| m.keys().cloned())
            .collect::<Vec<_>>();
        people.sort();
        let draw = crate::geography::roll(
            crate::util::i(&state["seed"]),
            crate::util::s(&row["id"]),
            &format!("{side}/casualty"),
            10000,
        ) as i64;
        let pressure = crate::geography::roll(
            crate::util::i(&state["seed"]),
            crate::util::s(&row["id"]),
            &format!("{side}/pressure"),
            31,
        ) as i64
            * people.len() as i64;
        result["rolls"][side] = json!({"casualty":draw,"strength":strength(&roster)+pressure});
        if draw < crate::util::i(&row["rules"]["casualty_bps"]) {
            let victim = crate::geography::roll(
                crate::util::i(&state["seed"]),
                crate::util::s(&row["id"]),
                &format!("{side}/victim"),
                people.len(),
            );
            casualties.push(people[victim].clone());
        }
        for person in people {
            spent.push(crate::util::s(&roster[&person]["unit"]).to_owned());
        }
    }
    casualties.sort();
    spent.sort();
    result["casualties"] = json!(casualties);
    result["spent"] = json!(spent);
    let casualty_count = crate::util::array(&result["casualties"])
        .iter()
        .map(|v| crate::util::s(v))
        .collect::<std::collections::HashSet<_>>();
    let attackers = crate::util::object(attack).map_or(0, |m| {
        m.keys()
            .filter(|p| !casualty_count.contains(p.as_str()))
            .count()
    });
    let defenders = crate::util::object(defend).map_or(0, |m| {
        m.keys()
            .filter(|p| !casualty_count.contains(p.as_str()))
            .count()
    });
    let outcome = if attackers + defenders == 0 {
        "mutual_losses"
    } else if attackers == 0 {
        "defender_advantage"
    } else if defenders == 0 {
        "attacker_advantage"
    } else if crate::util::i(&result["rolls"]["attacking"]["strength"])
        > crate::util::i(&result["rolls"]["defending"]["strength"])
    {
        "attacker_advantage"
    } else if crate::util::i(&result["rolls"]["defending"]["strength"])
        > crate::util::i(&result["rolls"]["attacking"]["strength"])
    {
        "defender_advantage"
    } else {
        "even_exchange"
    };
    result["outcome"] = json!(outcome);
    result
}

pub fn ready(
    state: &Value,
    graph: &Value,
    call: &Value,
    day: i64,
    purpose: &str,
    exclude: &str,
) -> Value {
    let mut result = serde_json::Map::new();
    if !crate::conflict::militia::current(state, graph, call, day) {
        return Value::Object(result);
    }
    let site = crate::util::array(&graph["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == crate::util::s(&call["site"]));
    let Some(site) = site else {
        return Value::Object(result);
    };
    if crate::util::i(&site["food_reserve"]) < crate::util::i(&site["population"]) {
        return Value::Object(result);
    }
    let available = crate::residents::available_workers_in_state(
        state,
        crate::util::s(&call["site"]),
        day,
        purpose,
    );
    if let Some(records) = state["militia"]["records"].as_object() {
        let mut ids = records.keys().cloned().collect::<Vec<_>>();
        ids.sort();
        for id in ids {
            let row = &records[&id];
            let person = crate::util::s(&row["person_id"]);
            let resident = &state["people"][person];
            let meal = &resident["reproductive"]["food"];
            let duties = crate::util::array(&row["duties"]);
            let last = duties
                .last()
                .map(|v| crate::util::i(&v["day"]))
                .unwrap_or(-1);
            if crate::util::s(&row["call"]) != crate::util::s(&call["id"])
                || crate::util::s(&row["status"]) != "enlisted"
                || day > crate::util::i(&row["until_day"])
                || person == exclude
                || !available.iter().any(|v| v == person)
                || crate::util::i(&row["tool"]["axe"]) != 1
                || crate::util::i(&row["tool"]["uses"]) < 1
                || duties.is_empty()
                || last != day - 1
                || crate::util::i(&meal["day"]) != day - 1
                || meal["score"] != 100
                || crate::conflict::militia::allegiance(state, call, person, day)
                    != crate::util::s(&call["side"])
            {
                continue;
            }
            result.insert(id,json!({"lease":row,"name":resident["name"],"location":resident["location"],"alive":resident["alive"],"meal":meal,"vigor":resident["genes"]["vigor"],"combat":resident["skills"]["combat"]}));
            if result.len() == CREW {
                break;
            }
        }
    }
    Value::Object(result)
}

pub fn opponents(state: &Value, graph: &Value, call: &Value, day: i64) -> Vec<String> {
    let mut result = crate::util::object(&state["militia"]["calls"])
        .into_iter()
        .flat_map(|calls| calls.iter())
        .filter_map(|(id, other)| {
            (id != crate::util::s(&call["id"])
                && crate::util::s(&other["site"]) == crate::util::s(&call["site"])
                && crate::util::s(&other["contest"]) == crate::util::s(&call["contest"])
                && crate::util::s(&other["side"]) != crate::util::s(&call["side"])
                && crate::conflict::militia::current(state, graph, other, day))
            .then_some(id.clone())
        })
        .collect::<Vec<_>>();
    result.sort();
    result
}

pub fn propose(
    state: &Value,
    graph: &Value,
    kind: &str,
    person: &str,
    target: &str,
    day: i64,
) -> Value {
    if !state["clashes"].is_object()
        || !["clash_order", "clash_attack", "clash_defend"].contains(&kind)
        || crate::util::i(&graph["simulation_day"]) != day - 1
    {
        return json!({});
    }
    let actor = &state["people"][person];
    let place = crate::util::s(&actor["location"]);
    if actor.is_null()
        || actor["alive"] != true
        || day - crate::util::i(&actor["born_day"]) < 18 * 365
        || !crate::residents::available_workers_in_state(state, place, day, kind)
            .iter()
            .any(|v| v == person)
        || !state["institutions"].is_object()
    {
        return json!({});
    }
    let site = crate::util::array(&graph["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == place);
    let Some(site) = site else { return json!({}) };
    if site["kind"] != "settlement"
        || ["abandoned", "ruined"].contains(&crate::util::s(&site["status"]))
    {
        return json!({});
    }
    let mut p = json!({"day":day,"site":place,"place":place,"person_id":person,"workers":1,"eligible_workers":[person],"expected_person":{"weights":actor["weights"]},"kind":kind,"target":target,"action_id":format!("{}/clash/{kind}/{person}/{day}",crate::util::s(&state["world"]))});
    if kind == "clash_order" {
        let call = &state["militia"]["calls"][target];
        let record_count = crate::util::object(&state["clashes"]["records"]).map_or(0, |m| m.len());
        if call.is_null()
            || crate::util::s(&call["leader"]) != person
            || crate::util::s(&call["site"]) != place
            || !crate::conflict::militia::current(state, graph, call, day)
            || record_count >= LIMIT
        {
            return json!({});
        }
        if crate::util::object(&state["clashes"]["records"])
            .into_iter()
            .flat_map(|m| m.values())
            .any(|r| {
                crate::util::s(&r["contest"]) == crate::util::s(&call["contest"])
                    && (r["status"] == "open" || day - crate::util::i(&r["day"]) < 7)
            })
        {
            return json!({});
        }
        let attackers = ready(state, graph, call, day, "clash_attack", person);
        if attackers.as_object().map_or(true, |m| m.is_empty()) {
            return json!({});
        }
        let mut defend_id = String::new();
        let mut defenders = json!({});
        for opponent in opponents(state, graph, call, day) {
            let crew = ready(
                state,
                graph,
                &state["militia"]["calls"][&opponent],
                day,
                "clash_defend",
                "",
            );
            if !crew.as_object().map_or(true, |m| m.is_empty()) {
                defend_id = opponent;
                defenders = crew;
                break;
            }
        }
        if defend_id.is_empty() {
            return json!({});
        }
        p["attack"] = json!(target);
        p["attacker"] = call.clone();
        p["attackers"] = attackers;
        p["defend"] = json!(defend_id);
        p["defender"] = state["militia"]["calls"][&defend_id].clone();
        p["defenders"] = defenders;
        p["clash"] = json!(format!(
            "clash/{}",
            crate::util::i(&state["clashes"]["sequence"]) + 1
        ));
        p["sequence"] = state["clashes"]["sequence"].clone();
        p["rules"] = state["clashes"]["rules"].clone();
        p["station"] = json!({"population":site["population"],"food":site["food_reserve"],"controller":site["controller"],"office":state["institutions"]["polities"][crate::util::s(&call["polity"])]["leader_id"]});
    } else {
        let row = &state["clashes"]["records"][target];
        if row.is_null()
            || row["status"] != "open"
            || crate::util::i(&row["day"]) != day
            || crate::util::s(&row["site"]) != place
            || row["responses"].get(person).is_some()
        {
            return json!({});
        }
        let roster = if kind == "clash_attack" {
            &row["attackers"]
        } else {
            &row["defenders"]
        };
        let units = roster
            .as_object()
            .into_iter()
            .flat_map(|m| m.iter())
            .filter_map(|(id, e)| {
                (crate::util::s(&e["lease"]["person_id"]) == person).then_some(id.clone())
            })
            .collect::<Vec<_>>();
        if units.len() != 1 {
            return json!({});
        }
        let unit = &units[0];
        let call_id = if kind == "clash_attack" {
            crate::util::s(&row["attack"])
        } else {
            crate::util::s(&row["defend"])
        };
        let evidence = ready(
            state,
            graph,
            &state["militia"]["calls"][call_id],
            day,
            kind,
            "",
        )[unit]
            .clone();
        if evidence.is_null() {
            return json!({});
        }
        p["clash"] = json!(target);
        p["unit"] = json!(unit);
        p["attack"] = row["attack"].clone();
        p["defend"] = row["defend"].clone();
        p["evidence"] = evidence;
        p["order"] = row["opening"]["decision_id"].clone();
    }
    p["clash_context"] = json!({"clash":p["clash"],"attack":p["attack"],"defend":p["defend"],"unit":p["unit"],"order":p["order"],"evidence":p["evidence"],"attackers":p["attackers"],"defenders":p["defenders"],"station":p["station"],"rules":p["rules"]});
    p
}

pub fn commit(world: &mut Value, p: &Value) -> Result<Value, String> {
    let kind = crate::util::s(&p["kind"]);
    let person = crate::util::s(&p["person_id"]);
    let target = crate::util::s(&p["target"]);
    let day = crate::util::i(&p["day"]);
    let fresh = propose(
        &world["society"],
        &world["regional_graph"],
        kind,
        person,
        target,
        day,
    );
    if fresh.as_object().map_or(true, |m| m.is_empty()) || !crate::util::same(&fresh, p) {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    let failure = crate::actions::claim(world, p).err().unwrap_or_default();
    if !failure.is_empty() && (failure != "decision_declined" || kind == "clash_order") {
        return Ok(json!({"committed":false,"reason":failure}));
    }
    let action = crate::util::s(&p["action_id"]).to_owned();
    let decision = world["society"]["decisions"][&action].clone();
    let choice = if failure.is_empty() {
        "fight"
    } else {
        "decline"
    };
    let signature = json!({"person_id":person,"person_name":world["society"]["people"][person]["name"],"day":day,"choice":choice,"decision_id":action,"decision":decision});
    let row_id;
    if kind == "clash_order" {
        let root = &mut world["society"]["clashes"];
        root["sequence"] = json!(crate::util::i(&root["sequence"]) + 1);
        row_id = crate::util::s(&p["clash"]).to_owned();
        root["records"][&row_id] = json!({"id":row_id,"day":day,"site":p["place"],"contest":p["attacker"]["contest"],"attack":p["attack"],"defend":p["defend"],"attacker":p["attacker"],"defender":p["defender"],"attackers":p["attackers"],"defenders":p["defenders"],"opening":signature,"station":p["station"],"rules":p["rules"],"responses":{},"status":"open","result":{}});
    } else {
        row_id = target.to_owned();
        world["society"]["clashes"]["records"][&row_id]["responses"][person] =
            json!({"signature":signature,"unit":p["unit"],"kind":kind,"evidence":p["evidence"]});
    }
    let site = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == crate::util::s(&p["place"]))
        .cloned()
        .unwrap_or(Value::Null);
    let data = json!({"action_id":action,"clash_id":row_id,"signature":signature,"order":if kind=="clash_order"{world["society"]["clashes"]["records"][&row_id].clone()}else{json!({})},"participant":world["society"]["clashes"]["records"][&row_id]["responses"][person]});
    let receipt = crate::history::record(
        world,
        "conflict",
        kind,
        crate::util::s(&site["id"]),
        data,
        day,
        &format!("decision/{action}"),
        site["chunk"].clone(),
    );
    crate::actions::complete_action(&mut world["regional_graph"], &action, receipt);
    crate::residents::complete(world, &action, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt}))
}

/// Return structural checks for the persisted battle ledger. Detailed action
/// proof, casualty and recovery cross-checks are implemented with resolvers.
pub fn validate(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let Some(root) = state.get("clashes") else {
        return Vec::new();
    };
    let day = if world["regional_graph"]["day_work"].is_object() {
        crate::util::i(&world["regional_graph"]["day_work"]["day"])
    } else {
        crate::util::i(&world["regional_graph"]["simulation_day"])
    };
    if !root.is_object()
        || !crate::util::whole(&root["version"], 1, 1)
        || !crate::util::whole(&root["started_day"], 0, day)
        || !crate::util::whole(&root["last_day"], crate::util::i(&root["started_day"]), day)
        || !crate::util::whole(&root["sequence"], 0, LIMIT as i64)
        || !root["records"].is_object()
        || root["records"].as_object().map_or(usize::MAX, |m| m.len()) > LIMIT
        || !crate::util::whole(&root["rules"]["casualty_bps"], 0, 10_000)
        || !root["origin"].is_string()
        || !state["militia"].is_object()
    {
        return vec!["Invalid armed clash model".into()];
    }
    for (id, row) in root["records"].as_object().unwrap() {
        if !row.is_object()
            || ![
                "id",
                "day",
                "site",
                "contest",
                "attack",
                "defend",
                "attacker",
                "defender",
                "attackers",
                "defenders",
                "opening",
                "station",
                "rules",
                "responses",
                "status",
                "result",
            ]
            .iter()
            .all(|k| row.get(*k).is_some())
            || crate::util::s(&row["id"]) != id
            || !["open", "resolved"].contains(&crate::util::s(&row["status"]))
            || !crate::util::whole(&row["day"], crate::util::i(&root["started_day"]), day)
            || !state["sites"].get(crate::util::s(&row["site"])).is_some()
            || !state["militia"]["calls"]
                .get(crate::util::s(&row["attack"]))
                .is_some()
            || !state["militia"]["calls"]
                .get(crate::util::s(&row["defend"]))
                .is_some()
            || !row["attacker"].is_object()
            || !row["defender"].is_object()
            || !row["attackers"].is_object()
            || !row["defenders"].is_object()
            || row["attackers"].as_object().map_or(true, |m| m.is_empty())
            || row["defenders"].as_object().map_or(true, |m| m.is_empty())
            || row["attackers"].as_object().map_or(usize::MAX, |m| m.len()) > CREW
            || row["defenders"].as_object().map_or(usize::MAX, |m| m.len()) > CREW
            || !row["opening"].is_object()
            || !row["station"].is_object()
            || !row["responses"].is_object()
            || row["responses"].as_object().map_or(usize::MAX, |m| m.len()) > CREW * 2
            || !row["result"].is_object()
            || !crate::util::whole(&row["rules"]["casualty_bps"], 0, 10_000)
        {
            return vec![format!("Invalid ordered clash {id}")];
        }
        for side in [&row["attackers"], &row["defenders"]] {
            if side.as_object().unwrap().values().any(|entry| {
                !entry["lease"].is_object()
                    || crate::util::s(&entry["lease"]["status"]) != "enlisted"
            }) {
                return vec![format!("Clash {id} contains an invalid named participant")];
            }
        }
        if row["status"] == "resolved" && row["result"].as_object().map_or(true, |m| m.is_empty()) {
            return vec![format!("Resolved clash {id} has no casualty result")];
        }
        if row["status"] == "open" && row["result"].as_object().is_some_and(|m| !m.is_empty()) {
            return vec![format!("Unresolved clash {id} already has an outcome")];
        }
    }
    Vec::new()
}

pub fn run_stage(world: &mut Value, day: i64) -> Result<(), String> {
    while !process_job(world, day)? {}
    Ok(())
}

/// Perform one source-sized clash work item, retaining the cursor in day_work.
pub fn process_job(world: &mut Value, day: i64) -> Result<bool, String> {
    if !world["society"]["clashes"].is_object()
        || world["society"]["institutions"]["autonomous"] != true
        || crate::util::i(&world["society"]["clashes"]["last_day"]) >= day
    {
        return Ok(true);
    }
    if !world["regional_graph"]["day_work"]["clash_work"].is_object() {
        let mut ids = crate::util::keys(&world["society"]["militia"]["calls"]);
        ids.sort();
        world["regional_graph"]["day_work"]["clash_work"] =
            json!({"version":1,"serial":1,"phase":0,"index":0,"member":0,"roster":ids});
        return Ok(false);
    }
    let mut w = world["regional_graph"]["day_work"]["clash_work"].clone();
    w["serial"] = json!(crate::util::i(&w["serial"]) + 1);
    let phase = crate::util::i(&w["phase"]);
    let index = crate::util::i(&w["index"]) as usize;
    let member = crate::util::i(&w["member"]) as usize;
    let roster = crate::util::array(&w["roster"])
        .iter()
        .map(|v| crate::util::s(v).to_owned())
        .collect::<Vec<_>>();
    if phase == 0 {
        if index >= roster.len() {
            let mut ids = crate::util::keys(&world["society"]["clashes"]["records"]);
            ids.sort();
            w["phase"] = json!(1);
            w["index"] = json!(0);
            w["member"] = json!(0);
            w["roster"] = json!(ids)
        } else {
            let id = &roster[index];
            let person =
                crate::util::s(&world["society"]["militia"]["calls"][id]["leader"]).to_owned();
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                "clash_order",
                &person,
                id,
                day,
            );
            if !p.as_object().map_or(true, |m| m.is_empty()) {
                commit(world, &p)?;
            }
            w["index"] = json!(index + 1)
        }
    } else if phase == 1 {
        if index >= roster.len() {
            world["society"]["clashes"]["last_day"] = json!(day);
            world["regional_graph"]["day_work"]
                .as_object_mut()
                .map(|m| m.remove("clash_work"));
            return Ok(true);
        }
        let id = &roster[index];
        let row = world["society"]["clashes"]["records"][id].clone();
        if row["status"] != "open" {
            w["index"] = json!(index + 1);
            w["member"] = json!(0)
        } else {
            let mut people = std::collections::BTreeMap::<String, &str>::new();
            for (side, kind) in [
                (&row["attackers"], "clash_attack"),
                (&row["defenders"], "clash_defend"),
            ] {
                if let Some(entries) = side.as_object() {
                    for e in entries.values() {
                        people.insert(crate::util::s(&e["lease"]["person_id"]).to_owned(), kind);
                    }
                }
            }
            let ids = people.keys().cloned().collect::<Vec<_>>();
            if member < ids.len() {
                let person = &ids[member];
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    people[person],
                    person,
                    id,
                    day,
                );
                if !p.as_object().map_or(true, |m| m.is_empty()) {
                    commit(world, &p)?;
                }
                w["member"] = json!(member + 1)
            } else {
                resolve(world, id, day)?;
                w["index"] = json!(index + 1);
                w["member"] = json!(0)
            }
        }
    } else {
        return Err("Invalid clash work phase".into());
    }
    world["regional_graph"]["day_work"]["clash_work"] = w;
    Ok(false)
}

pub fn resolve(world: &mut Value, id: &str, day: i64) -> Result<bool, String> {
    let row = world["society"]["clashes"]["records"][id].clone();
    if row["status"] != "open" || crate::util::i(&row["day"]) != day {
        return Ok(false);
    }
    let mut attack = serde_json::Map::new();
    let mut defend = serde_json::Map::new();
    for (person, vote) in crate::util::object(&row["responses"])
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if vote["signature"]["choice"] != "fight" {
            continue;
        }
        let aid = crate::util::s(&vote["signature"]["decision_id"]);
        if world["society"]["labor"]["claims"][person] != aid {
            continue;
        }
        if vote["kind"] == "clash_attack" {
            attack.insert(person.clone(), vote.clone());
        } else if vote["kind"] == "clash_defend" {
            defend.insert(person.clone(), vote.clone());
        }
    }
    let mut result = outcome(
        &world["society"],
        &row,
        &Value::Object(attack),
        &Value::Object(defend),
    );
    let site_id = crate::util::s(&row["site"]).to_owned();
    let Some(si) = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|s| crate::util::s(&s["id"]) == site_id)
    else {
        return Err("clash station disappeared".into());
    };
    let before = json!({"population":world["regional_graph"]["sites"][si]["population"],"food":world["regional_graph"]["sites"][si]["food_reserve"],"controller":world["regional_graph"]["sites"][si]["controller"],"office":world["society"]["institutions"]["polities"][crate::util::s(&row["attacker"]["polity"])]["leader_id"]});
    for unit_id in crate::util::array(&result["spent"])
        .iter()
        .map(|v| crate::util::s(v).to_owned())
        .collect::<Vec<_>>()
    {
        let row_ids = crate::util::object(&world["society"]["militia"]["records"])
            .into_iter()
            .flat_map(|m| m.iter())
            .filter_map(|(k, v)| (crate::util::s(&v["id"]) == unit_id).then_some(k.clone()))
            .collect::<Vec<_>>();
        if let Some(unit) = row_ids.first() {
            let item = &mut world["society"]["militia"]["records"][unit];
            item["tool"]["uses"] = json!((crate::util::i(&item["tool"]["uses"]) - 1).max(0));
            item["clash_uses"] = json!(crate::util::i(&item["clash_uses"]) + 1);
            let site = crate::util::s(&item["site"]).to_owned();
            let household = crate::util::s(&item["household"]).to_owned();
            if world["society"]["militia"]["ledger"][&site][&household].is_null() {
                world["society"]["militia"]["ledger"][&site][&household] = json!({"axes_lent":0,"axes_returned":0,"uses_lent":0,"uses_returned":0,"uses_spent":0});
            }
            world["society"]["militia"]["ledger"][&site][&household]["uses_spent"] = json!(
                crate::util::i(
                    &world["society"]["militia"]["ledger"][&site][&household]["uses_spent"]
                ) + 1
            );
        }
    }
    let mut names = serde_json::Map::new();
    let casualties = crate::util::array(&result["casualties"])
        .iter()
        .map(|v| crate::util::s(v).to_owned())
        .collect::<Vec<_>>();
    for person in &casualties {
        names.insert(
            person.clone(),
            world["society"]["people"][person]["name"].clone(),
        );
        world["society"]["people"][person]["alive"] = json!(false);
        world["society"]["people"][person]["died_day"] = json!(day);
        world["regional_graph"]["sites"][si]["population"] =
            json!((crate::util::i(&world["regional_graph"]["sites"][si]["population"]) - 1).max(0));
        if let Some(unit) = world["society"]["militia"]["assignments"]
            .get(person)
            .and_then(Value::as_str)
            .map(str::to_owned)
        {
            world["society"]["militia"]["records"][&unit]["status"] = json!("fallen");
        }
    }
    result["before"] = before;
    result["after"] = json!({"population":world["regional_graph"]["sites"][si]["population"],"food":world["regional_graph"]["sites"][si]["food_reserve"],"controller":world["regional_graph"]["sites"][si]["controller"],"office":world["society"]["institutions"]["polities"][crate::util::s(&row["attacker"]["polity"])]["leader_id"]});
    result["names"] = Value::Object(names);
    let chunk = world["regional_graph"]["sites"][si]["chunk"].clone();
    let open_id = crate::util::s(&row["opening"]["decision_id"]).to_owned();
    world["society"]["clashes"]["records"][id]["result"] = result.clone();
    world["society"]["clashes"]["records"][id]["status"] = json!("resolved");
    let participants = result["attacking"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .chain(
            result["defending"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.keys().cloned()),
        )
        .collect::<Vec<_>>();
    let receipt = crate::history::record(
        world,
        "conflict",
        "clash_resolved",
        &site_id,
        json!({"action_id":open_id,"clash":world["society"]["clashes"]["records"][id],"participants":participants,"casualties":result["names"],"control_changed":false,"property_seized":false}),
        day,
        &format!("decision/{open_id}"),
        chunk.clone(),
    );
    for person in casualties {
        crate::history::record(
            world,
            "population",
            "armed_casualty",
            &person,
            json!({"action_id":open_id,"person_id":person,"person_name":world["society"]["people"][&person]["name"],"clash_id":id,"source":"actual ordered local armed exchange"}),
            day,
            &format!("history/{receipt}"),
            chunk.clone(),
        );
    }
    Ok(true)
}
