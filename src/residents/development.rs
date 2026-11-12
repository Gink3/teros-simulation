//! Household-owned shelter construction from finite tools, labor and timber.
use super::{assets, integer, strv};
use serde_json::{json, Value};

const TIMBER: i64 = 4;
const LABOR: i64 = 8;
const CAPACITY: i64 = 4;

fn project(state: &Value, site: &str, household: &str) -> Value {
    state["sites"][site]["development"]["projects"][household].clone()
}
fn admissions_demand(state: &Value, graph: &Value, site: &str, day: i64) -> i64 {
    let mut total = 0;
    let Some(rows) = state["admissions"]["records"].as_object() else {
        return 0;
    };
    for row in rows.values() {
        if strv(&row["site"]) != site
            || strv(&row["status"]) != "approved"
            || day > integer(&row["expires"], -1)
        {
            continue;
        }
        let party = &state["frontier"]["parties"][strv(&row["household"])];
        let target = graph["sites"]
            .as_array()
            .and_then(|a| a.iter().find(|s| strv(&s["id"]) == site));
        if party["status"] != "searching"
            || !party["travel"].as_object().is_some_and(|o| !o.is_empty())
            || integer(&party["project"]["reserved_timber"], 0) > 0
            || integer(&party["project"]["labor"], 0) > 0
            || target.is_none()
            || ["abandoned", "ruined"].contains(&strv(&target.unwrap()["status"]))
            || party["chunk"] != target.unwrap()["chunk"]
        {
            continue;
        }
        let alive: Vec<_> = row["roster"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|id| {
                state["people"][strv(id)]["alive"] == true
                    && state["people"][strv(id)]["location"] == row["household"]
            })
            .collect();
        let adults: Vec<_> = alive
            .iter()
            .filter(|id| day - integer(&state["people"][strv(id)]["born_day"], day) >= 16 * 365)
            .collect();
        let approved_adults = row["adults"]
            .as_array()
            .map(|a| a.iter().map(|x| strv(x).to_owned()).collect::<Vec<_>>())
            .unwrap_or_default();
        if alive.len() != row["roster"].as_array().map_or(0, |a| a.len())
            || adults.iter().map(|x| strv(x)).collect::<Vec<_>>()
                != approved_adults
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
        {
            continue;
        }
        let mut hosts_current = true;
        if let Some(hosts) = row["hosts"].as_object() {
            for (owner, pid) in hosts {
                let host = &state["frontier"]["parties"][owner];
                let person = &state["people"][strv(pid)];
                if host["status"] != "established"
                    || strv(&host["settlement_id"]) != site
                    || person["alive"] != true
                    || strv(&person["location"]) != site
                {
                    hosts_current = false;
                    break;
                }
            }
        }
        if hosts_current {
            total += row["roster"].as_array().map_or(0, |a| a.len()) as i64;
        }
    }
    total
}
fn demand(state: &Value, site: &Value, graph: &Value, day: i64) -> bool {
    let population = integer(&site["population"], 0);
    let pending = state["sites"][strv(&site["id"])]["development"]["projects"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
        .map(|(id, p)| {
            let party = &state["frontier"]["parties"][id];
            let present = party["household_members"].as_array().is_some_and(|a| {
                a.iter().any(|pid| {
                    state["people"][strv(pid)]["alive"] == true
                        && state["people"][strv(pid)]["location"] == site["id"]
                })
            });
            if integer(&p["reserved_timber"], 0) > 0
                && party["status"] == "established"
                && party["settlement_id"] == site["id"]
                && present
            {
                CAPACITY
            } else {
                0
            }
        })
        .sum::<i64>();
    let farming = !state["sites"][strv(&site["id"])]["farming"]["plots"]
        .as_array()
        .map_or(true, |a| a.is_empty());
    let base_target = if (integer(&site["forage_rate"], 0) > population
        && integer(&site["food_reserve"], 0) >= population * 2)
        || (farming && integer(&site["food_reserve"], 0) >= population * 120)
    {
        population + 1
    } else {
        population
    };
    let target =
        base_target.max(population + admissions_demand(state, graph, strv(&site["id"]), day));
    integer(&site["housing_capacity"], 0) + pending < target
}

pub fn propose(state: &Value, graph: &Value, household: &str, day: i64) -> Option<Value> {
    let _profile_scope = crate::profiling::scope("development.propose");
    if integer(&graph["simulation_day"], -2) != day - 1 {
        return None;
    }
    let party = &state["frontier"]["parties"][household];
    if party["status"] != "established" {
        return None;
    }
    let site = graph["sites"]
        .as_array()?
        .iter()
        .find(|s| strv(&s["id"]) == strv(&party["settlement_id"]))?;
    if site["status"] == "abandoned"
        || site["status"] == "ruined"
        || integer(&site["population"], 0) <= 0
        || (site.get("owner_household").map(strv).unwrap_or(household) != household
            && !super::admitted(state, strv(&site["id"]), household))
        || site["structures"].as_array().map_or(0, |a| a.len()) >= 256
    {
        return None;
    }
    let sid = strv(&site["id"]);
    let meta = &state["sites"][sid];
    let owned = assets::account(state, sid, household);
    let pr = project(state, sid, household);
    let reserved = integer(&pr["reserved_timber"], 0);
    if reserved == 0 && !demand(state, site, graph, day) {
        return None;
    }
    if integer(&owned["axe"], 0) <= 0
        || integer(&owned["tool_uses"], 0) <= 0
        || integer(&meta["tools"]["axe"], 0) <= 0
        || integer(&meta["tool_uses"], 0) <= 0
    {
        return None;
    }
    let kind = if reserved > 0 || integer(&owned["timber"], 0) >= TIMBER {
        "settlement_build"
    } else {
        "settlement_timber"
    };
    if kind == "settlement_timber" && integer(&meta["standing_timber"], 0) <= 0 {
        return None;
    }
    if kind == "settlement_build" && reserved == 0 && integer(&meta["timber"], 0) < TIMBER {
        return None;
    }
    let required = if kind == "settlement_build" {
        LABOR - integer(&pr["labor"], 0)
    } else {
        (TIMBER - integer(&owned["timber"], 0)).min(integer(&meta["standing_timber"], 0))
    };
    let skill = if kind == "settlement_build" {
        "building"
    } else {
        "woodcutting"
    };
    let mut eligible = vec![];
    for id in super::available_workers_from_roster(
        state,
        sid,
        day,
        kind,
        &party["household_members"],
    ) {
        let person = &state["people"][&id];
        if party["household_members"]
            .as_array()
            .is_some_and(|a| a.iter().any(|p| strv(p) == id))
            && strv(&person["household_id"]) == household
            && integer(&person["skills"][skill], 0) >= 1
        {
            eligible.push(id);
            if eligible.len() >= 2.min(required.max(0) as usize) {
                break;
            }
        }
    }
    if eligible.is_empty() {
        return None;
    }
    let workers = eligible.len();
    Some(
        json!({"kind":kind,"action_id":format!("{}/development/{household}/{kind}/day/{day}",strv(&graph["world"])),"day":day,"site":sid,"household_id":household,"workers":workers,"eligible_workers":eligible,"expected":{"population":integer(&site["population"],0),"housing":integer(&site["housing_capacity"],0),"standing_timber":integer(&meta["standing_timber"],0),"owned":owned,"project":if pr.is_object(){pr}else{json!({})}}}),
    )
}

fn commit(world: &mut Value, proposal: &Value) -> Result<(), String> {
    let sid = strv(&proposal["site"]).to_owned();
    let owner = strv(&proposal["household_id"]).to_owned();
    let day = integer(&proposal["day"], -1);
    let aid = strv(&proposal["action_id"]).to_owned();
    let state = &world["society"];
    let fresh = propose(state, &world["regional_graph"], &owner, day).ok_or("stale_inputs")?;
    if !crate::util::same(&fresh, proposal) {
        return Err("stale_inputs".into());
    }
    if crate::actions::claim(world, proposal).is_err() {
        // The durable proposal lease and any resident refusal decision are retained;
        // this household simply performs no construction today.
        return Ok(());
    }
    let workers = world["society"]["decisions"][&aid]["labor"]["workers"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !world["society"]["sites"][&sid]["development"].is_object() {
        world["society"]["sites"][&sid]["development"] = json!({"version":1,"projects":{}});
    }
    if !world["society"]["sites"][&sid]["development"]["projects"]
        .get(&owner)
        .is_some_and(Value::is_object)
    {
        let owned = &proposal["expected"]["owned"];
        world["society"]["sites"][&sid]["development"]["projects"][&owner] = json!({"reserved_timber":0,"labor":0,"completed":0,"opening_timber":integer(&owned["timber"],0),"opening_uses":integer(&owned["tool_uses"],0),"gathered_timber":0,"built_timber":0,"spent_uses":0,"received_timber":0,"received_uses":0,"withdrawn_timber":0,"withdrawn_uses":0,"labor_total":0,"last_day":day});
    }
    let mut project = world["society"]["sites"][&sid]["development"]["projects"][&owner].clone();
    let count = workers.len() as i64;
    let site_idx = world["regional_graph"]["sites"]
        .as_array()
        .unwrap()
        .iter()
        .position(|s| strv(&s["id"]) == sid)
        .ok_or("missing_site")?;
    let before_housing = integer(
        &world["regional_graph"]["sites"][site_idx]["housing_capacity"],
        0,
    );
    let mut effects = json!({"household_id":owner,"workers":workers,"housing_before":before_housing,"timber":0,"construction_labor":0});
    if strv(&proposal["kind"]) == "settlement_timber" {
        if world["society"]["sites"][&sid]
            .get("standing_timber_opening")
            .is_none()
        {
            world["society"]["sites"][&sid]["standing_timber_opening"] = json!(integer(
                &world["society"]["sites"][&sid]["standing_timber"],
                0
            ));
            world["society"]["sites"][&sid]["standing_timber_gathered"] = json!(0);
        }
        let owned = &proposal["expected"]["owned"];
        let quantity = count.min((TIMBER - integer(&owned["timber"], 0)).min(integer(
            &world["society"]["sites"][&sid]["standing_timber"],
            0,
        )));
        if !assets::spend(&mut world["society"], &sid, &owner, 0, 1) {
            return Err("asset withdrawal failed".into());
        }
        world["society"]["sites"][&sid]["standing_timber"] =
            json!(integer(&world["society"]["sites"][&sid]["standing_timber"], 0) - quantity);
        world["society"]["sites"][&sid]["standing_timber_gathered"] = json!(
            integer(
                &world["society"]["sites"][&sid]["standing_timber_gathered"],
                0
            ) + quantity
        );
        world["society"]["sites"][&sid]["timber"] =
            json!(integer(&world["society"]["sites"][&sid]["timber"], 0) + quantity);
        world["society"]["sites"][&sid]["household_assets"][&owner]["timber"] = json!(
            integer(
                &world["society"]["sites"][&sid]["household_assets"][&owner]["timber"],
                0
            ) + quantity
        );
        project["gathered_timber"] = json!(integer(&project["gathered_timber"], 0) + quantity);
        project["spent_uses"] = json!(integer(&project["spent_uses"], 0) + 1);
        project["last_day"] = json!(day);
        effects["timber"] = json!(quantity);
    } else {
        let material = if integer(&project["reserved_timber"], 0) == 0 {
            TIMBER
        } else {
            0
        };
        if !assets::spend(&mut world["society"], &sid, &owner, material, 1) {
            return Err("asset withdrawal failed".into());
        }
        project["reserved_timber"] = json!(TIMBER);
        let labor = count.min(LABOR - integer(&project["labor"], 0));
        project["labor"] = json!(integer(&project["labor"], 0) + labor);
        project["labor_total"] = json!(integer(&project["labor_total"], 0) + labor);
        project["spent_uses"] = json!(integer(&project["spent_uses"], 0) + 1);
        project["last_day"] = json!(day);
        effects["construction_labor"] = json!(labor);
        if integer(&project["labor"], 0) >= LABOR {
            let site = &mut world["regional_graph"]["sites"][site_idx];
            if !site["structures"].is_array() {
                site["structures"] = json!([]);
            }
            let structure_index = site["structures"].as_array().unwrap().len();
            site["structures"].as_array_mut().unwrap().push(json!({"id":format!("{sid}/shelter/{structure_index}"),"kind":"lean_to","capacity":CAPACITY,"labor":LABOR,"timber":TIMBER,"condition":75,"built_day":day,"builder_household":owner,"action_id":aid}));
            site["housing_capacity"] = json!(integer(&site["housing_capacity"], 0) + CAPACITY);
            project["completed"] = json!(integer(&project["completed"], 0) + 1);
            project["built_timber"] = json!(integer(&project["built_timber"], 0) + TIMBER);
            project["reserved_timber"] = json!(0);
            project["labor"] = json!(0);
        }
    }
    let after_housing = integer(
        &world["regional_graph"]["sites"][site_idx]["housing_capacity"],
        0,
    );
    world["society"]["sites"][&sid]["development"]["projects"][&owner] = project.clone();
    effects["housing_after"] = json!(after_housing);
    effects["project"] = project.clone();
    let event = if after_housing > before_housing {
        "shelter_completed"
    } else if strv(&proposal["kind"]) == "settlement_timber" {
        "timber_gathered"
    } else {
        "shelter_progress"
    };
    let receipt = crate::history::record(
        world,
        "development",
        event,
        &sid,
        json!({"action_id":aid,"effects":effects}),
        day,
        "resident_housing_need",
        world["regional_graph"]["sites"][site_idx]["chunk"].clone(),
    );
    crate::actions::complete(world, &aid, receipt)?;
    Ok(())
}

pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if world["society"]["frontier"].is_null() {
        return Ok(());
    }
    let mut ids: Vec<String> = world["society"]["frontier"]["parties"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect();
    ids.sort();
    for id in ids {
        let proposal = propose(&world["society"], &world["regional_graph"], &id, day);
        if let Some(p) = proposal {
            commit(world, &p)?;
        }
    }
    Ok(())
}
