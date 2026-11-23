//! Voluntary co-arrival cooperation. It grants neither beds nor admission consent.
use crate::{
    util::{array, i, s, whole},
    Result,
};
use serde_json::{json, Value};

fn cohorts(state: &Value) -> Value {
    let mut result = json!({});
    if let Some(parties) = state["frontier"]["parties"].as_object() {
        for (id, party) in parties {
            let group = s(&party["arrival_group"]);
            if group.is_empty() {
                continue;
            }
            if result.get(group).is_none() {
                result[group] = json!([]);
            }
            result[group].as_array_mut().unwrap().push(json!(id));
        }
    }
    result
}
fn cohort<'a>(state: &'a Value, party: &Value) -> &'a [Value] {
    array(&state["frontier"]["cooperation"]["cohorts"][s(&party["arrival_group"])])
}

pub fn enabled(state: &Value) -> bool {
    state["frontier"].get("cooperation").is_some()
}

pub fn enable(world: &mut Value) -> Result<()> {
    // Older clients request cooperation whenever the V1 marker is absent.
    // An explicitly active V4 world already supplies that behavior, including
    // on a saved partial day. Validate it without installing a second policy.
    if super::cofounding::policy::enabled(&world["society"])
        || world["generation_settings"]["founding_communities"]==super::cofounding::policy::MODEL {
        let mut bad=super::cofounding::policy::errors(world);
        bad.extend(super::cofounding::registry::errors(world));
        return if bad.is_empty(){Ok(())}else{Err(bad.join("; "))};
    }
    super::cofounding::registry::ensure_execution_available(world)?;
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Enable cooperative founding only at a completed-day boundary".into());
    }
    if !world["society"]["frontier"]["parties"].is_object() {
        return Err("Cooperative founding requires resident founding households".into());
    }
    if enabled(&world["society"]) {
        let bad = errors(world);
        return if bad.is_empty() {
            Ok(())
        } else {
            Err(bad.join("; "))
        };
    }
    world["society"]["frontier"]["cooperation"] = json!({"version":1,"enabled_day":i(&world["regional_graph"]["simulation_day"]),"cohorts":cohorts(&world["society"])});
    Ok(())
}

pub fn errors(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let saved_spacing = state["frontier"].get("founding_spacing");
    if (world["generation_settings"]["founding_spacing"] == "local_claims_v1")
        != (saved_spacing == Some(&json!("local_claims_v1")))
        || saved_spacing.is_some_and(|value| value != "local_claims_v1")
    {
        return vec!["Invalid local founding claim policy".into()];
    }
    let row = &state["frontier"]["cooperation"];
    if !enabled(state) {
        return if world["generation_settings"]["founding_communities"] == "cooperative_v1" {
            vec!["Generated world lost its cooperative founding policy".into()]
        } else {
            vec![]
        };
    }
    if !row.as_object().is_some_and(|r| r.len() == 3)
        || row["version"] != 1
        || !whole(
            &row["enabled_day"],
            0,
            i(&world["regional_graph"]["simulation_day"]),
        )
        || !state["frontier"]["parties"].is_object()
        || row["cohorts"] != cohorts(state)
    {
        return vec!["Invalid cooperative founding policy".into()];
    }
    vec![]
}

/// Use current household residence when an old settlement has no owner field.
/// This is contact evidence, not a retroactive declaration of property ownership.
pub fn related_host(state: &Value, party: &Value, site: &Value) -> bool {
    let group = s(&party["arrival_group"]);
    if group.is_empty() {
        return false;
    }
    cohort(state, party).iter().any(|id| {
        let host = &state["frontier"]["parties"][s(id)];
        host["status"] == "established"
            && host["settlement_id"] == site["id"]
            && s(&host["arrival_group"]) == group
            && array(&host["household_members"]).iter().any(|id| {
                state["people"][s(id)]["alive"] == true
                    && state["people"][s(id)]["location"] == site["id"]
            })
    })
}

pub fn coordinate_options(
    state: &Value,
    graph: &Value,
    party: &Value,
    population: i64,
    adults: &[String],
    options: &mut Value,
) {
    if !enabled(state)
        || party["status"] != "searching"
        || i(&party["hunger"]) > 0
        || s(&party["arrival_group"]).is_empty()
        || adults.is_empty()
    {
        return;
    }
    let willing = adults.iter().any(|id| {
        let w = &state["people"][id]["weights"];
        w.get("settlement_join")
            .map(i)
            .unwrap_or_else(|| i(&w["settle"]))
            > 0
    });
    if !willing {
        return;
    }
    let building_together = cohort(state, party).iter().any(|id| {
        let peer = &state["frontier"]["parties"][s(id)];
        peer["id"] != party["id"]
            && peer["arrival_group"] == party["arrival_group"]
            && peer["chunk"] == party["chunk"]
            && peer["status"] == "camped"
    });
    let host = array(&graph["sites"]).iter().find(|site| {
        site["kind"] == "settlement"
            && site["chunk"] == party["chunk"]
            && related_host(state, party, site)
    });
    if building_together || host.is_some() {
        // Keep ordinary travel/refusal possible. A supplied household can choose to
        // remain with its known co-arrivals instead of making a new neighboring claim.
        if i(&party["food"]) >= population * 4 {
            options["rest"] = json!(i(&options["rest"]).max(500));
        }
        if options.get("seek_admission").is_some() {
            options["seek_admission"] = json!(100);
        }
        if options.get("enter_settlement").is_some() {
            options["enter_settlement"] = json!(150);
        }
    }
}

/// A small community can consider an actually reported co-arrival host. Stable
/// known IDs break equivalent choices and prevent two healthy towns swapping homes.
pub fn consolidation(
    state: &Value,
    graph: &Value,
    party: &Value,
    home: &Value,
    day: i64,
) -> Option<Value> {
    if !enabled(state) || i(&home["population"]) >= 8 || i(&home["population"]) <= 0 {
        return None;
    }
    let roster: Vec<String> = array(&party["household_members"])
        .iter()
        .map(|id| s(id).to_owned())
        .collect();
    let mut candidates: Vec<_> = array(&graph["sites"])
        .iter()
        .filter(|target| {
            target["kind"] == "settlement"
                && s(&target["id"]) < s(&home["id"])
                && (i(&target["chunk"][0]) - i(&home["chunk"][0])).abs()
                    + (i(&target["chunk"][1]) - i(&home["chunk"][1])).abs()
                    == 1
                && related_host(state, party, target)
        })
        .collect();
    candidates.sort_by_key(|target| s(&target["id"]));
    for target in candidates {
        let report = crate::economy::knowledge::for_members(state, &roster, s(&target["id"]), day);
        if report["occupied"] == true
            && report["housing_status"] == "space"
            && ["adequate", "surplus"].contains(&s(&report["food_status"]))
        {
            return Some(
                json!({"target":target["chunk"],"site":target["id"],"information":report,
                "relationship":"known co-arriving households","reason":"co-arrival household consolidation"}),
            );
        }
    }
    None
}
