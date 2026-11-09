//! Named coordinator elections, private ballots, acceptance, and office history.
use super::{organizations, strv};
use serde_json::{json, Value};
const LIMIT: usize = 128;
const DEADLINE: i64 = 21;

fn electorate(state: &Value, m: &Value, day: i64) -> Vec<String> {
    let mut out: Vec<String> = m["members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let id = strv(v);
            (state["people"][id]["alive"] == true
                && day - crate::util::i(&state["people"][id]["born_day"]) >= 16 * 365)
                .then(|| id.to_owned())
        })
        .collect();
    out.sort();
    out
}
pub fn role_proof(movement: &Value) -> Option<Value> {
    let terms = movement["coordinator_terms"].as_array()?;
    let index = terms.len().checked_sub(1)?;
    let term = &terms[index];
    Some(json!({"index":index,"person_id":term["person_id"],"started_day":term["started_day"],"kind":term["kind"],"selection":term["selection"]}))
}
fn action(kind: &str, person: &str, day: i64, world: &str) -> String {
    let code = match kind {
        "coordinator_nominate" => "n",
        "coordinator_ballot" => "v",
        "coordinator_accept" => "a",
        _ => "?",
    };
    format!("{world}/coordinator/{code}/{person}/{day}")
}
fn base(state: &Value, graph: &Value, person: &str, day: i64, kind: &str) -> Value {
    if !state["association_leadership"].is_object() {
        return json!({});
    }
    super::organizations::base(state, graph, person, day, kind)
}

pub fn propose(
    state: &Value,
    graph: &Value,
    kind: &str,
    person: &str,
    target: &str,
    day: i64,
) -> Value {
    if ![
        "coordinator_nominate",
        "coordinator_ballot",
        "coordinator_accept",
    ]
    .contains(&kind)
    {
        return json!({});
    }
    let mut p = base(state, graph, person, day, kind);
    if p.as_object().map_or(true, |m| m.is_empty()) {
        return json!({});
    }
    p["target"] = json!(target);
    p["action_id"] = json!(action(kind, person, day, strv(&graph["world"])));
    let mut context =
        json!({"kind":kind,"person_id":person,"target":target,"day":day,"place":p["place"]});
    if kind == "coordinator_nominate" {
        let m = &state["organizations"]["movements"][target];
        let root = &state["association_leadership"];
        if m["status"] != "active"
            || !strv(&m["coordinator_id"]).is_empty()
            || !m["members"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| strv(v) == person))
            || m["coordinator_terms"].as_array().map_or(0, |a| a.len()) >= LIMIT
            || root["elections"].as_object().map_or(0, |m| m.len()) >= LIMIT
            || root["elections"].as_object().is_some_and(|e| {
                e.values()
                    .any(|v| v["status"] == "open" && v["movement"] == target)
            })
        {
            return json!({});
        }
        let voters = electorate(state, m, day);
        if voters.is_empty() {
            return json!({});
        }
        let mut admissions = serde_json::Map::new();
        for id in &voters {
            admissions.insert(id.clone(), m["admissions"][id].clone());
        }
        let required = voters.len() / 2 + 1;
        context["electorate"] = json!(voters);
        context["required"] = json!(required);
        context["admissions"] = Value::Object(admissions);
        context["nominee"] = json!(person);
    } else {
        let e = &state["association_leadership"]["elections"][target];
        let m = &state["organizations"]["movements"][strv(&e["movement"])];
        if e["status"] != "open"
            || day > crate::util::i(&e["expires"])
            || strv(&e["place"]) != strv(&p["place"])
            || m["status"] != "active"
            || !strv(&m["coordinator_id"]).is_empty()
            || !state["people"][strv(&e["nominee"])]["alive"]
                .as_bool()
                .unwrap_or(false)
            || !m["members"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| strv(v) == strv(&e["nominee"])))
            || electorate(state, m, day)
                != e["electorate"]
                    .as_array()
                    .unwrap_or(&vec![])
                    .iter()
                    .map(|v| strv(v).to_owned())
                    .collect::<Vec<_>>()
        {
            return json!({});
        }
        let voters: Vec<String> = e["electorate"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| strv(v).to_owned())
            .collect();
        if kind == "coordinator_ballot" {
            if !voters.contains(&person.to_owned()) || e["votes"].get(person).is_some() {
                return json!({});
            }
            let fit = organizations::fit(state, person, &m["program"]);
            let known = state["organizations"]["contacts"][person]
                .get(strv(&e["nominee"]))
                .is_some();
            let yes = crate::util::i(&state["people"][person]["weights"]["coordinator_support"])
                .max(if known { fit } else { fit - 15 })
                .max(0);
            let no = crate::util::i(&state["people"][person]["weights"]["coordinator_oppose"])
                .max(100 - fit + 15)
                .max(0);
            if yes + no <= 0 {
                return json!({});
            }
            context["ballot_weights"] = json!({"yes":yes,"no":no});
            context["known_candidate"] = json!(known);
        } else if person != strv(&e["nominee"])
            || e["votes"]
                .as_object()
                .map_or(0, |v| v.values().filter(|x| x["choice"] == "yes").count())
                < crate::util::i(&e["required"]) as usize
        {
            return json!({});
        }
        context["election"] = e["id"].clone();
        context["movement"] = e["movement"].clone();
        context["nominee"] = e["nominee"].clone();
        context["electorate"] = e["electorate"].clone();
        context["required"] = e["required"].clone();
        context["expected_election"] = e.clone();
        context["expected_office"] = json!({"coordinator":m["coordinator_id"],"terms":m["coordinator_terms"].as_array().map_or(0,|a|a.len()),"program":m["program"]});
    }
    p["leadership_context"] = context;
    p
}
fn signature(state: &Value, p: &Value, choice: &str) -> Value {
    json!({"person_id":p["person_id"],"person_name":state["people"][strv(&p["person_id"])]["name"],"day":p["day"],"choice":choice,"decision_id":p["action_id"],"decision":state["decisions"][strv(&p["action_id"])]})
}
fn record(world: &mut Value, p: &Value, kind: &str, subject: &str, data: Value) -> i64 {
    let receipt = crate::history::record(
        world,
        "politics",
        kind,
        subject,
        data,
        crate::util::i(&p["day"]),
        &format!("decision/{}", strv(&p["action_id"])),
        json!([]),
    );
    crate::actions::complete_action(&mut world["regional_graph"], strv(&p["action_id"]), receipt);
    crate::residents::complete(world, strv(&p["action_id"]), receipt).ok();
    receipt
}
pub fn commit(world: &mut Value, p: &Value) -> Result<Value, String> {
    let current = propose(
        &world["society"],
        &world["regional_graph"],
        strv(&p["kind"]),
        strv(&p["person_id"]),
        strv(&p["target"]),
        crate::util::i(&p["day"]),
    );
    if current != *p {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    crate::actions::claim(world, p)?;
    let kind = strv(&p["kind"]);
    let target = strv(&p["target"]);
    let person = strv(&p["person_id"]);
    let mut state = world["society"].take();
    let mut graph = world["regional_graph"].take();
    let mid = strv(&p["leadership_context"]["movement"]).to_owned();
    match kind {
        "coordinator_nominate" => {
            state["association_leadership"]["sequence"] =
                json!(crate::util::i(&state["association_leadership"]["sequence"]) + 1);
            let id = format!(
                "coordinator-election/{}",
                crate::util::i(&state["association_leadership"]["sequence"])
            );
            let sig = signature(&state, p, "yes");
            let ctx = &p["leadership_context"];
            let voters = ctx["electorate"].clone();
            let mut votes = serde_json::Map::new();
            votes.insert(person.to_owned(), sig.clone());
            state["association_leadership"]["elections"][&id] = json!({"id":id,"movement":target,"place":p["place"],"nominee":person,"nominee_name":state["people"][person]["name"],"electorate":voters,"admissions":ctx["admissions"],"required":ctx["required"],"issued_day":p["day"],"expires":crate::util::i(&p["day"])+DEADLINE,"status":"open","closed_day":-1,"nomination":sig,"votes":votes,"acceptance":{}});
            let data = json!({"election":state["association_leadership"]["elections"][&id],"notice":"public nomination at the recorded meeting place; remote members do not vote remotely"});
            world["society"] = state;
            world["regional_graph"] = graph;
            let r = record(world, p, "coordinator_election_opened", &target, data);
            Ok(json!({"committed":true,"receipt":r}))
        }
        "coordinator_ballot" => {
            let weights = &p["leadership_context"]["ballot_weights"];
            let total = crate::util::i(&weights["yes"]) + crate::util::i(&weights["no"]);
            let draw = crate::geography::roll(
                crate::util::i(&state["seed"]),
                strv(&p["action_id"]),
                "coordinator_ballot",
                total.max(1) as usize,
            ) as i64;
            let mut sig = signature(
                &state,
                p,
                if draw < crate::util::i(&weights["yes"]) {
                    "yes"
                } else {
                    "no"
                },
            );
            sig["weights"] = weights.clone();
            sig["draw"] = json!(draw);
            state["association_leadership"]["elections"][target]["votes"][person] = sig.clone();
            let election = state["association_leadership"]["elections"][target].clone();
            world["society"] = state;
            world["regional_graph"] = graph;
            let r = record(
                world,
                p,
                "coordinator_ballot_cast",
                &mid,
                json!({"election_id":target,"ballot":sig}),
            );
            let _ = election;
            Ok(json!({"committed":true,"receipt":r}))
        }
        "coordinator_accept" => {
            let e = state["association_leadership"]["elections"][target].clone();
            state["association_leadership"]["elections"][target]["status"] = json!("elected");
            state["association_leadership"]["elections"][target]["closed_day"] = p["day"].clone();
            state["association_leadership"]["elections"][target]["acceptance"] =
                signature(&state, p, "accept");
            state["organizations"]["movements"][&mid]["coordinator_id"] = json!(person);
            let selection = state["association_leadership"]["elections"][target].clone();
            state["organizations"]["movements"][&mid]["coordinator_terms"].as_array_mut().ok_or("Invalid coordinator terms")?.push(json!({"person_id":person,"started_day":p["day"],"ended_day":-1,"kind":"election","selection":selection}));
            let name = state["people"][person]["name"].clone();
            world["society"] = state;
            world["regional_graph"] = graph;
            let r = record(
                world,
                p,
                "coordinator_elected",
                &mid,
                json!({"election":e,"coordinator_id":person,"coordinator_name":name}),
            );
            Ok(json!({"committed":true,"receipt":r}))
        }
        _ => {
            world["society"] = state;
            world["regional_graph"] = graph;
            Err("Invalid coordinator action".into())
        }
    }
}
pub fn vacate(state: &mut Value, m: &mut Value, day: i64) {
    if !m["coordinator_terms"]
        .as_array()
        .is_some_and(|a| !a.is_empty())
    {
        return;
    }
    let i = m["coordinator_terms"].as_array().unwrap().len() - 1;
    if crate::util::i(&m["coordinator_terms"][i]["ended_day"]) < 0 {
        m["coordinator_terms"][i]["ended_day"] = json!(day);
    }
    let _ = state;
}
pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if !world["society"]["association_leadership"].is_object() {
        return Ok(());
    }
    let mut ids: Vec<String> = world["society"]["association_leadership"]["elections"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    ids.sort();
    for id in &ids {
        let e = world["society"]["association_leadership"]["elections"][id].clone();
        if e["status"] != "open" {
            continue;
        }
        let m = world["society"]["organizations"]["movements"][strv(&e["movement"])].clone();
        let voters = electorate(&world["society"], &m, day);
        let current = m["status"] == "active"
            && strv(&m["coordinator_id"]).is_empty()
            && world["society"]["people"][strv(&e["nominee"])]["alive"] == true
            && e["electorate"].as_array().is_some_and(|a| {
                a.iter().map(|v| strv(v).to_owned()).collect::<Vec<_>>() == voters
            });
        if !current
            || day > crate::util::i(&e["expires"])
            || e["votes"].as_object().map_or(0, |m| m.len()) == voters.len()
                && e["votes"]
                    .as_object()
                    .map_or(0, |m| m.values().filter(|v| v["choice"] == "yes").count())
                    < crate::util::i(&e["required"]) as usize
        {
            world["society"]["association_leadership"]["elections"][id]["status"] =
                json!(if !current {
                    "void"
                } else if day > crate::util::i(&e["expires"]) {
                    "expired"
                } else {
                    "rejected"
                });
            world["society"]["association_leadership"]["elections"][id]["closed_day"] = json!(day);
        }
    }
    let mut ids: Vec<String> = world["society"]["association_leadership"]["elections"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    ids.sort();
    for id in ids {
        let e = world["society"]["association_leadership"]["elections"][&id].clone();
        if e["status"] != "open" {
            continue;
        }
        for voter in e["electorate"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| strv(v).to_owned())
            .collect::<Vec<_>>()
        {
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                "coordinator_ballot",
                &voter,
                &id,
                day,
            );
            if !p.is_null() && !p.as_object().is_some_and(|m| m.is_empty()) {
                let _ = commit(world, &p)?;
            }
        }
        let e = world["society"]["association_leadership"]["elections"][&id].clone();
        let yes = e["votes"]
            .as_object()
            .map_or(0, |m| m.values().filter(|v| v["choice"] == "yes").count());
        if yes >= crate::util::i(&e["required"]) as usize {
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                "coordinator_accept",
                strv(&e["nominee"]),
                &id,
                day,
            );
            if !p.is_null() && !p.as_object().is_some_and(|m| m.is_empty()) {
                let _ = commit(world, &p)?;
            }
        }
    }
    let mut mids: Vec<String> = world["society"]["organizations"]["movements"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    mids.sort();
    for mid in mids {
        let m = world["society"]["organizations"]["movements"][&mid].clone();
        if m["status"] != "active"
            || !strv(&m["coordinator_id"]).is_empty()
            || crate::geography::roll(
                crate::util::i(&world["society"]["seed"]),
                &mid,
                "coordinator_review",
                7,
            ) as i64
                != day.rem_euclid(7)
        {
            continue;
        }
        for nominee in electorate(&world["society"], &m, day) {
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                "coordinator_nominate",
                &nominee,
                &mid,
                day,
            );
            if !p.is_null() && !p.as_object().is_some_and(|m| m.is_empty()) {
                let _ = commit(world, &p)?;
                break;
            }
        }
    }
    world["society"]["association_leadership"]["last_day"] = json!(day);
    Ok(())
}
