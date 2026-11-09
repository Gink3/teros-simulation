//! Household-authorized militia and finite equipment leases.
use serde_json::{json, Value};
#[path = "militia_actions.rs"]
mod action;
pub use action::{commit, propose};

pub const LIMIT: usize = 256;
pub const LEASE_DAYS: i64 = 7;
pub const KINDS: &[&str] = &[
    "militia_call",
    "militia_volunteer",
    "militia_cancel",
    "militia_authorize",
    "militia_duty",
    "militia_return",
    "militia_recover",
];
const COMMAND_WORK: &[&str] = &[
    "authority_challenge",
    "authority_declare",
    "authority_response",
    "authority_withdraw",
    "institution_propose",
    "institution_vote",
    "institution_enact",
    "institution_contribute",
    "institution_reform",
    "institution_respond",
    "coordinator_nominate",
    "coordinator_ballot",
    "coordinator_accept",
    "association_leave",
    "campaign_start",
    "campaign_join",
    "campaign_leave",
    "campaign_close",
    "clash_order",
    "clash_attack",
    "clash_defend",
    "office_yield",
    "office_accept",
    "office_seize",
    "seizure_back",
    "seizure_resist",
];

pub fn choice(actor: &Value, proposal: &Value, base: i64) -> i64 {
    let kind = crate::util::s(&proposal["kind"]);
    let food = &actor["reproductive"]["food"];
    let expected = &proposal["expected_record"];
    let fallback = match kind {
        "militia_call" => base / 3,
        "militia_volunteer" => base / 2,
        "militia_cancel" => {
            if proposal["current_side"] != proposal["side"]
                || food.get("score").map(crate::util::i).unwrap_or(100) < 50
            {
                100
            } else {
                0
            }
        }
        "militia_return" => {
            if crate::util::s(&expected["status"]) == "return_due"
                || food.get("score").map(crate::util::i).unwrap_or(100) < 50
            {
                100
            } else {
                0
            }
        }
        "militia_recover" => 100,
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
    if society["contested_authority"].is_object() && society.get("militia").is_none() {
        society["militia"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"calls":{},"records":{},"assignments":{},"ledger":{},"opening_axes":-1,"equipment_day":-1,"origin":"equipment enrollment starts at first actual call; no earlier armed service inferred"});
    }
    Ok(())
}

pub fn total_axes(state: &Value) -> i64 {
    let site_axes = crate::util::object(&state["sites"])
        .into_iter()
        .flat_map(|m| m.values())
        .map(|v| crate::util::i(&v["tools"]["axe"]))
        .sum::<i64>();
    let household_axes = crate::util::object(&state["frontier"]["parties"])
        .into_iter()
        .flat_map(|m| m.values())
        .map(|v| crate::util::i(&v["tools"]["axe"]))
        .sum::<i64>();
    let leased_axes = crate::util::object(&state["militia"]["records"])
        .into_iter()
        .flat_map(|m| m.values())
        .map(|v| crate::util::i(&v["tool"]["axe"]))
        .sum::<i64>();
    site_axes + household_axes + leased_axes
}

pub fn held<'a>(state: &'a Value, person: &str) -> Option<&'a Value> {
    let assignment = &state["militia"]["assignments"][person];
    if assignment.is_null() {
        return None;
    }
    let row = &state["militia"]["records"][crate::util::s(assignment)];
    if ["enlisted", "return_due", "fallen"].contains(&crate::util::s(&row["status"])) {
        Some(row)
    } else {
        None
    }
}

pub fn permits(state: &Value, person: &str, kind: &str) -> bool {
    let Some(row) = held(state, person) else {
        return true;
    };
    !["enlisted", "return_due", "fallen"].contains(&crate::util::s(&row["status"]))
        || KINDS.contains(&kind)
        || COMMAND_WORK.contains(&kind)
}

pub fn current(state: &Value, graph: &Value, call: &Value, day: i64) -> bool {
    if crate::util::s(&call["status"]) != "open" || day > crate::util::i(&call["expires"]) {
        return false;
    }
    if call.get("campaign").is_some() {
        let c = &state["campaigns"]["records"][crate::util::s(&call["campaign"])];
        return !c.is_null() && crate::conflict::campaigns::command_ready(state, graph, c, day);
    }
    let c = &state["contested_authority"]["cases"][crate::util::s(&call["contest"])];
    c["status"] == "resisting"
        && crate::util::s(&call["leader"])
            == if crate::util::s(&call["side"]) == "challenger" {
                crate::util::s(&c["challenger"])
            } else {
                crate::util::s(&c["basis"]["incumbent"])
            }
}

pub fn allegiance(state: &Value, call: &Value, person: &str, day: i64) -> String {
    if call.get("campaign").is_some() {
        let campaign = &state["campaigns"]["records"][crate::util::s(&call["campaign"])];
        return if campaigns_pledged(campaign, person, day) {
            crate::util::s(&call["side"]).to_owned()
        } else {
            String::new()
        };
    }
    let rows = crate::util::array(
        &state["contested_authority"]["cases"][crate::util::s(&call["contest"])]["declarations"]
            [person],
    );
    rows.iter()
        .rev()
        .find(|r| crate::util::i(&r["day"]) <= day)
        .map(|r| crate::util::s(&r["choice"]).to_owned())
        .unwrap_or_default()
}

fn campaigns_pledged(campaign: &Value, person: &str, day: i64) -> bool {
    crate::conflict::campaigns::pledged(campaign, person, day)
}

pub fn representative(
    state: &Value,
    household: &str,
    site: &str,
    day: i64,
    graph: &Value,
) -> String {
    let mut ids = crate::util::array(&state["frontier"]["parties"][household]["household_members"])
        .iter()
        .map(|v| crate::util::s(v).to_owned())
        .collect::<Vec<_>>();
    ids.sort();
    ids.into_iter()
        .find(|id| {
            let p = &state["people"][id];
            p["alive"] == true
                && crate::util::s(&p["location"]) == site
                && day - crate::util::i(&p["born_day"]) >= 18 * 365
                && graph["sites"].as_array().map_or(false, |rows| {
                    rows.iter().any(|s| crate::util::s(&s["id"]) == site)
                })
        })
        .unwrap_or_default()
}

/// Structural and conservation checks for named calls, leases and ledgers.
/// Detailed proposal-signature and equipment-source proof checks are being
/// ported alongside the action commit paths.
pub fn validate(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let Some(root) = state.get("militia") else {
        return Vec::new();
    };
    let day = crate::util::i(&world["regional_graph"]["simulation_day"]);
    if !root.is_object()
        || !crate::util::whole(&root["version"], 1, 1)
        || !crate::util::whole(&root["started_day"], 0, day)
        || !crate::util::whole(&root["last_day"], crate::util::i(&root["started_day"]), day)
        || !crate::util::whole(&root["sequence"], 0, LIMIT as i64)
        || !root["calls"].is_object()
        || !root["records"].is_object()
        || !root["assignments"].is_object()
        || !root["ledger"].is_object()
        || !crate::util::whole(&root["opening_axes"], -1, 1_000_000)
        || !crate::util::whole(&root["equipment_day"], -1, day)
    {
        return vec!["Invalid militia ledger model".into()];
    }
    let records = root["records"].as_object().unwrap();
    if records.len() > LIMIT {
        return vec!["Militia lease registry exceeds its bound".into()];
    }
    for (id, row) in records {
        let uses = crate::util::i(&row["tool"]["uses"]);
        let axe = crate::util::i(&row["tool"]["axe"]);
        if crate::util::s(&row["id"]) != id
            || !state["people"][crate::util::s(&row["person_id"])].is_object()
            || ![
                "pending",
                "enlisted",
                "fallen",
                "return_due",
                "released",
                "declined",
                "expired",
                "cancelled",
            ]
            .contains(&crate::util::s(&row["status"]))
            || !crate::util::whole(&row["issued_day"], 0, day)
            || !crate::util::whole(
                &row["until_day"],
                crate::util::i(&row["issued_day"]),
                i64::MAX,
            )
            || !crate::util::whole(&row["loaned_uses"], 0, 1_000_000)
            || !crate::util::whole(&row["tool"]["uses"], 0, crate::util::i(&row["loaned_uses"]))
            || !crate::util::whole(&row["tool"]["axe"], 0, 1)
            || axe == 0 && uses != 0
        {
            return vec![format!("Invalid named militia lease {id}")];
        }
    }
    for (person, assignment) in root["assignments"].as_object().unwrap() {
        let id = crate::util::s(assignment);
        if !records.contains_key(id) || crate::util::s(&records[id]["person_id"]) != person {
            return vec![format!("Invalid militia assignment {person}")];
        }
    }
    Vec::new()
}

pub fn run_stage(world: &mut Value, day: i64) -> Result<(), String> {
    let state = &world["society"];
    if state.get("militia").is_none()
        || state["institutions"]["autonomous"] != true
        || crate::util::i(&state["militia"]["last_day"]) >= day
    {
        return Ok(());
    }
    let mut calls = crate::util::object(&world["society"]["militia"]["calls"])
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect::<Vec<_>>();
    calls.sort();
    for id in calls.clone() {
        let call = world["society"]["militia"]["calls"][&id].clone();
        if call["status"] == "open"
            && !current(&world["society"], &world["regional_graph"], &call, day)
        {
            world["society"]["militia"]["calls"][&id]["status"] = json!("closed");
            world["society"]["militia"]["calls"][&id]["closed_day"] = json!(day);
            let site = crate::util::s(&call["site"]).to_owned();
            let receipt = crate::history::record(
                world,
                "government",
                "militia_call_ended",
                &site,
                json!({"call":world["society"]["militia"]["calls"][&id],"leader_name":world["society"]["people"][crate::util::s(&call["leader"])]["name"]}),
                day,
                &format!(
                    "decision/{}",
                    crate::util::s(&call["approval"]["decision_id"])
                ),
                json!([]),
            );
            let _ = receipt;
        }
    }
    let mut rows = crate::util::object(&world["society"]["militia"]["records"])
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect::<Vec<_>>();
    rows.sort();
    for id in &rows {
        let row = world["society"]["militia"]["records"][id].clone();
        let before = crate::util::s(&row["status"]);
        let call = &world["society"]["militia"]["calls"][crate::util::s(&row["call"])];
        let alive = world["society"]["people"][crate::util::s(&row["person_id"])]["alive"] == true;
        let after = if before == "pending"
            && (day > crate::util::i(&row["expires"])
                || !alive
                || !current(&world["society"], &world["regional_graph"], call, day))
        {
            "expired"
        } else if ["enlisted", "return_due"].contains(&before) && !alive {
            "fallen"
        } else if before == "enlisted"
            && (day > crate::util::i(&row["until_day"])
                || crate::util::i(&row["tool"]["uses"]) <= 0
                || !current(&world["society"], &world["regional_graph"], call, day)
                || allegiance(
                    &world["society"],
                    call,
                    crate::util::s(&row["person_id"]),
                    day,
                ) != crate::util::s(&call["side"]))
        {
            "return_due"
        } else {
            before
        };
        if after != before {
            world["society"]["militia"]["records"][id]["status"] = json!(after);
            world["society"]["militia"]["records"][id]["closed_day"] =
                json!(if after == "expired" {
                    day
                } else {
                    crate::util::i(&row["closed_day"])
                });
            world["society"]["militia"]["records"][id]["reason"] = json!(if after == "expired" {
                "request deadline, mortality or command authority ended"
            } else if after == "fallen" {
                "actual resident mortality; gear remains for named recovery"
            } else {
                "lease, equipment, allegiance or actual command ended"
            });
            let _ = crate::history::record(
                world,
                "government",
                "militia_status_changed",
                crate::util::s(&row["site"]),
                json!({"unit":world["society"]["militia"]["records"][id],"person_name":world["society"]["people"][crate::util::s(&row["person_id"])]["name"],"gear_returned":false}),
                day,
                &format!(
                    "decision/{}",
                    crate::util::s(&row["request"]["decision_id"])
                ),
                json!([]),
            );
        }
    }
    if rows.len() >= LIMIT {
        let mut retired = rows
            .iter()
            .filter(|id| {
                ["released", "declined", "expired", "cancelled"].contains(&crate::util::s(
                    &world["society"]["militia"]["records"][*id]["status"],
                ))
            })
            .cloned()
            .collect::<Vec<_>>();
        retired.sort_by(|a, b| {
            crate::util::i(&world["society"]["militia"]["records"][a]["closed_day"])
                .cmp(&crate::util::i(
                    &world["society"]["militia"]["records"][b]["closed_day"],
                ))
                .then_with(|| a.cmp(b))
        });
        if let Some(id) = retired.first() {
            world["society"]["militia"]["records"]
                .as_object_mut()
                .map(|m| m.remove(id));
        }
    }
    for id in rows {
        let row = world["society"]["militia"]["records"][&id].clone();
        let status = crate::util::s(&row["status"]);
        match status {
            "pending" => {
                let person = crate::util::s(&row["person_id"]).to_owned();
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    "militia_cancel",
                    &person,
                    &id,
                    day,
                );
                if !p.as_object().map_or(true, |m| m.is_empty()) {
                    let _ = commit(world, &p)?;
                }
                let rep = representative(
                    &world["society"],
                    crate::util::s(&row["household"]),
                    crate::util::s(&row["site"]),
                    day,
                    &world["regional_graph"],
                );
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    "militia_authorize",
                    &rep,
                    &id,
                    day,
                );
                if !p.as_object().map_or(true, |m| m.is_empty()) {
                    let _ = commit(world, &p)?;
                }
            }
            "fallen" => {
                let rep = representative(
                    &world["society"],
                    crate::util::s(&row["household"]),
                    crate::util::s(&row["site"]),
                    day,
                    &world["regional_graph"],
                );
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    "militia_recover",
                    &rep,
                    &id,
                    day,
                );
                if !p.as_object().map_or(true, |m| m.is_empty()) {
                    let _ = commit(world, &p)?;
                }
            }
            "return_due" => {
                let person = crate::util::s(&row["person_id"]).to_owned();
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    "militia_return",
                    &person,
                    &id,
                    day,
                );
                if !p.as_object().map_or(true, |m| m.is_empty()) {
                    let _ = commit(world, &p)?;
                }
            }
            "enlisted" => {
                let person = crate::util::s(&row["person_id"]).to_owned();
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    "militia_return",
                    &person,
                    &id,
                    day,
                );
                if !p.as_object().map_or(true, |m| m.is_empty()) {
                    let _ = commit(world, &p)?;
                }
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    "militia_duty",
                    &person,
                    &id,
                    day,
                );
                if !p.as_object().map_or(true, |m| m.is_empty()) {
                    let _ = commit(world, &p)?;
                }
            }
            _ => (),
        }
    }
    let mut cases = crate::util::object(&world["society"]["contested_authority"]["cases"])
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect::<Vec<_>>();
    cases.sort();
    for id in cases {
        let c = world["society"]["contested_authority"]["cases"][&id].clone();
        if c["status"] != "resisting" {
            continue;
        }
        for person in [
            crate::util::s(&c["challenger"]).to_owned(),
            crate::util::s(&c["basis"]["incumbent"]).to_owned(),
        ] {
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                "militia_call",
                &person,
                &id,
                day,
            );
            if !p.as_object().map_or(true, |m| m.is_empty()) {
                let _ = commit(world, &p)?;
            }
        }
    }
    if crate::util::i(&world["regional_graph"]["day_work"]["version"]) >= 6 {
        let mut campaigns = crate::util::object(&world["society"]["campaigns"]["records"])
            .into_iter()
            .flat_map(|m| m.keys().cloned())
            .collect::<Vec<_>>();
        campaigns.sort();
        for id in campaigns {
            let leader =
                crate::util::s(&world["society"]["campaigns"]["records"][&id]["leader"]).to_owned();
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                "militia_call",
                &leader,
                &id,
                day,
            );
            if !p.as_object().map_or(true, |m| m.is_empty()) {
                let _ = commit(world, &p)?;
            }
        }
    }
    let mut call_ids = crate::util::object(&world["society"]["militia"]["calls"])
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect::<Vec<_>>();
    call_ids.sort();
    for id in call_ids {
        let call = world["society"]["militia"]["calls"][&id].clone();
        if !current(&world["society"], &world["regional_graph"], &call, day) {
            continue;
        }
        let candidates = if call.get("campaign").is_some() {
            crate::conflict::campaigns::members(
                &world["society"],
                &world["society"]["campaigns"]["records"][crate::util::s(&call["campaign"])],
                day,
                true,
            )
        } else {
            crate::util::array(
                &world["society"]["contested_authority"]["cases"][crate::util::s(&call["contest"])]
                    ["electorate"],
            )
            .iter()
            .map(|v| crate::util::s(v).to_owned())
            .collect()
        };
        for person in candidates {
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                "militia_volunteer",
                &person,
                &id,
                day,
            );
            if !p.as_object().map_or(true, |m| m.is_empty()) {
                let _ = commit(world, &p)?;
            }
        }
    }
    world["society"]["militia"]["last_day"] = json!(day);
    Ok(())
}
