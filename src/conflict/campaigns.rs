//! Continuing civic campaign agreements (source: `resident_campaigns.gd` and
//! `resident_campaign_day.gd`).
use serde_json::{json, Value};
#[path = "campaign_actions.rs"]
mod action;
pub use action::{commit, propose};

pub const LIMIT: usize = 256;
pub const MEMBERS: usize = 128;
pub const DAYS: i64 = 90;

pub fn choice(actor: &Value, proposal: &Value, base: i64) -> i64 {
    let kind = crate::util::s(&proposal["kind"]);
    let meal = &actor["reproductive"]["food"];
    let fallback = match kind {
        "campaign_start" => base / 4,
        "campaign_join" => crate::util::i(&proposal["fit"]) / 2,
        "campaign_leave" | "campaign_close" => {
            if meal.get("score").map(crate::util::i).unwrap_or(100) < 50 {
                50
            } else {
                0
            }
        }
        _ => base,
    };
    actor["weights"]
        .get(kind)
        .map(crate::util::i)
        .unwrap_or(fallback)
        .max(0)
}

pub fn initialize(world: &mut Value, day: i64) -> Result<(), String> {
    let society = world.get_mut("society").ok_or("world has no society")?;
    if society["militia"].is_object() && society.get("campaigns").is_none() {
        society["campaigns"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"records":{},"origin":"explicit continuing agreements; no earlier campaigns inferred"});
    }
    Ok(())
}

/// Whether a person's latest dated campaign agreement commits them today.
pub fn pledged(campaign: &Value, person: &str, day: i64) -> bool {
    if day < crate::util::i(&campaign["issued_day"])
        || day > crate::util::i(&campaign["expires"])
        || (crate::util::i(&campaign["closed_day"]) >= 0
            && day > crate::util::i(&campaign["closed_day"]))
    {
        return false;
    }
    crate::util::array(&campaign["members"][person])
        .iter()
        .rev()
        .find(|v| crate::util::i(&v["day"]) <= day)
        .map(|v| v["choice"] == "join")
        .unwrap_or(false)
}

/// Current named members, optionally restricted to the campaign station.
pub fn members(state: &Value, campaign: &Value, day: i64, local: bool) -> Vec<String> {
    if campaign["status"] != "open" || day > crate::util::i(&campaign["expires"]) {
        return Vec::new();
    }
    let site = crate::util::s(&campaign["site"]);
    let mut result = crate::util::object(&campaign["members"])
        .into_iter()
        .flat_map(|m| m.keys())
        .filter(|id| {
            state["people"][*id]["alive"] == true
                && pledged(campaign, id, day)
                && (!local || crate::util::s(&state["people"][*id]["location"]) == site)
        })
        .cloned()
        .collect::<Vec<_>>();
    result.sort();
    result
}

pub fn current(state: &Value, graph: &Value, campaign: &Value, day: i64) -> bool {
    let site_id = crate::util::s(&campaign["site"]);
    let site = crate::util::array(&graph["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == site_id);
    campaign["status"] == "open"
        && day <= crate::util::i(&campaign["expires"])
        && state["people"][crate::util::s(&campaign["leader"])]["alive"] == true
        && crate::util::s(&state["people"][crate::util::s(&campaign["leader"])]["location"])
            == site_id
        && site.is_some_and(|s| !["abandoned", "ruined"].contains(&crate::util::s(&s["status"])))
}

pub fn command_ready(state: &Value, graph: &Value, campaign: &Value, day: i64) -> bool {
    current(state, graph, campaign, day) && members(state, campaign, day, true).len() >= 2
}

/// Return source validation errors for the persisted model. Full record proofs
/// are validated as campaign action proposal/commit support is ported.
pub fn validate(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let Some(root) = state.get("campaigns") else {
        return Vec::new();
    };
    let day = crate::util::i(&world["regional_graph"]["simulation_day"]);
    if !root.is_object()
        || root.as_object().map_or(0, |m| m.len()) != 6
        || !crate::util::whole(&root["version"], 1, 1)
        || !crate::util::whole(&root["started_day"], 0, day)
        || !crate::util::whole(&root["last_day"], crate::util::i(&root["started_day"]), day)
        || !crate::util::whole(&root["sequence"], 0, LIMIT as i64)
        || !root["records"].is_object()
        || root["records"].as_object().map_or(usize::MAX, |m| m.len()) > LIMIT
        || !root["origin"].is_string()
        || !state["militia"]["calls"].is_object()
    {
        return vec!["Invalid continuing campaign model".into()];
    }
    for (id, c) in root["records"].as_object().unwrap() {
        if crate::util::s(&c["id"]) != id
            || !crate::util::whole(&c["serial"], 1, i64::MAX)
            || !["challenger", "loyalist"].contains(&crate::util::s(&c["side"]))
            || !["open", "closed", "ended"].contains(&crate::util::s(&c["status"]))
            || !c["members"].is_object()
            || c["members"].as_object().map_or(usize::MAX, |m| m.len()) > MEMBERS
            || !c["source_call"].is_object()
            || !c["source"].is_object()
            || !c["platform"].is_object()
            || !c["opening"].is_object()
            || !c["closing"].is_object()
            || crate::util::i(&c["expires"]) != crate::util::i(&c["issued_day"]) + DAYS
        {
            return vec![format!("Invalid campaign record {id}")];
        }
        for (person, choices) in c["members"].as_object().unwrap() {
            let rows = crate::util::array(choices);
            if !state["people"][person].is_object()
                || rows.is_empty()
                || rows.len() > 16
                || rows.iter().any(|v| {
                    !["join", "leave"].contains(&crate::util::s(&v["choice"]))
                        || !crate::util::whole(&v["day"], crate::util::i(&c["issued_day"]), day)
                        || !v["decision"].is_object()
                })
            {
                return vec![format!(
                    "Invalid campaign participant history {id}/{person}"
                )];
            }
        }
    }
    Vec::new()
}

fn attempt(
    world: &mut Value,
    kind: &str,
    person: &str,
    target: &str,
    day: i64,
) -> Result<(), String> {
    let proposal = propose(
        &world["society"],
        &world["regional_graph"],
        kind,
        person,
        target,
        day,
    );
    if proposal.as_object().map_or(true, |m| m.is_empty()) {
        return Ok(());
    }
    match commit(world, &proposal) {
        Ok(_) => Ok(()),
        // A refusal is an ordinary outcome of a political proposal.
        Err(e) if e == "decision_declined" || e == "workers_unavailable" => Ok(()),
        Err(e) => Err(e),
    }
}

fn sorted_keys(value: &Value) -> Vec<String> {
    let mut ids = crate::util::object(value)
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect::<Vec<_>>();
    ids.sort();
    ids
}

fn reconcile(world: &mut Value, id: &str, day: i64) {
    let campaign = world["society"]["campaigns"]["records"][id].clone();
    if campaign["status"] != "open"
        || current(&world["society"], &world["regional_graph"], &campaign, day)
    {
        return;
    }
    let leader = crate::util::s(&campaign["leader"]).to_owned();
    let station = crate::util::s(&campaign["site"]).to_owned();
    let station_row = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .find(|site| crate::util::s(&site["id"]) == station);
    let status = station_row
        .map(|site| crate::util::s(&site["status"]))
        .unwrap_or("missing");
    let ending = json!({
        "day":day,
        "leader_alive":world["society"]["people"][&leader]["alive"],
        "leader_location":world["society"]["people"][&leader]["location"],
        "station_status":status
    });
    let reason = if day > crate::util::i(&campaign["expires"]) {
        "campaign deadline"
    } else {
        "actual leader unavailable or station no longer inhabited"
    };
    let row = &mut world["society"]["campaigns"]["records"][id];
    row["status"] = json!("ended");
    row["closed_day"] = json!(day);
    row["serial"] = json!(crate::util::i(&row["serial"]) + 1);
    row["reason"] = json!(reason);
    row["ending"] = ending;
    let event = row.clone();
    let name = world["society"]["people"][&leader]["name"].clone();
    let cause = format!(
        "decision/{}",
        crate::util::s(&campaign["opening"]["decision_id"])
    );
    crate::history::record(
        world,
        "government",
        "campaign_ended",
        id,
        json!({"campaign":event,"leader_name":name,"leader_alive":world["society"]["people"][&leader]["alive"],"leader_location":world["society"]["people"][&leader]["location"]}),
        day * crate::DAY,
        &cause,
        json!([]),
    );
}

/// Source order: reconcile endings, existing member withdrawal/leader closure,
/// calls opening campaigns, then local citizens considering membership.
pub fn run_stage(world: &mut Value, day: i64) -> Result<(), String> {
    if !world["society"]["campaigns"].is_object()
        || world["society"]["institutions"]["autonomous"] != true
        || crate::util::i(&world["society"]["campaigns"]["last_day"]) >= day
    {
        return Ok(());
    }
    let ids = sorted_keys(&world["society"]["campaigns"]["records"]);
    for id in &ids {
        reconcile(world, id, day);
    }
    for id in &ids {
        let campaign = world["society"]["campaigns"]["records"][id].clone();
        if campaign["status"] != "open" {
            continue;
        }
        for person in sorted_keys(&campaign["members"]) {
            let kind = if person == crate::util::s(&campaign["leader"]) {
                "campaign_close"
            } else {
                "campaign_leave"
            };
            attempt(world, kind, &person, id, day)?;
        }
    }
    for id in sorted_keys(&world["society"]["militia"]["calls"]) {
        let call = world["society"]["militia"]["calls"][&id].clone();
        if call.get("campaign").is_none() {
            attempt(
                world,
                "campaign_start",
                crate::util::s(&call["leader"]),
                &id,
                day,
            )?;
        }
    }
    for id in sorted_keys(&world["society"]["campaigns"]["records"]) {
        let campaign = world["society"]["campaigns"]["records"][&id].clone();
        if campaign["status"] != "open" {
            continue;
        }
        let site = crate::util::s(&campaign["site"]);
        let mut citizens = crate::util::object(&world["society"]["people"])
            .into_iter()
            .flat_map(|people| people.iter())
            .filter(|(_, person)| {
                person["alive"] == true && crate::util::s(&person["location"]) == site
            })
            .map(|(person, _)| person.clone())
            .collect::<Vec<_>>();
        citizens.sort();
        for person in citizens {
            attempt(world, "campaign_join", &person, &id, day)?;
        }
    }
    world["society"]["campaigns"]["last_day"] = json!(day);
    Ok(())
}
