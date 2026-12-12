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
        let retired = crate::conflict::bandit_scouting::retirable_group_ids(
            &world["regional_graph"],
            &world["setting_history"],
        );
        if crate::util::array(&world["regional_graph"]["groups"])
            .len()
            .saturating_sub(retired.len())
            >= 512
        {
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
        let proposal = json!({"kind":"scout_departure","action_id":id,"day":day,"source":hid,"target":tid,"retire_groups":retired,"eligible_workers":eligible,"workers":1});
        match crate::actions::claim(world, &proposal) {
            Ok(()) => {}
            Err(e) if crate::actions::is_refusal(&e) => continue,
            Err(e) => return Err(e),
        }
        let actor = s(&world["society"]["decisions"][&id]["actor_id"]).to_owned();
        let retired_ids = crate::util::array(&proposal["retire_groups"])
            .iter()
            .map(|v| s(v).to_owned())
            .collect::<std::collections::BTreeSet<_>>();
        world["regional_graph"]["groups"]
            .as_array_mut()
            .unwrap()
            .retain(|g| !retired_ids.contains(s(&g["id"])));
        let gid = format!("scout/{hid}/{day}");
        world["regional_graph"]["groups"].as_array_mut().unwrap().push(json!({"id":gid,"kind":"scout","source":hid,"origin_controller":home["controller"],"raid_target":"","destination":hid,"location":hid,"route":[hid,tid,hid],"route_index":0,"population":1,"provisions":RATIONS,"provision_batches":{(format!("scout allocation/{hid}")):RATIONS},"created_day":day,"last_step_day":day,"status":"traveling","growth_days":0}));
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
            json!({"action_id":id,"person_id":actor,"person_name":world["society"]["people"][&actor]["name"],"home":hid,"target":tid,"rations":RATIONS}),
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
    match crate::actions::claim(world, &p) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => {
            return Ok(json!({}));
        }
        Err(e) => return Err(e),
    }
    let actor = s(&world["society"]["groups"][gid]["scouting"]["person_id"]).to_owned();
    let target = site(&world["regional_graph"], site_id);
    let mut report = crate::economy::knowledge::facts(
        &target,
        &world["society"]["people"][&actor],
        day,
        "local_scout",
    );
    crate::economy::knowledge::attach_work(&world["society"], &target, day, &mut report);
    let notice = crate::economy::commerce::advertisement(&world["society"], site_id, day);
    if notice.as_object().map_or(false, |m| !m.is_empty()) {
        report["market"] = notice;
    }
    crate::economy::knowledge::learn(&mut world["society"]["people"][&actor], &report, day, "");
    crate::economy::commerce::share_notices(&mut world["society"], site_id, &actor, day);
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

/// Group-local bandit reconnaissance used by the regional lifecycle before a
/// raid attempt. This is distinct from dispatched resident scout parties.
pub fn recon(world: &mut Value, group_id: &str, day: i64) -> Result<(), String> {
    if world["society"].as_object().map_or(true, |m| m.is_empty()) {
        return Ok(());
    }
    let Some(group) = crate::util::find(&world["regional_graph"]["groups"], group_id).cloned()
    else {
        return Ok(());
    };
    let site_id = s(&group["location"]).to_owned();
    if s(&group["kind"]) != "bandit" || s(&group["raid_target"]) != site_id {
        return Ok(());
    }
    if crate::economy::knowledge::report_for(&world["society"], group_id, &site_id, day)
        .as_object()
        .map_or(false, |o| !o.is_empty())
    {
        return Ok(());
    }
    let action_id = format!(
        "{}/scout/observe/{group_id}/at/{site_id}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let proposal = json!({"kind":"site_scouting","action_id":action_id,"day":day,"group":group_id,"site":site_id});
    match crate::actions::claim(world, &proposal) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => return Ok(()),
        Err(e) => return Err(e),
    }
    let actor = s(&world["society"]["decisions"][&action_id]["actor_id"]).to_owned();
    let site = crate::util::find(&world["regional_graph"]["sites"], &site_id)
        .cloned()
        .unwrap_or(Value::Null);
    if site.is_null() {
        return Err("bandit recon target disappeared".into());
    }
    let report = crate::economy::knowledge::facts(
        &site,
        &world["society"]["people"][&actor],
        day,
        "local_scout",
    );
    crate::economy::knowledge::learn(&mut world["society"]["people"][&actor], &report, day, "");
    let receipt = crate::history::record(
        world,
        "scouting",
        "observed",
        group_id,
        json!({"action_id":action_id,"report":report}),
        day,
        "local_observation",
        site["chunk"].clone(),
    );
    crate::actions::complete(world, &action_id, receipt)?;
    Ok(())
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
        if s(&mission["phase"]) == "observing" {
            let report = observe(world, &gid, s(&group["location"]), day)?;
            if report.as_object().map_or(false, |m| !m.is_empty()) {
                mission["phase"] = json!("returning");
                mission["report"] = report;
            }
            world["society"]["groups"][&gid]["scouting"] = mission;
            continue;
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
                match crate::actions::claim(world, &proposal) {
                    Ok(()) => {}
                    Err(e) if crate::actions::is_refusal(&e) => {
                        world["society"]["groups"][&gid]["scouting"] = mission;
                        continue;
                    }
                    Err(e) => return Err(e),
                }
                let ix = crate::util::array(&world["regional_graph"]["groups"])
                    .iter()
                    .position(|g| s(&g["id"]) == gid)
                    .unwrap();
                world["regional_graph"]["groups"][ix]["route_index"] = json!(next);
                world["regional_graph"]["groups"][ix]["location"] = json!(to);
                world["regional_graph"]["groups"][ix]["last_step_day"] = json!(day);
                if next == 1 && s(&mission["phase"]) == "outbound" {
                    mission["phase"] = json!("observing");
                }
                let mut effect = json!({"action_id":aid,"from":from,"location":to,"route_index":next,"population":1,"destination":group["destination"]});
                let travel_chunk = crate::util::find(&world["regional_graph"]["sites"], &to)
                    .map(|site| site["chunk"].clone())
                    .unwrap_or_else(|| json!([]));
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
                            // Source delivers the report to the resident roster
                            // before checking whether the returning scout can
                            // physically re-enter an overfull or ruined home.
                            if mission["report"].is_object()
                                && mission.get("delivered_day").is_none()
                                && i(&world["regional_graph"]["sites"][h]["population"]) > 0
                                && !["abandoned", "ruined"]
                                    .contains(&s(&world["regional_graph"]["sites"][h]["status"]))
                            {
                                let actor = s(&mission["person_id"]).to_owned();
                                for person in crate::residents::members(world, &home) {
                                    crate::economy::knowledge::learn(
                                        &mut world["society"]["people"][&person],
                                        &mission["report"],
                                        day,
                                        &actor,
                                    );
                                }
                                mission["delivered_day"] = json!(day);
                            }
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
                                    crate::economy::knowledge::learn(
                                        &mut world["society"]["people"][&actor],
                                        &mission["report"],
                                        day,
                                        &actor,
                                    );
                                }
                                world["regional_graph"]["groups"][ix]["population"] = json!(0);
                                world["regional_graph"]["groups"][ix]["provisions"] = json!(0);
                                world["regional_graph"]["groups"][ix]["provision_batches"] =
                                    json!({});
                                world["regional_graph"]["groups"][ix]["status"] =
                                    json!("dissolved");
                                mission["phase"] = json!("complete");
                                effect["outcome"] = json!("report_delivered");
                                effect["person_id"] = mission["person_id"].clone();
                                effect["food_returned"] = json!(returned);
                                effect["report"] =
                                    mission.get("report").cloned().unwrap_or(json!({}));
                            } else {
                                world["regional_graph"]["groups"][ix]["status"] = json!("stranded");
                                mission["phase"] = json!("failed");
                                effect["outcome"] = json!("home_unavailable");
                                effect["person_id"] = mission["person_id"].clone();
                                effect["report_delivered"] =
                                    json!(mission.get("delivered_day").is_some());
                                let home_site = world["regional_graph"]["sites"][h].clone();
                                let reserved =
                                    crate::util::array(&world["regional_graph"]["groups"])
                                        .iter()
                                        .any(|other| {
                                            s(&other["id"]) != gid
                                                && !["scout", "migrant", "caravan", "border_party"]
                                                    .contains(&s(&other["kind"]))
                                                && s(&other["status"]) != "dissolved"
                                                && s(&other["destination"]) == home
                                        });
                                if s(&home_site["status"]) == "ruined"
                                    && i(&home_site["condition"]) >= 20
                                    && s(&home_site["occupant_group"]).is_empty()
                                    && s(&home_site["frontier_claim"]).is_empty()
                                    && !reserved
                                {
                                    world["regional_graph"]["groups"][ix]["kind"] =
                                        json!("displaced");
                                    world["regional_graph"]["groups"][ix]["status"] =
                                        json!("settled");
                                    world["regional_graph"]["sites"][h]["occupant_group"] =
                                        json!(gid);
                                } else {
                                    let stranded = world["regional_graph"]["groups"][ix].clone();
                                    let refuge = crate::economy::commerce::plan_mobile_group_route(
                                        world, &stranded,
                                    );
                                    if refuge["route"].is_array() {
                                        world["regional_graph"]["groups"][ix]["kind"] =
                                            json!("displaced");
                                        world["regional_graph"]["groups"][ix]["destination"] =
                                            refuge["destination"].clone();
                                        let mut revised = route.clone();
                                        revised.extend(
                                            crate::util::array(&refuge["route"])
                                                .iter()
                                                .skip(1)
                                                .cloned(),
                                        );
                                        world["regional_graph"]["groups"][ix]["route"] =
                                            json!(revised);
                                    }
                                }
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
                    travel_chunk.clone(),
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
                    if !camp_pending {
                        let returned_kind =
                            if s(&world["regional_graph"]["groups"][ix]["status"]) == "dissolved" {
                                "returned"
                            } else {
                                "home_unavailable"
                            };
                        crate::history::record(
                            world,
                            "scouting",
                            returned_kind,
                            &gid,
                            effect,
                            day,
                            &format!("history/{receipt}"),
                            travel_chunk,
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

    #[test]
    fn refused_scout_travel_keeps_party_in_place_and_does_not_abort_stage() {
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":153,"day_work":{"version":17},"sites":[
                {"id":"home","kind":"settlement","status":"stable","population":2,"food_reserve":20,"housing_capacity":4,"chunk":[0,0]},
                {"id":"target","kind":"settlement","status":"stable","population":2,"food_reserve":20,"housing_capacity":4,"chunk":[1,0]}
            ],"roads":[{"id":"r","from":"home","to":"target","condition":100}],
            "groups":[{"id":"scout/home/1","kind":"scout","source":"home","destination":"home","location":"target","route":["home","target","home"],"route_index":1,"population":1,"provisions":10,"provision_batches":{"scout allocation/home":10},"created_day":1,"last_step_day":147,"status":"traveling"}],
            "committed_actions":{}
        },
        "society":{"world":"w","seed":1,"people":{"p":{"id":"p","name":"Pax","alive":true,"born_day":-6000,"location":"scout/home/1","weights":{"travel":0,"wait":100000},"decision_counter":0}},"groups":{"scout/home/1":{"scouting":{"home":"home","target":"target","person_id":"p","phase":"returning","dispatched_day":1}}},"decisions":{},"decision_order":[],"pending":{},"labor":{"day":-1,"claims":{},"actions":{}}},
        "setting_history":crate::history::empty("w")});
        assert!(advance(&mut world, 154).is_ok());
        assert_eq!(world["regional_graph"]["groups"][0]["location"], "target");
        assert_eq!(world["regional_graph"]["groups"][0]["route_index"], 1);
        assert_eq!(
            world["regional_graph"]["committed_actions"]
                ["w/regional/group-travel/scout/home/1/day/154"],
            0
        );
        assert_eq!(
            world["society"]["groups"]["scout/home/1"]["scouting"]["phase"],
            "returning"
        );
    }

    #[test]
    fn duplicate_scout_travel_is_nonfatal_and_does_not_move_the_party_twice() {
        let action_id = "w/regional/group-travel/scout/home/1/day/154";
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":153,"action_day":154,"day_work":{"version":17},"sites":[{"id":"home","kind":"settlement","status":"stable","population":2,"food_reserve":20,"housing_capacity":4,"chunk":[0,0]},{"id":"target","kind":"settlement","status":"stable","population":2,"food_reserve":20,"housing_capacity":4,"chunk":[1,0]}],"roads":[{"id":"r","from":"home","to":"target","condition":100}],"groups":[{"id":"scout/home/1","kind":"scout","source":"home","destination":"home","location":"target","route":["home","target","home"],"route_index":1,"population":1,"provisions":10,"provision_batches":{"scout allocation/home":10},"created_day":1,"last_step_day":147,"status":"traveling"}],"committed_actions":{(action_id):0}},
            "society":{"world":"w","seed":1,"people":{"p":{"id":"p","name":"Pax","alive":true,"born_day":-6000,"location":"scout/home/1","weights":{"travel":100000,"wait":0},"decision_counter":0}},"groups":{"scout/home/1":{"scouting":{"home":"home","target":"target","person_id":"p","phase":"returning","dispatched_day":1}}},"decisions":{},"decision_order":[],"pending":{},"labor":{"day":-1,"claims":{},"actions":{}}},
            "setting_history":crate::history::empty("w")
        });
        assert!(advance(&mut world, 154).is_ok());
        assert_eq!(world["regional_graph"]["groups"][0]["location"], "target");
        assert_eq!(world["regional_graph"]["groups"][0]["route_index"], 1);
        assert_eq!(world["regional_graph"]["committed_actions"][action_id], 0);
        assert_eq!(
            world["society"]["groups"]["scout/home/1"]["scouting"]["phase"],
            "returning"
        );
    }

    #[test]
    fn refused_scout_observation_remains_pending_for_a_later_day() {
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":9,"sites":[{"id":"home","kind":"settlement","status":"stable","population":2,"food_reserve":20,"housing_capacity":4,"chunk":[0,0]},{"id":"target","kind":"settlement","status":"stable","population":2,"food_reserve":20,"housing_capacity":4,"chunk":[1,0]}],"roads":[{"id":"r","from":"home","to":"target","condition":100}],"groups":[{"id":"scout/home/1","kind":"scout","source":"home","destination":"home","location":"target","route":["home","target","home"],"route_index":1,"population":1,"provisions":10,"provision_batches":{"scout allocation/home":10},"created_day":1,"last_step_day":3,"status":"traveling"}],"committed_actions":{}},
            "society":{"world":"w","seed":1,"people":{"p":{"id":"p","name":"Pax","alive":true,"born_day":-6000,"location":"scout/home/1","weights":{"scout":0,"wait":100000},"decision_counter":0}},"groups":{"scout/home/1":{"scouting":{"home":"home","target":"target","person_id":"p","phase":"observing","dispatched_day":1}}},"decisions":{},"decision_order":[],"pending":{},"labor":{"day":-1,"claims":{},"actions":{}}},
            "setting_history":crate::history::empty("w")
        });
        assert!(advance(&mut world, 10).is_ok());
        assert_eq!(
            world["society"]["groups"]["scout/home/1"]["scouting"]["phase"],
            "observing"
        );
        assert!(world["society"]["groups"]["scout/home/1"]["scouting"]
            .get("report")
            .is_none());
    }

    #[test]
    fn duplicate_observation_is_nonfatal_and_does_not_transfer_a_report_twice() {
        let action_id = "w/scout/observe/scout/home/1/at/target/day/10";
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":9,"action_day":10,"sites":[{"id":"home","kind":"settlement","status":"stable","population":2,"food_reserve":20,"housing_capacity":4,"chunk":[0,0]},{"id":"target","kind":"settlement","status":"stable","population":2,"food_reserve":20,"housing_capacity":4,"chunk":[1,0]}],"roads":[{"id":"r","from":"home","to":"target","condition":100}],"groups":[{"id":"scout/home/1","kind":"scout","source":"home","destination":"home","location":"target","route":["home","target","home"],"route_index":1,"population":1,"provisions":10,"provision_batches":{"scout allocation/home":10},"created_day":1,"last_step_day":3,"status":"traveling"}],"committed_actions":{(action_id):0}},
            "society":{"world":"w","seed":1,"people":{"p":{"id":"p","name":"Pax","alive":true,"born_day":-6000,"location":"scout/home/1","weights":{"scout":100000,"wait":0},"knowledge":{}}},"groups":{"scout/home/1":{"scouting":{"home":"home","target":"target","person_id":"p","phase":"observing","dispatched_day":1}}},"decisions":{},"decision_order":[],"pending":{},"labor":{"day":-1,"claims":{},"actions":{}}},
            "setting_history":crate::history::empty("w")
        });
        assert!(advance(&mut world, 10).is_ok());
        assert_eq!(world["regional_graph"]["committed_actions"][action_id], 0);
        assert_eq!(
            world["society"]["groups"]["scout/home/1"]["scouting"]["phase"],
            "observing"
        );
        assert!(world["society"]["groups"]["scout/home/1"]["scouting"]
            .get("report")
            .is_none());
        assert!(world["society"]["people"]["p"]["knowledge"]
            .get("target")
            .is_none());
    }
}
