use crate::{
    residents,
    util::{i, s, same},
};
use residents::assets;
use serde_json::{json, Value};
fn row<'a>(state: &'a Value, site: &str, owner: &str) -> &'a Value {
    &state["toolwork"]["sites"][site][owner]
}
fn stamp(v: &Value) -> Value {
    json!({"last_day":v.get("last_day").map(i).unwrap_or(-1),"receipt":i(&v["last"]["receipt"])})
}
pub fn propose(state: &Value, graph: &Value, owner: &str, day: i64) -> Value {
    let _profile_scope = crate::profiling::scope("toolwork.propose");
    if !state["toolwork"].is_object() || i(&graph["simulation_day"]) != day - 1 {
        return json!({});
    }
    let party = &state["frontier"]["parties"][owner];
    if party["status"] != "established" {
        return json!({});
    }
    let site_id = s(&party["settlement_id"]);
    let Some(site) = graph["sites"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| s(&v["id"]) == site_id)
    else {
        return json!({});
    };
    if ["abandoned", "ruined"].contains(&s(&site["status"]))
        || i(&site["population"]) <= 0
        || i(&site["food_reserve"]) < i(&site["population"])
    {
        return json!({});
    }
    let meta = &state["sites"][site_id];
    let owned = assets::account(state, site_id, owner);
    if i(&meta["tools"]["axe"]) < i(&owned["axe"])
        || i(&meta["tool_uses"]) < i(&owned["tool_uses"])
        || i(&meta["timber"]) < i(&owned["timber"])
    {
        return json!({});
    }
    let previous = row(state, site_id, owner);
    if previous.get("last_day").map(i).unwrap_or(-1) >= day
        || i(&owned["axe"]) < 1
        || i(&owned["tool_uses"]) > 8 * i(&owned["axe"])
    {
        return json!({});
    }
    let gather = i(&owned["timber"]) < 1;
    let kind = if gather { "tool_timber" } else { "tool_repair" };
    if gather && (i(&owned["tool_uses"]) < 1 || i(&meta["standing_timber"]) < 1) {
        return json!({});
    }
    let required = if gather { 1 } else { 2 };
    let skill = if gather { "woodcutting" } else { "building" };
    let mut workers = vec![];
    let mut observations = json!({});
    for id in residents::available_workers_from_roster(
        state,
        site_id,
        day,
        kind,
        &party["household_members"],
    ) {
        let person = &state["people"][&id];
        let food = &person["reproductive"]["food"];
        if !party["household_members"]
            .as_array()
            .is_some_and(|a| a.contains(&json!(id)))
            || person["household_id"] != owner
            || i(&person["skills"][skill]) < 1
            || food.get("day").map(i).unwrap_or(-1) != day - 1
            || i(&food["score"]) != 100
        {
            continue;
        }
        observations[&id] =
            json!({"skills":person["skills"],"weights":person["weights"],"meal":food});
        workers.push(id);
        if workers.len() == required {
            break;
        }
    }
    if workers.len() != required {
        return json!({});
    }
    // The reference has duplicate `workers` keys and reads expected.previous even
    // though it wrote previous at top level. Keep count distinct from observations.
    json!({"kind":kind,"action_id":format!("{}/toolwork/{kind}/{owner}/{day}",s(&graph["world"])),"day":day,"site":site_id,"household_id":owner,"workers":required,"eligible_workers":workers,"quantity":if gather {1}else{40.min(40*i(&owned["axe"])-i(&owned["tool_uses"]))},"expected":{"owned":owned,"standing_timber":i(&meta["standing_timber"]),"depot":{"axe":i(&meta["tools"]["axe"]),"tool_uses":i(&meta["tool_uses"]),"timber":i(&meta["timber"])},"workers":observations,"previous":stamp(previous),"population":i(&site["population"]),"food_reserve":i(&site["food_reserve"])},"population":i(&site["population"]),"food_reserve":i(&site["food_reserve"]),"previous":stamp(previous)})
}
pub fn commit(world: &mut Value, p: &Value) -> Result<Value, String> {
    let owner = s(&p["household_id"]);
    let day = i(&p["day"]);
    let site = s(&p["site"]);
    let kind = s(&p["kind"]);
    let action = s(&p["action_id"]);
    let fresh = propose(&world["society"], &world["regional_graph"], owner, day);
    if fresh.as_object().map_or(true, |a| a.is_empty()) || !same(&fresh, p) {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    if let Err(reason) = crate::actions::claim(world, p) {
        return Ok(json!({"committed":false,"reason":reason}));
    }
    let state = &mut world["society"];
    if !state["toolwork"]["sites"][site].is_object() {
        state["toolwork"]["sites"][site] = json!({});
    }
    let mut r = row(state, site, owner).clone();
    if !r.is_object() {
        r = json!({"gather_jobs":0,"repair_jobs":0,"gathered_timber":0,"spent_timber":0,"spent_uses":0,"restored_uses":0,"last_day":day,"last":{}});
    }
    if kind == "tool_timber" {
        if state["sites"][site]
            .get("standing_timber_opening")
            .is_none()
        {
            state["sites"][site]["standing_timber_opening"] =
                json!(i(&state["sites"][site]["standing_timber"]));
            state["sites"][site]["standing_timber_gathered"] = json!(0);
        }
        assets::spend_external(state, site, owner, 0, 1);
        for (field, delta) in [("standing_timber", -1), ("standing_timber_gathered", 1)] {
            state["sites"][site][field] = json!(i(&state["sites"][site][field]) + delta);
        }
        assets::receive_external(state, site, owner, 1);
        for f in ["gather_jobs", "gathered_timber", "spent_uses"] {
            r[f] = json!(i(&r[f]) + 1);
        }
    } else {
        assets::spend_external(state, site, owner, 1, 0);
        assets::restore_uses(state, site, owner, i(&p["quantity"]));
        for (f, d) in [
            ("repair_jobs", 1),
            ("spent_timber", 1),
            ("restored_uses", i(&p["quantity"])),
        ] {
            r[f] = json!(i(&r[f]) + d);
        }
    }
    r["last_day"] = json!(day);
    let effects = json!({"before":p["expected"]["owned"],"after":assets::account(state,site,owner),"quantity":i(&p["quantity"]),"standing_after":i(&state["sites"][site]["standing_timber"]),"axes_created":0});
    let decision = state["decisions"][action].clone();
    let name = state["frontier"]["parties"][owner]["name"].clone();
    let previous = i(&p["expected"]["previous"]["receipt"]);
    let cause = if previous > 0 {
        format!("history/{previous}")
    } else {
        format!("decision/{action}")
    };
    let receipt = crate::history::record(
        world,
        "industry",
        kind,
        site,
        json!({"action_id":action,"household_id":owner,"household_name":name,"decision":decision,"inputs":p["expected"],"effects":effects}),
        day,
        &cause,
        json!([]),
    );
    r["last"] =
        json!({"receipt":receipt,"decision":decision,"inputs":p["expected"],"effects":effects});
    world["society"]["toolwork"]["sites"][site][owner] = r;
    crate::actions::complete(world, action, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt}))
}
pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if !world["society"]["toolwork"].is_object()
        || i(&world["society"]["toolwork"]["last_day"]) >= day
    {
        return Ok(());
    }
    let owners: Vec<_> = world["society"]["frontier"]["parties"]
        .as_object()
        .into_iter()
        .flat_map(|a| a.keys().cloned())
        .collect();
    for owner in owners {
        let p = propose(&world["society"], &world["regional_graph"], &owner, day);
        if p.as_object().is_some_and(|a| !a.is_empty()) {
            commit(world, &p)?;
        }
    }
    world["society"]["toolwork"]["last_day"] = json!(day);
    Ok(())
}
