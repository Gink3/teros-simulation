//! Household-owned shelter construction from finite tools, labor and timber.
use super::{assets, integer, strv};
use serde_json::{json, Value};

pub(crate) const TIMBER: i64 = 4;
pub(crate) const LABOR: i64 = 8;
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
            || !party["travel"].as_object().is_some_and(|o| o.is_empty())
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
    for id in
        super::available_workers_from_roster(state, sid, day, kind, &party["household_members"])
    {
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

fn commit(world: &mut Value, proposal: &Value, physical: Option<&[String]>) -> Result<(), String> {
    let sid = strv(&proposal["site"]).to_owned();
    let owner = strv(&proposal["household_id"]).to_owned();
    let day = integer(&proposal["day"], -1);
    let aid = strv(&proposal["action_id"]).to_owned();
    let state = &world["society"];
    let fresh = propose(state, &world["regional_graph"], &owner, day).ok_or("stale_inputs")?;
    if !crate::util::same(&fresh, proposal) {
        return Err("stale_inputs".into());
    }
    let claimed = match physical {
        Some(roster) => crate::actions::claim_with_physical_roster(world, proposal, roster),
        None => crate::actions::claim(world, proposal),
    };
    if claimed.is_err() {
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
        finish_project(
            &mut world["regional_graph"]["sites"][site_idx],
            &mut project,
            &owner,
            day,
            &aid,
        );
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

// Host-funded materials stay with their project; incoming helpers only donate
// labor. Both execution paths use the same completion threshold and structure.
pub(crate) fn finish_project(
    site: &mut Value,
    project: &mut Value,
    owner: &str,
    day: i64,
    action: &str,
) {
    if integer(&project["labor"], 0) >= LABOR {
        let sid = strv(&site["id"]).to_owned();
        if !site["structures"].is_array() {
            site["structures"] = json!([]);
        }
        let structure_index = site["structures"].as_array().unwrap().len();
        site["structures"].as_array_mut().unwrap().push(json!({"id":format!("{sid}/shelter/{structure_index}"),"kind":"lean_to","capacity":CAPACITY,"labor":LABOR,"timber":TIMBER,"condition":75,"built_day":day,"builder_household":owner,"action_id":action}));
        site["housing_capacity"] = json!(integer(&site["housing_capacity"], 0) + CAPACITY);
        project["completed"] = json!(integer(&project["completed"], 0) + 1);
        project["built_timber"] = json!(integer(&project["built_timber"], 0) + TIMBER);
        project["reserved_timber"] = json!(0);
        project["labor"] = json!(0);
    }
}

/// Complete registry identities for a single construction pass. Construction
/// changes resources, structures, skills and claims, but never people/addresses.
fn physical_rosters(state: &Value) -> std::collections::BTreeMap<String, Vec<String>> {
    let _profile_scope = crate::profiling::scope("development.index_locations");
    let mut rosters: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for (id, person) in state["people"].as_object().into_iter().flatten() {
        rosters
            .entry(strv(&person["location"]).to_owned())
            .or_default()
            .push(id.clone());
    }
    for ids in rosters.values_mut() {
        ids.sort();
    }
    rosters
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
    let mut rosters = None;
    for id in ids {
        let proposal = propose(&world["society"], &world["regional_graph"], &id, day);
        if let Some(p) = proposal {
            // Build only once a real proposal exists. No construction action
            // moves or creates people; every decision rechecks current facts.
            let index = rosters.get_or_insert_with(|| physical_rosters(&world["society"]));
            let physical = index
                .get(strv(&p["site"]))
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            commit(world, &p, Some(physical))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> Value {
        json!({"regional_graph":{"world":"w","seed":42,"simulation_day":0,"sites":[{"id":"town","kind":"settlement","status":"active","chunk":[0,0],"population":4,"housing_capacity":0,"forage_rate":20,"food_reserve":40,"owner_household":"family","structures":[]}],"groups":[]},
        "society":{"world":"w","seed":42,"people":{
            "a":{"id":"different-inner-id","name":"Ada","alive":true,"location":"town","household_id":"family","born_day":-7300,"weights":{"work":100,"construction":100,"wait":0},"skills":{"building":1,"woodcutting":1}},
            "b":{"id":"b","name":"Bram","alive":true,"location":"town","household_id":"family","born_day":-7300,"weights":{"work":100,"construction":100,"wait":0},"skills":{"building":1,"woodcutting":1}},
            "child":{"name":"Child","alive":true,"location":"town","household_id":"family","born_day":0},
            "visitor":{"name":"Vera","alive":true,"location":"town","household_id":"other","born_day":-7300,"weights":{"work":100,"construction":100,"wait":0}},
            "dead":{"name":"Dara","alive":false,"location":"town","born_day":-7300}},
          "frontier":{"parties":{"family":{"id":"family","status":"established","settlement_id":"town","household_members":["a","b","child"]}}},
          "sites":{"town":{"name":"Town","timber":4,"standing_timber":100,"tools":{"axe":1},"tool_uses":20,"household_assets":{"family":{"axe":1,"tool_uses":20,"timber":4}}}},"decisions":{},"decision_order":[],"pending":{}}})
    }

    fn approved_guest_world() -> Value {
        let mut w = world();
        w["regional_graph"]["sites"][0]["housing_capacity"] = json!(8);
        let guests: Vec<String> = (0..7).map(|n| format!("guest/{n}")).collect();
        for (n, id) in guests.iter().enumerate() {
            w["society"]["people"][id] = json!({"name":format!("Guest {n}"),"alive":true,"location":"guests","household_id":"guests","born_day":if n<2 {-7300} else {0}});
        }
        w["society"]["frontier"]["parties"]["guests"] = json!({"id":"guests","status":"searching","chunk":[0,0],"travel":{},"project":{"reserved_timber":0,"labor":0},"household_members":guests,"food":98});
        w["society"]["admissions"] = json!({"records":{"request":{"id":"request","site":"town","household":"guests","status":"approved","issued_day":0,"expires":20,"roster":guests,"adults":["guest/0","guest/1"],"hosts":{"family":"a"}}}});
        w
    }

    #[test]
    fn approved_stationary_guests_drive_construction_without_free_beds_or_residents() {
        let mut w = approved_guest_world();
        let opening_people = w["society"]["people"].clone();
        assert!(propose(&w["society"], &w["regional_graph"], "family", 1).is_some());
        for day in 1..=4 {
            w["regional_graph"]["simulation_day"] = json!(day-1);
            advance(&mut w, day).unwrap();
            if day == 1 {
                assert_eq!(w["regional_graph"]["sites"][0]["housing_capacity"], 8);
                assert_eq!(w["society"]["sites"]["town"]["development"]["projects"]["family"]["reserved_timber"], 4);
            }
        }
        assert_eq!(w["regional_graph"]["sites"][0]["housing_capacity"], 12);
        assert_eq!(w["regional_graph"]["sites"][0]["population"], 4);
        assert_eq!(w["society"]["sites"]["town"]["household_assets"]["family"]["timber"], 0);
        assert_eq!(w["society"]["sites"]["town"]["development"]["projects"]["family"]["labor_total"], 8);
        assert_eq!(w["society"]["admissions"]["records"]["request"]["status"], "approved");
        assert_eq!(w["society"]["people"].as_object().unwrap().len(), opening_people.as_object().unwrap().len());
        for id in (0..7).map(|n| format!("guest/{n}")) {
            assert_eq!(w["society"]["people"][&id], opening_people[&id]);
        }
    }

    #[test]
    fn moving_expired_and_changed_guests_do_not_create_housing_demand() {
        for change in 0..7 {
            let mut w = approved_guest_world();
            match change {
                0 => w["society"]["frontier"]["parties"]["guests"]["travel"] = json!({"target":[1,0],"remaining_days":2}),
                1 => w["society"]["admissions"]["records"]["request"]["expires"] = json!(0),
                2 => w["society"]["admissions"]["records"]["request"]["status"] = json!("requested"),
                3 => w["society"]["people"]["guest/2"]["alive"] = json!(false),
                4 => w["society"]["people"]["guest/0"]["location"] = json!("away"),
                5 => w["society"]["people"]["a"]["alive"] = json!(false),
                _ => w["society"]["frontier"]["parties"]["guests"]["travel"] = Value::Null,
            }
            assert!(propose(&w["society"], &w["regional_graph"], "family", 1).is_none(), "change {change}");
        }
    }

    #[test]
    fn construction_pass_rosters_preserve_complete_decisions_resources_and_reload() {
        for authority in [false, true] {
            let mut indexed = world();
            if authority {
                indexed["society"]["frontier"]["parties"]["town"] =
                    json!({"household_members":["a","a","b","visitor","child"]});
            }
            let mut reference = indexed.clone();
            for day in 1..=4 {
                for w in [&mut indexed, &mut reference] {
                    w["regional_graph"]["simulation_day"] = json!(day - 1);
                }
                advance(&mut indexed, day).unwrap();
                let mut ids: Vec<_> = reference["society"]["frontier"]["parties"]
                    .as_object()
                    .unwrap()
                    .keys()
                    .cloned()
                    .collect();
                ids.sort();
                for id in ids {
                    if let Some(p) = propose(
                        &reference["society"],
                        &reference["regional_graph"],
                        &id,
                        day,
                    ) {
                        commit(&mut reference, &p, None).unwrap();
                    }
                }
                assert_eq!(indexed, reference, "{authority} {day}");
                indexed = serde_json::from_slice(&serde_json::to_vec(&indexed).unwrap()).unwrap();
                reference =
                    serde_json::from_slice(&serde_json::to_vec(&reference).unwrap()).unwrap();
            }
            assert!(
                integer(
                    &indexed["regional_graph"]["sites"][0]["housing_capacity"],
                    0
                ) >= 4,
                "authority {authority}: {}",
                indexed["society"]["decisions"]
            );
        }
    }

    #[test]
    fn indexed_work_claims_keep_capacity_refusal_duplicate_and_cached_ordering() {
        for scenario in [
            "normal",
            "capacity",
            "refuse",
            "future-labor",
            "claimed-worker",
        ] {
            let mut reference = world();
            reference["regional_graph"]["simulation_day"] = json!(3);
            let proposal = propose(
                &reference["society"],
                &reference["regional_graph"],
                "family",
                4,
            )
            .unwrap();
            match scenario {
                "capacity" => {
                    reference["regional_graph"]["action_day"] = json!(4);
                    reference["regional_graph"]["committed_actions"] = Value::Object(
                        (0..crate::actions::MAX_ACTION_RECEIPTS)
                            .map(|n| (format!("earlier/{n}"), json!(0)))
                            .collect(),
                    );
                }
                "refuse" => {
                    for id in ["a", "b"] {
                        reference["society"]["people"][id]["weights"] =
                            json!({"work":0,"construction":0,"wait":100});
                    }
                }
                "future-labor" => {
                    reference["society"]["labor"] = json!({"day":5,"claims":{},"actions":{}})
                }
                "claimed-worker" => {
                    reference["society"]["labor"] =
                        json!({"day":4,"claims":{"a":"earlier-job"},"actions":{}})
                }
                _ => {}
            }
            let mut indexed = reference.clone();
            let physical = physical_rosters(&indexed["society"]);
            for _ in 0..2 {
                let actual = crate::actions::claim_with_physical_roster(
                    &mut indexed,
                    &proposal,
                    &physical["town"],
                );
                let expected = crate::actions::claim(&mut reference, &proposal);
                assert_eq!(actual, expected, "{scenario}");
                assert_eq!(indexed, reference, "{scenario}");
            }
            if scenario == "capacity" {
                assert_eq!(indexed["society"]["decisions"], json!({}));
            }
            if scenario == "normal" {
                // Releasing only the lease exercises the original cached-decision path.
                for w in [&mut indexed, &mut reference] {
                    w["regional_graph"]["committed_actions"] = json!({});
                    w["society"]["people"]["a"]["alive"] = json!(false);
                }
                assert_eq!(
                    crate::actions::claim_with_physical_roster(
                        &mut indexed,
                        &proposal,
                        &physical["town"]
                    ),
                    crate::actions::claim(&mut reference, &proposal)
                );
                assert_eq!(indexed, reference);
            }
        }
    }
}
