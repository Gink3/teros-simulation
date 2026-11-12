use serde_json::{json, Value};
pub const WAIT_DAYS: i64 = 28;
pub const HOME_DAYS: i64 = 10;
pub const STEP_DAYS: i64 = 7;
pub const RATIONS: i64 = 16;

pub fn enabled(state: &Value, graph: &Value) -> bool {
    state.get("bandit_scouting").is_some()
        && (graph.get("day_work").is_none() || crate::util::i(&graph["day_work"]["version"]) >= 17)
}

pub fn batch_total(value: &Value) -> i64 {
    let Some(rows) = value.as_object() else {
        return -1;
    };
    let mut total = 0;
    for quantity in rows.values() {
        if !crate::util::whole(quantity, 1, 100_000_000) {
            return -1;
        }
        total += crate::util::i(quantity);
    }
    total
}

pub fn expected_scout<'a>(
    state: &'a Value,
    graph: &Value,
    home: &str,
    day: i64,
) -> Option<&'a Value> {
    crate::util::object(&state["groups"])
        .into_iter()
        .flat_map(|m| m.iter())
        .find(|(id, meta)| {
            let mission = &meta["scouting"];
            crate::util::s(&mission["home_group"]) == home
                && mission.get("delivered_day").is_none()
                && day <= crate::util::i(&mission["home_wait_until"])
                && graph["groups"].as_array().map_or(false, |groups| {
                    groups
                        .iter()
                        .any(|g| crate::util::s(&g["id"]) == id.as_str())
                })
        })
        .map(|(_, meta)| &meta["scouting"])
}

pub fn away(state: &Value, graph: &Value, home: &str, day: i64) -> bool {
    expected_scout(state, graph, home, day).is_some()
}

pub fn required(group: &Value) -> i64 {
    RATIONS + 4 * (crate::util::i(&group["population"]) - 1)
}

/// Retire only groups already recorded as empty and dissolved in the latest
/// persisted census, retaining the source's 64-group headroom. Border-party
/// rows belong to retained expedition records: only their owning subsystem can
/// retire both together, after closing their finite cargo and resident duties.
pub fn retirable_group_ids(graph: &Value, history: &Value) -> Vec<String> {
    let groups = crate::util::array(&graph["groups"]);
    if groups.len() < 512 {
        return Vec::new();
    }
    let snapshots = crate::util::array(&history["snapshots"]);
    let Some(census) = snapshots.last().map(|row| &row["regional_groups"]) else {
        return Vec::new();
    };
    let needed = groups.len().saturating_sub(512 - 64);
    let mut candidates = groups
        .iter()
        .filter_map(|group| {
            let id = crate::util::s(&group["id"]);
            let historical = &census[id];
            (group["kind"] != "border_party"
                && group["status"] == "dissolved"
                && crate::util::i(&group["population"]) == 0
                && crate::util::i(&group["provisions"]) <= 0
                && historical["status"] == "dissolved"
                && crate::util::i(&historical["population"]) == 0)
                .then_some((crate::util::i(&group["last_step_day"]), id.to_owned()))
        })
        .collect::<Vec<_>>();
    candidates.sort();
    if candidates.len() < needed {
        return Vec::new();
    }
    candidates
        .into_iter()
        .take(needed)
        .map(|(_, id)| id)
        .collect()
}

/// Return the best stale known settlement address available to a resident camp.
pub fn target(state: &Value, graph: &Value, group: &Value, day: i64) -> Value {
    if !enabled(state, graph)
        || crate::util::i(&graph["simulation_day"]) != day - 1
        || group["kind"] != "bandit"
        || group["status"] != "settled"
        || crate::util::i(&group["population"]) < 2
        || away(state, graph, crate::util::s(&group["id"]), day)
        || crate::conflict::bandit_plans::active(state, crate::util::s(&group["id"])).is_some()
    {
        return json!({});
    }
    let camp_id = crate::util::s(&group["location"]);
    let camp = crate::util::array(&graph["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == camp_id);
    let Some(camp) = camp else { return json!({}) };
    if crate::util::s(&camp["occupant_group"]) != crate::util::s(&group["id"])
        || !crate::conflict::bandit_plans::eligible_ruin(camp, crate::util::s(&group["id"]))
    {
        return json!({});
    }
    let mut people = crate::util::object(&state["people"])
        .into_iter()
        .flat_map(|m| m.iter())
        .filter_map(|(id, p)| {
            (p["alive"] == true && crate::util::s(&p["location"]) == crate::util::s(&group["id"]))
                .then_some(id.clone())
        })
        .collect::<Vec<_>>();
    people.sort();
    let adults = people
        .iter()
        .filter(|id| day - crate::util::i(&state["people"][*id]["born_day"]) >= 16 * 365)
        .count();
    if adults < 2 {
        return json!({});
    }
    let mut known = std::collections::BTreeMap::<String, Value>::new();
    for id in &people {
        if let Some(reports) = state["people"][id]["knowledge"].as_object() {
            for (place, report) in reports {
                if place == camp_id
                    || crate::util::array(&graph["sites"])
                        .iter()
                        .find(|s| crate::util::s(&s["id"]) == place)
                        .map_or(true, |s| s["kind"] != "settlement")
                    || crate::economy::knowledge::report_for(
                        state,
                        crate::util::s(&group["id"]),
                        place,
                        day,
                    )
                    .as_object()
                    .map_or(0, |m| m.len())
                        > 0
                {
                    continue;
                }
                let road = crate::util::array(&graph["roads"]).iter().find(|r| {
                    (crate::util::s(&r["from"]) == camp_id && crate::util::s(&r["to"]) == place)
                        || (crate::util::s(&r["to"]) == camp_id
                            && crate::util::s(&r["from"]) == place)
                });
                if let Some(road) = road {
                    if crate::util::i(&road["condition"]) > 0 {
                        let observed = crate::util::i(&report["observed_day"]);
                        let replace = known.get(place).map_or(true, |v| {
                            observed > crate::util::i(&v["report"]["observed_day"])
                        });
                        if replace {
                            known.insert(place.clone(),json!({"target":place,"report":report,"holder":id,"road":road["id"],"condition":road["condition"]}));
                        }
                    }
                }
            }
        }
    }
    known
        .into_values()
        .min_by(|a, b| {
            crate::util::i(&a["report"]["observed_day"])
                .cmp(&crate::util::i(&b["report"]["observed_day"]))
                .then_with(|| crate::util::s(&a["target"]).cmp(crate::util::s(&b["target"])))
        })
        .unwrap_or(json!({}))
}
pub fn initialize(world: &mut Value, day: i64) -> Result<(), String> {
    let s = &mut world["society"];
    if s["bandit_plans"].is_object() && !s["bandit_scouting"].is_object() {
        s["bandit_scouting"] = json!({"version":1,"started_day":day,"origin":"resident camp reconnaissance begins now; no earlier missions inferred"})
    }
    Ok(())
}
pub fn validate(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let Some(root) = state.get("bandit_scouting") else {
        return Vec::new();
    };
    let day = crate::util::i(&world["regional_graph"]["simulation_day"]);
    if !root.is_object()
        || root.as_object().map_or(0, |m| m.len()) != 3
        || !crate::util::whole(&root["version"], 1, 1)
        || !crate::util::whole(&root["started_day"], 0, day)
        || !root["origin"].is_string()
    {
        return vec!["Invalid camp reconnaissance policy".into()];
    }
    for (id, meta) in crate::util::object(&state["groups"])
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if !meta.is_object() {
            return vec![format!("Invalid camp scout metadata for {id}")];
        }
        let mission = &meta["scouting"];
        if mission.get("home_group").is_none() {
            continue;
        }
        if !meta["camp_scout_policy"].as_i64().map_or(false, |n| n == 1)
            || !mission.is_object()
            || mission.as_object().map_or(0, |m| m.len()) < 10
            || !mission["packing"].is_object()
            || !mission["departure_meal"].is_object()
            || !crate::util::whole(
                &mission["dispatched_day"],
                crate::util::i(&root["started_day"]) + 1,
                day,
            )
        {
            return vec![format!("Invalid camp reconnaissance mission {id}")];
        }
    }
    Vec::new()
}
pub fn dispatch(world: &mut Value, day: i64) -> Result<(), String> {
    if !enabled(&world["society"], &world["regional_graph"]) || day.rem_euclid(7) != 0 {
        return Ok(());
    }
    let mut groups = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .filter(|g| g["kind"] == "bandit" && g["status"] == "settled")
        .map(|g| crate::util::s(&g["id"]).to_owned())
        .collect::<Vec<_>>();
    groups.sort();
    for id in groups {
        let group = crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .find(|g| crate::util::s(&g["id"]) == id)
            .cloned()
            .unwrap_or(Value::Null);
        let address = target(&world["society"], &world["regional_graph"], &group, day);
        if address.as_object().map_or(true, |m| m.is_empty())
            || crate::util::i(&group["provisions"]) < required(&group)
            || batch_total(&group["provision_batches"]) != crate::util::i(&group["provisions"])
        {
            continue;
        }
        let retire_groups =
            retirable_group_ids(&world["regional_graph"], &world["setting_history"]);
        if crate::util::array(&world["regional_graph"]["groups"])
            .len()
            .saturating_sub(retire_groups.len())
            >= 512
        {
            continue;
        }
        let camp = crate::util::s(&group["location"]).to_owned();
        let action_id = format!(
            "{}/bs/{id}/d/{day}",
            crate::util::s(&world["regional_graph"]["world"])
        );
        let p = json!({"kind":"bandit_scout_departure","action_id":action_id,"day":day,"group":id,"source":id,"site":id,"camp":camp,"target":address["target"],"address":address,"workers":1,"retire_groups":retire_groups,"camp_recon":{"address":address,"home_group":id,"camp":camp,"rations":RATIONS,"wait_until":day+WAIT_DAYS},"expected":{"group":group,"members":crate::residents::members(world, &id),"camp_occupant":camp,"group_count":crate::util::array(&world["regional_graph"]["groups"]).len()}});
        if crate::util::array(&p["expected"]["members"])
            .iter()
            .filter(|person| {
                day - crate::util::i(
                    &world["society"]["people"][crate::util::s(person)]["born_day"],
                ) >= 16 * 365
            })
            .count()
            < 2
        {
            continue;
        }
        let fresh = target(&world["society"], &world["regional_graph"], &group, day);
        if !crate::util::same(&fresh, &p["address"]) {
            continue;
        }
        if let Err(error) = crate::actions::claim(world, &p) {
            if crate::actions::is_refusal(&error) {
                continue;
            }
            return Err(error);
        }
        let actor =
            crate::util::s(&world["society"]["decisions"][&action_id]["actor_id"]).to_owned();
        if actor.is_empty() || world["society"]["decisions"][&action_id]["accepted"] != true {
            continue;
        }
        let retired = crate::util::array(&p["retire_groups"])
            .iter()
            .map(|v| crate::util::s(v).to_owned())
            .collect::<std::collections::BTreeSet<_>>();
        if !retired.is_empty() {
            world["regional_graph"]["groups"]
                .as_array_mut()
                .ok_or("missing group list")?
                .retain(|group| !retired.contains(crate::util::s(&group["id"])));
        }
        let ci = crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .position(|g| crate::util::s(&g["id"]) == id)
            .ok_or("missing camp group")?;
        let mut left = RATIONS;
        let mut allocated = json!({});
        let mut batches =
            crate::util::object(&world["regional_graph"]["groups"][ci]["provision_batches"])
                .into_iter()
                .flat_map(|m| m.keys().cloned())
                .collect::<Vec<_>>();
        batches.sort();
        for batch in batches {
            if left <= 0 {
                break;
            }
            let available =
                crate::util::i(&world["regional_graph"]["groups"][ci]["provision_batches"][&batch]);
            let take = available.min(left);
            if take <= 0 {
                continue;
            }
            left -= take;
            allocated[&batch] = json!(take);
            let remainder = available - take;
            if remainder == 0 {
                world["regional_graph"]["groups"][ci]["provision_batches"]
                    .as_object_mut()
                    .unwrap()
                    .remove(&batch);
            } else {
                world["regional_graph"]["groups"][ci]["provision_batches"][&batch] =
                    json!(remainder);
            }
        }
        if left != 0 {
            return Err("camp scout ration allocation changed after decision".into());
        }
        world["regional_graph"]["groups"][ci]["provisions"] =
            json!(crate::util::i(&world["regional_graph"]["groups"][ci]["provisions"]) - RATIONS);
        let scout_batches = allocated.clone();
        world["regional_graph"]["groups"][ci]["population"] =
            json!(crate::util::i(&world["regional_graph"]["groups"][ci]["population"]) - 1);
        let scout_id = format!("scout/camp/{id}/{day}");
        let sc = json!({"id":scout_id,"kind":"scout","source":camp,"origin_controller":world["regional_graph"]["groups"][ci]["origin_controller"],"raid_target":"","destination":camp,"location":camp,"route":[camp,p["target"],camp],"route_index":0,"population":1,"provisions":RATIONS,"provision_batches":scout_batches,"created_day":day,"last_step_day":day,"status":"traveling","growth_days":0});
        world["regional_graph"]["groups"]
            .as_array_mut()
            .ok_or("missing group list")?
            .push(sc);
        world["society"]["people"][&actor]["location"] = json!(scout_id);
        world["society"]["groups"][&id]["camp_scout_policy"] = json!(1);
        let packing = json!({"inputs":p["expected"],"address":address,"decision":world["society"]["decisions"][&action_id],"allocated":allocated,"population_after":world["regional_graph"]["groups"][ci]["population"],"food_after":world["regional_graph"]["groups"][ci]["provisions"]});
        world["society"]["groups"][&scout_id] = json!({"name":format!("{} camp reconnaissance",crate::util::s(&world["society"]["people"][&actor]["name"])),"scouting":{"home":camp,"home_group":id,"target":p["target"],"person_id":actor,"phase":"outbound","dispatched_day":day,"purpose":"camp_recon","home_wait_until":day+WAIT_DAYS,"packing":packing}});
        let chunk = crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .find(|s| crate::util::s(&s["id"]) == camp)
            .map(|s| s["chunk"].clone())
            .unwrap_or(json!([]));
        let receipt = crate::history::record(
            world,
            "scouting",
            "camp_scout_departed",
            &scout_id,
            json!({"action_id":action_id,"home_group":id,"person_id":actor,"person_name":world["society"]["people"][&actor]["name"],"packing":packing,"rations":RATIONS}),
            day * crate::DAY,
            &format!("decision/{action_id}"),
            chunk,
        );
        crate::actions::complete_action(&mut world["regional_graph"], &action_id, receipt);
        crate::residents::complete(world, &action_id, receipt)?;
        let scout_index = crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .position(|g| crate::util::s(&g["id"]) == scout_id)
            .ok_or("missing scout group")?;
        let meal = crate::economy::commerce::propose_group_provision_consumption(
            &world["regional_graph"]["groups"][scout_index],
            day - 1,
            day,
            crate::util::s(&world["regional_graph"]["world"]),
            "daily",
            1,
            "camp_scout_departure_subsistence",
        );
        world["society"]["groups"][&scout_id]["scouting"]["departure_meal"] =
            crate::economy::commerce::commit_group_provision_consumption(world, &meal)?;
    }
    Ok(())
}
pub fn prepare_food(world: &mut Value, group_id: &str, day: i64) -> Result<(), String> {
    let Some(gi) = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| crate::util::s(&g["id"]) == group_id)
    else {
        return Ok(());
    };
    let group = world["regional_graph"]["groups"][gi].clone();
    if group["kind"] != "bandit"
        || group["status"] != "settled"
        || !enabled(&world["society"], &world["regional_graph"])
    {
        return Ok(());
    }
    let waiting =
        expected_scout(&world["society"], &world["regional_graph"], group_id, day).cloned();
    let address = waiting
        .as_ref()
        .map(|m| m["packing"]["address"].clone())
        .unwrap_or_else(|| target(&world["society"], &world["regional_graph"], &group, day));
    if address.as_object().map_or(true, |m| m.is_empty()) {
        return Ok(());
    }
    let camp_id = crate::util::s(&group["location"]).to_owned();
    let Some(si) = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|site| crate::util::s(&site["id"]) == camp_id)
    else {
        return Ok(());
    };
    let camp = world["regional_graph"]["sites"][si].clone();
    if crate::util::s(&camp["occupant_group"]) != group_id
        || !crate::conflict::bandit_plans::eligible_ruin(&camp, group_id)
    {
        return Ok(());
    }
    let reserve = if waiting.is_some() {
        HOME_DAYS * (crate::util::i(&group["population"]) + 1)
    } else {
        required(&group)
    };
    for (kind, stock, ledger, provenance, domain, receipt) in [
        (
            "ruin-salvage",
            "food_reserve",
            "ledger_transferred",
            camp_id.clone(),
            "ruin",
            "salvage_transfer",
        ),
        (
            "group-forage",
            "forage_stock",
            "forage_ledger_gathered",
            format!("ecology/{camp_id}"),
            "ecology",
            "wild_food_gathered",
        ),
    ] {
        let current_group = crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .find(|g| crate::util::s(&g["id"]) == group_id)
            .cloned()
            .unwrap_or(Value::Null);
        let current_site = crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .find(|s| crate::util::s(&s["id"]) == camp_id)
            .cloned()
            .unwrap_or(Value::Null);
        let capacity =
            crate::residents::available_workers_in_state(&world["society"], group_id, day, kind)
                .len() as i64
                * 3;
        let requested = capacity.min(
            (reserve + crate::util::i(&current_group["population"])
                - crate::util::i(&current_group["provisions"]))
            .max(0),
        );
        if requested <= 0 || crate::util::i(&current_site[stock]) <= 0 {
            continue;
        }
        let data = json!({"group":group_id,"camp_recon":{"address":address,"required":reserve,"purpose":if waiting.is_some(){"ten-day home buffer while awaiting a scout"}else{"actual reconnaissance rations and four-day home buffer"}}});
        let p = crate::economy::commerce::propose_stock_to_group(
            &current_group,
            &current_site,
            day - 1,
            day,
            crate::util::s(&world["regional_graph"]["world"]),
            kind,
            stock,
            ledger,
            requested,
            &provenance,
            domain,
            receipt,
            &camp_id,
            &data,
        );
        if p.get("kind").is_some() {
            crate::economy::commerce::commit_stock_to_group(world, &p)?;
        }
    }
    Ok(())
}
pub fn complete_returns(world: &mut Value, day: i64) -> Result<(), String> {
    let mut scouts = crate::util::object(&world["society"]["groups"])
        .into_iter()
        .flat_map(|m| m.iter())
        .filter(|(_, meta)| {
            meta["scouting"]["purpose"] == "camp_recon"
                && crate::util::i(&meta["scouting"]["camp_return_day"]) == day
        })
        .map(|(id, _)| id.clone())
        .collect::<Vec<_>>();
    scouts.sort();
    for id in scouts {
        let mission = world["society"]["groups"][&id]["scouting"].clone();
        let Some(si) = crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .position(|g| crate::util::s(&g["id"]) == id)
        else {
            continue;
        };
        let Some(hi) = crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .position(|g| crate::util::s(&g["id"]) == crate::util::s(&mission["home_group"]))
        else {
            return_home_unavailable(world, &id, &mission, day, si, None)?;
            continue;
        };
        let home = world["regional_graph"]["groups"][hi].clone();
        let scout = world["regional_graph"]["groups"][si].clone();
        let camp = crate::util::s(&mission["home"]).to_owned();
        let home_site = crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .find(|site| crate::util::s(&site["id"]) == camp);
        let site_occupied = home_site.map_or(false, |site| {
            crate::util::s(&site["occupant_group"]) == crate::util::s(&home["id"])
        });
        if home["kind"] != "bandit"
            || home["status"] != "settled"
            || crate::util::i(&home["population"]) <= 0
            || crate::util::s(&home["location"]) != camp
            || crate::util::s(&scout["kind"]) != "scout"
            || crate::util::s(&scout["location"]) != camp
            || crate::util::i(&scout["route_index"]) != 2
            || crate::util::i(&scout["population"]) != 1
            || !site_occupied
        {
            return_home_unavailable(world, &id, &mission, day, si, Some(hi))?;
            continue;
        }
        let person = crate::util::s(&mission["person_id"]).to_owned();
        let people_before = crate::residents::members(world, crate::util::s(&home["id"]));
        let result = json!({"day":day,"home_group":home["id"],"person_id":person,"person_name":world["society"]["people"][&person]["name"],"food_returned":scout["provisions"],"batches":scout["provision_batches"],"population_before":home["population"],"food_before":home["provisions"],"batches_before":home["provision_batches"],"members_before":people_before,"report":mission.get("report").cloned().unwrap_or(json!({}))});
        world["regional_graph"]["groups"][hi]["population"] =
            json!(crate::util::i(&home["population"]) + 1);
        world["regional_graph"]["groups"][hi]["provisions"] =
            json!(crate::util::i(&home["provisions"]) + crate::util::i(&scout["provisions"]));
        if !world["regional_graph"]["groups"][hi]["provision_batches"].is_object() {
            world["regional_graph"]["groups"][hi]["provision_batches"] = json!({});
        }
        if let Some(batches) = scout["provision_batches"].as_object() {
            for (batch, quantity) in batches {
                world["regional_graph"]["groups"][hi]["provision_batches"][batch] = json!(
                    crate::util::i(
                        &world["regional_graph"]["groups"][hi]["provision_batches"][batch]
                    ) + crate::util::i(quantity)
                );
            }
        }
        world["society"]["people"][&person]["location"] = home["id"].clone();
        if mission["report"].is_object() {
            let members = crate::residents::members(world, crate::util::s(&home["id"]));
            for recipient in members {
                crate::economy::knowledge::learn(
                    &mut world["society"]["people"][&recipient],
                    &mission["report"],
                    day,
                    &person,
                );
            }
            world["society"]["groups"][&id]["scouting"]["delivered_day"] = json!(day);
        }
        let hi = crate::util::array(&world["regional_graph"]["groups"])
            .iter()
            .position(|g| crate::util::s(&g["id"]) == crate::util::s(&home["id"]))
            .unwrap();
        world["regional_graph"]["groups"][si]["population"] = json!(0);
        world["regional_graph"]["groups"][si]["provisions"] = json!(0);
        world["regional_graph"]["groups"][si]["provision_batches"] = json!({});
        world["regional_graph"]["groups"][si]["status"] = json!("dissolved");
        world["society"]["groups"][&id]["scouting"]["phase"] = json!("complete");
        let mut complete = result;
        complete["population_after"] = world["regional_graph"]["groups"][hi]["population"].clone();
        complete["food_after"] = world["regional_graph"]["groups"][hi]["provisions"].clone();
        complete["batches_after"] =
            world["regional_graph"]["groups"][hi]["provision_batches"].clone();
        complete["action_id"] =
            world["society"]["groups"][&id]["scouting"]["camp_return_action"].clone();
        complete["departure"] = mission["packing"].clone();
        world["society"]["groups"][&id]["scouting"]["camp_return_result"] = complete.clone();
        let chunk = crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .find(|site| crate::util::s(&site["id"]) == camp)
            .map(|site| site["chunk"].clone())
            .unwrap_or(json!([]));
        crate::history::record(
            world,
            "scouting",
            "camp_report_returned",
            &id,
            complete,
            day * crate::DAY,
            &format!(
                "history/{}",
                crate::util::i(&mission["camp_return_receipt"])
            ),
            chunk,
        );
    }
    Ok(())
}

/// Source `_return_home` fallback for a camp that becomes unavailable after
/// the scout's final travel step but before the mobile-group finish stage.
fn return_home_unavailable(
    world: &mut Value,
    mission_id: &str,
    mission: &Value,
    day: i64,
    scout_index: usize,
    home_group_index: Option<usize>,
) -> Result<(), String> {
    let camp = crate::util::s(&mission["home"]).to_owned();
    let person = crate::util::s(&mission["person_id"]).to_owned();
    let Some(home_index) = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|site| crate::util::s(&site["id"]) == camp)
    else {
        world["regional_graph"]["groups"][scout_index]["status"] = json!("stranded");
        world["society"]["groups"][mission_id]["scouting"]["phase"] = json!("failed");
        world["society"]["groups"][mission_id]["scouting"]["failed_day"] = json!(day);
        return Ok(());
    };
    let home = world["regional_graph"]["sites"][home_index].clone();
    if mission.get("report").is_some()
        && mission.get("delivered_day").is_none()
        && crate::util::i(&home["population"]) > 0
        && !["abandoned", "ruined"].contains(&crate::util::s(&home["status"]))
    {
        if let Some(home_group_index) = home_group_index {
            let members = crate::residents::members(
                world,
                crate::util::s(&world["regional_graph"]["groups"][home_group_index]["id"]),
            );
            for recipient in members {
                crate::economy::knowledge::learn(
                    &mut world["society"]["people"][&recipient],
                    &mission["report"],
                    day,
                    &person,
                );
            }
        }
        world["society"]["groups"][mission_id]["scouting"]["delivered_day"] = json!(day);
    }
    let unavailable = ["abandoned", "ruined"].contains(&crate::util::s(&home["status"]))
        || crate::util::i(&home["population"]) >= crate::util::i(&home["housing_capacity"]);
    if !unavailable {
        // A status/location/population race can make home_available false even
        // though the site can still admit the person; follow the normal return.
        let returned =
            crate::util::i(&world["regional_graph"]["groups"][scout_index]["provisions"]);
        world["regional_graph"]["sites"][home_index]["population"] =
            json!(crate::util::i(&home["population"]) + 1);
        world["regional_graph"]["sites"][home_index]["food_reserve"] =
            json!(crate::util::i(&home["food_reserve"]) + returned);
        world["regional_graph"]["sites"][home_index]["ledger_received"] =
            json!(crate::util::i(&home["ledger_received"]) + returned);
        world["society"]["people"][&person]["location"] = json!(camp);
        if mission.get("report").is_some() {
            crate::economy::knowledge::learn(
                &mut world["society"]["people"][&person],
                &mission["report"],
                day,
                &person,
            );
        }
        let scout = &mut world["regional_graph"]["groups"][scout_index];
        scout["population"] = json!(0);
        scout["provisions"] = json!(0);
        scout["provision_batches"] = json!({});
        scout["status"] = json!("dissolved");
        world["society"]["groups"][mission_id]["scouting"]["phase"] = json!("complete");
        return Ok(());
    }

    world["regional_graph"]["groups"][scout_index]["status"] = json!("stranded");
    world["society"]["groups"][mission_id]["scouting"]["phase"] = json!("failed");
    world["society"]["groups"][mission_id]["scouting"]["failed_day"] = json!(day);
    let scout = world["regional_graph"]["groups"][scout_index].clone();
    let reserved = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .any(|other| {
            crate::util::s(&other["id"]) != crate::util::s(&scout["id"])
                && !["scout", "migrant", "caravan", "border_party"].contains(&crate::util::s(&other["kind"]))
                && crate::util::s(&other["status"]) != "dissolved"
                && crate::util::s(&other["destination"]) == camp
        });
    if crate::util::s(&home["status"]) == "ruined"
        && crate::util::i(&home["condition"]) >= 20
        && crate::util::s(&home["occupant_group"]).is_empty()
        && crate::util::s(&home["frontier_claim"]).is_empty()
        && !reserved
    {
        world["regional_graph"]["groups"][scout_index]["kind"] = json!("displaced");
        world["regional_graph"]["groups"][scout_index]["status"] = json!("settled");
        world["regional_graph"]["sites"][home_index]["occupant_group"] =
            world["regional_graph"]["groups"][scout_index]["id"].clone();
    } else {
        let refuge = crate::economy::commerce::plan_mobile_group_route(world, &scout);
        if refuge["route"].is_array() {
            world["regional_graph"]["groups"][scout_index]["kind"] = json!("displaced");
            world["regional_graph"]["groups"][scout_index]["destination"] =
                refuge["destination"].clone();
            let mut route = crate::util::array(&scout["route"]).to_vec();
            route.extend(crate::util::array(&refuge["route"]).iter().skip(1).cloned());
            world["regional_graph"]["groups"][scout_index]["route"] = json!(route);
        }
    }
    Ok(())
}

/// Mark a camp scout's physical arrival for the later mobile-group admission
/// stage. The travel system owns the route action and supplies its receipt;
/// population, provisions and report transfer remain atomic at group finish.
pub fn begin_return(
    world: &mut Value,
    group_id: &str,
    day: i64,
    action_id: &str,
    travel_receipt: i64,
) -> Result<bool, String> {
    let mission = world["society"]["groups"][group_id]["scouting"].clone();
    if mission["purpose"] != "camp_recon" {
        return Ok(false);
    }
    let Some(gi) = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| crate::util::s(&g["id"]) == group_id)
    else {
        return Ok(false);
    };
    let group = world["regional_graph"]["groups"][gi].clone();
    let Some(hi) = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| crate::util::s(&g["id"]) == crate::util::s(&mission["home_group"]))
    else {
        return Ok(false);
    };
    let home = &world["regional_graph"]["groups"][hi];
    let camp = crate::util::s(&mission["home"]);
    let occupied = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .any(|s| {
            crate::util::s(&s["id"]) == camp
                && crate::util::s(&s["occupant_group"]) == crate::util::s(&home["id"])
        });
    if crate::util::s(&group["location"]) != camp
        || crate::util::i(&group["route_index"]) + 1
            != crate::util::array(&group["route"]).len() as i64
        || crate::util::s(&home["kind"]) != "bandit"
        || crate::util::s(&home["status"]) != "settled"
        || crate::util::s(&home["location"]) != camp
        || crate::util::i(&home["population"]) <= 0
        || !occupied
    {
        return Ok(false);
    }
    let effect = json!({"outcome":"camp_admission_pending","person_id":mission["person_id"],"home_group":mission["home_group"],"report_delivered":false});
    world["society"]["groups"][group_id]["scouting"]["camp_return_day"] = json!(day);
    world["society"]["groups"][group_id]["scouting"]["camp_return_action"] = json!(action_id);
    world["society"]["groups"][group_id]["scouting"]["camp_return_receipt"] = json!(travel_receipt);
    let chunk = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == camp)
        .map(|s| s["chunk"].clone())
        .unwrap_or(json!([]));
    crate::history::record(
        world,
        "scouting",
        "camp_return_pending",
        group_id,
        effect,
        day * crate::DAY,
        &format!("history/{travel_receipt}"),
        chunk,
    );
    Ok(true)
}
