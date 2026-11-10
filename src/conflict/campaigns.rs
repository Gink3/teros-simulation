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

/// Check a retained campaign choice against the source action receipt.
pub fn proof(
    state: &Value,
    campaign: &Value,
    signature: &Value,
    action: &str,
    person: &str,
) -> bool {
    let day = crate::util::i(&signature["day"]);
    let through = if crate::util::i(&campaign["closed_day"]) >= 0 {
        crate::util::i(&campaign["closed_day"])
    } else {
        crate::util::i(&campaign["expires"])
    };
    let decision = &signature["decision"];
    let context = &decision["campaign_context"];
    let members = json!([person]);
    !signature.is_null()
        && crate::util::s(&signature["person_id"]) == person
        && state["people"].get(person).is_some()
        && signature["person_name"] == state["people"][person]["name"]
        && crate::util::whole(
            &signature["day"],
            crate::util::i(&campaign["issued_day"]),
            through,
        )
        && day - crate::util::i(&state["people"][person]["born_day"]) >= 18 * 365
        && crate::util::s(&signature["choice"])
            == match action {
                "campaign_start" | "campaign_join" => "join",
                "campaign_leave" => "leave",
                "campaign_close" => "close",
                _ => "",
            }
        && crate::util::s(&signature["decision_id"])
            == format!(
                "{}/campaign/{action}/{person}/{day}",
                crate::util::s(&state["world"])
            )
        && decision["id"] == signature["decision_id"]
        && decision["actor_id"] == person
        && decision["actor_name"] == signature["person_name"]
        && crate::util::i(&decision["day"]) == day
        && decision["accepted"] == true
        && decision["action"] == action
        && decision["chosen"] == action
        && decision["group_id"] == campaign["site"]
        && crate::util::same(&decision["member_ids"], &members)
        && crate::util::same(&decision["labor"]["workers"], &members)
        && crate::util::i(&decision["labor"]["person_days"]) == 1
        && crate::util::whole(&decision["options"]["organize"], 1, 1_000_000_000)
        && crate::util::whole(&decision["options"]["wait"], 0, 1_000_000)
        && context.is_object()
        && context["campaign"] == campaign["id"]
        && context["contest"] == campaign["contest"]
        && context["side"] == campaign["side"]
        && context["leader"] == campaign["leader"]
        && crate::util::same(&context["platform"], &campaign["platform"])
}

/// Return source validation errors for the persisted model. Full record proofs
/// are validated as campaign action proposal/commit support is ported.
pub fn validate(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let Some(root) = state.get("campaigns") else {
        return Vec::new();
    };
    let day = if world["regional_graph"]["day_work"].is_object() {
        crate::util::i(&world["regional_graph"]["day_work"]["day"])
    } else {
        crate::util::i(&world["regional_graph"]["simulation_day"])
    };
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
            || !proof(
                state,
                c,
                &c["opening"],
                "campaign_start",
                crate::util::s(&c["leader"]),
            )
            || c["opening"]["choice"] != "join"
            || c["source_call"]["id"] != c["source"]["lease"]["call"]
            || c["source_call"]["contest"] != c["contest"]
            || c["source_call"]["side"] != c["side"]
            || c["source_call"]["leader"] != c["leader"]
            || c["source_call"]["site"] != c["site"]
            || c["source_call"]["polity"] != c["polity"]
            || crate::util::i(&c["source"]["observed_day"]) != crate::util::i(&c["issued_day"])
            || c["source"]["person_alive"] != true
            || c["source"]["location"] != c["site"]
            || c["name"]
                .as_str()
                .map_or(true, |name| name.is_empty() || name.len() > 256)
            || c["objective"]
                != if c["side"] == "challenger" {
                    "replace original incumbent"
                } else {
                    "defend original incumbent"
                }
        {
            return vec![format!("Invalid campaign record {id}")];
        }
        for (person, choices) in c["members"].as_object().unwrap() {
            let rows = crate::util::array(choices);
            if !state["people"][person].is_object()
                || rows.is_empty()
                || rows.len() > 16
                || (person == crate::util::s(&c["leader"])
                    && (rows.len() != 1 || !crate::util::same(&rows[0], &c["opening"])))
                || (person != crate::util::s(&c["leader"])
                    && rows.iter().any(|v| {
                        !["join", "leave"].contains(&crate::util::s(&v["choice"]))
                            || !proof(
                                state,
                                c,
                                v,
                                &format!("campaign_{}", crate::util::s(&v["choice"])),
                                person,
                            )
                            || !crate::util::whole(&v["day"], crate::util::i(&c["issued_day"]), day)
                    }))
            {
                return vec![format!(
                    "Invalid campaign participant history {id}/{person}"
                )];
            }
        }
        if !c["members"].get(crate::util::s(&c["leader"])).is_some()
            || (c["status"] == "closed"
                && (!proof(
                    state,
                    c,
                    &c["closing"],
                    "campaign_close",
                    crate::util::s(&c["leader"]),
                ) || c["closing"]["choice"] != "close"
                    || c["closing"]["day"] != c["closed_day"]))
            || c["status"] != "closed" && !c["closing"].as_object().map_or(true, |m| m.is_empty())
        {
            return vec![format!(
                "Campaign {id} lost its actual member or leader closing proof"
            )];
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

/// Reconcile retained campaigns when an office or territorial authority changes.
pub fn reconcile_all(world: &mut Value, day: i64) {
    for id in sorted_keys(&world["society"]["campaigns"]["records"]) {
        reconcile(world, &id, day);
    }
}

/// Source order: reconcile endings, existing member withdrawal/leader closure,
/// calls opening campaigns, then local citizens considering membership.
pub fn run_stage(world: &mut Value, day: i64) -> Result<(), String> {
    while !process_job(world, day)? {}
    Ok(())
}

/// Perform one source-sized campaign work item. The cursor is retained in
/// regional_graph.day_work so a saved world can resume within this stage.
pub fn process_job(world: &mut Value, day: i64) -> Result<bool, String> {
    if !world["society"]["campaigns"].is_object()
        || world["society"]["institutions"]["autonomous"] != true
        || crate::util::i(&world["society"]["campaigns"]["last_day"]) >= day
    {
        return Ok(true);
    }
    if !world["regional_graph"]["day_work"]["campaign_work"].is_object() {
        world["regional_graph"]["day_work"]["campaign_work"] = json!({"version":1,"serial":1,"phase":0,"index":0,"member":0,"roster":sorted_keys(&world["society"]["campaigns"]["records"])});
        return Ok(false);
    }
    let mut w = world["regional_graph"]["day_work"]["campaign_work"].clone();
    w["serial"] = json!(crate::util::i(&w["serial"]) + 1);
    let phase = crate::util::i(&w["phase"]);
    let index = crate::util::i(&w["index"]) as usize;
    let member = crate::util::i(&w["member"]) as usize;
    let roster = crate::util::array(&w["roster"])
        .iter()
        .map(|v| crate::util::s(v).to_owned())
        .collect::<Vec<_>>();
    match phase {
        0 => {
            if index >= roster.len() {
                w["phase"] = json!(1);
                w["index"] = json!(0);
            } else {
                reconcile(world, &roster[index], day);
                w["index"] = json!(index + 1);
            }
        }
        1 => {
            if index >= roster.len() {
                w["phase"] = json!(2);
                w["index"] = json!(0);
                w["member"] = json!(0);
                w["roster"] = json!(sorted_keys(&world["society"]["militia"]["calls"]));
            } else {
                let id = &roster[index];
                let c = world["society"]["campaigns"]["records"][id].clone();
                if c["status"] != "open" {
                    w["index"] = json!(index + 1);
                    w["member"] = json!(0);
                } else {
                    let ids = sorted_keys(&c["members"]);
                    if member < ids.len() {
                        let person = &ids[member];
                        let kind = if person == crate::util::s(&c["leader"]) {
                            "campaign_close"
                        } else {
                            "campaign_leave"
                        };
                        attempt(world, kind, person, id, day)?;
                        w["member"] = json!(member + 1);
                    } else {
                        w["index"] = json!(index + 1);
                        w["member"] = json!(0);
                    }
                }
            }
        }
        2 => {
            if index >= roster.len() {
                w["phase"] = json!(3);
                w["index"] = json!(0);
                w["member"] = json!(0);
                w["roster"] = json!(sorted_keys(&world["society"]["campaigns"]["records"]));
            } else {
                let id = &roster[index];
                let c = world["society"]["militia"]["calls"][id].clone();
                if c.get("campaign").is_none() {
                    attempt(
                        world,
                        "campaign_start",
                        crate::util::s(&c["leader"]),
                        id,
                        day,
                    )?;
                }
                w["index"] = json!(index + 1);
            }
        }
        3 => {
            if index >= roster.len() {
                w["phase"] = json!(4);
                w["index"] = json!(0);
                w["member"] = json!(0);
                w["roster"] = json!([]);
            } else {
                let id = &roster[index];
                let c = world["society"]["campaigns"]["records"][id].clone();
                let mut ids = crate::util::object(&world["society"]["people"])
                    .into_iter()
                    .flat_map(|m| m.iter())
                    .filter(|(_, p)| p["alive"] == true && p["location"] == c["site"])
                    .map(|(k, _)| k.clone())
                    .collect::<Vec<_>>();
                ids.sort();
                if c["status"] != "open" || member >= ids.len() {
                    w["index"] = json!(index + 1);
                    w["member"] = json!(0);
                } else {
                    attempt(world, "campaign_join", &ids[member], id, day)?;
                    w["member"] = json!(member + 1);
                }
            }
        }
        4 => {
            world["society"]["campaigns"]["last_day"] = json!(day);
            world["regional_graph"]["day_work"]
                .as_object_mut()
                .map(|m| m.remove("campaign_work"));
            return Ok(true);
        }
        _ => return Err("Invalid campaign work phase".into()),
    }
    world["regional_graph"]["day_work"]["campaign_work"] = w;
    Ok(false)
}
