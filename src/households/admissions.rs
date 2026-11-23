//! Invitations neither invent residents nor bypass actual adult consent and housing.
pub(crate) const RECORD_LIMIT: usize = 256;
use crate::{
    residents,
    util::{i, s, same},
};
use serde_json::{json, Value};
fn nonempty(v: &Value) -> bool {
    v.as_object().is_some_and(|m| !m.is_empty())
}
fn ids(v: &Value) -> Vec<String> {
    v.as_object()
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect()
}
fn site<'a>(graph: &'a Value, id: &str) -> Option<&'a Value> {
    graph["sites"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| s(&x["id"]) == id)
}
fn site_index(graph: &Value, id: &str) -> Option<usize> {
    graph["sites"]
        .as_array()?
        .iter()
        .position(|x| s(&x["id"]) == id)
}
pub fn enabled(state: &Value, graph: &Value) -> bool {
    state["admissions"].is_object()
        && (graph.get("day_work").is_none() || i(&graph["day_work"]["version"]) >= 7)
}
pub fn guest_roster(state: &Value, party: &Value) -> Vec<String> {
    let mut result = vec![];
    for id in party["household_members"].as_array().into_iter().flatten() {
        let person = &state["people"][s(id)];
        if person["alive"] != true {
            continue;
        }
        if person["location"] != party["id"] {
            return vec![];
        }
        result.push(s(id).to_owned());
    }
    result.sort();
    result
}
pub fn adults(state: &Value, roster: &[String], day: i64, years: i64) -> Vec<String> {
    roster
        .iter()
        .filter(|id| day - i(&state["people"][*id]["born_day"]) >= years * 365)
        .cloned()
        .collect()
}
pub fn hosts(state: &Value, site: &str, day: i64) -> Value {
    let mut result = json!({});
    for id in ids(&state["frontier"]["parties"]) {
        let p = &state["frontier"]["parties"][&id];
        if p["status"] != "established" || s(&p["settlement_id"]) != site {
            continue;
        }
        let roster: Vec<String> = p["household_members"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| {
                state["people"][s(v)]["alive"] == true
                    && s(&state["people"][s(v)]["location"]) == site
            })
            .map(|v| s(v).to_owned())
            .collect();
        if roster.is_empty() {
            if p["household_members"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|v| state["people"][s(v)]["alive"] == true)
            {
                return json!({});
            }
            continue;
        }
        let mut reps = adults(state, &roster, day, 18);
        reps.sort();
        if reps.is_empty() {
            return json!({});
        }
        result[&id] = json!(reps[0]);
    }
    result
}
pub fn pending(state: &Value, household: &str) -> Value {
    state["admissions"]["records"][s(&state["admissions"]["pending"][household])]
        .as_object()
        .map(|_| {
            state["admissions"]["records"][s(&state["admissions"]["pending"][household])].clone()
        })
        .unwrap_or(json!({}))
}
fn avoid_refused_founding_host(state: &mut Value, household: &str, day: i64) {
    if state["frontier"]["founding_spacing"] != "local_claims_v1" {
        return;
    }
    let party = &mut state["frontier"]["parties"][household];
    party["avoid_chunk"] = party["chunk"].clone();
    party["avoid_until"] = json!(day + 14);
}

// Counts describe quote evaluations, including revalidation, not decisions.
fn unavailable_quote(reason: &'static str) -> Value {
    crate::profiling::counts(|| [(reason, 1)]);
    json!({})
}

pub fn quote(state: &Value, graph: &Value, party: &Value, day: i64) -> Value {
    crate::profiling::counts(|| [("admission_quote.attempts", 1)]);
    if !enabled(state, graph) {
        return unavailable_quote("admission_quote.disabled");
    }
    if party["status"] != "searching" {
        return unavailable_quote("admission_quote.not_searching");
    }
    if nonempty(&party["travel"]) {
        return unavailable_quote("admission_quote.traveling");
    }
    if i(&party["project"]["reserved_timber"]) > 0 {
        return unavailable_quote("admission_quote.reserved_construction");
    }
    if i(&party["project"]["labor"]) > 0 {
        return unavailable_quote("admission_quote.started_construction");
    }
    if nonempty(&pending(state, s(&party["id"]))) {
        return unavailable_quote("admission_quote.pending_request");
    }
    if ids(&state["admissions"]["records"]).len() >= RECORD_LIMIT {
        return unavailable_quote("admission_quote.record_limit");
    }
    if day - party.get("admission_review_day").map(i).unwrap_or(-1000) < 7 {
        return unavailable_quote("admission_quote.review_cooldown");
    }
    if state["frontier"]["founding_spacing"] == "local_claims_v1"
        && party["avoid_chunk"] == party["chunk"] && i(&party["avoid_until"]) > day
    {
        return unavailable_quote("admission_quote.avoiding_host");
    }
    let Some(town) = graph["sites"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| v["kind"] == "settlement" && same(&v["chunk"], &party["chunk"]))
    else {
        return unavailable_quote("admission_quote.no_local_settlement");
    };
    let key = format!("{},{}", i(&party["chunk"][0]), i(&party["chunk"][1]));
    if party["known"][&key]["ruin"]["id"] != town["id"] {
        crate::profiling::counts(|| [(if i(&town["population"]) > 0
            && !["abandoned", "ruined"].contains(&s(&town["status"])) {
                "admission_context.unobserved_inhabited"
            } else {
                "admission_context.unobserved_inactive"
            }, 1)]);
        return unavailable_quote("admission_quote.unobserved_settlement");
    }
    if ["abandoned", "ruined"].contains(&s(&town["status"]))
        || i(&town["population"]) < 1
    {
        return unavailable_quote("admission_quote.inactive_settlement");
    }
    let roster = guest_roster(state, party);
    let workers = adults(state, &roster, day, 16);
    let reps = hosts(state, s(&town["id"]), day);
    if roster.is_empty() {
        return unavailable_quote("admission_quote.no_present_roster");
    }
    if workers.is_empty() {
        return unavailable_quote("admission_quote.no_adults");
    }
    if !nonempty(&reps) {
        return unavailable_quote("admission_quote.no_host_representative");
    }
    if i(&town["food_reserve"]) + i(&party["food"])
        < (i(&town["population"]) + roster.len() as i64) * 4
    {
        return unavailable_quote("admission_quote.insufficient_food_reserve");
    }
    crate::profiling::counts(|| [("admission_quote.available", 1)]);
    json!({"site":town["id"],"household":party["id"],"roster":roster,"adults":workers,"hosts":reps,"population":i(&town["population"]),"housing":i(&town["housing_capacity"]),"site_food":i(&town["food_reserve"]),"guest_food":i(&party["food"]),"day":day})
}

pub fn current(state: &Value, graph: &Value, row: &Value, day: i64) -> bool {
    if !["requested", "approved"].contains(&s(&row["status"])) || day > i(&row["expires"]) {
        return false;
    }
    let p = &state["frontier"]["parties"][s(&row["household"])];
    let Some(town) = site(graph, s(&row["site"])) else {
        return false;
    };
    let roster = guest_roster(state, p);
    let requested: Vec<_> = row["roster"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| s(x).to_owned())
        .collect();
    if p["status"] != "searching"
        || nonempty(&p["travel"])
        || i(&p["project"]["reserved_timber"]) > 0
        || i(&p["project"]["labor"]) > 0
        || ["abandoned", "ruined"].contains(&s(&town["status"]))
        || !same(&p["chunk"], &town["chunk"])
        || !same(&json!(roster), &row["roster"])
        || !same(&json!(adults(state, &requested, day, 16)), &row["adults"])
    {
        return false;
    }
    for host in ids(&row["hosts"]) {
        let h = &state["frontier"]["parties"][&host];
        let person = &state["people"][s(&row["hosts"][&host])];
        if h["status"] != "established"
            || h["settlement_id"] != row["site"]
            || person["alive"] != true
            || person["location"] != row["site"]
        {
            return false;
        }
    }
    true
}
fn votes(state: &mut Value, workers: &[String], action: &str) -> Value {
    let seed = i(&state["seed"]);
    let mut result = vec![];
    for id in workers {
        let p = &mut state["people"][id];
        let join = p["weights"]
            .get("settlement_join")
            .map(i)
            .unwrap_or(i(&p["weights"]["settle"]))
            .max(0);
        let stay = p["weights"].get("wait").map(i).unwrap_or(10).max(0);
        let counter = i(&p["decision_counter"]);
        let draw = crate::geography::roll(
            seed,
            id,
            &format!("{action}/consent/{counter}"),
            (join + stay).max(1) as usize,
        ) as i64;
        p["decision_counter"] = json!(counter + 1);
        result.push(json!({"person_id":id,"person_name":p["name"],"counter":counter,"draw":draw,"weights":{"join":join,"stay":stay},"chosen":if join>0&&draw<join{"join"}else{"stay"}}));
    }
    json!(result)
}
pub(super) fn work(
    state: &mut Value,
    household: &str,
    workers: &[String],
    day: i64,
    action: &str,
    kind: &str,
) -> bool {
    if !residents::reserve_labor_in_state(state, day, action, kind, household, workers) {
        return false;
    }
    let p = &mut state["frontier"]["parties"][household];
    p["fatigue"] = json!(6.min(i(&p["fatigue"]) + 1));
    p["ledger"]["labor"] = json!(i(&p["ledger"]["labor"]) + workers.len() as i64);
    true
}
fn end(state: &mut Value, id: &str, status: &str, day: i64, reason: &str) {
    let row = &mut state["admissions"]["records"][id];
    row["status"] = json!(status);
    row["closed_day"] = json!(day);
    row["reason"] = json!(reason);
    let h = s(&row["household"]).to_owned();
    state["admissions"]["pending"]
        .as_object_mut()
        .map(|m| m.remove(&h));
}
pub fn request(
    state: &mut Value,
    graph: &Value,
    household: &str,
    workers: &[String],
    day: i64,
    action: &str,
) -> Value {
    let inputs = quote(state, graph, &state["frontier"]["parties"][household], day);
    if !nonempty(&inputs)
        || !same(&json!(workers), &inputs["adults"])
        || state["decisions"].get(action).is_none()
    {
        return json!({"outcome":"admission_unavailable","labor":0});
    }
    if !work(state, household, workers, day, action, "admission_request") {
        return json!({"outcome":"workers_unavailable","labor":0});
    }
    let votes = votes(state, workers, action);
    let agreed = votes
        .as_array()
        .unwrap()
        .iter()
        .all(|v| v["chosen"] == "join");
    let sequence = i(&state["admissions"]["sequence"]) + 1;
    state["admissions"]["sequence"] = json!(sequence);
    let id = format!("admission/{sequence}");
    let mut terms = json!({"expires":day+21,"beds":inputs["roster"].as_array().unwrap().len(),"food_days":4,"welcome_food_days":14,"owned_assets_only":true});
    if residents::communities::enabled(state) {
        terms["housing_work"] = json!(super::guest_housing::TERMS);
    }
    state["admissions"]["records"][&id] = json!({"id":id,"household":household,"site":inputs["site"],"roster":inputs["roster"],"adults":workers,"hosts":inputs["hosts"],"issued_day":day,"expires":day+21,"terms":terms,"status":if agreed{"requested"}else{"dissent"},"closed_day":if agreed{-1}else{day},"reason":if agreed{""}else{"an actual adult chose to stay outside"},"request":{"decision":state["decisions"][action],"votes":votes,"inputs":inputs,"terms":terms},"responses":{},"boarding":{},"entry":{},"ending":{}});
    state["frontier"]["parties"][household]["admission_review_day"] = json!(day);
    if agreed {
        state["admissions"]["pending"][household] = json!(id);
    } else {
        avoid_refused_founding_host(state, household, day);
    }
    json!({"outcome":if agreed{"admission_requested"}else{"admission_dissent"},"admission_id":id,"household_name":state["frontier"]["parties"][household]["name"],"request":state["admissions"]["records"][&id],"labor":workers.len()})
}
pub fn propose_response(
    state: &Value,
    graph: &Value,
    id: &str,
    household: &str,
    day: i64,
) -> Value {
    let row = &state["admissions"]["records"][id];
    if row["status"] != "requested"
        || !current(state, graph, row, day)
        || row["hosts"].get(household).is_none()
        || row["responses"].get(household).is_some()
    {
        return json!({});
    }
    let person = s(&row["hosts"][household]);
    let p = &state["people"][person];
    let place = s(&p["location"]);
    let Some(town) = site(graph, place) else {
        return json!({});
    };
    if !state["institutions"].is_object()
        || !state["organizations"].is_object()
        || !state["politics"].is_object()
        || i(&graph["simulation_day"]) != day - 1
        || p["alive"] != true
        || day - i(&p["born_day"]) < 16 * 365
        || !residents::available_workers_in_state(state, place, day, "admission_response")
            .contains(&person.to_owned())
        || town["kind"] != "settlement"
        || ["abandoned", "ruined"].contains(&s(&town["status"]))
        || row["site"] != place
    {
        return json!({});
    }
    let prefs = residents::politics::preferences(state, person);
    let population = i(&town["population"]);
    let food = i(&town["food_reserve"]);
    let count = row["roster"].as_array().map_or(0, |a| a.len()) as i64;
    let accept = p["weights"]
        .get("admission_accept")
        .map(i)
        .unwrap_or(i(&prefs["participation"]) + i(&prefs["redistribution"]) / 2)
        .max(0);
    let refuse = p["weights"]
        .get("admission_refuse")
        .map(i)
        .unwrap_or(40 + (population * 4 - food).max(0))
        .max(0);
    if accept + refuse <= 0 {
        return json!({});
    }
    json!({"day":day,"site":place,"place":place,"person_id":person,"workers":1,"eligible_workers":[person],"expected_person":{"preferences":prefs,"weights":p["weights"],"memberships":residents::organizations::memberships(state,person)},"kind":"admission_response","target":id,"household":household,"action_id":format!("{}/admission/{id}/{person}/{day}",s(&state["world"])),"terms":row["terms"],"expected_responses":ids(&row["responses"]),"observed":{"population":population,"housing":i(&town["housing_capacity"]),"food":food,"requester_food":i(&state["frontier"]["parties"][s(&row["household"])]["food"])},"welcome_food":(count*14).min((food-population*4).max(0)),"weights":{"accept":accept,"refuse":refuse}})
}
pub fn commit_response(world: &mut Value, p: &Value) -> Result<Value, String> {
    let day = i(&p["day"]);
    let id = s(&p["target"]);
    let h = s(&p["household"]);
    let action = s(&p["action_id"]);
    let fresh = propose_response(&world["society"], &world["regional_graph"], id, h, day);
    if !nonempty(&fresh) || !same(&fresh, p) {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    if let Err(reason) = crate::actions::claim(world, p) {
        return Ok(json!({"committed":false,"reason":reason}));
    }
    let site_id = s(&world["society"]["admissions"]["records"][id]["site"]).to_owned();
    let index = site_index(&world["regional_graph"], &site_id).ok_or("admission lost site")?;
    let mut town = world["regional_graph"]["sites"][index].clone();
    let state = &mut world["society"];
    let draw = crate::geography::roll(
        i(&state["seed"]),
        action,
        "admission_response",
        (i(&p["weights"]["accept"]) + i(&p["weights"]["refuse"])) as usize,
    ) as i64;
    let accept = draw < i(&p["weights"]["accept"]);
    let response = json!({"person_id":p["person_id"],"person_name":state["people"][s(&p["person_id"])]["name"],"day":day,"choice":if accept{"accept"}else{"refuse"},"decision_id":action,"decision":state["decisions"][action],"weights":p["weights"],"draw":draw,"observed":p["observed"]});
    state["admissions"]["records"][id]["responses"][h] = response.clone();
    if !accept {
        end(
            state,
            id,
            "refused",
            day,
            "an actual host representative refused",
        );
        let guest = s(&state["admissions"]["records"][id]["household"]).to_owned();
        avoid_refused_founding_host(state, &guest, day);
    } else if ids(&state["admissions"]["records"][id]["responses"]).len()
        == ids(&state["admissions"]["records"][id]["hosts"]).len()
    {
        state["admissions"]["records"][id]["status"] = json!("approved");
        let guest = s(&state["admissions"]["records"][id]["household"]).to_owned();
        let period = (day - 1) / 30;
        if i(&town["ledger_period"]) != period {
            town["ledger_period"] = json!(period);
            town["ledger_opening_reserve"] = town["food_reserve"].clone();
            for k in [
                "ledger_harvested",
                "ledger_consumed",
                "ledger_spoiled",
                "ledger_transferred",
            ] {
                town[k] = json!(0);
            }
            if town.get("ledger_received").is_some() {
                town["ledger_received"] = json!(0);
            }
        }
        let before = i(&town["food_reserve"]);
        let dest = i(&state["frontier"]["parties"][&guest]["food"]);
        let q = i(&p["welcome_food"]);
        town["food_reserve"] = json!(before - q);
        town["ledger_transferred"] = json!(i(&town["ledger_transferred"]) + q);
        state["frontier"]["parties"][&guest]["food"] = json!(dest + q);
        let ledger = &mut state["frontier"]["parties"][&guest]["ledger"];
        ledger["received_food"] = json!(i(&ledger["received_food"]) + q);
        state["admissions"]["records"][id]["boarding"] = json!({"day":day,"source_before":before,"destination_before":dest,"population":i(&town["population"]),"quantity":q,"decision_id":action,"source_after":before-q,"destination_after":dest+q});
    }
    world["regional_graph"]["sites"][index] = town;
    let row = world["society"]["admissions"]["records"][id].clone();
    let site_id = s(&row["site"]);
    let chunk = site(&world["regional_graph"], s(&p["place"]))
        .map(|v| v["chunk"].clone())
        .unwrap_or(json!([]));
    let receipt = crate::history::record(
        world,
        "government",
        "household_admission_response",
        site_id,
        json!({"action_id":action,"admission_id":id,"household":h,"response":response,"status":row["status"],"welcome_food":row["boarding"]}),
        day,
        &format!("decision/{action}"),
        chunk,
    );
    crate::actions::complete(world, action, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt}))
}
pub fn reconcile(world: &mut Value, id: &str, day: i64) {
    let row = &world["society"]["admissions"]["records"][id];
    if !["requested", "approved"].contains(&s(&row["status"]))
        || current(&world["society"], &world["regional_graph"], row, day)
    {
        return;
    }
    let h = s(&row["household"]).to_owned();
    let place = s(&row["site"]).to_owned();
    let status = if day > i(&row["expires"]) {
        "expired"
    } else {
        "void"
    };
    let state = &mut world["society"];
    let p = &state["frontier"]["parties"][&h];
    let ending = json!({"day":day,"party_status":p["status"],"chunk":p["chunk"],"traveling":nonempty(&p["travel"]),"members":guest_roster(state,p),"available_hosts":hosts(state,&place,day)});
    state["admissions"]["records"][id]["ending"] = ending;
    end(
        state,
        id,
        status,
        day,
        "invitation deadline or actual household/host/location changed",
    );
    let row = state["admissions"]["records"][id].clone();
    let name = state["frontier"]["parties"][&h]["name"].clone();
    let cause = format!("decision/{}", s(&row["request"]["decision"]["id"]));
    crate::history::record(
        world,
        "household",
        "admission_ended",
        &h,
        json!({"request":row,"household_name":name}),
        day,
        &cause,
        json!([]),
    );
}
pub fn demand(state: &Value, graph: &Value, site: &str, day: i64) -> i64 {
    state["admissions"]["records"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .filter(|r| r["site"] == site && r["status"] == "approved" && current(state, graph, r, day))
        .map(|r| r["roster"].as_array().map_or(0, |a| a.len()) as i64)
        .sum()
}
pub fn can_enter(state: &Value, graph: &Value, party: &Value, day: i64) -> bool {
    let row = pending(state, s(&party["id"]));
    if row["status"] != "approved" || !current(state, graph, &row, day) {
        return false;
    }
    let Some(town) = site(graph, s(&row["site"])) else {
        return false;
    };
    let mut reserved = 0;
    for other in state["admissions"]["records"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if other["site"] == row["site"]
            && other["status"] == "approved"
            && (i(&other["issued_day"]) < i(&row["issued_day"])
                || (other["issued_day"] == row["issued_day"] && s(&other["id"]) < s(&row["id"])))
            && current(state, graph, other, day)
        {
            reserved += other["roster"].as_array().map_or(0, |a| a.len()) as i64;
        }
    }
    if crate::economy::food_support::enabled(state) {
        for (id, p) in state["people"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.iter())
        {
            if p["alive"] == true
                && (p["location"] == town["id"]
                    || row["roster"]
                        .as_array()
                        .is_some_and(|a| a.contains(&json!(id))))
            {
                reserved += i(&p["reproductive"]["pregnancy"]["count"]);
            }
        }
        let mut adults = 0;
        let mut willingness = 0;
        for id in row["adults"].as_array().into_iter().flatten() {
            let p = &state["people"][s(id)];
            if i(&p["weights"]["work"]) > 0 {
                adults += 1;
                willingness += crate::economy::food_support::willingness(p);
            }
        }
        if crate::economy::food_support::capacity(state, town, day, adults, willingness)
            < i(&town["population"]) + reserved + row["roster"].as_array().unwrap().len() as i64
        {
            return false;
        }
    }
    let count = row["roster"].as_array().unwrap().len() as i64;
    i(&town["housing_capacity"]) - i(&town["population"]) - reserved >= count
        && i(&town["food_reserve"]) + i(&party["food"]) >= (i(&town["population"]) + count) * 4
}
pub fn enter(
    state: &mut Value,
    graph: &mut Value,
    household: &str,
    workers: &[String],
    day: i64,
    action: &str,
) -> Value {
    if !can_enter(state, graph, &state["frontier"]["parties"][household], day) {
        return json!({"outcome":"admission_not_ready","labor":0});
    }
    let row = pending(state, household);
    let id = s(&row["id"]);
    let place = s(&row["site"]);
    if !same(&json!(workers), &row["adults"])
        || state["decisions"].get(action).is_none()
        || !work(state, household, workers, day, action, "admission_entry")
    {
        return json!({"outcome":"workers_unavailable","labor":0});
    }
    let index = site_index(graph, place).unwrap();
    let town = &mut graph["sites"][index];
    let votes = votes(state, workers, action);
    let agreed = votes
        .as_array()
        .unwrap()
        .iter()
        .all(|v| v["chosen"] == "join");
    let p = &state["frontier"]["parties"][household];
    let goods = json!({"axe":i(&p["tools"]["axe"]),"tool_uses":i(&p["tool_uses"]),"timber":i(&p["timber"]),"food":i(&p["food"])});
    state["admissions"]["records"][id]["entry"] = json!({"day":day,"decision":state["decisions"][action],"votes":votes,"before":{"population":i(&town["population"]),"housing":i(&town["housing_capacity"]),"food":i(&town["food_reserve"]),"owned":residents::assets::account(state,place,household),"controller":town["controller"],"owner":town.get("owner_household").cloned().unwrap_or(json!(""))},"goods":goods,"admitted":agreed});
    if !agreed {
        end(
            state,
            id,
            "withdrawn",
            day,
            "an actual adult declined final entry",
        );
        return json!({"outcome":"admission_withdrawn","admission_id":id,"entry":state["admissions"]["records"][id]["entry"],"labor":workers.len()});
    }
    let stock = &mut state["sites"][place];
    if !stock["tools"].is_object() {
        stock["tools"] = json!({});
    }
    stock["tools"]["axe"] = json!(i(&stock["tools"]["axe"]) + i(&goods["axe"]));
    for f in ["tool_uses", "timber"] {
        stock[f] = json!(i(&stock[f]) + i(&goods[f]));
    }
    let p = state["frontier"]["parties"][household].clone();
    residents::assets::deposit(state, place, &p);
    town["population"] =
        json!(i(&town["population"]) + row["roster"].as_array().unwrap().len() as i64);
    town["food_reserve"] = json!(i(&town["food_reserve"]) + i(&goods["food"]));
    if i(&town["ledger_period"]) >= 0 {
        town["ledger_received"] = json!(i(&town["ledger_received"]) + i(&goods["food"]));
    }
    for person in row["roster"].as_array().unwrap() {
        state["people"][s(person)]["location"] = json!(place);
    }
    let p = &mut state["frontier"]["parties"][household];
    for f in ["axe", "tool_uses", "timber", "food"] {
        let key = format!("transferred_{f}");
        p["ledger"][&key] = json!(i(&p["ledger"][&key]) + i(&goods[f]));
    }
    p["tools"] = json!({});
    for f in ["tool_uses", "timber", "food"] {
        p[f] = json!(0);
    }
    p["project"] = json!({"reserved_timber":0,"labor":0,"completed":true});
    p["status"] = json!("established");
    p["settlement_id"] = json!(place);
    p["review_day"] = json!(day);
    end(
        state,
        id,
        "admitted",
        day,
        "actual household entry into completed available housing",
    );
    state["admissions"]["records"][id]["entry"]["after"] = json!({"population":i(&town["population"]),"food":i(&town["food_reserve"]),"owned":residents::assets::account(state,place,household),"controller":town["controller"],"owner":town.get("owner_household").cloned().unwrap_or(json!("")),"housing":i(&town["housing_capacity"])});
    if !town["occupancy_history"].is_array() {
        town["occupancy_history"] = json!([]);
    }
    town["occupancy_history"].as_array_mut().unwrap().push(json!({"day":day,"kind":"household_admission","household_id":household,"members":row["roster"],"action_id":action,"admission_id":id}));
    for person in row["roster"].as_array().unwrap() {
        for host in row["hosts"].as_object().unwrap().values() {
            residents::organizations::met(
                state,
                s(person),
                s(host),
                day,
                place,
                "actual household admission",
            );
        }
    }
    json!({"outcome":"household_admitted","admission_id":id,"household_name":state["frontier"]["parties"][household]["name"],"site_id":place,"site_name":town["name"],"entry":state["admissions"]["records"][id]["entry"],"members":row["roster"],"labor":workers.len()})
}
pub fn invitation_proofs(state: &Value, graph: &Value, site: &str, day: i64) -> Value {
    let mut result = json!({});
    for (id, row) in state["admissions"]["records"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if row["site"] != site || row["status"] != "approved" || !current(state, graph, row, day) {
            continue;
        }
        let approvals: Vec<_> = row["responses"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .map(|v| json!({"decision_id":v["decision_id"],"person_name":v["person_name"]}))
            .collect();
        result[id] = json!({"household_name":state["frontier"]["parties"][s(&row["household"])]["name"],"people":row["roster"].as_array().unwrap().len(),"approvals":approvals});
    }
    result
}
pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if !world["society"]["admissions"].is_object()
        || i(&world["society"]["admissions"]["last_day"]) >= day
    {
        return Ok(());
    }
    for id in ids(&world["society"]["admissions"]["records"]) {
        reconcile(world, &id, day);
        for h in ids(&world["society"]["admissions"]["records"][&id]["hosts"]) {
            if world["society"]["admissions"]["records"][&id]["status"] != "requested" {
                break;
            }
            let p = propose_response(&world["society"], &world["regional_graph"], &id, &h, day);
            if nonempty(&p) {
                commit_response(world, &p)?;
            }
        }
    }
    world["society"]["admissions"]["last_day"] = json!(day);
    Ok(())
}
