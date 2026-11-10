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
    for (id, call) in root["calls"].as_object().unwrap() {
        let campaign = call.get("campaign").is_some();
        let target = if campaign {
            crate::util::s(&call["campaign"])
        } else {
            crate::util::s(&call["contest"])
        };
        let case_id = if campaign {
            crate::util::s(&state["campaigns"]["records"][target]["contest"])
        } else {
            crate::util::s(&call["contest"])
        };
        let basis = &state["contested_authority"]["cases"][case_id];
        let leader = crate::util::s(&call["leader"]);
        if crate::util::s(&call["id"]) != id
            || !["challenger", "loyalist"].contains(&crate::util::s(&call["side"]))
            || !["open", "closed"].contains(&crate::util::s(&call["status"]))
            || !crate::util::whole(
                &call["issued_day"],
                crate::util::i(&root["started_day"]),
                day,
            )
            || !crate::util::whole(&call["closed_day"], -1, day)
            || (call["status"] == "open") != (crate::util::i(&call["closed_day"]) == -1)
            || crate::util::s(&call["site"]) != crate::util::s(&basis["site"])
            || crate::util::s(&call["polity"]) != crate::util::s(&basis["polity"])
            || !crate::util::whole(
                &call["expires"],
                crate::util::i(&call["issued_day"]),
                i64::MAX,
            )
            || crate::util::i(&call["approval"]["day"]) != crate::util::i(&call["issued_day"])
            || !proof(
                state,
                &call["approval"],
                "militia_call",
                leader,
                target,
                call,
                "",
                crate::util::i(&call["issued_day"]),
                crate::util::i(&call["issued_day"]),
                &[leader.to_owned()],
            )
        {
            return vec![format!(
                "Militia call {id} has no valid named authority decision"
            )];
        }
        if campaign {
            let c = &state["campaigns"]["records"][target];
            if crate::util::s(&call["polity"]) != crate::util::s(&c["polity"])
                || crate::util::s(&call["site"]) != crate::util::s(&c["site"])
                || crate::util::s(&call["side"]) != crate::util::s(&c["side"])
                || leader != crate::util::s(&c["leader"])
                || case_id != crate::util::s(&c["contest"])
                || crate::util::i(&call["expires"]) != crate::util::i(&c["expires"])
            {
                return vec![format!(
                    "Campaign militia call {id} changed its source agreement"
                )];
            }
        } else if crate::util::s(&call["polity"]) != crate::util::s(&basis["polity"])
            || crate::util::s(&call["site"]) != crate::util::s(&basis["site"])
            || leader
                != if call["side"] == "challenger" {
                    crate::util::s(&basis["challenger"])
                } else {
                    crate::util::s(&basis["basis"]["incumbent"])
                }
        {
            return vec![format!(
                "Militia call {id} changed its resisting authority basis"
            )];
        }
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
            || !crate::util::whole(&row["until_day"], -1, i64::MAX)
            || !crate::util::whole(&row["loaned_uses"], 0, 1_000_000)
            || !crate::util::whole(&row["tool"]["uses"], 0, crate::util::i(&row["loaned_uses"]))
            || !crate::util::whole(&row["tool"]["axe"], 0, 1)
            || axe == 0 && uses != 0
            || row["authorization"]
                .as_object()
                .map_or(false, |m| !m.is_empty())
                && row["authorization"]["choice"] == "lend"
                && (crate::util::i(&row["until_day"])
                    != (crate::util::i(&row["authorization"]["signature"]["day"]) + LEASE_DAYS)
                        .min(crate::util::i(
                            &world["society"]["militia"]["calls"][crate::util::s(&row["call"])]
                                ["expires"],
                        ))
                    || crate::util::i(&row["loaned_uses"]) <= 0)
            || (row["authorization"]
                .as_object()
                .map_or(true, |m| m.is_empty())
                || row["authorization"]["choice"] != "lend")
                && (crate::util::i(&row["until_day"]) != -1
                    || crate::util::i(&row["loaned_uses"]) != 0
                    || !crate::util::array(&row["duties"]).is_empty())
        {
            return vec![format!("Invalid named militia lease {id}")];
        }
        let call = &root["calls"][crate::util::s(&row["call"])] as &Value;
        if call.is_null()
            || !proof(
                state,
                &row["request"],
                "militia_volunteer",
                crate::util::s(&row["person_id"]),
                crate::util::s(&row["call"]),
                call,
                crate::util::s(&row["household"]),
                crate::util::i(&call["issued_day"]),
                crate::util::i(&call["expires"]),
                &[crate::util::s(&row["person_id"]).to_owned()],
            )
            || crate::util::i(&row["request"]["day"]) != crate::util::i(&row["issued_day"])
        {
            return vec![format!(
                "Militia lease {id} has no actual volunteer request"
            )];
        }
        let authorization = &row["authorization"];
        let mut prior_day = crate::util::i(&row["issued_day"]);
        if authorization.as_object().map_or(false, |m| !m.is_empty()) {
            let signature = &authorization["signature"];
            let lender = crate::util::s(&signature["person_id"]);
            let mut workers = vec![crate::util::s(&row["person_id"]).to_owned()];
            if !lender.is_empty() && lender != crate::util::s(&row["person_id"]) {
                workers.push(lender.to_owned());
            }
            workers.sort();
            let inputs = &authorization["inputs"];
            let weights = &authorization["weights"];
            let owned_axes = crate::util::i(&inputs["owned"]["axe"]);
            let owned_uses = crate::util::i(&inputs["owned"]["tool_uses"]);
            let total = crate::util::i(&weights["lend"]) + crate::util::i(&weights["refuse"]);
            let draw = crate::util::i(&authorization["draw"]);
            let expected_uses = (owned_uses + owned_axes - 1) / owned_axes.max(1);
            if !proof(
                state,
                signature,
                "militia_authorize",
                lender,
                id,
                call,
                crate::util::s(&row["household"]),
                crate::util::i(&row["issued_day"]),
                crate::util::i(&row["expires"]),
                &workers,
            ) || owned_axes < 1
                || owned_uses < 1
                || !crate::util::whole(&inputs["uses"], expected_uses, expected_uses)
                || crate::util::i(&inputs["depot"]["axes"]) < 1
                || crate::util::i(&inputs["depot"]["uses"]) < expected_uses
                || !crate::util::whole(&weights["lend"], 0, 1_000_000)
                || !crate::util::whole(&weights["refuse"], 0, 1_000_000)
                || !crate::util::whole(&authorization["draw"], 0, total - 1)
                || total <= 0
                || draw
                    != crate::geography::names::roll(
                        crate::util::i(&state["seed"]),
                        crate::util::s(&signature["decision_id"]),
                        "militia_loan",
                        total.max(1) as usize,
                    ) as i64
                || crate::util::s(&authorization["choice"])
                    != if draw < crate::util::i(&weights["lend"]) {
                        "lend"
                    } else {
                        "refuse"
                    }
                || authorization["choice"] == "lend"
                    && crate::util::i(&row["loaned_uses"]) != expected_uses
                || !crate::util::same(
                    &signature["decision"]["militia_context"]["loan_inputs"],
                    inputs,
                )
                || !crate::util::same(
                    &signature["decision"]["militia_context"]["loan_weights"],
                    weights,
                )
            {
                return vec![format!(
                    "Militia lease {id} bypassed its actual household equipment authorization"
                )];
            }
            prior_day = crate::util::i(&signature["day"]);
        }
        let mut duty_days = std::collections::BTreeSet::new();
        for duty in crate::util::array(&row["duties"]) {
            let duty_day = crate::util::i(&duty["day"]);
            if !proof(
                state,
                duty,
                "militia_duty",
                crate::util::s(&row["person_id"]),
                id,
                call,
                crate::util::s(&row["household"]),
                prior_day + 1,
                crate::util::i(&row["until_day"]),
                &[crate::util::s(&row["person_id"]).to_owned()],
            ) || !duty_days.insert(duty_day)
            {
                return vec![format!(
                    "Militia lease {id} has no exclusive actual duty proof"
                )];
            }
            prior_day = duty_day;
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

/// Validate a retained militia decision against its named actor, command,
/// authorized household, action identity, workers and work receipt.
pub fn proof(
    state: &Value,
    value: &Value,
    kind: &str,
    person: &str,
    target: &str,
    call: &Value,
    household: &str,
    earliest: i64,
    latest: i64,
    workers: &[String],
) -> bool {
    if !value.is_object()
        || crate::util::s(&value["person_id"]) != person
        || state["people"].get(person).is_none()
        || crate::util::s(&value["person_name"]) != crate::util::s(&state["people"][person]["name"])
        || !crate::util::whole(&value["day"], earliest, latest)
        || crate::util::i(&value["day"]) - crate::util::i(&state["people"][person]["born_day"])
            < 18 * 365
        || value["choice"] != "accepted"
        || !value["decision"].is_object()
    {
        return false;
    }
    let day = crate::util::i(&value["day"]);
    let decision = &value["decision"];
    if [
        "militia_call",
        "militia_volunteer",
        "militia_authorize",
        "militia_duty",
    ]
    .contains(&kind)
    {
        let parent = if call.get("campaign").is_some() {
            &state["campaigns"]["records"][crate::util::s(&call["campaign"])]
        } else {
            &state["contested_authority"]["cases"][crate::util::s(&call["contest"])]
        };
        for cutoff in [
            crate::util::i(&call["closed_day"]),
            crate::util::i(&parent["closed_day"]),
        ] {
            if crate::util::whole(&json!(cutoff), 0, latest) && day > cutoff {
                return false;
            }
        }
    }
    let code = match kind {
        "militia_call" => "c",
        "militia_volunteer" => "v",
        "militia_cancel" => "x",
        "militia_authorize" => "a",
        "militia_duty" => "d",
        "militia_return" => "r",
        "militia_recover" => "g",
        _ => return false,
    };
    let expected_id = format!(
        "{}/militia/{}/{}/{}",
        crate::util::s(&state["world"]),
        code,
        person,
        day
    );
    let members = Value::Array(workers.iter().map(|v| json!(v)).collect());
    if crate::util::s(&value["decision_id"]) != expected_id
        || decision["id"] != value["decision_id"]
        || crate::util::s(&decision["actor_id"]) != person
        || decision["actor_name"] != value["person_name"]
        || crate::util::i(&decision["day"]) != day
        || decision["action"] != kind
        || decision["chosen"] != kind
        || decision["accepted"] != true
        || !crate::util::same(&decision["member_ids"], &members)
        || !crate::util::same(&decision["labor"]["workers"], &members)
        || crate::util::i(&decision["labor"]["person_days"]) != workers.len() as i64
        || !crate::util::whole(&decision["options"]["work"], 1, 1_000_000_000)
        || !crate::util::whole(&decision["options"]["wait"], 0, 1_000_000)
    {
        return false;
    }
    let context = &decision["militia_context"];
    if !context.is_object()
        || context["kind"] != kind
        || context["target"] != target
        || context["site"] != call["site"]
        || context["household"] != household
        || context["call"] != call["id"]
        || context["contest"] != call["contest"]
        || context["side"] != call["side"]
        || crate::util::s(context.get("campaign").unwrap_or(&Value::Null))
            != crate::util::s(call.get("campaign").unwrap_or(&Value::Null))
    {
        return false;
    }
    if kind == "militia_volunteer"
        && !crate::util::same(
            &context["service_terms"],
            &json!({"call":call["id"],"household":household,"expires":(day+LEASE_DAYS).min(crate::util::i(&call["expires"])),"max_service_days":LEASE_DAYS,"joint_equipment_receipt":true,"return_owned_equipment":true}),
        )
    {
        return false;
    }
    if kind == "militia_duty" {
        let food = &context["food"];
        if !crate::util::whole(&food["population"], 1, 100_000)
            || !crate::util::whole(
                &food["reserve"],
                crate::util::i(&food["population"]),
                100_000_000,
            )
            || crate::util::i(&food["previous_meal"]["day"]) != day - 1
            || crate::util::i(&food["previous_meal"]["score"]) != 100
        {
            return false;
        }
    }
    true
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

/// Reconcile authority and finite service leases without running new militia choices.
pub fn reconcile(world: &mut Value, day: i64, retire: bool) -> Result<(), String> {
    if !world["society"]["militia"].is_object() {
        return Ok(());
    }
    let mut calls = crate::util::object(&world["society"]["militia"]["calls"])
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect::<Vec<_>>();
    calls.sort();
    for id in calls {
        let call = world["society"]["militia"]["calls"][&id].clone();
        if call["status"] == "open"
            && !current(&world["society"], &world["regional_graph"], &call, day)
        {
            world["society"]["militia"]["calls"][&id]["status"] = json!("closed");
            world["society"]["militia"]["calls"][&id]["closed_day"] = json!(day);
            let site = crate::util::s(&call["site"]).to_owned();
            crate::history::record(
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
            crate::history::record(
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
    if retire && rows.len() >= LIMIT {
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
    Ok(())
}

fn attempt(
    world: &mut Value,
    kind: &str,
    person: &str,
    target: &str,
    day: i64,
) -> Result<(), String> {
    let p = propose(
        &world["society"],
        &world["regional_graph"],
        kind,
        person,
        target,
        day,
    );
    if !p.as_object().map_or(true, |m| m.is_empty()) {
        commit(world, &p)?;
    }
    Ok(())
}

/// Process one durable militia job using the original day-work phase order.
pub fn process_job(world: &mut Value, day: i64) -> Result<bool, String> {
    if !world["society"]["militia"].is_object()
        || world["society"]["institutions"]["autonomous"] != true
        || crate::util::i(&world["society"]["militia"]["last_day"]) >= day
    {
        return Ok(true);
    }
    if !world["regional_graph"]["day_work"]["militia_work"].is_object() {
        let mut ids = crate::util::keys(&world["society"]["militia"]["calls"]);
        ids.sort();
        let version = if crate::util::i(&world["regional_graph"]["day_work"]["version"]) >= 6 {
            2
        } else {
            1
        };
        world["regional_graph"]["day_work"]["militia_work"] = json!({"version":version,"serial":1,"phase":0,"index":0,"roster":ids,"member":0,"step":0});
        return Ok(false);
    }
    let mut w = world["regional_graph"]["day_work"]["militia_work"].clone();
    w["serial"] = json!(crate::util::i(&w["serial"]) + 1);
    let phase = crate::util::i(&w["phase"]);
    let index = crate::util::i(&w["index"]) as usize;
    let member = crate::util::i(&w["member"]) as usize;
    let step = crate::util::i(&w["step"]);
    let roster = crate::util::array(&w["roster"])
        .iter()
        .map(|v| crate::util::s(v).to_owned())
        .collect::<Vec<_>>();
    match phase {
        0 => {
            if index >= roster.len() {
                let mut ids = crate::util::keys(&world["society"]["militia"]["records"]);
                ids.sort();
                w["phase"] = json!(1);
                w["index"] = json!(0);
                w["roster"] = json!(ids)
            } else {
                let id = &roster[index];
                let c = world["society"]["militia"]["calls"][id].clone();
                if c["status"] == "open"
                    && !current(&world["society"], &world["regional_graph"], &c, day)
                {
                    world["society"]["militia"]["calls"][id]["status"] = json!("closed");
                    world["society"]["militia"]["calls"][id]["closed_day"] = json!(day);
                    crate::history::record(
                        world,
                        "government",
                        "militia_call_ended",
                        crate::util::s(&c["site"]),
                        json!({"call":world["society"]["militia"]["calls"][id],"leader_name":world["society"]["people"][crate::util::s(&c["leader"])]["name"]}),
                        day,
                        &format!("decision/{}", crate::util::s(&c["approval"]["decision_id"])),
                        json!([]),
                    );
                }
                w["index"] = json!(index + 1)
            }
        }
        1 => {
            if index >= roster.len() {
                w["phase"] = json!(2);
                w["index"] = json!(0);
                w["roster"] = json!([])
            } else {
                let id = &roster[index];
                let r = world["society"]["militia"]["records"][id].clone();
                let before = crate::util::s(&r["status"]);
                let call = world["society"]["militia"]["calls"][crate::util::s(&r["call"])].clone();
                let alive =
                    world["society"]["people"][crate::util::s(&r["person_id"])]["alive"] == true;
                let after = if before == "pending"
                    && (day > crate::util::i(&r["expires"])
                        || !alive
                        || !current(&world["society"], &world["regional_graph"], &call, day))
                {
                    "expired"
                } else if ["enlisted", "return_due"].contains(&before) && !alive {
                    "fallen"
                } else if before == "enlisted"
                    && (day > crate::util::i(&r["until_day"])
                        || crate::util::i(&r["tool"]["uses"]) <= 0
                        || !current(&world["society"], &world["regional_graph"], &call, day)
                        || allegiance(
                            &world["society"],
                            &call,
                            crate::util::s(&r["person_id"]),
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
                            crate::util::i(&r["closed_day"])
                        });
                    world["society"]["militia"]["records"][id]["reason"] =
                        json!(if after == "expired" {
                            "request deadline, mortality or command authority ended"
                        } else if after == "fallen" {
                            "actual resident mortality; gear remains for named recovery"
                        } else {
                            "lease, equipment, allegiance or actual command ended"
                        });
                    crate::history::record(
                        world,
                        "government",
                        "militia_status_changed",
                        crate::util::s(&r["site"]),
                        json!({"unit":world["society"]["militia"]["records"][id],"person_name":world["society"]["people"][crate::util::s(&r["person_id"])]["name"],"gear_returned":false}),
                        day,
                        &format!("decision/{}", crate::util::s(&r["request"]["decision_id"])),
                        json!([]),
                    );
                }
                w["index"] = json!(index + 1)
            }
        }
        2 => {
            let mut ids = crate::util::keys(&world["society"]["militia"]["records"]);
            ids.sort();
            if ids.len() >= LIMIT {
                let mut retired = ids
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
                } else {
                    w["phase"] = json!(3);
                    w["index"] = json!(0);
                    w["member"] = json!(0);
                    w["step"] = json!(0);
                    w["roster"] = json!(ids);
                }
            } else {
                w["phase"] = json!(3);
                w["index"] = json!(0);
                w["member"] = json!(0);
                w["step"] = json!(0);
                w["roster"] = json!(ids);
            }
        }
        3 => {
            if index >= roster.len() {
                let mut ids = crate::util::keys(&world["society"]["contested_authority"]["cases"]);
                ids.sort();
                w["phase"] = json!(4);
                w["index"] = json!(0);
                w["member"] = json!(0);
                w["roster"] = json!(ids)
            } else {
                let id = &roster[index];
                let r = world["society"]["militia"]["records"][id].clone();
                let kind = crate::util::s(&r["status"]);
                match kind {
                    "pending" => {
                        if step == 0 {
                            attempt(
                                world,
                                "militia_cancel",
                                crate::util::s(&r["person_id"]),
                                id,
                                day,
                            )?;
                            w["step"] = json!(1)
                        } else {
                            let actor = representative(
                                &world["society"],
                                crate::util::s(&r["household"]),
                                crate::util::s(&r["site"]),
                                day,
                                &world["regional_graph"],
                            );
                            attempt(world, "militia_authorize", &actor, id, day)?;
                            w["index"] = json!(index + 1);
                            w["step"] = json!(0)
                        }
                    }
                    "fallen" => {
                        let actor = representative(
                            &world["society"],
                            crate::util::s(&r["household"]),
                            crate::util::s(&r["site"]),
                            day,
                            &world["regional_graph"],
                        );
                        attempt(world, "militia_recover", &actor, id, day)?;
                        w["index"] = json!(index + 1)
                    }
                    "return_due" => {
                        attempt(
                            world,
                            "militia_return",
                            crate::util::s(&r["person_id"]),
                            id,
                            day,
                        )?;
                        w["index"] = json!(index + 1)
                    }
                    "enlisted" => {
                        if step == 0 {
                            attempt(
                                world,
                                "militia_return",
                                crate::util::s(&r["person_id"]),
                                id,
                                day,
                            )?;
                            w["step"] = json!(1)
                        } else {
                            attempt(
                                world,
                                "militia_duty",
                                crate::util::s(&r["person_id"]),
                                id,
                                day,
                            )?;
                            w["index"] = json!(index + 1);
                            w["step"] = json!(0)
                        }
                    }
                    _ => {
                        w["index"] = json!(index + 1);
                        w["step"] = json!(0)
                    }
                }
            }
        }
        4 => {
            if index >= roster.len() {
                let ids = if crate::util::i(&w["version"]) >= 2 {
                    let mut ids = crate::util::keys(&world["society"]["campaigns"]["records"]);
                    ids.sort();
                    ids
                } else {
                    let mut ids = crate::util::keys(&world["society"]["militia"]["calls"]);
                    ids.sort();
                    ids
                };
                w["phase"] = json!(if crate::util::i(&w["version"]) >= 2 {
                    7
                } else {
                    5
                });
                w["index"] = json!(0);
                w["member"] = json!(0);
                w["roster"] = json!(ids)
            } else {
                let id = &roster[index];
                let c = world["society"]["contested_authority"]["cases"][id].clone();
                if c["status"] != "resisting" || member >= 2 {
                    w["index"] = json!(index + 1);
                    w["member"] = json!(0)
                } else {
                    let actor = if member == 0 {
                        crate::util::s(&c["challenger"])
                    } else {
                        crate::util::s(&c["basis"]["incumbent"])
                    }
                    .to_owned();
                    attempt(world, "militia_call", &actor, id, day)?;
                    w["member"] = json!(member + 1)
                }
            }
        }
        7 => {
            if index >= roster.len() {
                let mut ids = crate::util::keys(&world["society"]["militia"]["calls"]);
                ids.sort();
                w["phase"] = json!(5);
                w["index"] = json!(0);
                w["member"] = json!(0);
                w["roster"] = json!(ids)
            } else {
                let id = &roster[index];
                let actor = crate::util::s(&world["society"]["campaigns"]["records"][id]["leader"])
                    .to_owned();
                attempt(world, "militia_call", &actor, id, day)?;
                w["index"] = json!(index + 1)
            }
        }
        5 => {
            if index >= roster.len() {
                w["phase"] = json!(6);
                w["index"] = json!(0);
                w["member"] = json!(0);
                w["roster"] = json!([])
            } else {
                let id = &roster[index];
                let call = world["society"]["militia"]["calls"][id].clone();
                if !current(&world["society"], &world["regional_graph"], &call, day) {
                    w["index"] = json!(index + 1);
                    w["member"] = json!(0)
                } else {
                    let candidates = if call.get("campaign").is_some() {
                        crate::conflict::campaigns::members(
                            &world["society"],
                            &world["society"]["campaigns"]["records"]
                                [crate::util::s(&call["campaign"])],
                            day,
                            true,
                        )
                    } else {
                        crate::util::array(
                            &world["society"]["contested_authority"]["cases"]
                                [crate::util::s(&call["contest"])]["electorate"],
                        )
                        .iter()
                        .map(|v| crate::util::s(v).to_owned())
                        .collect()
                    };
                    if member >= candidates.len() {
                        w["index"] = json!(index + 1);
                        w["member"] = json!(0)
                    } else {
                        attempt(world, "militia_volunteer", &candidates[member], id, day)?;
                        w["member"] = json!(member + 1)
                    }
                }
            }
        }
        6 => {
            world["society"]["militia"]["last_day"] = json!(day);
            world["regional_graph"]["day_work"]
                .as_object_mut()
                .map(|m| m.remove("militia_work"));
            return Ok(true);
        }
        _ => return Err("Invalid militia work phase".into()),
    }
    world["regional_graph"]["day_work"]["militia_work"] = w;
    Ok(false)
}
