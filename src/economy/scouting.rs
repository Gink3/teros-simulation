//! Resident scouting parties and dated local observations.
use serde_json::{json, Value};

const RATIONS: i64 = 16;
const STEP_DAYS: i64 = 7;
fn i(v: &Value) -> i64 {
    crate::util::i(v)
}
fn s(v: &Value) -> &str {
    crate::util::s(v)
}
fn site(graph: &Value, id: &str) -> Value {
    crate::util::find(&graph["sites"], id)
        .cloned()
        .unwrap_or(Value::Null)
}
fn road(graph: &Value, a: &str, b: &str) -> Value {
    crate::util::array(&graph["roads"])
        .iter()
        .find(|r| {
            ((s(&r["from"]) == a && s(&r["to"]) == b) || (s(&r["from"]) == b && s(&r["to"]) == a))
                && i(&r["condition"]) > 0
        })
        .cloned()
        .unwrap_or(Value::Null)
}

fn contact_policy(state: &Value, home: &str) -> bool {
    state["frontier"]["parties"]
        .as_object()
        .map_or(false, |parties| {
            parties.values().any(|p| {
                p["connections_enabled"] == true
                    && s(&p["status"]) == "established"
                    && s(&p["settlement_id"]) == home
            })
        })
}

fn camp_return_possible(world: &Value, mission: &Value, group_id: &str) -> bool {
    if s(&mission["purpose"]) != "camp_recon" {
        return false;
    }
    let home_group = s(&mission["home_group"]);
    let Some(home) = crate::util::find(&world["regional_graph"]["groups"], home_group) else {
        return false;
    };
    let camp = s(&mission["home"]);
    home["kind"] == "bandit"
        && home["status"] == "settled"
        && s(&home["location"]) == camp
        && i(&home["population"]) > 0
        && crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .any(|site| s(&site["id"]) == camp && s(&site["occupant_group"]) == home_group)
        && crate::util::find(&world["regional_graph"]["groups"], group_id).is_some()
}

pub fn dispatch(world: &mut Value, day: i64) -> Result<(), String> {
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    if day.rem_euclid(7) != 0 {
        return Ok(());
    }
    let mut homes = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .filter(|s| s["kind"] == "settlement")
        .cloned()
        .collect::<Vec<_>>();
    homes.sort_by(|a, b| s(&a["id"]).cmp(s(&b["id"])));
    for home in homes {
        let hid = s(&home["id"]).to_owned();
        if i(&home["population"]) < 2
            || ["abandoned", "ruined"].contains(&s(&home["status"]))
            || i(&home["food_reserve"]) < (i(&home["population"]) - 1) * 4 + RATIONS
        {
            continue;
        }
        if crate::util::array(&world["regional_graph"]["groups"]).len() >= 512 {
            continue;
        }
        let mut adults = 0;
        let mut children = 0;
        for person in crate::residents::members(world, &hid) {
            if day - i(&world["society"]["people"][&person]["born_day"]) >= 16 * 365 {
                adults += 1;
            } else {
                children += 1;
            }
        }
        if children > 0 && adults < 2 {
            continue;
        }
        if !contact_policy(&world["society"], &hid)
            && i(&home["stress_days"]) == 0
            && i(&home["food_reserve"]) >= i(&home["population"]) * 90
        {
            continue;
        }
        if crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .any(|g| {
                g["kind"] == "scout" && s(&g["source"]) == hid && s(&g["status"]) != "dissolved"
            })
        {
            continue;
        }
        let mut targets = Vec::new();
        for r in crate::util::array(&world["regional_graph"]["roads"]) {
            let other = if s(&r["from"]) == hid {
                s(&r["to"])
            } else if s(&r["to"]) == hid {
                s(&r["from"])
            } else {
                continue;
            };
            if i(&r["condition"]) <= 0 {
                continue;
            }
            let t = site(&world["regional_graph"], other);
            if t["kind"] == "settlement"
                && crate::economy::knowledge::report_for(&world["society"], &hid, other, day)
                    .as_object()
                    .map_or(true, |m| m.is_empty())
            {
                targets.push(t)
            }
        }
        targets.sort_by(|a, b| s(&a["id"]).cmp(s(&b["id"])));
        let Some(target) = targets.first() else {
            continue;
        };
        let tid = s(&target["id"]).to_owned();
        let id = format!(
            "{}/scout/depart/{hid}/day/{day}",
            s(&world["regional_graph"]["world"])
        );
        let mut eligible = crate::residents::available_workers_in_state(
            &world["society"],
            &hid,
            day,
            "scout_departure",
        );
        eligible.retain(|p| s(&world["society"]["people"][p]["location"]) == hid);
        if eligible.is_empty() {
            continue;
        }
        let proposal = json!({"kind":"scout_departure","action_id":id,"day":day,"source":hid,"target":tid,"eligible_workers":[eligible[0]],"workers":1});
        match crate::actions::claim(world, &proposal) {
            Ok(()) => {}
            Err(e) if e == "decision_declined" || e == "workers_unavailable" => continue,
            Err(e) => return Err(e),
        }
        let actor = s(&world["society"]["decisions"][&id]["actor_id"]).to_owned();
        let gid = format!("scout/{hid}/{day}");
        world["regional_graph"]["groups"].as_array_mut().unwrap().push(json!({"id":gid,"kind":"scout","source":hid,"origin_controller":home["controller"],"raid_target":"","destination":hid,"location":hid,"route":[hid,tid,hid],"route_index":0,"population":1,"provisions":RATIONS,"provision_batches":{"scout allocation":RATIONS},"created_day":day,"last_step_day":day,"status":"traveling","growth_days":0}));
        world["society"]["groups"][&gid] = json!({"name":format!("{} scouting party",s(&world["society"]["people"][&actor]["name"])),"scouting":{"home":hid,"target":tid,"person_id":actor,"phase":"outbound","dispatched_day":day,"purpose":if contact_policy(&world["society"],&hid){"community_contacts"}else{"food_information"}}});
        world["society"]["people"][&actor]["location"] = json!(gid);
        if let Some(h) = world["regional_graph"]["sites"]
            .as_array_mut()
            .and_then(|a| a.iter_mut().find(|s| s["id"] == hid))
        {
            h["population"] = json!(i(&h["population"]) - 1);
            h["food_reserve"] = json!(i(&h["food_reserve"]) - RATIONS);
            h["ledger_transferred"] = json!(i(&h["ledger_transferred"]) + RATIONS);
        }
        let receipt = crate::history::record(
            world,
            "scouting",
            "departed",
            &gid,
            json!({"action_id":id,"person_id":actor,"home":hid,"target":tid,"rations":RATIONS}),
            day,
            "resident_information_need",
            home["chunk"].clone(),
        );
        crate::actions::complete(world, &id, receipt)?;
    }
    Ok(())
}

fn observe(world: &mut Value, gid: &str, site_id: &str, day: i64) -> Result<Value, String> {
    let aid = format!(
        "{}/scout/observe/{gid}/at/{site_id}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let p = json!({"kind":"site_scouting","action_id":aid,"day":day,"group":gid,"site":site_id});
    crate::actions::claim(world, &p)?;
    let actor = s(&world["society"]["groups"][gid]["scouting"]["person_id"]).to_owned();
    let target = site(&world["regional_graph"], site_id);
    let report = crate::economy::knowledge::facts(
        &target,
        &world["society"]["people"][&actor],
        day,
        "local_scout",
    );
    crate::economy::knowledge::learn(
        &mut world["society"]["people"][&actor],
        &report,
        day,
        &actor,
    );
    let receipt = crate::history::record(
        world,
        "scouting",
        "observed",
        gid,
        json!({"action_id":aid,"report":report}),
        day,
        "local_observation",
        target["chunk"].clone(),
    );
    crate::actions::complete(world, &aid, receipt)?;
    Ok(report)
}

pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    let mut ids = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .filter(|g| {
            g["kind"] == "scout" && g["status"] != "dissolved" && i(&g["created_day"]) < day
        })
        .map(|g| s(&g["id"]).to_owned())
        .collect::<Vec<_>>();
    ids.sort();
    for gid in ids {
        crate::economy::commerce::prepare_mobile_group_supply(world, &gid, day)?;
        let Some(mut group) = crate::util::find(&world["regional_graph"]["groups"], &gid).cloned()
        else {
            continue;
        };
        let Some(mut mission) = world["society"]["groups"][&gid]["scouting"]
            .as_object()
            .cloned()
            .map(Value::Object)
        else {
            continue;
        };
        if i(&group["provisions"]) > 0 {
            let meal = crate::economy::commerce::propose_group_provision_consumption(
                &group,
                day - 1,
                day,
                s(&world["regional_graph"]["world"]),
                "daily",
                1,
                "scout_subsistence",
            );
            if meal.get("kind").is_some() {
                crate::economy::commerce::commit_group_provision_consumption(world, &meal)?;
                group = crate::util::find(&world["regional_graph"]["groups"], &gid)
                    .cloned()
                    .unwrap_or(group);
            }
        } else {
            mission["phase"] = json!("failed");
            world["society"]["groups"][&gid]["scouting"] = mission;
            continue;
        }
        if s(&mission["phase"]) == "outbound" && s(&group["location"]) == s(&mission["target"]) {
            let report = observe(world, &gid, s(&group["location"]), day)?;
            mission["phase"] = json!("returning");
            mission["report"] = report;
        }
        let route = crate::util::array(&group["route"]).to_vec();
        let next = i(&group["route_index"]).max(0) as usize + 1;
        if day - i(&group["last_step_day"]) >= STEP_DAYS && next < route.len() {
            let from = s(&group["location"]).to_owned();
            let to = s(&route[next]).to_owned();
            if !road(&world["regional_graph"], &from, &to).is_null() {
                let aid = format!(
                    "{}/regional/group-travel/{gid}/day/{day}",
                    s(&world["regional_graph"]["world"])
                );
                let proposal = json!({"kind":"scout_travel","action_id":aid,"day":day,"group":gid});
                crate::actions::claim(world, &proposal)?;
                let ix = crate::util::array(&world["regional_graph"]["groups"])
                    .iter()
                    .position(|g| s(&g["id"]) == gid)
                    .unwrap();
                world["regional_graph"]["groups"][ix]["route_index"] = json!(next);
                world["regional_graph"]["groups"][ix]["location"] = json!(to);
                world["regional_graph"]["groups"][ix]["last_step_day"] = json!(day);
                let mut effect = json!({"action_id":aid,"from":from,"location":to,"route_index":next,"population":1,"destination":group["destination"]});
                let mut camp_pending = false;
                if next + 1 == route.len() {
                    if camp_return_possible(world, &mission, &gid) {
                        camp_pending = true;
                        effect["outcome"] = json!("camp_admission_pending");
                        effect["person_id"] = mission["person_id"].clone();
                        effect["home_group"] = mission["home_group"].clone();
                        effect["report_delivered"] = json!(false);
                    } else {
                        let home = s(&mission["home"]).to_owned();
                        let home_index = crate::util::array(&world["regional_graph"]["sites"])
                            .iter()
                            .position(|v| s(&v["id"]) == home);
                        if let Some(h) = home_index {
                            let available = i(&world["regional_graph"]["sites"][h]["population"])
                                < i(&world["regional_graph"]["sites"][h]["housing_capacity"])
                                && !["abandoned", "ruined"]
                                    .contains(&s(&world["regional_graph"]["sites"][h]["status"]));
                            if available {
                                let returned =
                                    i(&world["regional_graph"]["groups"][ix]["provisions"]);
                                world["regional_graph"]["sites"][h]["population"] = json!(
                                    i(&world["regional_graph"]["sites"][h]["population"]) + 1
                                );
                                world["regional_graph"]["sites"][h]["food_reserve"] = json!(
                                    i(&world["regional_graph"]["sites"][h]["food_reserve"])
                                        + returned
                                );
                                world["regional_graph"]["sites"][h]["ledger_received"] = json!(
                                    i(&world["regional_graph"]["sites"][h]["ledger_received"])
                                        + returned
                                );
                                let actor = s(&mission["person_id"]).to_owned();
                                world["society"]["people"][&actor]["location"] = json!(home);
                                if mission["report"].is_object() {
                                    for person in crate::residents::members(world, &home) {
                                        crate::economy::knowledge::learn(
                                            &mut world["society"]["people"][&person],
                                            &mission["report"],
                                            day,
                                            &actor,
                                        );
                                    }
                                }
                                world["regional_graph"]["groups"][ix]["population"] = json!(0);
                                world["regional_graph"]["groups"][ix]["provisions"] = json!(0);
                                world["regional_graph"]["groups"][ix]["provision_batches"] =
                                    json!({});
                                world["regional_graph"]["groups"][ix]["status"] =
                                    json!("dissolved");
                                mission["phase"] = json!("complete");
                                effect["outcome"] = json!("report_delivered");
                                effect["food_returned"] = json!(returned);
                            } else {
                                world["regional_graph"]["groups"][ix]["status"] = json!("stranded");
                                mission["phase"] = json!("failed");
                                effect["outcome"] = json!("home_unavailable");
                            }
                        }
                    }
                }
                let receipt = crate::history::record(
                    world,
                    "group",
                    "travel",
                    &gid,
                    effect.clone(),
                    day,
                    "scout_mission",
                    json!([]),
                );
                crate::economy::commerce::record_traffic(world, "scout", &from, &to, 1, receipt);
                if camp_pending {
                    if crate::conflict::bandit_scouting::begin_return(
                        world, &gid, day, &aid, receipt,
                    )? {
                        mission = world["society"]["groups"][&gid]["scouting"].clone();
                    } else {
                        return Err("camp_return_state_changed".into());
                    }
                }
                if effect.get("outcome").is_some() {
                    let outcome = s(&effect["outcome"]).to_owned();
                    if !camp_pending {
                        crate::history::record(
                            world,
                            "scouting",
                            &outcome,
                            &gid,
                            effect,
                            day,
                            &format!("history/{receipt}"),
                            json!([]),
                        );
                    }
                }
                crate::actions::complete(world, &aid, receipt)?;
            }
        }
        world["society"]["groups"][&gid]["scouting"] = mission;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scouting_dispatch_requires_open_road_and_food_reserve() {
        let g = json!({"simulation_day":2,"world":"w","sites":[{"id":"a","kind":"settlement","population":2,"food_reserve":24,"status":"stable"},{"id":"b","kind":"settlement"}],"roads":[],"groups":[]});
        let mut w = json!({"regional_graph":g,"society":{"frontier":{"parties":{}},"people":{},"sites":{},"groups":{},"decisions":{}}});
        assert!(dispatch(&mut w, 3).is_ok());
        assert!(crate::util::array(&w["regional_graph"]["groups"]).is_empty());
    }
}
