//! Named bandit intents and their dated preparation/travel proof.
use serde_json::{json, Value};

pub const LIMIT: usize = 128;
pub const MAX_PATH: usize = 5;

pub fn initialize(world: &mut Value, day: i64) -> Result<(), String> {
    let society = world.get_mut("society").ok_or("world has no society")?;
    if !society.is_null()
        && society.get("bandit_plans").is_none()
        && !crate::util::object(&society["groups"])
            .into_iter()
            .flat_map(|m| m.values())
            .any(|meta| meta.get("bandit_plan_policy").is_some())
    {
        society["bandit_plans"] =
            json!({"version":1,"started_day":day,"sequence":0,"revision":0,"records":{}});
    }
    Ok(())
}

pub fn enabled(state: &Value, graph: &Value) -> bool {
    state.get("bandit_plans").is_some()
        && (graph.get("day_work").is_none() || crate::util::i(&graph["day_work"]["version"]) >= 14)
}

pub fn active<'a>(state: &'a Value, group: &str) -> Option<&'a Value> {
    crate::util::object(&state["bandit_plans"]["records"])
        .into_iter()
        .flat_map(|m| m.values())
        .find(|row| {
            crate::util::s(&row["group"]) == group
                && ["preparing", "traveling"].contains(&crate::util::s(&row["phase"]))
        })
}

pub fn stock(site: &Value) -> i64 {
    crate::util::i(&site["food_reserve"]) + crate::util::i(&site["forage_stock"])
}

pub fn eligible_ruin(site: &Value, group_id: &str) -> bool {
    site.is_object()
        && crate::util::s(&site["kind"]) == "settlement"
        && crate::util::s(&site["status"]) == "ruined"
        && crate::util::i(&site["condition"]) >= 20
        && crate::util::s(&site["frontier_claim"]).is_empty()
        && (crate::util::s(&site["occupant_group"]).is_empty()
            || crate::util::s(&site["occupant_group"]) == group_id)
}

pub fn valid_plan(state: &Value, graph: &Value, group: &Value, row: &Value, day: i64) -> bool {
    let camp_id = crate::util::s(&row["camp"]);
    let camp = crate::util::array(&graph["sites"])
        .iter()
        .find(|site| crate::util::s(&site["id"]) == camp_id);
    let Some(camp) = camp else { return false };
    let mut members = state["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
        .filter_map(|(id, person)| {
            (person["alive"] == true
                && crate::util::s(&person["location"]) == crate::util::s(&group["id"]))
            .then_some(id.clone())
        })
        .collect::<Vec<_>>();
    members.sort();
    if crate::util::s(&group["status"]) != "settled"
        || crate::util::s(&group["location"]) != camp_id
        || crate::util::s(&camp["occupant_group"]) != crate::util::s(&group["id"])
        || !eligible_ruin(camp, crate::util::s(&group["id"]))
        || day - crate::util::i(&row["day"]) > 14
        || serde_json::to_value(&members).ok().as_ref() != Some(&row["members"])
    {
        return false;
    }
    let report = crate::economy::knowledge::report_for(
        state,
        crate::util::s(&group["id"]),
        crate::util::s(&row["target"]),
        day,
    );
    !report.is_null()
        && crate::util::s(&report["food_status"]) == "surplus"
        && report["occupied"] == true
        && day + (crate::util::array(&row["outward"]).len() as i64 - 1) * 7 + 2
            - crate::util::i(&report["observed_day"])
            <= 30
        && crate::economy::routes::path(graph, camp_id, crate::util::s(&row["target"]))
            == crate::util::array(&row["outward"])
                .iter()
                .map(|v| crate::util::s(v).to_owned())
                .collect::<Vec<_>>()
}

pub fn propose(state: &Value, graph: &Value, group_id: &str, kind: &str, day: i64) -> Value {
    if !enabled(state, graph)
        || crate::util::i(&graph["simulation_day"]) != day - 1
        || !["bandit_plan", "bandit_depart", "bandit_cancel"].contains(&kind)
    {
        return json!({});
    }
    let Some(group) = crate::util::array(&graph["groups"])
        .iter()
        .find(|g| crate::util::s(&g["id"]) == group_id)
    else {
        return json!({});
    };
    if crate::util::s(&group["kind"]) != "bandit"
        || crate::util::s(&group["status"]) == "dissolved"
        || !state["groups"][group_id].is_object()
    {
        return json!({});
    }
    let active = active(state, group_id);
    let members = crate::residents::members(&json!({"society":state}), group_id);
    let camp_id = crate::util::s(&group["location"]);
    let Some(camp) = crate::util::array(&graph["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == camp_id)
    else {
        return json!({});
    };
    let plan;
    if kind == "bandit_plan" {
        if (crate::conflict::bandit_scouting::enabled(state, graph)
            && crate::conflict::bandit_scouting::away(state, graph, group_id, day))
            || crate::util::i(&state["bandit_plans"]["sequence"]) >= 100_000_000
            || !crate::util::s(&group["raid_target"]).is_empty()
            || active.is_some()
            || crate::util::s(&group["status"]) != "settled"
            || crate::util::s(&camp["occupant_group"]) != group_id
            || !eligible_ruin(camp, group_id)
            || crate::util::i(&group["provisions"]) >= crate::util::i(&group["population"]) * 21
            || stock(camp) >= crate::util::i(&group["population"]) * 14
        {
            return json!({});
        }
        let records = crate::util::object(&state["bandit_plans"]["records"]);
        if records.map_or(0, |m| m.len()) >= LIMIT
            && records
                .into_iter()
                .flat_map(|m| m.values())
                .all(|r| ["preparing", "traveling"].contains(&crate::util::s(&r["phase"])))
        {
            return json!({});
        }
        let adults = members
            .iter()
            .filter(|id| day - crate::util::i(&state["people"][*id]["born_day"]) >= 16 * 365)
            .count() as i64;
        let mut targets = std::collections::BTreeSet::new();
        for id in &members {
            if let Some(known) = state["people"][id]["knowledge"].as_object() {
                targets.extend(known.keys().cloned());
            }
        }
        let mut choices = Vec::new();
        for target in targets {
            if target == camp_id {
                continue;
            }
            let Some(site) = crate::util::array(&graph["sites"])
                .iter()
                .find(|s| crate::util::s(&s["id"]) == target)
            else {
                continue;
            };
            if site["kind"] != "settlement" {
                continue;
            }
            let info = crate::economy::knowledge::report_for(state, group_id, &target, day);
            if info.is_null() || info["food_status"] != "surplus" || info["occupied"] != true {
                continue;
            }
            let outward = crate::economy::routes::path(graph, camp_id, &target);
            if outward.len() < 2
                || outward.len() > MAX_PATH
                || day + (outward.len() as i64 - 1) * 7 + 2 - crate::util::i(&info["observed_day"])
                    > 30
            {
                continue;
            }
            let population = crate::util::i(&group["population"]);
            let required = population * ((outward.len() as i64 - 1) * 7 + 2);
            let deficit =
                (required - (crate::util::i(&group["provisions"]) - population).max(0)).max(0);
            let gain = adults * 3 - population;
            if deficit > 0 && gain <= 0 {
                continue;
            }
            let prep = if deficit == 0 {
                0
            } else {
                (deficit + gain.max(1) - 1) / gain.max(1)
            };
            let camp_food = stock(camp);
            if prep > 14
                || day + prep + (outward.len() as i64 - 1) * 7 + 2
                    - crate::util::i(&info["observed_day"])
                    > 30
                || camp_food < deficit + prep * population
            {
                continue;
            }
            let mut back = outward.clone();
            back.reverse();
            if !back.is_empty() {
                back.remove(0);
            }
            let mut route = outward.clone();
            route.extend(back);
            choices.push(json!({"outward":outward,"route":route,"target":target,"required":required,"information":info,"population":population,"members":members,"camp":camp_id,"preparation_days":prep,"need":{"carried":crate::util::i(&group["provisions"]),"camp_food":camp_food,"population":population,"reserve_days":21,"camp_days":14}}));
        }
        choices.sort_by(|a, b| {
            crate::util::i(&a["required"])
                .cmp(&crate::util::i(&b["required"]))
                .then_with(|| crate::util::s(&a["target"]).cmp(crate::util::s(&b["target"])))
        });
        let Some(candidate) = choices.into_iter().next() else {
            return json!({});
        };
        plan = candidate;
    } else {
        let Some(row) = active else { return json!({}) };
        if crate::util::s(&row["phase"]) != "preparing" {
            return json!({});
        }
        let valid = valid_plan(state, graph, group, row, day);
        if kind == "bandit_depart" && !valid
            || kind == "bandit_depart"
                && crate::util::i(&group["provisions"]) < crate::util::i(&row["required"])
            || kind == "bandit_cancel" && valid
        {
            return json!({});
        }
        plan = row.clone();
    }
    let context = plan.clone();
    json!({"kind":kind,"action_id":format!("{}/bandit/{kind}/{group_id}/day/{day}",crate::util::s(&graph["world"])),"day":day,"group":group_id,"target":crate::util::s(&plan["target"]),"workers":1,"plan":plan,"bandit_context":context,"expected":{"group":group,"camp":camp,"revision":crate::util::i(&state["bandit_plans"]["revision"]),"members":members}})
}

pub fn commit(world: &mut Value, proposal: &Value) -> Result<Value, String> {
    let kind = crate::util::s(&proposal["kind"]);
    let group_id = crate::util::s(&proposal["group"]);
    let day = crate::util::i(&proposal["day"]);
    let fresh = propose(
        &world["society"],
        &world["regional_graph"],
        group_id,
        kind,
        day,
    );
    if fresh.is_null() || fresh.as_object().map_or(true, |m| m.is_empty()) || fresh != *proposal {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    if let Err(error) = crate::actions::claim(world, proposal) {
        if error == "decision_declined" {
            return Ok(
                json!({"committed":false,"reason":"decision_declined","action_id":proposal["action_id"]}),
            );
        }
        return Err(error);
    }
    let action = crate::util::s(&proposal["action_id"]).to_owned();
    let decision = world["society"]["decisions"][&action].clone();
    if decision["accepted"] != true {
        return Ok(json!({"committed":false,"reason":"decision_declined","action_id":action}));
    }
    let group_idx = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| crate::util::s(&g["id"]) == group_id)
        .ok_or("bandit group disappeared")?;
    let row_id;
    if kind == "bandit_plan" {
        let book = &mut world["society"]["bandit_plans"];
        book["sequence"] = json!(crate::util::i(&book["sequence"]) + 1);
        row_id = format!("bandit-plan/{}", crate::util::i(&book["sequence"]));
        let row = json!({"id":row_id,"group":group_id,"phase":"preparing","day":day,"closed_day":-1,"departed_day":-1,"reason":"","outward":proposal["plan"]["outward"],"route":proposal["plan"]["route"],"target":proposal["target"],"camp":proposal["plan"]["camp"],"required":proposal["plan"]["required"],"population":proposal["plan"]["population"],"members":proposal["plan"]["members"],"opening":decision,"departure":{},"cancellation":{},"raid":{},"outcome":{}});
        book["records"][&row_id] = row;
        world["society"]["groups"][group_id]["bandit_plan_policy"] = json!(1);
        world["society"]["groups"][group_id]["bandit_plan_id"] = json!(row_id);
    } else {
        row_id = crate::util::s(&proposal["plan"]["id"]).to_owned();
        if kind == "bandit_depart" {
            let camp_id =
                crate::util::s(&world["society"]["bandit_plans"]["records"][&row_id]["camp"])
                    .to_owned();
            let route = world["society"]["bandit_plans"]["records"][&row_id]["route"].clone();
            let target = world["society"]["bandit_plans"]["records"][&row_id]["target"].clone();
            {
                let row = &mut world["society"]["bandit_plans"]["records"][&row_id];
                row["phase"] = json!("traveling");
                row["departed_day"] = json!(day);
                row["departure"] = decision;
            }
            if let Some(site) = world["regional_graph"]["sites"]
                .as_array_mut()
                .and_then(|sites| {
                    sites
                        .iter_mut()
                        .find(|s| crate::util::s(&s["id"]) == camp_id)
                })
            {
                site["occupant_group"] = json!("");
            }
            let group = &mut world["regional_graph"]["groups"][group_idx];
            group["source"] = json!(camp_id);
            group["destination"] = json!(camp_id);
            group["route"] = route;
            group["route_index"] = json!(0);
            group["raid_target"] = target;
            group["status"] = json!("traveling");
            group["last_step_day"] = json!(day);
            group["growth_days"] = json!(0);
        } else {
            let row = &mut world["society"]["bandit_plans"]["records"][&row_id];
            row["phase"] = json!("cancelled");
            row["closed_day"] = json!(day);
            row["reason"] = json!("outdated report, route, membership or preparation deadline");
            row["cancellation"] = decision;
            world["society"]["groups"][group_id]
                .as_object_mut()
                .unwrap()
                .remove("bandit_plan_id");
        }
    }
    world["society"]["bandit_plans"]["revision"] =
        json!(crate::util::i(&world["society"]["bandit_plans"]["revision"]) + 1);
    let chunk = world["regional_graph"]["sites"]
        .as_array()
        .and_then(|sites| {
            sites
                .iter()
                .find(|s| crate::util::s(&s["id"]) == crate::util::s(&proposal["plan"]["camp"]))
        })
        .map(|s| s["chunk"].clone())
        .unwrap_or(json!([]));
    let receipt = crate::history::record(
        world,
        "group",
        kind,
        group_id,
        json!({"action_id":action,"plan":world["society"]["bandit_plans"]["records"][&row_id],"group_before":proposal["expected"]["group"],"provisions_unchanged":true}),
        day,
        "weighted_choice",
        chunk,
    );
    crate::actions::complete_action(&mut world["regional_graph"], &action, receipt);
    crate::residents::complete(world, &action, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt}))
}

pub fn validate(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let Some(book) = state.get("bandit_plans") else {
        if crate::util::object(&state["groups"])
            .into_iter()
            .flat_map(|m| m.values())
            .any(|m| m.get("bandit_plan_policy").is_some() || m.get("bandit_plan_id").is_some())
        {
            return vec!["Resident bandits lost their original plan registry".into()];
        }
        return Vec::new();
    };
    let day = crate::util::i(&world["regional_graph"]["simulation_day"]);
    if !book.is_object()
        || book.as_object().map_or(0, |m| m.len()) != 5
        || !crate::util::whole(&book["version"], 1, 1)
        || !crate::util::whole(&book["started_day"], 0, day)
        || !crate::util::whole(&book["sequence"], 0, 100_000_000)
        || !crate::util::whole(
            &book["revision"],
            crate::util::i(&book["sequence"]),
            1_000_000_000,
        )
        || !book["records"].is_object()
        || book["records"].as_object().map_or(usize::MAX, |m| m.len()) > LIMIT
    {
        return vec!["Invalid bandit plan registry".into()];
    }
    let mut active_groups = std::collections::BTreeMap::new();
    for (id, row) in book["records"].as_object().unwrap() {
        let serial = id
            .strip_prefix("bandit-plan/")
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0);
        let ongoing = ["preparing", "traveling"].contains(&crate::util::s(&row["phase"]));
        if crate::util::s(&row["id"]) != id
            || row.as_object().map_or(0, |m| m.len()) != 19
            || !crate::util::whole(&json!(serial), 1, crate::util::i(&book["sequence"]))
            || !crate::util::whole(&row["day"], crate::util::i(&book["started_day"]) + 1, day)
            || !["preparing", "traveling", "cancelled", "returned", "lost"]
                .contains(&crate::util::s(&row["phase"]))
            || !crate::util::whole(
                &row["closed_day"],
                if ongoing {
                    -1
                } else {
                    crate::util::i(&row["day"])
                },
                if ongoing { -1 } else { day },
            )
            || !crate::util::whole(&row["population"], 1, 100_000)
            || crate::util::array(&row["members"]).len()
                != crate::util::i(&row["population"]) as usize
            || !crate::util::array(&row["members"])
                .iter()
                .all(|m| state["people"][crate::util::s(m)].is_object())
            || crate::util::array(&row["outward"]).len() < 2
            || crate::util::array(&row["outward"]).len() > MAX_PATH
            || !row["opening"].is_object()
            || !row["departure"].is_object()
            || !row["cancellation"].is_object()
            || !row["raid"].is_object()
            || !row["outcome"].is_object()
        {
            return vec![format!("Invalid bandit plan {id}")];
        }
        let mut expected_route = crate::util::array(&row["outward"]).to_vec();
        let mut back = crate::util::array(&row["outward"]).to_vec();
        back.reverse();
        if !back.is_empty() {
            back.remove(0);
        }
        expected_route.extend(back);
        if !crate::util::same(&row["route"], &json!(expected_route))
            || crate::util::i(&row["required"])
                != crate::util::i(&row["population"])
                    * ((crate::util::array(&row["outward"]).len() as i64 - 1) * 7 + 2)
            || !proof(
                state,
                row,
                &row["opening"],
                "bandit_plan",
                crate::util::i(&row["day"]),
            )
            || crate::util::array(&row["outward"]).iter().any(|place| {
                !crate::util::array(&world["regional_graph"]["sites"])
                    .iter()
                    .any(|site| site["id"] == *place)
            })
        {
            return vec![format!(
                "Bandit plan changed its accepted route or named opening choice {id}"
            )];
        }
        let context = &row["opening"]["bandit_context"];
        for key in [
            "outward",
            "route",
            "target",
            "required",
            "population",
            "members",
            "camp",
        ] {
            if !crate::util::same(&context[key], &row[key]) {
                return vec![format!("Bandit plan changed its accepted intent {id}")];
            }
        }
        let information = &row["opening"]["information"];
        if information["site_id"] != row["target"]
            || information["food_status"] != "surplus"
            || information["occupied"] != true
            || !state["people"][crate::util::s(&information["observer_id"])].is_object()
            || !crate::util::array(&row["members"])
                .iter()
                .any(|m| m == &information["holder_id"])
        {
            return vec![format!("Bandit plan lost its dated food opportunity {id}")];
        }
        let departed = row["departure"]
            .as_object()
            .map_or(false, |m| !m.is_empty());
        if departed {
            let departure_day = crate::util::i(&row["departed_day"]);
            if !crate::util::whole(&row["departed_day"], crate::util::i(&row["day"]) + 1, day)
                || !proof(
                    state,
                    row,
                    &row["departure"],
                    "bandit_depart",
                    departure_day,
                )
                || !crate::util::same(
                    &row["departure"]["bandit_context"]["opening"],
                    &row["opening"],
                )
            {
                return vec![format!("Bandit plan lacks its actual crew departure {id}")];
            }
        } else if crate::util::i(&row["departed_day"]) != -1
            || ["traveling", "returned"].contains(&crate::util::s(&row["phase"]))
        {
            return vec![format!("Bandit plan journey has no departure {id}")];
        }
        let cancelled = row["phase"] == "cancelled";
        if cancelled {
            if departed
                || !proof(
                    state,
                    row,
                    &row["cancellation"],
                    "bandit_cancel",
                    crate::util::i(&row["closed_day"]),
                )
            {
                return vec![format!(
                    "Bandit plan cancellation lacks its actual choice {id}"
                )];
            }
        } else if row["cancellation"]
            .as_object()
            .map_or(false, |m| !m.is_empty())
        {
            return vec![format!("Bandit plan invented a cancellation {id}")];
        }
        let raid = &row["raid"];
        if raid.as_object().map_or(false, |m| !m.is_empty())
            && (!departed
                || raid.as_object().map_or(0, |m| m.len()) != 6
                || raid["target"] != row["target"]
                || !crate::util::whole(&raid["day"], crate::util::i(&row["departed_day"]) + 1, day)
                || !crate::util::whole(&raid["receipt"], 1, 9_000_000_000_000_000)
                || !crate::util::whole(&raid["population"], 1, 100_000)
                || crate::util::array(&raid["members"]).len()
                    != crate::util::i(&raid["population"]) as usize
                || !crate::util::array(&raid["members"])
                    .iter()
                    .all(|p| state["people"][crate::util::s(p)].is_object())
                || !crate::util::whole(
                    &raid["quantity"],
                    0,
                    crate::util::i(&raid["population"]) * 14,
                ))
        {
            return vec![format!("Bandit plan lost its actual raid consequence {id}")];
        }
        if ["returned", "lost"].contains(&crate::util::s(&row["phase"])) {
            let expected_status = if row["phase"] == "returned" {
                "settled"
            } else {
                "dissolved"
            };
            let min_population = if row["phase"] == "returned" { 1 } else { 0 };
            let max_population = if row["phase"] == "returned" {
                100_000
            } else {
                0
            };
            if row["outcome"].as_object().map_or(0, |m| m.len()) != 5
                || crate::util::i(&row["outcome"]["day"]) != crate::util::i(&row["closed_day"])
                || !crate::util::whole(&row["outcome"]["receipt"], 1, 9_000_000_000_000_000)
                || !crate::util::array(&world["regional_graph"]["sites"])
                    .iter()
                    .any(|s| s["id"] == row["outcome"]["location"])
                || row["outcome"]["status"] != expected_status
                || !crate::util::whole(
                    &row["outcome"]["population"],
                    min_population,
                    max_population,
                )
            {
                return vec![format!(
                    "Bandit plan lost its actual arrival or mortality outcome {id}"
                )];
            }
        } else if row["outcome"].as_object().map_or(false, |m| !m.is_empty()) {
            return vec![format!("Bandit plan invented a terminal outcome {id}")];
        }
        if ongoing {
            let group_id = crate::util::s(&row["group"]);
            if active_groups
                .insert(group_id.to_owned(), id.clone())
                .is_some()
                || crate::util::s(&state["groups"][group_id]["bandit_plan_id"]) != id.as_str()
            {
                return vec![format!(
                    "Bandit active intent is missing or duplicated {id}"
                )];
            }
            let group = crate::util::array(&world["regional_graph"]["groups"])
                .iter()
                .find(|g| crate::util::s(&g["id"]) == group_id);
            let raid_pending = row["raid"].as_object().map_or(false, |m| !m.is_empty());
            if group.map_or(true, |g| {
                g["kind"] != "bandit"
                    || g["status"] == "dissolved"
                    || row["phase"] == "preparing"
                        && (g["status"] != "settled"
                            || g["location"] != row["camp"]
                            || !crate::util::s(&g["raid_target"]).is_empty())
                    || row["phase"] == "traveling"
                        && (!(crate::util::s(&g["status"]) == "traveling"
                            || crate::util::s(&g["status"]) == "stranded")
                            || crate::util::s(&g["raid_target"])
                                != if raid_pending {
                                    ""
                                } else {
                                    crate::util::s(&row["target"])
                                })
            }) {
                return vec![format!("Bandit active plan lost its group {id}")];
            }
        }
    }
    for (group_id, meta) in crate::util::object(&state["groups"])
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if meta.get("bandit_plan_policy").is_some() && meta["bandit_plan_policy"] != 1
            || meta.get("bandit_plan_id").is_some()
                && meta["bandit_plan_id"]
                    != active_groups
                        .get(group_id)
                        .cloned()
                        .map(Value::String)
                        .unwrap_or(Value::Null)
        {
            return vec![format!(
                "Bandit metadata lost its actual active plan {group_id}"
            )];
        }
    }
    Vec::new()
}

pub fn advance(world: &mut Value, group_id: &str, day: i64) -> Result<(), String> {
    let group = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .find(|g| crate::util::s(&g["id"]) == group_id)
        .cloned();
    let Some(group) = group else { return Ok(()) };
    if !enabled(&world["society"], &world["regional_graph"])
        || crate::util::s(&group["kind"]) != "bandit"
        || crate::util::s(&group["status"]) == "dissolved"
    {
        return Ok(());
    }
    if let Some(row) = active(&world["society"], group_id).cloned() {
        if crate::util::s(&row["phase"]) == "preparing" {
            let kind = if valid_plan(
                &world["society"],
                &world["regional_graph"],
                &group,
                &row,
                day,
            ) {
                "bandit_depart"
            } else {
                "bandit_cancel"
            };
            let proposal = propose(
                &world["society"],
                &world["regional_graph"],
                group_id,
                kind,
                day,
            );
            if !proposal.as_object().map_or(true, |m| m.is_empty()) {
                let _ = commit(world, &proposal)?;
            }
            if let Some(current) = active(&world["society"], group_id).cloned() {
                let current_group = crate::util::array(&world["regional_graph"]["groups"])
                    .iter()
                    .find(|g| crate::util::s(&g["id"]) == group_id)
                    .cloned()
                    .unwrap_or(Value::Null);
                if crate::util::s(&current["phase"]) == "preparing"
                    && valid_plan(
                        &world["society"],
                        &world["regional_graph"],
                        &current_group,
                        &current,
                        day,
                    )
                {
                    prepare_food(world, group_id, &current, day)?;
                }
            }
        }
    } else {
        let proposal = propose(
            &world["society"],
            &world["regional_graph"],
            group_id,
            "bandit_plan",
            day,
        );
        if !proposal.as_object().map_or(true, |m| m.is_empty()) {
            let _ = commit(world, &proposal)?;
        }
    }
    Ok(())
}

pub fn prepare_food(
    world: &mut Value,
    group_id: &str,
    row: &Value,
    day: i64,
) -> Result<(), String> {
    let Some(gi) = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| crate::util::s(&g["id"]) == group_id)
    else {
        return Ok(());
    };
    let camp_id = crate::util::s(&row["camp"]).to_owned();
    let Some(si) = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|s| crate::util::s(&s["id"]) == camp_id)
    else {
        return Ok(());
    };
    let sources = [
        (
            "food_reserve",
            "ledger_transferred",
            "ruin-salvage",
            "ruin",
            "salvage_transfer",
            camp_id.clone(),
        ),
        (
            "forage_stock",
            "forage_ledger_gathered",
            "group-forage",
            "ecology",
            "wild_food_gathered",
            format!("ecology/{camp_id}"),
        ),
    ];
    for (stock_field, ledger_field, kind, domain, receipt, origin) in sources {
        let capacity = crate::residents::available_workers_in_state(
            &world["society"],
            group_id,
            day,
            "",
        )
        .len() as i64
            * 3;
        let need = (crate::util::i(&row["required"])
            + crate::util::i(&world["regional_graph"]["groups"][gi]["population"])
            - crate::util::i(&world["regional_graph"]["groups"][gi]["provisions"]))
        .max(0);
        let requested = capacity.min(need);
        if requested <= 0 || crate::util::i(&world["regional_graph"]["sites"][si][stock_field]) <= 0
        {
            continue;
        }
        let data =
            json!({"group":group_id,"plan":row["id"],"purpose":"chosen expedition supplies"});
        let p = crate::economy::commerce::propose_stock_to_group(
            &world["regional_graph"]["groups"][gi],
            &world["regional_graph"]["sites"][si],
            day - 1,
            day,
            crate::util::s(&world["regional_graph"]["world"]),
            kind,
            stock_field,
            ledger_field,
            requested,
            &origin,
            domain,
            receipt,
            &camp_id,
            &data,
        );
        if !p.as_object().map_or(true, |m| m.is_empty()) {
            crate::economy::commerce::commit_stock_to_group(world, &p)?;
        }
    }
    Ok(())
}

fn proof(state: &Value, row: &Value, value: &Value, kind: &str, day: i64) -> bool {
    if !value.is_object() || !value["bandit_context"].is_object() {
        return false;
    }
    let actor = crate::util::s(&value["actor_id"]);
    let action = format!(
        "{}/bandit/{kind}/{}/day/{day}",
        crate::util::s(&state["world"]),
        crate::util::s(&row["group"])
    );
    let category = if kind == "bandit_plan" {
        "raid"
    } else if kind == "bandit_depart" {
        "travel"
    } else {
        "settle"
    };
    if crate::util::s(&value["id"]) != action
        || crate::util::i(&value["day"]) != day
        || crate::util::s(&value["action"]) != kind
        || crate::util::s(&value["chosen"]) != kind
        || value["accepted"] != true
        || actor.is_empty()
        || !state["people"][actor].is_object()
        || day - crate::util::i(&state["people"][actor]["born_day"]) < 16 * 365
        || !value["labor"].is_object()
        || !crate::util::array(&value["labor"]["workers"]).len().gt(&0)
        || crate::util::i(&value["labor"]["person_days"])
            != crate::util::array(&value["labor"]["workers"]).len() as i64
        || !crate::util::whole(&value["options"][category], 1, 1_000_000_000)
        || !crate::util::whole(&value["options"]["wait"], 0, 1_000_000)
        || !crate::util::array(&value["member_ids"])
            .iter()
            .all(|person| state["people"][crate::util::s(person)].is_object())
        || kind != "bandit_cancel" && !crate::util::same(&value["member_ids"], &row["members"])
    {
        return false;
    }
    let workers = crate::util::array(&value["labor"]["workers"]);
    if kind == "bandit_depart" {
        let adults = crate::util::array(&row["members"])
            .iter()
            .filter(|person| {
                day - crate::util::i(&state["people"][crate::util::s(person)]["born_day"])
                    >= 16 * 365
            })
            .map(|person| crate::util::s(person).to_owned())
            .collect::<Vec<_>>();
        adults
            == workers
                .iter()
                .map(|v| crate::util::s(v).to_owned())
                .collect::<Vec<_>>()
            && adults.iter().any(|id| id == actor)
    } else {
        workers.len() == 1 && crate::util::s(&workers[0]) == actor
    }
}

pub fn after_raid(
    world: &mut Value,
    group_id: &str,
    target_id: &str,
    day: i64,
    result: &Value,
) -> Result<(), String> {
    if !enabled(&world["society"], &world["regional_graph"]) || result["committed"] != true {
        return Ok(());
    }
    let action = crate::util::s(&result["action_id"]).to_owned();
    let actor = crate::util::s(&world["society"]["decisions"][&action]["actor_id"]).to_owned();
    if actor.is_empty() {
        return Err("bandit raid has no named observing actor".into());
    }
    let Some(ti) = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|site| crate::util::s(&site["id"]) == target_id)
    else {
        return Err("bandit raid target disappeared before observation".into());
    };
    let target = world["regional_graph"]["sites"][ti].clone();
    let report = crate::economy::knowledge::facts(
        &target,
        &world["society"]["people"][&actor],
        day,
        "raid_observation",
    );
    let recipients = crate::util::array(&world["society"]["decisions"][&action]["member_ids"])
        .iter()
        .map(|id| crate::util::s(id).to_owned())
        .collect::<Vec<_>>();
    let actor_name = world["society"]["people"][&actor]["name"].clone();
    for person in &recipients {
        if world["society"]["people"][person].is_object() {
            crate::economy::knowledge::learn(
                &mut world["society"]["people"][person],
                &report,
                day,
                &actor,
            );
        }
    }
    if let Some(row_id) =
        active(&world["society"], group_id).map(|r| crate::util::s(&r["id"]).to_owned())
    {
        let row = world["society"]["bandit_plans"]["records"][&row_id].clone();
        world["society"]["bandit_plans"]["records"][&row_id]["raid"] = json!({"day":day,"receipt":result["receipt"],"quantity":result["quantity"],"target":target_id,"population":world["regional_graph"]["groups"].as_array().into_iter().flatten().find(|g|crate::util::s(&g["id"])==group_id).map(|g|g["population"].clone()).unwrap_or(json!(0)),"members":recipients});
        world["society"]["bandit_plans"]["revision"] =
            json!(crate::util::i(&world["society"]["bandit_plans"]["revision"]) + 1);
        let _ = row;
    }
    let chunk = target["chunk"].clone();
    crate::history::record(
        world,
        "knowledge",
        "raid_observation",
        group_id,
        json!({"action_id":action,"report":report,"actor_name":actor_name}),
        day * crate::DAY,
        &format!("history/{}", crate::util::i(&result["receipt"])),
        chunk,
    );
    Ok(())
}

pub fn finish(world: &mut Value, group_id: &str, day: i64) -> Result<(), String> {
    if !enabled(&world["society"], &world["regional_graph"]) {
        return Ok(());
    }
    let Some(row_id) =
        active(&world["society"], group_id).map(|r| crate::util::s(&r["id"]).to_owned())
    else {
        return Ok(());
    };
    let Some(gi) = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| crate::util::s(&g["id"]) == group_id)
    else {
        return Ok(());
    };
    let group = world["regional_graph"]["groups"][gi].clone();
    let mut phase = "";
    let mut cause = String::new();
    let mut receipt = 0;
    if group["status"] == "dissolved" {
        let action = format!(
            "{}/regional/group-starvation/{group_id}/day/{day}",
            crate::util::s(&world["regional_graph"]["world"])
        );
        receipt = crate::util::i(&world["regional_graph"]["committed_actions"][action]);
        if receipt > 0 {
            phase = "lost";
            cause = format!("history/{receipt}");
        }
    } else if world["society"]["bandit_plans"]["records"][&row_id]["phase"] == "traveling"
        && group["status"] == "settled"
    {
        let action = format!(
            "{}/regional/group-arrival/{group_id}/day/{day}",
            crate::util::s(&world["regional_graph"]["world"])
        );
        receipt = crate::util::i(&world["regional_graph"]["committed_actions"][action]);
        if receipt > 0 {
            phase = "returned";
            cause = format!("history/{receipt}");
        }
    }
    if phase.is_empty() {
        return Ok(());
    }
    let row = &mut world["society"]["bandit_plans"]["records"][&row_id];
    row["phase"] = json!(phase);
    row["reason"] = json!(if phase == "lost" {
        "actual group starvation"
    } else if group["location"] == row["camp"] {
        "returned to camp"
    } else {
        "settled at an alternate ruin"
    });
    row["outcome"] = json!({"day":day,"receipt":receipt,"location":group["location"],"population":group["population"],"status":group["status"]});
    row["closed_day"] = json!(day);
    world["society"]["bandit_plans"]["revision"] =
        json!(crate::util::i(&world["society"]["bandit_plans"]["revision"]) + 1);
    if world["society"]["groups"][group_id].is_object() {
        world["society"]["groups"][group_id]
            .as_object_mut()
            .unwrap()
            .remove("bandit_plan_id");
    }
    crate::history::record(
        world,
        "group",
        &format!("bandit_plan_{phase}"),
        group_id,
        json!({"plan":world["society"]["bandit_plans"]["records"][&row_id],"outcome_location":group["location"]}),
        day * crate::DAY,
        &cause,
        json!([]),
    );
    Ok(())
}
