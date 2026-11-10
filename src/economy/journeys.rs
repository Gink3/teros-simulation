//! Named resident migrations along established roads.
use serde_json::{json, Value};
const STEP: i64 = 7;
const RATIONS: i64 = 16;
fn i(v: &Value) -> i64 {
    crate::util::i(v)
}
fn s(v: &Value) -> &str {
    crate::util::s(v)
}
fn site(g: &Value, id: &str) -> Value {
    crate::util::find(&g["sites"], id)
        .cloned()
        .unwrap_or(Value::Null)
}
fn connected_road(g: &Value, a: &str, b: &str) -> bool {
    crate::util::array(&g["roads"]).iter().any(|r| {
        ((s(&r["from"]) == a && s(&r["to"]) == b) || (s(&r["to"]) == a && s(&r["from"]) == b))
            && i(&r["condition"]) > 0
    })
}

fn eligible(state: &Value, home: &str, target: &str, day: i64) -> Vec<String> {
    let mut out = Vec::new();
    let mut resident_ids = state["people"]
        .as_object()
        .map(|people| {
            people
                .iter()
                .filter(|(_, p)| p["alive"] == true && s(&p["location"]) == home)
                .map(|(id, _)| id.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    resident_ids.sort();
    for id in resident_ids {
        let p = &state["people"][&id];
        if !p["alive"].as_bool().unwrap_or(false) || day - i(&p["born_day"]) < 16 * 365 {
            continue;
        }
        let report = &p["knowledge"][target];
        if report.is_object()
            && i(&report["observed_day"]) <= day
            && day - i(&report["observed_day"]) <= 30
            && report["occupied"] == true
            && !["abandoned", "ruined"].contains(&s(&report["status"]))
            && ["adequate", "surplus"].contains(&s(&report["food_status"]))
            && s(&report["housing_status"]) == "space"
        {
            out.push(id)
        }
    }
    out.sort();
    out
}

pub fn dispatch(world: &mut Value, day: i64) -> Result<(), String> {
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    if day.rem_euclid(10) != 0 {
        return Ok(());
    }
    let mut homes = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .filter(|x| x["kind"] == "settlement" && i(&x["stress_days"]) >= 9)
        .cloned()
        .collect::<Vec<_>>();
    homes.sort_by(|a, b| s(&a["id"]).cmp(s(&b["id"])));
    for home in homes {
        let hid = s(&home["id"]).to_owned();
        if ["abandoned", "ruined"].contains(&s(&home["status"]))
            || i(&home["population"]) < 1
            || i(&home["food_reserve"]) < RATIONS + (i(&home["population"]) - 1).max(0)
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
        if crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .any(|g| g["kind"] == "migrant" && s(&g["source"]) == hid && g["status"] != "dissolved")
        {
            continue;
        }
        let mut choices = Vec::new();
        for r in crate::util::array(&world["regional_graph"]["roads"]) {
            let tid = if s(&r["from"]) == hid {
                s(&r["to"])
            } else if s(&r["to"]) == hid {
                s(&r["from"])
            } else {
                continue;
            };
            if i(&r["condition"]) <= 0 {
                continue;
            }
            let target = site(&world["regional_graph"], tid);
            if target["kind"] != "settlement" {
                continue;
            }
            let ids = eligible(&world["society"], &hid, tid, day);
            if !ids.is_empty() {
                choices.push((tid.to_owned(), ids, target));
            }
        }
        choices.sort_by(|a, b| a.0.cmp(&b.0));
        let Some((tid, workers, target)) = choices.into_iter().next() else {
            continue;
        };
        let retired = crate::conflict::bandit_scouting::retirable_group_ids(
            &world["regional_graph"],
            &world["setting_history"],
        );
        if workers.is_empty()
            || crate::util::array(&world["regional_graph"]["groups"])
                .len()
                .saturating_sub(retired.len())
                >= 512
        {
            continue;
        }
        let aid = format!(
            "{}/resident-migration/{hid}/to/{tid}/day/{day}",
            s(&world["regional_graph"]["world"])
        );
        let proposal = json!({"kind":"resident_migration_departure","action_id":aid,"day":day,"source":hid,"target":tid,"admission_policy":"return_home_if_refused","retire_groups":retired,"eligible_workers":workers,"workers":1});
        match crate::actions::claim(world, &proposal) {
            Ok(()) => {}
            Err(e) if e == "decision_declined" || e == "workers_unavailable" => continue,
            Err(e) => return Err(e),
        }
        let actor = s(&world["society"]["decisions"][&aid]["actor_id"]).to_owned();
        let retired_ids = crate::util::array(&proposal["retire_groups"])
            .iter()
            .map(|v| s(v).to_owned())
            .collect::<std::collections::BTreeSet<_>>();
        world["regional_graph"]["groups"]
            .as_array_mut()
            .unwrap()
            .retain(|g| !retired_ids.contains(s(&g["id"])));
        let gid = format!("migrant/{hid}/{day}");
        world["regional_graph"]["groups"].as_array_mut().unwrap().push(json!({"id":gid,"kind":"migrant","source":hid,"origin_controller":home["controller"],"raid_target":"","destination":tid,"location":hid,"route":[hid,tid],"route_index":0,"population":1,"provisions":RATIONS,"provision_batches":{"migration allocation":RATIONS},"created_day":day,"last_step_day":day,"status":"traveling","growth_days":0}));
        world["society"]["groups"][&gid] = json!({"name":format!("{} migration party",s(&world["society"]["people"][&actor]["name"])),"migration":{"person_id":actor,"home":hid,"target":tid,"admission_policy":"return_home_if_refused","phase":"outbound","departed_day":day}});
        world["society"]["people"][&actor]["location"] = json!(gid);
        if let Some(ix) = crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .position(|x| s(&x["id"]) == hid)
        {
            let src = &mut world["regional_graph"]["sites"][ix];
            let period = (day - 1).div_euclid(30);
            if i(&src["ledger_period"]) != period {
                src["ledger_period"] = json!(period);
                src["ledger_opening_reserve"] = src["food_reserve"].clone();
                for k in [
                    "ledger_harvested",
                    "ledger_consumed",
                    "ledger_spoiled",
                    "ledger_transferred",
                    "ledger_received",
                ] {
                    src[k] = json!(0);
                }
            }
            src["population"] = json!(i(&src["population"]) - 1);
            src["food_reserve"] = json!(i(&src["food_reserve"]) - RATIONS);
            src["ledger_transferred"] = json!(i(&src["ledger_transferred"]) + RATIONS);
        }
        let receipt = crate::history::record(
            world,
            "migration",
            "departed",
            &hid,
            json!({"action_id":aid,"group":gid,"person_id":actor,"target":tid,"rations":RATIONS}),
            day,
            "resident_food_pressure",
            home["chunk"].clone(),
        );
        crate::actions::complete(world, &aid, receipt)?;
        let _ = target;
    }
    Ok(())
}

fn admit(world: &mut Value, gid: &str, ix: usize, day: i64) -> Value {
    let group = world["regional_graph"]["groups"][ix].clone();
    let mission = world["society"]["groups"][gid]["migration"].clone();
    let dest = s(&group["location"]).to_owned();
    let Some(si) = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|x| s(&x["id"]) == dest)
    else {
        return json!({"outcome":"destination_unavailable"});
    };
    let target = &world["regional_graph"]["sites"][si];
    let available = !["abandoned", "ruined"].contains(&s(&target["status"]))
        && i(&target["population"]) > 0
        && i(&target["population"]) < i(&target["housing_capacity"])
        && i(&target["food_reserve"]) >= i(&target["population"]);
    if !available {
        return json!({"outcome":"destination_unavailable"});
    }
    let food = i(&group["provisions"]);
    let p = s(&mission["person_id"]).to_owned();
    world["regional_graph"]["sites"][si]["population"] =
        json!(i(&world["regional_graph"]["sites"][si]["population"]) + 1);
    world["regional_graph"]["sites"][si]["food_reserve"] =
        json!(i(&world["regional_graph"]["sites"][si]["food_reserve"]) + food);
    world["regional_graph"]["sites"][si]["ledger_received"] =
        json!(i(&world["regional_graph"]["sites"][si]["ledger_received"]) + food);
    world["society"]["people"][&p]["location"] = json!(dest);
    world["regional_graph"]["groups"][ix]["population"] = json!(0);
    world["regional_graph"]["groups"][ix]["provisions"] = json!(0);
    world["regional_graph"]["groups"][ix]["provision_batches"] = json!({});
    world["regional_graph"]["groups"][ix]["status"] = json!("dissolved");
    world["society"]["groups"][gid]["migration"]["phase"] = json!("complete");
    world["society"]["groups"][gid]["migration"]["arrived_day"] = json!(day);
    world["society"]["groups"][gid]["migration"]["residence"] = json!(dest);
    json!({"outcome":"admitted","person_id":p,"site":dest,"food_deposited":food})
}

pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    let mut ids = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .filter(|g| g["kind"] == "migrant" && g["status"] != "dissolved")
        .map(|g| s(&g["id"]).to_owned())
        .collect::<Vec<_>>();
    ids.sort();
    for gid in ids {
        let Some(mut group) = crate::util::find(&world["regional_graph"]["groups"], &gid).cloned()
        else {
            continue;
        };
        crate::economy::commerce::prepare_mobile_group_supply(world, &gid, day)?;
        group = crate::util::find(&world["regional_graph"]["groups"], &gid)
            .cloned()
            .unwrap_or(group);
        let meal = crate::economy::commerce::propose_group_provision_consumption(
            &group,
            day - 1,
            day,
            s(&world["regional_graph"]["world"]),
            "daily",
            1,
            "migrant_subsistence",
        );
        if meal.get("kind").is_some() {
            crate::economy::commerce::commit_group_provision_consumption(world, &meal)?;
        } else {
            let starving = crate::economy::commerce::propose_group_starvation(
                &world["regional_graph"],
                &group,
                day - 1,
                day,
                s(&world["regional_graph"]["world"]),
                1,
            );
            if starving.get("kind").is_some() {
                crate::economy::commerce::commit_group_starvation(world, &starving)?;
            }
            continue;
        }
        group = crate::util::find(&world["regional_graph"]["groups"], &gid)
            .cloned()
            .unwrap_or(group);
        if day - i(&group["last_step_day"]) < STEP {
            continue;
        }
        let mission = world["society"]["groups"][&gid]["migration"].clone();
        let next = i(&group["route_index"]) as usize + 1;
        let traveling = next < crate::util::array(&group["route"]).len();
        if traveling
            && !connected_road(
                &world["regional_graph"],
                s(&group["location"]),
                s(&group["route"][next]),
            )
        {
            continue;
        }
        let aid = if traveling {
            format!(
                "{}/regional/group-travel/{gid}/day/{day}",
                s(&world["regional_graph"]["world"])
            )
        } else {
            format!(
                "{}/migrant/residence/{gid}/day/{day}",
                s(&world["regional_graph"]["world"])
            )
        };
        let proposal = json!({"kind":if traveling{"migrant_travel"}else{"migrant_residence"},"action_id":aid,"day":day,"group":gid});
        match crate::actions::claim(world, &proposal) {
            Ok(()) => {}
            Err(e) if e == "decision_declined" || e == "workers_unavailable" => continue,
            Err(e) => return Err(e),
        }
        let ix = crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .position(|g| s(&g["id"]) == gid)
            .unwrap();
        let from = s(&world["regional_graph"]["groups"][ix]["location"]).to_owned();
        world["regional_graph"]["groups"][ix]["last_step_day"] = json!(day);
        if traveling {
            world["regional_graph"]["groups"][ix]["route_index"] = json!(next);
            world["regional_graph"]["groups"][ix]["location"] =
                world["regional_graph"]["groups"][ix]["route"][next].clone();
        }
        let mut data = json!({"action_id":aid,"from":from,"location":world["regional_graph"]["groups"][ix]["location"],"route_index":world["regional_graph"]["groups"][ix]["route_index"],"population":1,"destination":world["regional_graph"]["groups"][ix]["destination"]});
        if i(&world["regional_graph"]["groups"][ix]["route_index"]) + 1
            == crate::util::array(&world["regional_graph"]["groups"][ix]["route"]).len() as i64
        {
            let admission = admit(world, &gid, ix, day);
            let outcome = s(&admission["outcome"]).to_owned();
            if let Some(fields) = admission.as_object() {
                for (key, value) in fields {
                    data[key] = value.clone();
                }
            }
            if outcome != "admitted" {
                if s(&mission["phase"]) == "outbound" {
                    world["regional_graph"]["groups"][ix]["route"]
                        .as_array_mut()
                        .unwrap()
                        .push(mission["home"].clone());
                    world["regional_graph"]["groups"][ix]["destination"] = mission["home"].clone();
                    world["society"]["groups"][&gid]["migration"]["phase"] = json!("returning");
                } else {
                    world["regional_graph"]["groups"][ix]["status"] = json!("stranded");
                    world["society"]["groups"][&gid]["migration"]["phase"] = json!("stranded");
                }
            }
        }
        let location = s(&world["regional_graph"]["groups"][ix]["location"]).to_owned();
        let ss = site(&world["regional_graph"], &location);
        let receipt = crate::history::record(
            world,
            if traveling { "group" } else { "migration" },
            if traveling {
                "travel"
            } else {
                "residence_review"
            },
            &gid,
            data.clone(),
            day,
            "resident_journey",
            ss["chunk"].clone(),
        );
        if traveling {
            let to = s(&world["regional_graph"]["groups"][ix]["location"]).to_owned();
            crate::economy::commerce::record_traffic(world, "scout", &from, &to, 1, receipt);
        }
        if data.get("outcome").is_some() {
            crate::history::record(
                world,
                "migration",
                s(&data["outcome"]),
                &gid,
                data.clone(),
                day,
                &format!("history/{receipt}"),
                ss["chunk"].clone(),
            );
        }
        crate::actions::complete(world, &aid, receipt)?;
    }
    Ok(())
}

pub fn validate(state: &Value, graph: &Value) -> Vec<String> {
    for group in crate::util::array(&graph["groups"]) {
        if s(&group["kind"]) != "migrant" {
            continue;
        }
        let id = s(&group["id"]);
        let mission = &state["groups"][id]["migration"];
        if !mission.is_object()
            || [
                "person_id",
                "home",
                "target",
                "phase",
                "departed_day",
                "admission_policy",
            ]
            .iter()
            .any(|k| mission.get(k).is_none())
            || state["people"].get(s(&mission["person_id"])).is_none()
            || !["outbound", "returning", "stranded", "complete", "dead"]
                .contains(&s(&mission["phase"]))
            || s(&mission["admission_policy"]) != "return_home_if_refused"
            || i(&mission["departed_day"]) < 0
            || i(&mission["departed_day"]) > i(&graph["simulation_day"])
        {
            return vec!["Invalid resident journey identity".into()];
        }
        let route = crate::util::array(&group["route"]);
        if s(&mission["home"]) != s(&group["source"])
            || site(graph, s(&mission["target"]))["kind"] != "settlement"
            || ![2, 3].contains(&route.len())
            || route.first().map(s) != Some(s(&mission["home"]))
            || route.get(1).map(s) != Some(s(&mission["target"]))
            || (route.len() == 3 && route.get(2).map(s) != Some(s(&mission["home"])))
            || i(&mission["departed_day"]) != i(&group["created_day"])
        {
            return vec!["Invalid resident journey route".into()];
        }
        if s(&group["status"]) != "dissolved"
            && (i(&group["population"]) != 1
                || state["people"][s(&mission["person_id"])]["alive"] != true
                || s(&state["people"][s(&mission["person_id"])]["location"]) != id
                || ["complete", "dead"].contains(&s(&mission["phase"])))
        {
            return vec!["Resident journey person and party disagree".into()];
        }
        if s(&mission["phase"]) == "outbound" && (route.len() != 2 || i(&group["route_index"]) != 0)
            || s(&mission["phase"]) == "returning"
                && (route.len() != 3 || i(&group["route_index"]) != 1)
            || s(&mission["phase"]) == "stranded"
                && (route.len() != 3
                    || i(&group["route_index"]) != 2
                    || s(&group["status"]) != "stranded")
            || s(&group["status"]) == "dissolved"
                && !["complete", "dead"].contains(&s(&mission["phase"]))
        {
            return vec!["Resident journey phase and route disagree".into()];
        }
        if s(&mission["phase"]) == "complete"
            && (i(&mission["arrived_day"]) < i(&mission["departed_day"]) + STEP
                || i(&mission["arrived_day"]) > i(&graph["simulation_day"])
                || s(&mission["residence"]) != s(&group["location"]))
        {
            return vec!["Invalid resident journey arrival".into()];
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_requires_stress_and_food_pressure() {
        let mut w = json!({"regional_graph":{"simulation_day":9,"world":"w","sites":[{"id":"s","kind":"settlement","status":"stable","stress_days":8,"population":3,"food_reserve":100}],"roads":[],"groups":[]},"society":{"people":{},"frontier":{"parties":{}}}});
        assert!(dispatch(&mut w, 10).is_ok());
        assert!(crate::util::array(&w["regional_graph"]["groups"]).is_empty());
    }

    #[test]
    fn admission_deposits_carried_food_and_reconciles_named_resident() {
        let mut world = json!({"regional_graph":{"sites":[{"id":"s","kind":"settlement","status":"stable","population":2,"housing_capacity":3,"food_reserve":4,"ledger_received":0}],"groups":[{"id":"m","kind":"migrant","location":"s","population":1,"provisions":3,"provision_batches":{"allocation":3},"status":"traveling"}]},"society":{"people":{"p":{"alive":true,"location":"m"}},"groups":{"m":{"migration":{"person_id":"p","phase":"outbound"}}}}});
        let result = admit(&mut world, "m", 0, 10);
        assert_eq!(result["outcome"], "admitted");
        assert_eq!(world["regional_graph"]["sites"][0]["population"], 3);
        assert_eq!(world["regional_graph"]["sites"][0]["food_reserve"], 7);
        assert_eq!(world["regional_graph"]["sites"][0]["ledger_received"], 3);
        assert_eq!(world["society"]["people"]["p"]["location"], "s");
        assert_eq!(world["regional_graph"]["groups"][0]["provisions"], 0);
        assert_eq!(world["regional_graph"]["groups"][0]["status"], "dissolved");
        assert_eq!(
            world["society"]["groups"]["m"]["migration"]["phase"],
            "complete"
        );
    }

    #[test]
    fn migration_eligibility_requires_fresh_adequate_named_knowledge() {
        let state = json!({"people":{
            "a":{"alive":true,"born_day":-30*365,"location":"home","knowledge":{"target":{"observed_day":10,"occupied":true,"status":"stable","food_status":"adequate","housing_status":"space"}}},
            "b":{"alive":true,"born_day":-30*365,"location":"home","knowledge":{"target":{"observed_day":1,"occupied":true,"status":"stable","food_status":"adequate","housing_status":"space"}}},
            "c":{"alive":true,"born_day":-15*365,"location":"home","knowledge":{"target":{"observed_day":10,"occupied":true,"status":"stable","food_status":"surplus","housing_status":"space"}}},
            "d":{"alive":true,"born_day":-30*365,"location":"home","knowledge":{"target":{"observed_day":10,"occupied":true,"status":"stable","food_status":"adequate","housing_status":"full"}}}
        }});
        assert_eq!(eligible(&state, "home", "target", 40), vec!["a"]);
    }
}
