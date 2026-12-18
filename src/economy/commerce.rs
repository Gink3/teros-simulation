//! Household purses, finite coin escrow, dated market orders, and food cargo.
use serde_json::{json, Value};
pub const CAPACITY: i64 = 16;
pub const RATIONS: i64 = 16;
pub const STEP_DAYS: i64 = 7;
pub const ORDER_DAYS: i64 = 45;
pub const ORDER_LIMIT: usize = 128;
fn i(v: &Value) -> i64 {
    crate::util::i(v)
}

pub fn initialize_travel(state: &mut Value, plan: &Value, day: i64) {
    if !state["commerce"].is_object() {
        return;
    }
    if state["commerce"].get("travel_policy").is_none() {
        state["commerce"]["version"] = json!(3);
        state["commerce"]["travel_policy"] = crate::economy::travel::policy(plan, day, false);
    }
    if state["commerce"].get("routing").is_none() {
        let version = i(&state["commerce"]["version"]).max(2);
        state["commerce"]["version"] = json!(version);
        state["commerce"]["routing"] = json!({"version":1,"started_day":day,"source":"public road network; earlier direct journeys retain their route policy"});
    }
}

pub fn prepare_mobile_survival_roster(world: &mut Value, day: i64) {
    if i(&world["regional_graph"]["day_work"]["version"]) < 15 {
        return;
    }
    let mut roster = Vec::new();
    let mut observations = json!({});
    for group in crate::util::array(&world["regional_graph"]["groups"]) {
        if s(&group["kind"]) == "border_party" || s(&group["status"]) == "dissolved"
            || i(&group["created_day"]) >= day
            || i(&group["provisions"]) >= i(&group["population"])
        {
            continue;
        }
        let id = s(&group["id"]).to_owned();
        let location = s(&group["location"]);
        let site = crate::util::find(&world["regional_graph"]["sites"], location)
            .cloned()
            .unwrap_or(Value::Null);
        let salvage = group["status"] == "settled"
            && site["status"] == "ruined"
            && s(&site["occupant_group"]) == id;
        observations[&id] = json!({
            "location":location,
            "population":group["population"],
            "provisions":group["provisions"],
            "forage":site.get("forage_stock").cloned().unwrap_or(json!(0)),
            "salvage":if salvage {site.get("food_reserve").cloned().unwrap_or(json!(0))} else {json!(0)},
            "forage_day":site.get("forage_last_day").cloned().unwrap_or(json!(-1))
        });
        roster.push(id);
    }
    roster.sort();
    if !world["regional_graph"]["day_work"]["survival_work"].is_object() {
        world["regional_graph"]["day_work"]["survival_work"] = json!({"version":1,"index":0,"roster":roster,"observations":observations,"attempts":{}});
    }
}
fn s(v: &Value) -> &str {
    crate::util::s(v)
}

pub fn record_traffic(
    world: &mut Value,
    channel: &str,
    from: &str,
    to: &str,
    population: i64,
    receipt: i64,
) {
    if !world["regional_graph"]["day_work"]["traffic"][channel].is_object() {
        world["regional_graph"]["day_work"]["traffic"][channel] = json!({});
    }
    let (a, b) = if from <= to { (from, to) } else { (to, from) };
    let key = format!("{a}|{b}");
    if !world["regional_graph"]["day_work"]["traffic"][channel][&key].is_object() {
        world["regional_graph"]["day_work"]["traffic"][channel][&key] =
            json!({"population":0,"receipts":[]});
    }
    let flow = &mut world["regional_graph"]["day_work"]["traffic"][channel][&key];
    flow["population"] = json!(i(&flow["population"]) + population);
    flow["receipts"]
        .as_array_mut()
        .map(|a| a.push(json!(format!("history/{receipt}"))));
}

pub fn initialize_household(state: &mut Value, party: &Value) {
    let id = s(&party["id"]).to_owned();
    if state["commerce"]["wallets"].get(&id).is_some() {
        return;
    }
    let adults: Vec<String> = crate::util::array(&party["household_members"])
        .iter()
        .filter_map(|v| {
            let person = &state["people"][s(v)];
            (person["alive"] == true && -i(&person["born_day"]) >= 16 * 365)
                .then(|| s(v).to_owned())
        })
        .collect();
    if adults.is_empty() {
        return;
    }
    if !state["commerce"].is_object() {
        state["commerce"] =
            json!({"version":1,"wallets":{},"orders":{},"sequence":0,"opening_coins":0});
    }
    let merchant = party["household_members"]
        .as_array()
        .and_then(|a| a.get(2))
        .map(s)
        .filter(|id| adults.iter().any(|p| p == id))
        .unwrap_or(&adults[0])
        .to_owned();
    state["people"][&merchant]["merchant_purse"] = json!({"opening":100,"coins":100,"received":0,"spent":0,"source":"declared initial merchant capital"});
    let location = party.get("settlement_id").map(s).unwrap_or(&id);
    state["commerce"]["wallets"][&id] = json!({"owner":id,"location":location,"opening":100,"coins":100,"received":0,"spent":0,"source":"declared initial household treasury"});
    state["commerce"]["opening_coins"] = json!(i(&state["commerce"]["opening_coins"]) + 200);
}

pub fn wallet_move(state: &mut Value, owner: &str, source: &str, target: &str) {
    if state["commerce"]["wallets"][owner].is_null()
        || s(&state["commerce"]["wallets"][owner]["location"]) != source
    {
        return;
    }
    let ids: Vec<String> = crate::util::keys(&state["commerce"]["orders"]);
    for id in ids {
        let o = &state["commerce"]["orders"][&id];
        if s(&o["buyer"]) != owner || s(&o["site"]) != source || s(&o["status"]) != "open" {
            continue;
        }
        let escrow = i(&o["escrow"]);
        state["commerce"]["wallets"][owner]["coins"] =
            json!(i(&state["commerce"]["wallets"][owner]["coins"]) + escrow);
        state["commerce"]["orders"][&id]["escrow"] = json!(0);
        state["commerce"]["orders"][&id]["status"] = json!("cancelled");
        state["commerce"]["orders"][&id]["closed_day"] = json!(i(&state["labor"]["day"]));
        state["commerce"]["orders"][&id]["reason"] = json!("household departure");
    }
    state["commerce"]["wallets"][owner]["location"] = json!(target);
}

pub fn home_owner(state: &Value, site: &str) -> String {
    let Some(parties) = state["frontier"]["parties"].as_object() else {
        return String::new();
    };
    for (id, p) in parties {
        if s(&p["status"]) == "established"
            && s(&p["settlement_id"]) == site
            && s(&state["commerce"]["wallets"][id]["location"]) == site
        {
            return id.clone();
        }
    }
    String::new()
}
pub fn open_order<'a>(state: &'a Value, site: &str) -> Option<&'a Value> {
    state["commerce"]["orders"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .find(|o| s(&o["site"]) == site && s(&o["status"]) == "open")
}
pub fn advertisement(state: &Value, site: &str, day: i64) -> Value {
    let Some(o) = open_order(state, site) else {
        return json!({});
    };
    if i(&o["expires"]) < day {
        return json!({});
    }
    json!({"id":o["id"],"buyer":o["buyer"],"remaining":o["remaining"],"bid":o["bid"],"expires":o["expires"],"issued_day":o["issued_day"],"issuer_id":o["issuer_id"],"issuer_name":o["issuer_name"]})
}

/// Pass fresh market notices carried by a visiting observer to the settlement's
/// current residents. Observation dates remain the original source dates.
pub fn share_notices(state: &mut Value, site: &str, actor_id: &str, day: i64) {
    let actor = state["people"][actor_id].clone();
    let reports: Vec<Value> = actor["knowledge"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .filter(|r| {
            (r["market"].as_object().map_or(false, |m| !m.is_empty()) || r["work_notice"].is_object())
                && day - i(&r["observed_day"]) <= 30
                && i(&r["observed_day"]) <= day
        })
        .cloned()
        .collect();
    let mut residents: Vec<String> = state["people"]
        .as_object()
        .into_iter()
        .flat_map(|people| people.iter())
        .filter(|(_, person)| person["alive"] == true && s(&person["location"]) == site)
        .map(|(id, _)| id.clone())
        .collect();
    residents.sort();
    for report in reports {
        for resident in &residents {
            crate::economy::knowledge::learn(
                &mut state["people"][resident],
                &report,
                day,
                actor_id,
            );
        }
    }
}

pub fn propose_order(state: &Value, graph: &Value, site: &Value, day: i64) -> Value {
    let perishable = crate::economy::food_support::enabled(state);
    if state.get("commerce").is_none()
        || i(&graph["simulation_day"]) != day - 1
        || s(&site["kind"]) != "settlement"
        || i(&site["population"]) <= 0
        || ["abandoned", "ruined"].contains(&s(&site["status"]))
        || i(&site["food_reserve"]) >= i(&site["population"]) * if perishable { 7 } else { 30 }
    {
        return json!({});
    }
    let site_id = s(&site["id"]);
    let owner = home_owner(state, site_id);
    if owner.is_empty()
        || open_order(state, site_id).is_some()
        || state["commerce"]["orders"]
            .as_object()
            .map_or(0, |m| m.len())
            >= ORDER_LIMIT
    {
        return json!({});
    }
    if !crate::util::array(&graph["roads"])
        .iter()
        .any(|r| i(&r["condition"]) > 0 && (s(&r["from"]) == site_id || s(&r["to"]) == site_id))
    {
        return json!({});
    }
    let bid =
        if i(&site["food_reserve"]) < i(&site["population"]) * 7 || i(&site["stress_days"]) > 0 {
            3
        } else {
            2
        };
    let wallet = &state["commerce"]["wallets"][&owner];
    let quantity = CAPACITY
        .min(
            (i(&site["population"]) * if perishable { 14 } else { 30 } - i(&site["food_reserve"]))
                .max(0),
        )
        .min((i(&wallet["coins"]) / bid).max(0));
    let people =
        crate::residents::available_workers_in_state(state, site_id, day, "commerce_order")
            .into_iter()
            .filter(|p| s(&state["people"][p]["household_id"]) == owner)
            .collect::<Vec<_>>();
    if quantity <= 0 || people.is_empty() {
        return json!({});
    }
    json!({"kind":"commerce_order","action_id":format!("{}/commerce/order/{site_id}/day/{day}",s(&graph["world"])),"day":day,"site":site_id,"buyer":owner,"bid":bid,"quantity":quantity,"workers":1,"eligible_workers":[people[0]],"expected":{"food":site["food_reserve"],"population":site["population"],"wallet":wallet,"sequence":state["commerce"]["sequence"]}})
}

pub fn commit_order(world: &mut Value, p: &Value) -> Result<Value, String> {
    let day = i(&p["day"]);
    let site_id = s(&p["site"]).to_owned();
    let owner = s(&p["buyer"]).to_owned();
    let id = s(&p["action_id"]).to_owned();
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    let site = crate::util::find(&world["regional_graph"]["sites"], &site_id)
        .cloned()
        .ok_or("missing_site")?;
    let current = propose_order(&world["society"], &world["regional_graph"], &site, day);
    if !crate::util::same(&current, p) {
        return Err("stale_inputs".into());
    }
    if let Err(reason) = crate::actions::claim(world, p) {
        if crate::actions::is_refusal(&reason) {
            return Ok(json!({"committed":false,"reason":reason,"action_id":id}));
        }
        return Err(reason);
    }
    let seq = i(&world["society"]["commerce"]["sequence"]) + 1;
    world["society"]["commerce"]["sequence"] = json!(seq);
    let order_id = format!("order/{seq}");
    let actor = s(&world["society"]["decisions"][&id]["actor_id"]).to_owned();
    let actor_name = world["society"]["people"][&actor]["name"].clone();
    let escrow = i(&p["bid"]) * i(&p["quantity"]);
    world["society"]["commerce"]["wallets"][&owner]["coins"] =
        json!(i(&world["society"]["commerce"]["wallets"][&owner]["coins"]) - escrow);
    world["society"]["commerce"]["orders"][&order_id] = json!({"id":order_id,"site":site_id,"buyer":owner,"issuer_id":actor,"issuer_name":actor_name,"action_id":id,"quantity":p["quantity"],"remaining":p["quantity"],"delivered":0,"bid":p["bid"],"escrow":escrow,"paid":0,"issued_day":day,"expires":day+ORDER_DAYS,"closed_day":-1,"status":"open","reason":"food reserve below thirty days"});
    let report = crate::economy::knowledge::facts(
        &site,
        &world["society"]["people"][&actor],
        day,
        "local_market_notice",
    );
    let mut report = report;
    super::knowledge::attach_work(&world["society"], &site, day, &mut report);
    report["market"] = advertisement(&world["society"], &site_id, day);
    let mut members: Vec<String> = world["society"]["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
        .filter(|(_, p)| p["alive"] == true && s(&p["location"]) == site_id)
        .map(|(id, _)| id.clone())
        .collect();
    members.sort();
    for member in members {
        crate::economy::knowledge::learn(
            &mut world["society"]["people"][&member],
            &report,
            day,
            &actor,
        );
    }
    let chunk = site["chunk"].clone();
    let receipt = crate::history::record(
        world,
        "commerce",
        "food_order_posted",
        &site_id,
        json!({"action_id":id,"order":world["society"]["commerce"]["orders"][&order_id]}),
        day,
        "local_food_demand",
        chunk,
    );
    crate::actions::complete(world, &id, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt,"order_id":order_id}))
}

pub fn run_order_stage(world: &mut Value, day: i64) -> Result<(), String> {
    if world["society"]["commerce"].is_null() {
        return Ok(());
    }
    let mut orders = crate::util::keys(&world["society"]["commerce"]["orders"]);
    orders.sort();
    for id in orders {
        let o = world["society"]["commerce"]["orders"][&id].clone();
        if s(&o["status"]) != "open" {
            continue;
        }
        if day > i(&o["expires"]) {
            let buyer = s(&o["buyer"]).to_owned();
            let site_id = s(&o["site"]).to_owned();
            let escrow = i(&o["escrow"]);
            world["society"]["commerce"]["wallets"][&buyer]["coins"] =
                json!(i(&world["society"]["commerce"]["wallets"][&buyer]["coins"]) + escrow);
            world["society"]["commerce"]["orders"][&id]["escrow"] = json!(0);
            world["society"]["commerce"]["orders"][&id]["status"] = json!("expired");
            world["society"]["commerce"]["orders"][&id]["reason"] =
                json!("delivery deadline passed");
            world["society"]["commerce"]["orders"][&id]["closed_day"] = json!(day);
            let chunk = crate::util::find(&world["regional_graph"]["sites"], &site_id)
                .map(|v| v["chunk"].clone())
                .unwrap_or(json!([]));
            crate::history::record(
                world,
                "commerce",
                "order_expired",
                &site_id,
                json!({"order_id":id,"issuer_id":o["issuer_id"],"issuer_name":o["issuer_name"],"mandate_action":o["action_id"]}),
                day,
                &format!("decision/{}", s(&o["action_id"])),
                chunk,
            );
            continue;
        }
        let site = crate::util::find(&world["regional_graph"]["sites"], s(&o["site"]))
            .cloned()
            .unwrap_or(Value::Null);
        if i(&site["population"]) > 0 && i(&site["food_reserve"]) >= i(&site["population"]) * 60 {
            let owner = s(&o["buyer"]).to_owned();
            let crew = crate::residents::available_workers_in_state(
                &world["society"],
                s(&site["id"]),
                day,
                "commerce_cancel",
            )
            .into_iter()
            .filter(|p| s(&world["society"]["people"][p]["household_id"]) == owner)
            .collect::<Vec<_>>();
            if crew.is_empty() {
                continue;
            }
            let p = json!({"kind":"commerce_cancel","action_id":format!("{}/commerce/cancel/{id}/day/{day}",s(&world["regional_graph"]["world"])),"day":day,"site":site["id"],"workers":1,"eligible_workers":crew});
            match crate::actions::claim(world, &p) {
                Ok(()) => (),
                Err(e) if crate::actions::is_refusal(&e) => continue,
                Err(e) => return Err(e),
            }
            let aid = s(&p["action_id"]).to_owned();
            let escrow = i(&world["society"]["commerce"]["orders"][&id]["escrow"]);
            world["society"]["commerce"]["wallets"][&owner]["coins"] =
                json!(i(&world["society"]["commerce"]["wallets"][&owner]["coins"]) + escrow);
            world["society"]["commerce"]["orders"][&id]["escrow"] = json!(0);
            world["society"]["commerce"]["orders"][&id]["status"] = json!("cancelled");
            world["society"]["commerce"]["orders"][&id]["reason"] = json!("food reserve recovered");
            world["society"]["commerce"]["orders"][&id]["closed_day"] = json!(day);
            let receipt = crate::history::record(
                world,
                "commerce",
                "order_cancelled",
                s(&site["id"]),
                json!({"action_id":aid,"order_id":id}),
                day,
                "local_food_recovery",
                site["chunk"].clone(),
            );
            crate::actions::complete(world, &aid, receipt)?;
        }
    }
    let count = world["society"]["commerce"]["orders"]
        .as_object()
        .map_or(0, |m| m.len());
    if count >= ORDER_LIMIT {
        let mut closed: Vec<Value> = world["society"]["commerce"]["orders"]
            .as_object()
            .unwrap()
            .values()
            .filter(|o| s(&o["status"]) != "open" && i(&o["escrow"]) == 0)
            .cloned()
            .collect();
        closed.sort_by(|a, b| {
            i(&a["closed_day"])
                .cmp(&i(&b["closed_day"]))
                .then(s(&a["id"]).cmp(s(&b["id"])))
        });
        if let Some(old) = closed.first() {
            world["society"]["commerce"]["orders"]
                .as_object_mut()
                .unwrap()
                .remove(s(&old["id"]));
        }
    }
    let mut ids: Vec<String> = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .filter(|site| s(&site["kind"]) == "settlement")
        .map(|site| s(&site["id"]).to_owned())
        .collect();
    ids.sort();
    for id in ids {
        let p = {
            let site =
                crate::util::find(&world["regional_graph"]["sites"], &id).ok_or("missing_site")?;
            propose_order(&world["society"], &world["regional_graph"], site, day)
        };
        if p == json!({}) {
            continue;
        }
        match commit_order(world, &p) {
            Ok(_) => (),
            Err(e) if crate::actions::is_refusal(&e) => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn site<'a>(graph: &'a Value, id: &str) -> Option<&'a Value> {
    crate::util::find(&graph["sites"], id)
}

fn adults(state: &Value, home: &str, owner: &str, day: i64) -> Vec<String> {
    crate::residents::available_workers_in_state(state, home, day, "")
        .into_iter()
        .filter(|id| s(&state["people"][id]["household_id"]) == owner)
        .collect()
}

fn export_terms(state:&Value, source:&Value, day:i64)->(&'static str,i64,i64){
    if source["food_ecology"]["living"]!=true {return ("legacy",60,120);}
    let production=&state["food_support"]["sites"][s(&source["id"])];
    let population=i(&source["population"]).max(1);
    if super::food_support::sum(&production["farm"], day, 90)>=population*14 {
        ("recent harvest",14,21)
    }else if source["food_ecology"]["fisheries"]==true && i(&source["forage_stock"])>=population*14
        && i(&source["forage_rate"])>=population{
        ("fishery",14,21)
    }else{
        ("mixed stores",21,30)
    }
}

pub fn propose_departure(
    state: &Value,
    graph: &Value,
    person_id: &str,
    target_id: &str,
    day: i64,
    history: &Value,
) -> Value {
    freight_departure(state, graph, person_id, target_id, day, history, &Default::default())
}

fn freight_departure(
    state: &Value,
    graph: &Value,
    person_id: &str,
    target_id: &str,
    day: i64,
    history: &Value,
    crossings: &std::collections::BTreeSet<String>,
) -> Value {
    if state.get("commerce").is_none() || i(&graph["simulation_day"]) != day - 1 {
        return json!({});
    }
    let actor = &state["people"][person_id];
    let purse = &actor["merchant_purse"];
    let source = site(graph, s(&actor["location"])).unwrap_or(&Value::Null);
    let target = site(graph, target_id).unwrap_or(&Value::Null);
    if actor["alive"] != true
        || !purse.is_object()
        || s(&source["kind"]) != "settlement"
        || s(&target["kind"]) != "settlement"
        || s(&source["id"]) == target_id
        || ["abandoned", "ruined"].contains(&s(&source["status"]))
    {
        return json!({});
    }
    let seller = home_owner(state, s(&source["id"]));
    if seller.is_empty() || s(&actor["household_id"]) != seller {
        return json!({});
    }
    if crate::util::array(&graph["groups"]).iter().any(|g| {
        s(&g["kind"]) == "caravan"
            && s(&g["status"]) != "dissolved"
            && s(&state["groups"][s(&g["id"])]["commerce"]["person_id"]) == person_id
    }) {
        return json!({});
    }
    let metric = crate::economy::travel::enabled(state, graph);
    let route_plan = if crate::economy::routes::enabled(state, graph) {
        crate::economy::routes::freight_plan(
            graph,
            s(&source["id"]),
            target_id,
            if metric {
                &state["commerce"]["travel_policy"]
            } else {
                &Value::Null
            },
            crossings,
        )
    } else {
        json!({})
    };
    let connected = crate::util::array(&graph["roads"]).iter().any(|r| {
        i(&r["condition"]) > 0
            && ((s(&r["from"]) == s(&source["id"]) && s(&r["to"]) == target_id)
                || (s(&r["to"]) == s(&source["id"]) && s(&r["from"]) == target_id))
    });
    let travel_days = if i(&route_plan["version"]) >= 2 {
        crate::util::array(&route_plan["edges"])
            .iter()
            .map(|e| i(&e["days"]))
            .sum()
    } else if route_plan.is_object() && !route_plan.is_null() && route_plan.get("route").is_some() {
        i(&route_plan["delivery_index"]) * STEP_DAYS
    } else {
        STEP_DAYS
    };
    let report =
        crate::economy::knowledge::for_members(state, &[person_id.to_owned()], target_id, day);
    let notice = &report["market"];
    if (crate::economy::routes::enabled(state, graph) && route_plan.get("route").is_none())
        || (!crate::economy::routes::enabled(state, graph) && !connected)
        || notice.is_null()
        || i(&notice["expires"]) < day + travel_days
    {
        return json!({});
    }
    let population = i(&source["population"]);
    // Perishable regional food cannot accumulate a four-month reserve.
    // Only producers with evidence of a local surplus can sell at low cost.
    let (specialty,protected,discount)=export_terms(state,source,day);
    let ask = if i(&source["food_reserve"]) >= population * discount {
        1
    } else {
        2
    };
    let rations = if route_plan.get("rations").is_some() {
        i(&route_plan["rations"])
    } else {
        RATIONS
    };
    let quantity = CAPACITY
        .min(i(&notice["remaining"]))
        .min((i(&source["food_reserve"]) - population * protected - rations).max(0))
        .min((i(&purse["coins"]) / ask - rations).max(0));
    if quantity <= 0 || (i(&notice["bid"]) - ask) * quantity <= ask * rations {
        return json!({});
    }
    let crew = adults(state, s(&source["id"]), &seller, day);
    if !crew.iter().any(|id| id == person_id) || crew.len() < 2 {
        return json!({});
    }
    let mut eligible = crew
        .iter()
        .filter(|id| id.as_str() != person_id)
        .cloned()
        .collect::<Vec<_>>();
    let mut workers = 0;
    for p in crate::util::array(&graph["sites"]) {
        let _ = p;
    }
    let retired = crate::conflict::bandit_scouting::retirable_group_ids(graph, history);
    if crate::util::array(&graph["groups"])
        .len()
        .saturating_sub(retired.len())
        >= 512
    {
        return json!({});
    }
    let road = crate::util::array(&graph["roads"])
        .iter()
        .find(|r| {
            (s(&r["from"]) == s(&source["id"]) && s(&r["to"]) == target_id)
                || (s(&r["to"]) == s(&source["id"]) && s(&r["from"]) == target_id)
        })
        .unwrap_or(&Value::Null);
    let _ = &mut eligible;
    let _ = &mut workers;
    let mut proposal = json!({"kind":"commerce_departure","action_id":format!("{}/commerce/depart/{person_id}/day/{day}",s(&graph["world"])),"day":day,"source":source["id"],"target":target_id,"seller":seller,"person_id":person_id,"workers":1,"eligible_workers":[person_id],"quantity":quantity,"ask":ask,"information":report,"retire_groups":retired,"expected":{"food":source["food_reserve"],"population":source["population"],"purse":purse,"seller_wallet":state["commerce"]["wallets"][&seller],"condition":road["condition"]}});
    if source["food_ecology"]["living"]==true {
        proposal["export_terms"]=json!({"specialty":specialty,"reserve_days":protected,"discount_days":discount});
    }
    if route_plan.get("route").is_some() {
        proposal["route_plan"] = route_plan;
        proposal["rations"] = json!(rations);
    }
    proposal
}

pub fn expected_profit(proposal: &Value) -> i64 {
    (i(&proposal["information"]["market"]["bid"]) - i(&proposal["ask"])) * i(&proposal["quantity"])
        - i(&proposal["ask"]) * i(&proposal["rations"]).max(RATIONS)
}

/// Deterministic per-merchant selection and purchase. Failed seller choices
/// leave the carrier and both finite purses unchanged.
pub fn dispatch(world: &mut Value, day: i64) -> Result<(), String> {
    let mut people: Vec<String> = world["society"]["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
        .filter(|(_, p)| p.get("merchant_purse").is_some())
        .map(|(id, _)| id.clone())
        .collect();
    people.sort();
    let crossings = crate::campaign::crossings::discounted_roads(world);
    for person in people {
        let mut targets: Vec<String> =
            crate::util::object(&world["society"]["people"][&person]["knowledge"])
                .into_iter()
                .flat_map(|m| m.iter())
                .filter(|(_, r)| r.get("market").is_some() && !r["market"].is_null())
                .map(|(id, _)| id.clone())
                .collect();
        targets.sort();
        let mut proposals: Vec<Value> = targets
            .iter()
            .map(|t| {
                freight_departure(
                    &world["society"],
                    &world["regional_graph"],
                    &person,
                    t,
                    day,
                    &world["setting_history"],
                    &crossings,
                )
            })
            .filter(|p| p.get("kind").is_some())
            .collect();
        let route_value = |p:&Value| expected_profit(p) + crate::materials::route_bonus(world,p);
        proposals.sort_by(|a, b| {
            route_value(b)
                .cmp(&route_value(a))
                .then(s(&a["target"]).cmp(s(&b["target"])))
        });
        let Some(p) = proposals.first() else { continue };
        let p = p.clone();
        commit_departure(world, &p)?;
    }
    Ok(())
}

pub fn commit_departure(world: &mut Value, p: &Value) -> Result<Value, String> {
    let day = i(&p["day"]);
    let person = s(&p["person_id"]).to_owned();
    let target = s(&p["target"]).to_owned();
    let fresh = freight_departure(
        &world["society"],
        &world["regional_graph"],
        &person,
        &target,
        day,
        &world["setting_history"],
        &crate::campaign::crossings::discounted_roads(world),
    );
    if !crate::util::same(&fresh, p) {
        return Err("stale_inputs".into());
    }
    let id = s(&p["action_id"]).to_owned();
    match crate::actions::claim(world, p) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => {
            return Ok(json!({"committed":false,"reason":e,"action_id":id}));
        }
        Err(e) => return Err(e),
    }
    let source_id = s(&p["source"]).to_owned();
    let source = site(&world["regional_graph"], &source_id)
        .cloned()
        .ok_or("missing_site")?;
    let seller = s(&p["seller"]).to_owned();
    let mut crew = adults(&world["society"], &source_id, &seller, day);
    crew.retain(|v| v != &person);
    let sale = json!({"kind":"commerce_sale","action_id":format!("{id}/sale"),"day":day,"site":source_id,"workers":1,"eligible_workers":crew});
    if crate::actions::claim(world, &sale).is_err() {
        let receipt = crate::history::record(
            world,
            "commerce",
            "purchase_refused",
            &source_id,
            json!({"action_id":id,"reason":"seller_refused"}),
            day,
            "seller_choice",
            source["chunk"].clone(),
        );
        crate::actions::complete(world, &id, receipt)?;
        return Ok(json!({"committed":false,"reason":"seller_refused"}));
    }
    let rations = if p.get("rations").is_some() {
        i(&p["rations"])
    } else {
        RATIONS
    };
    let quantity = i(&p["quantity"]);
    let cost = (quantity + rations) * i(&p["ask"]);
    world["society"]["people"][&person]["merchant_purse"]["coins"] =
        json!(i(&world["society"]["people"][&person]["merchant_purse"]["coins"]) - cost);
    world["society"]["people"][&person]["merchant_purse"]["spent"] =
        json!(i(&world["society"]["people"][&person]["merchant_purse"]["spent"]) + cost);
    world["society"]["commerce"]["wallets"][&seller]["coins"] =
        json!(i(&world["society"]["commerce"]["wallets"][&seller]["coins"]) + cost);
    world["society"]["commerce"]["wallets"][&seller]["received"] =
        json!(i(&world["society"]["commerce"]["wallets"][&seller]["received"]) + cost);
    let site_index = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|s| crate::util::s(&s["id"]) == source_id)
        .ok_or("missing_site")?;
    world["regional_graph"]["sites"][site_index]["food_reserve"] = json!(
        i(&world["regional_graph"]["sites"][site_index]["food_reserve"]) - quantity - rations
    );
    world["regional_graph"]["sites"][site_index]["population"] =
        json!(i(&world["regional_graph"]["sites"][site_index]["population"]) - 1);
    if let Some(groups) = world["regional_graph"]["groups"].as_array_mut() {
        groups.retain(|g| {
            !crate::util::array(&p["retire_groups"])
                .iter()
                .any(|x| crate::util::s(x) == crate::util::s(&g["id"]))
        });
    }
    let group_id = format!("caravan/{person}/{day}");
    let batch = format!("10-cargo/{group_id}");
    let route = if p["route_plan"].get("route").is_some() {
        p["route_plan"]["route"].clone()
    } else {
        json!([source_id, target, source_id])
    };
    world["regional_graph"]["groups"].as_array_mut().ok_or("missing_groups")?.push(json!({"id":group_id,"kind":"caravan","source":source_id,"origin_controller":source["controller"],"raid_target":"","destination":source_id,"location":source_id,"route":route,"route_index":0,"population":1,"provisions":quantity+rations,"provision_batches":{"00-rations":rations,batch.clone():quantity},"created_day":day,"last_step_day":day,"status":"traveling","growth_days":0}));
    world["society"]["people"][&person]["location"] = json!(group_id);
    let order = p["information"]["market"].clone();
    world["society"]["groups"][&group_id] = json!({"name":format!("{} trading caravan",s(&world["society"]["people"][&person]["name"])),"commerce":{"person_id":person,"seller":seller,"ask":p["ask"],"home":source_id,"target":target,"order":order,"batch":batch,"loaded":quantity,"delivered":0,"gifted":0,"eaten":0,"paid":cost,"earned":0,"phase":"outbound","departed_day":day}});
    if p["route_plan"].get("route").is_some() {
        world["society"]["groups"][&group_id]["commerce"]["routing"] = json!({"version":p["route_plan"]["version"],"plan":p["route_plan"],"departure":world["society"]["decisions"][&id],"revisions":[]});
    }
    crate::economy::food_support::record(
        &mut world["society"],
        &source_id,
        "exports",
        day,
        quantity + rations,
    );
    let mut purchase=json!({"action_id":id,"group":group_id,"merchant_id":person,"quantity":quantity,"rations":rations,"paid":cost,"information":p["information"]});
    if let Some(mat) = crate::materials::load(world, &source_id, &target, &group_id) {
        purchase["timber"] = mat;
    }
    if let Some(terms)=p.get("export_terms") {purchase["export_terms"]=terms.clone();}
    let receipt = crate::history::record(
        world,
        "commerce",
        "cargo_purchased",
        &source_id,
        purchase,
        day,
        "known_food_demand",
        source["chunk"].clone(),
    );
    let cause = format!("history/{receipt}");
    crate::history::record(
        world,
        "commerce",
        "food_sold",
        &source_id,
        json!({"action_id":format!("{id}/sale"),"group":group_id,"quantity":quantity+rations,"paid":cost}),
        day,
        &cause,
        source["chunk"].clone(),
    );
    crate::actions::complete(world, &format!("{id}/sale"), receipt)?;
    crate::actions::complete(world, &id, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt,"group_id":group_id}))
}

fn consume_batch(group: &mut Value, trip: &Value, amount: i64) -> i64 {
    let key = s(&trip["batch"]).to_owned();
    let n = amount.min(i(&group["provision_batches"][&key])).max(0);
    let remain = i(&group["provision_batches"][&key]) - n;
    if remain == 0 {
        group["provision_batches"]
            .as_object_mut()
            .map(|m| m.remove(&key));
    } else {
        group["provision_batches"][&key] = json!(remain);
    }
    group["provisions"] = json!((i(&group["provisions"]) - n).max(0));
    n
}

pub fn propose_stock_to_group(
    group: &Value,
    source: &Value,
    graph_day: i64,
    day: i64,
    world: &str,
    action_type: &str,
    stock_field: &str,
    ledger_field: &str,
    requested: i64,
    provenance: &str,
    receipt_domain: &str,
    receipt_kind: &str,
    receipt_subject: &str,
    receipt_data: &Value,
) -> Value {
    if day != graph_day + 1
        || requested <= 0
        || action_type.is_empty()
        || stock_field.is_empty()
        || !["traveling", "stranded", "settled"].contains(&s(&group["status"]))
        || s(&group["location"]) != s(&source["id"])
    {
        return json!({});
    }
    let stock = i(&source[stock_field]);
    let quantity = stock.min(requested);
    if quantity <= 0 {
        return json!({});
    }
    let id = s(&group["id"]);
    let sid = s(&source["id"]);
    let action_id = format!("{world}/regional/{action_type}/{id}/from/{sid}/day/{day}");
    json!({"kind":"stock_to_group","action_type":action_type,"action_id":action_id,"day":day,"group":id,"source":sid,"stock_field":stock_field,"ledger_field":ledger_field,"quantity":quantity,"provenance":provenance,"receipt_domain":receipt_domain,"receipt_kind":receipt_kind,"receipt_subject":receipt_subject,"receipt_data":receipt_data,"expected":{"source_stock":stock,"source_ledger":if ledger_field.is_empty(){0}else{i(&source[ledger_field])},"group_provisions":i(&group["provisions"]),"group_batches":group.get("provision_batches").cloned().unwrap_or(json!({})),"group_location":group["location"]}})
}

/// Apply a finite settlement stock transfer to a group's named provision batch.
/// The proposal carries both source debit and destination credit preconditions.
pub fn commit_stock_to_group(world: &mut Value, p: &Value) -> Result<Value, String> {
    if s(&p["kind"]) != "stock_to_group" {
        return Err("invalid_proposal".into());
    }
    let day = i(&p["day"]);
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    let gid = s(&p["group"]).to_owned();
    let sid = s(&p["source"]).to_owned();
    let gi = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| s(&g["id"]) == gid)
        .ok_or("missing_group")?;
    let si = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|g| s(&g["id"]) == sid)
        .ok_or("missing_source")?;
    let fresh = propose_stock_to_group(
        &world["regional_graph"]["groups"][gi],
        &world["regional_graph"]["sites"][si],
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
        s(&p["action_type"]),
        s(&p["stock_field"]),
        s(&p["ledger_field"]),
        i(&p["quantity"]),
        s(&p["provenance"]),
        s(&p["receipt_domain"]),
        s(&p["receipt_kind"]),
        s(&p["receipt_subject"]),
        &p["receipt_data"],
    );
    if fresh.is_null() || !crate::util::same(&fresh, p) {
        return Err("stale_inputs".into());
    }
    let aid = s(&p["action_id"]).to_owned();
    match crate::actions::claim(world, p) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => {
            return Ok(json!({"committed":false,"action_id":aid,"reason":e}));
        }
        Err(e) => return Err(e),
    }
    let qty = i(&p["quantity"]);
    let field = s(&p["stock_field"]).to_owned();
    let ledger = s(&p["ledger_field"]).to_owned();
    let source_before = i(&world["regional_graph"]["sites"][si][&field]);
    let group_before = i(&world["regional_graph"]["groups"][gi]["provisions"]);
    world["regional_graph"]["sites"][si][&field] = json!(source_before - qty);
    if !ledger.is_empty() {
        world["regional_graph"]["sites"][si][&ledger] =
            json!(i(&world["regional_graph"]["sites"][si][&ledger]) + qty);
    }
    let provenance = s(&p["provenance"]).to_owned();
    world["regional_graph"]["groups"][gi]["provision_batches"][&provenance] =
        json!(i(&world["regional_graph"]["groups"][gi]["provision_batches"][&provenance]) + qty);
    world["regional_graph"]["groups"][gi]["provisions"] = json!(group_before + qty);
    let mut data = p["receipt_data"].clone();
    for (k,v) in json!({"action_id":aid,"action":p["action_type"],"source":sid,"destination":gid,"resource":"food","quantity":qty,"source_before":source_before,"source_after":source_before-qty,"destination_before":group_before,"destination_after":group_before+qty,"stock_remaining":source_before-qty}).as_object().unwrap(){data[k]=v.clone();}
    let receipt = crate::history::record(
        world,
        s(&p["receipt_domain"]),
        s(&p["receipt_kind"]),
        s(&p["receipt_subject"]),
        data,
        day,
        "regional_calendar",
        world["regional_graph"]["sites"][si]["chunk"].clone(),
    );
    crate::actions::complete_action(&mut world["regional_graph"], &aid, receipt);
    Ok(json!({"committed":true,"action_id":aid,"receipt":receipt,"quantity":qty}))
}

pub fn propose_group_provision_consumption(
    group: &Value,
    graph_day: i64,
    day: i64,
    world: &str,
    phase: &str,
    requested: i64,
    cause: &str,
) -> Value {
    if day != graph_day + 1
        || requested <= 0
        || !["daily", "after_salvage", "after_forage"].contains(&phase)
        || i(&group["population"]) <= 0
        || !["traveling", "stranded", "settled"].contains(&s(&group["status"]))
    {
        return json!({});
    }
    let batches = group.get("provision_batches").cloned().unwrap_or(json!({}));
    let total: i64 = crate::util::object(&batches)
        .into_iter()
        .flat_map(|m| m.values())
        .map(i)
        .sum();
    let provisions = i(&group["provisions"]);
    if provisions <= 0 || total != provisions {
        return json!({});
    }
    let id = s(&group["id"]);
    let action_id = format!("{world}/regional/group-consumption/{id}/day/{day}/{phase}");
    json!({"kind":"group_provision_consumption","action_id":action_id,"day":day,"group":id,"phase":phase,"quantity":provisions.min(requested),"cause":cause,"expected":{"population":i(&group["population"]),"provisions":provisions,"batches":batches,"location":group["location"],"status":group["status"]}})
}

pub fn commit_group_provision_consumption(world: &mut Value, p: &Value) -> Result<Value, String> {
    let day = i(&p["day"]);
    if s(&p["kind"]) != "group_provision_consumption"
        || i(&world["regional_graph"]["simulation_day"]) != day - 1
    {
        return Err("stale_frontier".into());
    }
    let id = s(&p["group"]).to_owned();
    let ix = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| s(&g["id"]) == id)
        .ok_or("missing_group")?;
    let fresh = propose_group_provision_consumption(
        &world["regional_graph"]["groups"][ix],
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
        s(&p["phase"]),
        i(&p["quantity"]),
        s(&p["cause"]),
    );
    if !crate::util::same(&fresh, p) {
        return Err("stale_inputs".into());
    }
    let aid = s(&p["action_id"]).to_owned();
    crate::actions::claim(world, p)?;
    let mut left = i(&p["quantity"]);
    let mut sources = json!({});
    let mut keys = crate::util::keys(&world["regional_graph"]["groups"][ix]["provision_batches"]);
    keys.sort();
    for key in keys {
        if left <= 0 {
            break;
        }
        let available = i(&world["regional_graph"]["groups"][ix]["provision_batches"][&key]);
        let take = left.min(available);
        if take <= 0 {
            continue;
        }
        left -= take;
        let remain = available - take;
        if remain == 0 {
            world["regional_graph"]["groups"][ix]["provision_batches"]
                .as_object_mut()
                .unwrap()
                .remove(&key);
        } else {
            world["regional_graph"]["groups"][ix]["provision_batches"][&key] = json!(remain);
        }
        sources[&key] = json!(take);
    }
    let remaining = i(&world["regional_graph"]["groups"][ix]["provisions"]) - i(&p["quantity"]);
    world["regional_graph"]["groups"][ix]["provisions"] = json!(remaining);
    let receipt = crate::history::record(
        world,
        "group",
        "provision_consumption",
        &id,
        json!({"action_id":aid,"phase":p["phase"],"quantity":p["quantity"],"sources":sources,"sink":"daily subsistence","location":p["expected"]["location"],"provisions_remaining":remaining}),
        day,
        s(&p["cause"]),
        json!([]),
    );
    crate::actions::complete(world, &aid, receipt)?;
    Ok(
        json!({"committed":true,"action_id":aid,"receipt":receipt,"quantity":p["quantity"],"sources":sources}),
    )
}

pub fn propose_group_starvation(
    graph: &Value,
    group: &Value,
    graph_day: i64,
    day: i64,
    world: &str,
    shortfall: i64,
) -> Value {
    if day != graph_day + 1
        || shortfall <= 0
        || i(&group["population"]) <= 0
        || i(&group["provisions"]) > 0
        || !["traveling", "stranded", "settled"].contains(&s(&group["status"]))
    {
        return json!({});
    }
    let total: i64 = crate::util::object(&group["provision_batches"])
        .into_iter()
        .flat_map(|m| m.values())
        .map(i)
        .sum();
    if total != i(&group["provisions"]) {
        return json!({});
    }
    let id = s(&group["id"]);
    let occupied = crate::util::array(&graph["sites"])
        .iter()
        .any(|v| s(&v["occupant_group"]) == id);
    json!({"kind":"group_starvation","action_id":format!("{world}/regional/group-starvation/{id}/day/{day}"),"day":day,"group":id,"shortfall":shortfall,"deaths":shortfall.min(i(&group["population"])),"expected":{"population":group["population"],"provisions":group["provisions"],"provision_batches":group["provision_batches"],"location":group["location"],"status":group["status"],"occupancy_matches":occupied}})
}

pub fn commit_group_starvation(world: &mut Value, p: &Value) -> Result<Value, String> {
    let day = i(&p["day"]);
    let id = s(&p["group"]).to_owned();
    let ix = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| s(&g["id"]) == id)
        .ok_or("missing_group")?;
    let fresh = propose_group_starvation(
        &world["regional_graph"],
        &world["regional_graph"]["groups"][ix],
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
        i(&p["shortfall"]),
    );
    if !crate::util::same(&fresh, p) {
        return Err("stale_inputs".into());
    }
    let aid = s(&p["action_id"]).to_owned();
    if let Err(e) = crate::actions::claim_action(&mut world["regional_graph"], &aid, day) {
        if crate::actions::is_refusal(&e) {
            return Ok(json!({"committed":false,"reason":e,"action_id":aid}));
        }
        return Err(e);
    }
    let before = i(&world["regional_graph"]["groups"][ix]["population"]);
    let after = before - i(&p["deaths"]);
    world["regional_graph"]["groups"][ix]["population"] = json!(after);
    let death = crate::history::record(
        world,
        "group",
        "starvation",
        &id,
        json!({"action_id":aid,"quantity":p["deaths"],"sink":"death","population_before":before,"population_after":after,"food_shortfall":p["shortfall"]}),
        day,
        "regional_calendar",
        json!([]),
    );
    if after <= 0 {
        world["regional_graph"]["groups"][ix]["status"] = json!("dissolved");
        for site in world["regional_graph"]["sites"]
            .as_array_mut()
            .into_iter()
            .flatten()
        {
            if s(&site["occupant_group"]) == id {
                site["occupant_group"] = json!("");
            }
        }
        let cause = format!("history/{death}");
        crate::history::record(
            world,
            "group",
            "dissolved",
            &id,
            json!({"action_id":aid,"reason":"starvation","location":world["regional_graph"]["groups"][ix]["location"]}),
            day,
            &cause,
            json!([]),
        );
    }
    crate::actions::complete_action(&mut world["regional_graph"], &aid, death);
    Ok(json!({"committed":true,"receipt":death,"deaths":p["deaths"],"dissolved":after<=0}))
}

pub fn prepare_mobile_group_supply(
    world: &mut Value,
    group_id: &str,
    day: i64,
) -> Result<(), String> {
    prepare_mobile_group_supply_with_priority(world, group_id, day, &json!({})).map(|_| ())
}

fn prepare_mobile_group_supply_with_priority(
    world: &mut Value,
    group_id: &str,
    day: i64,
    priority: &Value,
) -> Result<Vec<Value>, String> {
    let mut attempts = Vec::new();
    let Some(gi) = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| s(&g["id"]) == group_id)
    else {
        return Ok(attempts);
    };
    let group = world["regional_graph"]["groups"][gi].clone();
    if i(&group["provisions"]) >= i(&group["population"]) {
        return Ok(attempts);
    }
    let location = s(&group["location"]).to_owned();
    let Some(si) = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|x| s(&x["id"]) == location)
    else {
        return Ok(attempts);
    };
    let site = world["regional_graph"]["sites"][si].clone();
    let mut sources = Vec::new();
    if s(&group["status"]) == "settled"
        && s(&site["status"]) == "ruined"
        && s(&site["occupant_group"]) == group_id
    {
        sources.push((
            "ruin-salvage",
            "food_reserve",
            "ledger_transferred",
            s(&site["id"]).to_owned(),
            "ruin",
            "salvage_transfer",
        ));
    }
    sources.push((
        "group-forage",
        "forage_stock",
        "forage_ledger_gathered",
        format!("ecology/{location}"),
        "ecology",
        "wild_food_gathered",
    ));
    for (kind, stock, ledger, provenance, domain, receipt) in sources {
        let group = crate::util::find(&world["regional_graph"]["groups"], group_id)
            .cloned()
            .unwrap_or(Value::Null);
        let site = crate::util::find(&world["regional_graph"]["sites"], &location)
            .cloned()
            .unwrap_or(Value::Null);
        let capacity =
            crate::residents::available_workers_in_state(&world["society"], group_id, day, kind)
                .len() as i64
                * 3;
        let requested =
            capacity.min((i(&group["population"]) * 3 - i(&group["provisions"])).max(0));
        if requested <= 0 || i(&site[stock]) <= 0 {
            continue;
        }
        let mut receipt_data =
            json!({"group":group_id,"source":"local supplies before travel","consumer":"group"});
        if priority.as_object().map_or(false, |m| !m.is_empty()) {
            receipt_data["survival_priority"] = priority.clone();
        }
        let proposal = propose_stock_to_group(
            &group,
            &site,
            day - 1,
            day,
            s(&world["regional_graph"]["world"]),
            kind,
            stock,
            ledger,
            requested,
            &provenance,
            domain,
            receipt,
            &location,
            &receipt_data,
        );
        if proposal.get("kind").is_none() {
            continue;
        }
        let result = commit_stock_to_group(world, &proposal)?;
        attempts.push(json!({"action_id":proposal["action_id"],"quantity":proposal["quantity"],"committed":result["committed"]==true,"receipt":result.get("receipt").cloned().unwrap_or(json!(0)),"reason":result.get("reason").cloned().unwrap_or(json!(""))}));
        if result["committed"] == true {
            let current = crate::util::find(&world["regional_graph"]["groups"], group_id)
                .cloned()
                .unwrap_or(Value::Null);
            crate::history::record(
                world,
                "group",
                "provisioned",
                group_id,
                json!({"action_id":result["action_id"],"source":location,"quantity":result["quantity"],"provisions":current["provisions"],"policy":"three-day carried buffer when below one day's food"}),
                day,
                "regional_calendar",
                site["chunk"].clone(),
            );
        }
    }
    Ok(attempts)
}

fn renew_habitat_for_mobile_group(
    world: &mut Value,
    site_id: &str,
    day: i64,
) -> Result<Value, String> {
    let Some(index) = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|site| s(&site["id"]) == site_id)
    else {
        return Ok(json!({}));
    };
    let site = world["regional_graph"]["sites"][index].clone();
    if s(&site["kind"]) != "settlement" || i(&site["forage_last_day"]) >= day {
        return Ok(json!({}));
    }
    let keys = [
        "forage_stock",
        "forage_capacity",
        "forage_rate",
        "forage_last_day",
        "forage_ledger_period",
        "forage_ledger_opening",
        "forage_ledger_regrown",
        "forage_ledger_gathered",
        "food_reserve",
        "ledger_period",
        "ledger_opening_reserve",
        "ledger_harvested",
        "ledger_consumed",
        "ledger_spoiled",
        "ledger_transferred",
    ];
    let mut expected = json!({});
    for key in keys {
        expected[key] = json!(i(&site[key]));
    }
    if site.get("ledger_received").is_some() {
        expected["ledger_received"] = json!(i(&site["ledger_received"]));
    }
    let period = (day - 1).div_euclid(30);
    let growth = (i(&site["forage_capacity"]) - i(&site["forage_stock"]))
        .max(0)
        .min(super::food_support::renewal(&site,i(&site["forage_last_day"]),day));
    let mut after = expected.clone();
    if i(&site["ledger_period"]) != period {
        after["ledger_period"] = json!(period);
        after["ledger_opening_reserve"] = site["food_reserve"].clone();
        for key in [
            "ledger_harvested",
            "ledger_consumed",
            "ledger_spoiled",
            "ledger_transferred",
            "ledger_received",
        ] {
            if after.get(key).is_some() {
                after[key] = json!(0);
            }
        }
    }
    if i(&site["forage_ledger_period"]) != period {
        after["forage_ledger_period"] = json!(period);
        after["forage_ledger_opening"] = site["forage_stock"].clone();
        after["forage_ledger_regrown"] = json!(0);
        after["forage_ledger_gathered"] = json!(0);
    }
    after["forage_stock"] = json!(i(&site["forage_stock"]) + growth);
    after["forage_last_day"] = json!(day);
    after["forage_ledger_regrown"] = json!(i(&after["forage_ledger_regrown"]) + growth);
    let action_id = format!(
        "{}/regional/habitat-renewal/{site_id}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let proposal = json!({"kind":"habitat_renewal","action_id":action_id,"day":day,"site":site_id,"expected":expected,"after":after,"growth":growth});
    crate::actions::claim(world, &proposal)?;
    for (key, value) in after.as_object().ok_or("invalid habitat renewal")? {
        world["regional_graph"]["sites"][index][key] = value.clone();
    }
    let receipt = crate::history::record(
        world,
        "ecology",
        "habitat_renewal",
        site_id,
        json!({"action_id":action_id,"process":"scheduled finite habitat regrowth and accounting boundary","quantity":growth,"stock_before":site["forage_stock"],"stock_after":world["regional_graph"]["sites"][index]["forage_stock"],"capacity":site["forage_capacity"],"previous_day":site["forage_last_day"],"day":day}),
        day,
        &format!("regional_calendar/day/{day}"),
        site["chunk"].clone(),
    );
    crate::actions::complete(world, &action_id, receipt)?;
    Ok(json!({"committed":true,"action_id":action_id,"receipt":receipt,"growth":growth}))
}

pub fn propose_bandit_raid(
    group: &Value,
    target: &Value,
    graph_day: i64,
    day: i64,
    world: &str,
    inspect_vacant: bool,
) -> Value {
    if day != graph_day + 1
        || s(&group["kind"]) != "bandit"
        || s(&group["status"]) != "traveling"
        || s(&group["raid_target"]) != s(&target["id"])
        || s(&group["location"]) != s(&target["id"])
        || s(&target["kind"]) != "settlement"
        || (["abandoned", "ruined"].contains(&s(&target["status"])) && !inspect_vacant)
    {
        return json!({});
    }
    let id = s(&group["id"]);
    let quantity = if ["abandoned", "ruined"].contains(&s(&target["status"])) {
        0
    } else {
        (i(&target["food_reserve"]) - i(&target["population"]) * 30)
            .max(0)
            .min(i(&group["population"]) * 14)
    };
    json!({"kind":"bandit_food_raid","action_id":format!("{world}/regional/bandit-raid/{id}/day/{day}"),"day":day,"group":id,"target":target["id"],"quantity":quantity,"expected":{"target_food":target["food_reserve"],"target_status":target["status"],"target_transferred":target["ledger_transferred"],"group_population":group["population"],"group_provisions":group["provisions"],"group_batches":group["provision_batches"],"group_raid_target":group["raid_target"]}})
}

pub fn commit_bandit_raid(
    world: &mut Value,
    p: &Value,
    inspect_vacant: bool,
) -> Result<Value, String> {
    let day = i(&p["day"]);
    let id = s(&p["group"]).to_owned();
    let target_id = s(&p["target"]).to_owned();
    let gi = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| s(&g["id"]) == id)
        .ok_or("missing_group")?;
    let si = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .position(|site| s(&site["id"]) == target_id)
        .ok_or("missing_site")?;
    let fresh = propose_bandit_raid(
        &world["regional_graph"]["groups"][gi],
        &world["regional_graph"]["sites"][si],
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
        inspect_vacant,
    );
    if !crate::util::same(&fresh, p) {
        return Err("stale_inputs".into());
    }
    let aid = s(&p["action_id"]).to_owned();
    if let Err(reason) = crate::actions::claim(world, p) {
        if crate::actions::is_refusal(&reason) {
            return Ok(json!({"committed":false,"reason":reason,"action_id":aid}));
        }
        return Err(reason);
    }
    let qty = i(&p["quantity"]);
    let before = i(&world["regional_graph"]["sites"][si]["food_reserve"]);
    let group_before = i(&world["regional_graph"]["groups"][gi]["provisions"]);
    if qty > 0 {
        world["regional_graph"]["sites"][si]["food_reserve"] = json!(before - qty);
        world["regional_graph"]["sites"][si]["ledger_transferred"] =
            json!(i(&world["regional_graph"]["sites"][si]["ledger_transferred"]) + qty);
        let batch = format!("raid/{target_id}");
        world["regional_graph"]["groups"][gi]["provision_batches"][&batch] =
            json!(i(&world["regional_graph"]["groups"][gi]["provision_batches"][&batch]) + qty);
        world["regional_graph"]["groups"][gi]["provisions"] = json!(group_before + qty);
    }
    let kind = if qty > 0 {
        "raid_resolved"
    } else {
        "raid_failed"
    };
    let receipt = crate::history::record(
        world,
        "conflict",
        kind,
        &id,
        json!({"action_id":aid,"action":"bandit_food_raid","group":id,"target":target_id,"location":world["regional_graph"]["sites"][si]["chunk"],"participants":world["regional_graph"]["groups"][gi]["population"],"group_population":world["regional_graph"]["groups"][gi]["population"],"resource":"food","quantity":qty,"food_stolen":qty,"source":if qty>0{target_id.clone()}else{String::new()},"sink":if qty>0{id.clone()}else{String::new()},"source_before":before,"source_after":before-qty,"destination_before":group_before,"destination_after":group_before+qty,"outcome":if qty>0{"supplies taken"}else{"no surplus food available"}}),
        day,
        "regional_calendar",
        world["regional_graph"]["sites"][si]["chunk"].clone(),
    );
    if qty > 0 {
        let cause = format!("history/{receipt}");
        crate::history::record(
            world,
            "settlement",
            "raid_loss",
            &target_id,
            json!({"action_id":aid,"group":id,"quantity":qty,"resource":"food","reserve_after":before-qty}),
            day,
            &cause,
            world["regional_graph"]["sites"][si]["chunk"].clone(),
        );
        crate::history::record(
            world,
            "group",
            "raid_gain",
            &id,
            json!({"action_id":aid,"target":target_id,"quantity":qty,"resource":"food","provision_source":format!("raid/{target_id}"),"provisions_after":group_before+qty}),
            day,
            &cause,
            world["regional_graph"]["sites"][si]["chunk"].clone(),
        );
    }
    crate::actions::complete(world, &aid, receipt)?;
    world["regional_graph"]["groups"][gi]["raid_target"] = json!("");
    let result = json!({"committed":true,"action_id":aid,"receipt":receipt,"quantity":qty});
    crate::conflict::after_raid(world, &id, &target_id, day, &result)?;
    Ok(result)
}

fn eligible_group_ruin(site: &Value, group: &Value) -> bool {
    !site.is_null()
        && s(&site["kind"]) == "settlement"
        && s(&site["status"]) == "ruined"
        && i(&site["condition"]) >= 20
        && s(&site["frontier_claim"]).is_empty()
        && (s(&site["occupant_group"]).is_empty() || s(&site["occupant_group"]) == s(&group["id"]))
}

fn founding_site_score(site: &Value) -> i64 {
    let mut score = 0;
    for biome in crate::util::array(&site["biomes"]) {
        score += match s(biome) {
            "grassland" => 12,
            "wetland" => 10,
            "woodland" => 9,
            "dense_woods" => 5,
            "hills" | "upland" => 4,
            "mountains" => -12,
            _ => 0,
        };
    }
    let elevation = site["elevation"].as_f64().unwrap_or(0.5);
    if (0.25..=0.68).contains(&elevation) {
        score += 8;
    }
    score
        + ((i(&site["forage_capacity"]) as f64 / 18.0).floor() as i64).min(24)
        + i(&site["condition"]) / 5
}

pub(crate) fn plan_mobile_group_route(world: &Value, group: &Value) -> Value {
    let graph = &world["regional_graph"];
    let location = s(&group["location"]);
    let destination_id = s(&group["destination"]);
    let destination = crate::util::find(&graph["sites"], destination_id).unwrap_or(&Value::Null);
    let raid_target = s(&group["raid_target"]);
    let goal = crate::conflict::bandit_plans::active(&world["society"], s(&group["id"]));
    let planned_raid = !raid_target.is_empty()
        && crate::conflict::bandit_plans::enabled(&world["society"], graph)
        && goal
            .map(|intent| s(&intent["phase"]) == "traveling" && s(&intent["target"]) == raid_target)
            .unwrap_or(false);
    if planned_raid {
        if !eligible_group_ruin(destination, group) {
            return json!({});
        }
        let approach = crate::economy::routes::path(graph, location, raid_target);
        let escape = crate::economy::routes::path(graph, raid_target, destination_id);
        if approach.len() < 2 || escape.len() < 2 {
            return json!({});
        }
        let mut route = approach;
        route.extend(escape.into_iter().skip(1));
        return json!({"destination":destination_id,"route":route});
    }
    if !raid_target.is_empty()
        && s(&group["kind"]) == "bandit"
        && eligible_group_ruin(destination, group)
    {
        let target = crate::util::find(&graph["sites"], raid_target).unwrap_or(&Value::Null);
        if !target.is_null()
            && s(&target["kind"]) == "settlement"
            && !["abandoned", "ruined"].contains(&s(&target["status"]))
        {
            let mut approach = crate::economy::routes::path(graph, location, raid_target);
            let escape = crate::economy::routes::path(graph, raid_target, destination_id);
            if approach.len() >= 2 && escape.len() > 1 {
                approach.extend(escape.into_iter().skip(1));
                return json!({"destination":destination_id,"route":approach});
            }
        }
    }
    if eligible_group_ruin(destination, group) {
        let route = crate::economy::routes::path(graph, location, destination_id);
        if route.len() > 1 {
            return json!({"destination":destination_id,"route":route});
        }
    }
    let mut candidates = Vec::new();
    for site in crate::util::array(&graph["sites"]) {
        if !eligible_group_ruin(site, group) {
            continue;
        }
        let reserved = crate::util::array(&graph["groups"]).iter().any(|other| {
            !["scout", "migrant", "caravan", "border_party"].contains(&s(&other["kind"]))
                && s(&other["id"]) != s(&group["id"])
                && s(&other["destination"]) == s(&site["id"])
                && s(&other["status"]) != "dissolved"
        });
        if reserved {
            continue;
        }
        let route = crate::economy::routes::path(graph, location, s(&site["id"]));
        if route.len() > 1 {
            candidates.push((site, route));
        }
    }
    candidates.sort_by(|(a, ar), (b, br)| {
        founding_site_score(b)
            .cmp(&founding_site_score(a))
            .then_with(|| ar.len().cmp(&br.len()))
            .then_with(|| s(&a["id"]).cmp(s(&b["id"])))
    });
    candidates.first().map_or(
        json!({}),
        |(site, route)| json!({"destination":site["id"],"route":route}),
    )
}

fn commit_group_route_blocked(world: &mut Value, group_id: &str, day: i64) -> Result<(), String> {
    let graph = &world["regional_graph"];
    let Some(group) = crate::util::find(&graph["groups"], group_id).cloned() else {
        return Ok(());
    };
    if !["traveling", "stranded"].contains(&s(&group["status"]))
        || i(&group["created_day"]) >= day
        || day - i(&group["last_step_day"]) < 7
        || group_has_reachable_ruin(&world["regional_graph"], &group)
    {
        return Ok(());
    }
    let was_stranded = s(&group["status"]) == "stranded";
    let action_id = format!(
        "{}/regional/group-route-blocked/{group_id}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let proposal = json!({"kind":"group_route_blocked","action_id":action_id,"day":day,"group":group_id,"expected":{"status":group["status"],"last_step_day":group["last_step_day"],"location":group["location"],"destination":group["destination"],"population":group["population"]}});
    match crate::actions::claim(world, &proposal) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => return Ok(()),
        Err(e) => return Err(e),
    }
    if let Some(row) = world["regional_graph"]["groups"]
        .as_array_mut()
        .and_then(|rows| rows.iter_mut().find(|v| s(&v["id"]) == group_id))
    {
        row["status"] = json!("stranded");
        row["last_step_day"] = json!(day);
    }
    let receipt = crate::history::record(
        world,
        "group",
        if was_stranded {
            "route_wait"
        } else {
            "route_blocked"
        },
        group_id,
        json!({"action_id":action_id,"location":group["location"],"destination":group["destination"],"reason":"no eligible ruin reachable on open roads"}),
        day,
        &format!("regional_calendar/day/{day}"),
        json!([]),
    );
    crate::actions::complete(world, &action_id, receipt)?;
    Ok(())
}

fn group_has_reachable_ruin(graph: &Value, group: &Value) -> bool {
    let destination =
        crate::util::find(&graph["sites"], s(&group["destination"])).unwrap_or(&Value::Null);
    if eligible_group_ruin(destination, group)
        && crate::economy::routes::path(graph, s(&group["location"]), s(&destination["id"])).len()
            > 1
    {
        return true;
    }
    crate::util::array(&graph["sites"]).iter().any(|site| {
        if !eligible_group_ruin(site, group) {
            return false;
        }
        let reserved = crate::util::array(&graph["groups"]).iter().any(|other| {
            !["scout", "migrant", "caravan", "border_party"].contains(&s(&other["kind"]))
                && s(&other["id"]) != s(&group["id"])
                && s(&other["destination"]) == s(&site["id"])
                && s(&other["status"]) != "dissolved"
        });
        !reserved
            && crate::economy::routes::path(graph, s(&group["location"]), s(&site["id"])).len() > 1
    })
}

fn resolve_group_raid(world: &mut Value, group_id: &str, day: i64) -> Result<(), String> {
    let Some(group) = crate::util::find(&world["regional_graph"]["groups"], group_id).cloned()
    else {
        return Ok(());
    };
    if s(&group["kind"]) != "bandit"
        || s(&group["raid_target"]).is_empty()
        || s(&group["location"]) != s(&group["raid_target"])
    {
        return Ok(());
    }
    let target = s(&group["raid_target"]).to_owned();
    let Some(site) = crate::util::find(&world["regional_graph"]["sites"], &target).cloned() else {
        return Ok(());
    };
    let intent = crate::conflict::bandit_plans::active(&world["society"], group_id);
    let inspect =
        crate::conflict::bandit_plans::enabled(&world["society"], &world["regional_graph"])
            && intent
                .map(|v| s(&v["phase"]) == "traveling" && s(&v["target"]) == target)
                .unwrap_or(false);
    let proposal = propose_bandit_raid(
        &group,
        &site,
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
        inspect,
    );
    if proposal.get("kind").is_some() {
        commit_bandit_raid(world, &proposal, inspect)?;
    }
    Ok(())
}

fn group_growth_progress(
    world: &mut Value,
    group_id: &str,
    site_id: &str,
    day: i64,
) -> Result<(), String> {
    let Some(group) = crate::util::find(&world["regional_graph"]["groups"], group_id).cloned()
    else {
        return Ok(());
    };
    let Some(site) = crate::util::find(&world["regional_graph"]["sites"], site_id).cloned() else {
        return Ok(());
    };
    if i(&world["regional_graph"]["simulation_day"]) != day - 1
        || s(&group["status"]) != "settled"
        || i(&group["population"]) <= 0
        || s(&group["location"]) != site_id
        || s(&site["occupant_group"]) != group_id
    {
        return Ok(());
    }
    let mut fed = 0;
    let mut starved = false;
    for event in crate::util::array(&world["setting_history"]["events"]) {
        if s(&event["subject"]) != group_id || i(&event["at"]) != day * crate::DAY {
            continue;
        }
        if s(&event["domain"]) == "group"
            && s(&event["kind"]) == "provision_consumption"
            && s(&event["data"]["sink"]) == "daily subsistence"
        {
            fed += i(&event["data"]["quantity"]);
        }
        if s(&event["domain"]) == "group" && s(&event["kind"]) == "starvation" {
            starved = true;
        }
    }
    let supported = !starved
        && fed >= i(&group["population"])
        && i(&site["condition"]) >= 40
        && i(&site["forage_rate"]) > i(&group["population"]);
    let previous = i(&group["growth_days"]);
    let next = if supported { previous + 1 } else { 0 };
    if next == previous {
        return Ok(());
    }
    let action_id = format!(
        "{}/regional/group-growth-progress/{group_id}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let p = json!({"kind":"group_growth_progress","action_id":action_id,"day":day,"group":group_id,"site":site_id,"next_growth_days":next,"fed_quantity":fed,"supported":supported,"expected":{"status":group["status"],"population":group["population"],"location":group["location"],"growth_days":previous,"site_occupant":site["occupant_group"],"site_condition":site["condition"],"forage_rate":site["forage_rate"]}});
    match crate::actions::claim(world, &p) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => return Ok(()),
        Err(e) => return Err(e),
    }
    if let Some(row) = world["regional_graph"]["groups"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|v| s(&v["id"]) == group_id))
    {
        row["growth_days"] = json!(next);
    }
    let receipt = if next >= 180 || previous > 0 && next == 0 {
        crate::history::record(
            world,
            "group",
            if next >= 180 {
                "growth_threshold"
            } else {
                "growth_stalled"
            },
            group_id,
            json!({"action_id":action_id,"growth_days":next,"previous_growth_days":previous,"fed_quantity":fed,"location":group["location"],"reason":if next>=180{"180 fed days reached"}else{"subsistence or habitat support ended"}}),
            day,
            &format!("regional_calendar/day/{day}"),
            site["chunk"].clone(),
        )
    } else {
        0
    };
    crate::actions::complete(world, &action_id, receipt)?;
    Ok(())
}

fn group_growth_birth(
    world: &mut Value,
    group_id: &str,
    site_id: &str,
    day: i64,
    unmet: i64,
) -> Result<(), String> {
    if world["society"].get("reproduction").is_some() || unmet > 0 {
        return Ok(());
    }
    let Some(group) = crate::util::find(&world["regional_graph"]["groups"], group_id).cloned()
    else {
        return Ok(());
    };
    let Some(site) = crate::util::find(&world["regional_graph"]["sites"], site_id).cloned() else {
        return Ok(());
    };
    if s(&group["status"]) != "settled"
        || i(&group["population"]) <= 0
        || i(&group["growth_days"]) < 180
        || s(&group["location"]) != site_id
        || s(&site["occupant_group"]) != group_id
        || i(&site["condition"]) < 40
        || i(&site["forage_rate"]) <= i(&group["population"])
    {
        return Ok(());
    }
    let action_id = format!(
        "{}/regional/group-birth/{group_id}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let p = json!({"kind":"group_growth_birth","action_id":action_id,"day":day,"group":group_id,"site":site_id,"unmet_need":unmet,"expected":{"population":group["population"],"growth_days":group["growth_days"],"status":group["status"],"provisions":group["provisions"],"provision_batches":group["provision_batches"],"site_condition":site["condition"],"forage_rate":site["forage_rate"],"site_occupant":site["occupant_group"]}});
    match crate::actions::claim(world, &p) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => return Ok(()),
        Err(e) => return Err(e),
    }
    if let Some(row) = world["regional_graph"]["groups"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|v| s(&v["id"]) == group_id))
    {
        row["population"] = json!(i(&group["population"]) + 1);
        row["growth_days"] = json!(0);
    }
    let receipt = crate::history::record(
        world,
        "group",
        "birth",
        group_id,
        json!({"action_id":action_id,"quantity":1,"source":"sustained habitat surplus","population_before":group["population"],"population_after":i(&group["population"])+1,"habitat_rate":site["forage_rate"]}),
        day,
        &format!("regional_calendar/day/{day}"),
        json!([]),
    );
    crate::actions::complete(world, &action_id, receipt)?;
    Ok(())
}

fn refound_displaced_group(
    world: &mut Value,
    group_id: &str,
    site_id: &str,
    day: i64,
) -> Result<(), String> {
    let Some(group) = crate::util::find(&world["regional_graph"]["groups"], group_id).cloned()
    else {
        return Ok(());
    };
    let Some(site) = crate::util::find(&world["regional_graph"]["sites"], site_id).cloned() else {
        return Ok(());
    };
    if s(&group["status"]) != "settled"
        || s(&group["kind"]) != "displaced"
        || i(&group["population"]) < 4
        || i(&group["provisions"]) != 0
        || i(&site["housing_capacity"]) < i(&group["population"])
        || s(&group["location"]) != site_id
        || s(&site["occupant_group"]) != group_id
        || s(&site["kind"]) != "settlement"
        || s(&site["status"]) != "ruined"
        || i(&site["condition"]) < 40
        || i(&site["population"]) != 0
        || !s(&site["frontier_claim"]).is_empty()
    {
        return Ok(());
    }
    let faction_id = s(&group["origin_controller"]).to_owned();
    let faction = crate::util::find(&world["regional_graph"]["factions"], &faction_id)
        .cloned()
        .unwrap_or(Value::Null);
    let mut members = crate::util::array(&faction["member_sites"]).to_vec();
    let action_id = format!(
        "{}/regional/group-refounding/{group_id}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let p = json!({"kind":"group_refounding","action_id":action_id,"day":day,"group":group_id,"site":site_id,"faction":if faction.is_null(){""}else{&faction_id},"expected":{"group_status":group["status"],"group_kind":group["kind"],"group_population":group["population"],"group_provisions":group["provisions"],"group_location":group["location"],"group_origin_controller":faction_id,"site_status":site["status"],"site_condition":site["condition"],"site_population":site["population"],"site_occupant":site["occupant_group"],"site_controller":site["controller"],"site_housing":site["housing_capacity"],"site_ruin_since":site["ruin_since_day"],"site_last_decay":site["last_ruin_decay_day"],"site_ruin_event":site["ruin_event_id"],"faction_members":members}});
    match crate::actions::claim(world, &p) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => return Ok(()),
        Err(e) => return Err(e),
    }
    let population = i(&group["population"]);
    let controller = s(&site["controller"]).to_owned();
    let active = !faction.is_null();
    if let Some(row) = world["regional_graph"]["sites"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|v| s(&v["id"]) == site_id))
    {
        row["occupant_group"] = json!("");
        row["population"] = json!(population);
        row["resident_forage_buffer"] = json!(true);
        row["condition"] = json!(i(&site["condition"]).max(40));
        row["status"] = json!("founded");
        row["stress_days"] = json!(0);
        row["surplus_days"] = json!(0);
        row["growth_days"] = json!(0);
        row["abandoned_days"] = json!(0);
        row["ruin_since_day"] = json!(-1);
        row["last_ruin_decay_day"] = json!(-1);
        row["ruin_event_id"] = json!(0);
        if active {
            row["controller"] = json!(faction_id);
        }
    }
    if active {
        if !members.iter().any(|v| s(v) == site_id) {
            members.push(json!(site_id));
        }
        members.sort_by(|a, b| s(a).cmp(s(b)));
        if let Some(f) = world["regional_graph"]["factions"]
            .as_array_mut()
            .and_then(|a| a.iter_mut().find(|v| s(&v["id"]) == faction_id))
        {
            f["member_sites"] = json!(members);
        }
    }
    if let Some(row) = world["regional_graph"]["groups"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|v| s(&v["id"]) == group_id))
    {
        row["population"] = json!(0);
        row["status"] = json!("dissolved");
        row["growth_days"] = json!(0);
    }
    let mut cause = format!("regional_calendar/day/{day}");
    let reform = crate::history::record(
        world,
        "group",
        "community_reformed",
        group_id,
        json!({"action_id":action_id,"site":site_id,"population":population,"reason":"sustained habitat carrying capacity","status_before":site["status"],"controller":if active{json!(faction_id)}else{json!("")}}),
        day,
        &cause,
        json!([]),
    );
    cause = format!("history/{reform}");
    if active {
        let reclaim = crate::history::record(
            world,
            "control",
            "site_reclaimed",
            site_id,
            json!({"action_id":action_id,"from":controller,"to":faction_id,"reason":"displaced cohort rejoined its active origin faction"}),
            day,
            &cause,
            json!([]),
        );
        cause = format!("history/{reclaim}");
    }
    let refounded = crate::history::record(
        world,
        "settlement",
        "refounded",
        site_id,
        json!({"action_id":action_id,"group":group_id,"population":population,"condition":i(&site["condition"]).max(40),"controller":if active{json!(faction_id)}else{json!(site["controller"])}}),
        day,
        &cause,
        site["chunk"].clone(),
    );
    crate::actions::complete(world, &action_id, refounded)?;
    Ok(())
}

pub fn advance_mobile_groups(world: &mut Value, day: i64) -> Result<(), String> {
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    if let Some(groups) = world["regional_graph"]["groups"].as_array_mut() {
        groups.sort_by(|a, b| s(&a["id"]).cmp(s(&b["id"])));
    }
    let mut ids: Vec<String> = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .filter(|g| {
            !["scout", "migrant", "caravan", "border_party"].contains(&s(&g["kind"]))
                && s(&g["status"]) != "dissolved"
                && i(&g["created_day"]) < day
        })
        .map(|g| s(&g["id"]).to_owned())
        .collect();
    ids.sort();
    let mut traffic = world["regional_graph"]["day_work"]["traffic"]["all"].clone();
    if !traffic.is_object() {
        traffic = json!({});
    }
    for id in ids {
        crate::conflict::group_begin(world, &id, day)?;
        if crate::util::find(&world["regional_graph"]["groups"], &id).is_none() {
            continue;
        }
        crate::economy::scouting::recon(world, &id, day)?;
        resolve_group_raid(world, &id, day)?;
        prepare_mobile_group_supply(world, &id, day)?;
        let mut group = crate::util::find(&world["regional_graph"]["groups"], &id)
            .cloned()
            .unwrap_or(Value::Null);
        let needs_travel = ["traveling", "stranded"].contains(&s(&group["status"]))
            && day - i(&group["last_step_day"]) >= 7;
        if needs_travel {
            let plan = plan_mobile_group_route(world, &group);
            let suffix = crate::util::array(&plan["route"])
                .iter()
                .map(|v| s(v).to_owned())
                .collect::<Vec<_>>();
            let old_route = crate::util::array(&group["route"])
                .iter()
                .map(|v| s(v).to_owned())
                .collect::<Vec<_>>();
            let at = i(&group["route_index"]).max(0) as usize;
            let route_valid = at < old_route.len()
                && old_route.get(at).map(String::as_str) == Some(s(&group["location"]));
            let mut route = if route_valid {
                old_route[..=at].to_vec()
            } else {
                Vec::new()
            };
            if !route.is_empty()
                && suffix.first().map(String::as_str) == Some(s(&group["location"]))
            {
                route.extend(suffix.into_iter().skip(1));
            }
            if route.len() < 2 {
                commit_group_route_blocked(world, &id, day)?;
            }
            if at + 1 < route.len() {
                advance_group_travel(world, &id, day, &group, &route, at, &plan, &mut traffic)?;
            }
        }
        group = crate::util::find(&world["regional_graph"]["groups"], &id)
            .cloned()
            .unwrap_or(Value::Null);
        let mut shortfall = i(&group["population"]).max(0);
        if shortfall > 0 && i(&group["provisions"]) > 0 {
            let meal = propose_group_provision_consumption(
                &group,
                day - 1,
                day,
                s(&world["regional_graph"]["world"]),
                "daily",
                shortfall,
                "regional subsistence",
            );
            if meal.get("kind").is_some() {
                let amount = i(&meal["quantity"]);
                commit_group_provision_consumption(world, &meal)?;
                shortfall = (shortfall - amount).max(0);
            }
        }
        group = crate::util::find(&world["regional_graph"]["groups"], &id)
            .cloned()
            .unwrap_or(Value::Null);
        if shortfall > 0 {
            let starvation = propose_group_starvation(
                &world["regional_graph"],
                &group,
                day - 1,
                day,
                s(&world["regional_graph"]["world"]),
                shortfall,
            );
            if starvation.get("kind").is_some() {
                commit_group_starvation(world, &starvation)?;
            }
        }
        group = crate::util::find(&world["regional_graph"]["groups"], &id)
            .cloned()
            .unwrap_or(Value::Null);
        if s(&group["status"]) == "settled" {
            let site_id = s(&group["location"]).to_owned();
            group_growth_progress(world, &id, &site_id, day)?;
            group_growth_birth(world, &id, &site_id, day, shortfall)?;
            group = crate::util::find(&world["regional_graph"]["groups"], &id)
                .cloned()
                .unwrap_or(Value::Null);
            if s(&group["kind"]) == "displaced"
                && i(&group["population"]) >= 4
                && i(&group["provisions"]) == 0
            {
                refound_displaced_group(world, &id, &site_id, day)?;
            }
        }
        crate::conflict::group_finish(world, &id, day)?;
    }
    crate::conflict::groups_finish(world, day)?;
    if let Some(scout) = world["regional_graph"]["day_work"]["traffic"]["scout"].as_object() {
        for (key, flow) in scout {
            if !traffic[key].is_object() {
                traffic[key] = json!({"population":0,"receipts":[]});
            }
            traffic[key]["population"] =
                json!(i(&traffic[&key]["population"]) + i(&flow["population"]));
            let receipts = crate::util::array(&flow["receipts"]).to_vec();
            for receipt in receipts {
                traffic[&key]["receipts"]
                    .as_array_mut()
                    .map(|a| a.push(receipt));
            }
        }
    }
    world["regional_graph"]["day_work"]["traffic"]["scout"] = json!({});
    world["regional_graph"]["day_work"]["traffic"]["all"] = traffic;
    Ok(())
}

fn advance_group_travel(
    world: &mut Value,
    id: &str,
    day: i64,
    group: &Value,
    route: &[String],
    at: usize,
    plan: &Value,
    traffic: &mut Value,
) -> Result<(), String> {
    let from = s(&group["location"]).to_owned();
    let to = route[at + 1].clone();
    let road = crate::util::array(&world["regional_graph"]["roads"])
        .iter()
        .find(|r| {
            ((s(&r["from"]) == from && s(&r["to"]) == to)
                || (s(&r["to"]) == from && s(&r["from"]) == to))
                && i(&r["condition"]) > 0
        })
        .cloned();
    let Some(road) = road else { return Ok(()) };
    let aid = format!(
        "{}/regional/group-travel/{id}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    let proposal =
        json!({"kind":"group_travel_step","action_id":aid,"day":day,"group":id,"workers":0});
    match crate::actions::claim(world, &proposal) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => return Ok(()),
        Err(e) => return Err(e),
    }
    let ix = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .position(|g| s(&g["id"]) == id)
        .ok_or("missing_group")?;
    world["regional_graph"]["groups"][ix]["route"] = json!(route);
    world["regional_graph"]["groups"][ix]["destination"] = plan["destination"].clone();
    world["regional_graph"]["groups"][ix]["route_index"] = json!(at + 1);
    world["regional_graph"]["groups"][ix]["location"] = json!(to);
    world["regional_graph"]["groups"][ix]["last_step_day"] = json!(day);
    let receipt = crate::history::record(
        world,
        "group",
        "travel",
        id,
        json!({"action_id":aid,"from":from,"location":to,"route_index":at+1,"destination":group["destination"],"population":group["population"],"road":road["id"]}),
        day,
        "regional_calendar",
        json!([]),
    );
    crate::actions::complete(world, &aid, receipt)?;
    if at + 1 == route.len() {
        commit_group_arrival(world, id, day, &format!("history/{receipt}"))?;
    }
    crate::economy::scouting::recon(world, id, day)?;
    resolve_group_raid(world, id, day)?;
    let mut endpoints = [from, to];
    endpoints.sort();
    let key = format!("{}|{}", endpoints[0], endpoints[1]);
    if !traffic[&key].is_object() {
        traffic[&key] = json!({"population":0,"receipts":[]});
    }
    traffic[&key]["population"] = json!(i(&traffic[&key]["population"]) + i(&group["population"]));
    traffic[&key]["receipts"]
        .as_array_mut()
        .unwrap()
        .push(json!(format!("history/{receipt}")));
    Ok(())
}

/// Propose occupation of a reached ruin using the source's complete expected
/// participant snapshot. The travel receipt is retained as the decision cause.
pub fn propose_group_arrival(
    graph: &Value,
    group: &Value,
    site: &Value,
    graph_day: i64,
    day: i64,
    world: &str,
    cause: &str,
) -> Value {
    if day != graph_day + 1 || group.is_null() || site.is_null() {
        return json!({});
    }
    let route = crate::util::array(&group["route"]);
    if s(&group["status"]) != "traveling"
        || i(&group["population"]) <= 0
        || i(&group["created_day"]) >= day
        || route.len() < 2
        || i(&group["route_index"]) != (route.len() - 1) as i64
        || s(&group["location"]) != s(&site["id"])
        || s(&group["destination"]) != s(&site["id"])
        || s(route.last().unwrap()) != s(&site["id"])
        || s(&site["kind"]) != "settlement"
        || s(&site["status"]) != "ruined"
        || i(&site["condition"]) < 20
        || !s(&site["frontier_claim"]).is_empty()
        || (!s(&site["occupant_group"]).is_empty() && s(&site["occupant_group"]) != s(&group["id"]))
    {
        return json!({});
    }
    let from = s(&route[route.len() - 2]);
    if !crate::util::array(&graph["roads"]).iter().any(|road| {
        i(&road["condition"]) > 0
            && ((s(&road["from"]) == from && s(&road["to"]) == s(&site["id"]))
                || (s(&road["to"]) == from && s(&road["from"]) == s(&site["id"])))
    }) {
        return json!({});
    }
    let group_id = s(&group["id"]);
    json!({"kind":"group_arrival","action_id":format!("{world}/regional/group-arrival/{group_id}/day/{day}"),"day":day,"group":group_id,"site":site["id"],"cause":cause,"expected":{"group_status":group["status"],"group_destination":group["destination"],"group_location":group["location"],"group_route":route,"group_route_index":group["route_index"],"group_population":group["population"],"site_status":site["status"],"site_condition":site["condition"],"site_occupant":site.get("occupant_group").cloned().unwrap_or(json!(""))}})
}

fn commit_group_arrival(
    world: &mut Value,
    group_id: &str,
    day: i64,
    cause: &str,
) -> Result<(), String> {
    let Some(group) = crate::util::find(&world["regional_graph"]["groups"], group_id).cloned()
    else {
        return Ok(());
    };
    let site_id = s(&group["location"]).to_owned();
    let Some(site) = crate::util::find(&world["regional_graph"]["sites"], &site_id).cloned() else {
        return Ok(());
    };
    let proposal = propose_group_arrival(
        &world["regional_graph"],
        &group,
        &site,
        day - 1,
        day,
        s(&world["regional_graph"]["world"]),
        cause,
    );
    if proposal.as_object().map_or(true, |v| v.is_empty()) {
        return Ok(());
    }
    let action_id = s(&proposal["action_id"]).to_owned();
    match crate::actions::claim(world, &proposal) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => return Ok(()),
        Err(e) => return Err(e),
    }
    if let Some(row) = world["regional_graph"]["groups"]
        .as_array_mut()
        .and_then(|rows| rows.iter_mut().find(|v| s(&v["id"]) == group_id))
    {
        row["status"] = json!("settled");
    }
    if let Some(row) = world["regional_graph"]["sites"]
        .as_array_mut()
        .and_then(|rows| rows.iter_mut().find(|v| s(&v["id"]) == site_id))
    {
        row["occupant_group"] = json!(group_id);
    }
    let receipt = crate::history::record(
        world,
        "ruin",
        "occupied",
        &site_id,
        json!({"action_id":action_id,"group":group_id,"population":group["population"],"source":group["source"],"provisions":group["provisions"]}),
        day,
        cause,
        json!([]),
    );
    crate::actions::complete(world, &action_id, receipt)?;
    Ok(())
}

/// Perform the source's food-first work for hungry mobile groups before
/// resident journeys and optional group activity for the day.
pub fn prepare_mobile_survival(world: &mut Value, day: i64) -> Result<(), String> {
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Err("stale_frontier".into());
    }
    prepare_mobile_survival_roster(world, day);
    while !process_mobile_survival_job(world, day)? {}
    Ok(())
}

/// Process one group from the source's open-stage hunger roster. The cursor is
/// stored on `regional_graph.day_work` so a partially processed day resumes at
/// the same group with its original opening observations.
pub fn process_mobile_survival_job(world: &mut Value, day: i64) -> Result<bool, String> {
    if i(&world["regional_graph"]["day_work"]["version"]) < 15 {
        crate::economy::journeys::dispatch(world, day)?;
        return Ok(true);
    }
    if !world["regional_graph"]["day_work"]["survival_work"].is_object() {
        return Err("survival_work cursor was not prepared".into());
    }
    let cursor = world["regional_graph"]["day_work"]["survival_work"].clone();
    let roster = crate::util::array(&cursor["roster"]);
    let index = i(&cursor["index"]).max(0) as usize;
    if index >= roster.len() {
        world["regional_graph"]["day_work"]
            .as_object_mut()
            .unwrap()
            .remove("survival_work");
        crate::economy::journeys::dispatch(world, day)?;
        return Ok(true);
    }
    let id = s(&roster[index]).to_owned();
    let group = crate::util::find(&world["regional_graph"]["groups"], &id)
        .cloned()
        .unwrap_or(Value::Null);
    let opening = cursor["observations"][&id].clone();
    let renewal = renew_habitat_for_mobile_group(world, s(&group["location"]), day)?;
    let group = crate::util::find(&world["regional_graph"]["groups"], &id)
        .cloned()
        .unwrap_or(group);
    let before = json!({"location":group["location"],"population":group["population"],"provisions":group["provisions"],"forage":crate::util::find(&world["regional_graph"]["sites"],s(&group["location"])).map(|v|v["forage_stock"].clone()).unwrap_or(json!(0)),"salvage":if group["status"]=="settled"{crate::util::find(&world["regional_graph"]["sites"],s(&group["location"])).filter(|v|v["status"]=="ruined"&&s(&v["occupant_group"])==id).map(|v|v["food_reserve"].clone()).unwrap_or(json!(0))}else{json!(0)},"forage_day":crate::util::find(&world["regional_graph"]["sites"],s(&group["location"])).map(|v|v["forage_last_day"].clone()).unwrap_or(json!(-1))});
    let priority = json!({"day":day,"group":id,"opening":opening,"before":before,"policy":"food work before optional activity"});
    let actions = prepare_mobile_group_supply_with_priority(world, &id, day, &priority)?;
    let after = crate::util::find(&world["regional_graph"]["groups"], &id)
        .map(|g| i(&g["provisions"]))
        .unwrap_or(0);
    world["regional_graph"]["day_work"]["survival_work"]["attempts"][&id] =
        json!({"before":before,"after":after,"actions":actions,"renewal":renewal});
    world["regional_graph"]["day_work"]["survival_work"]["index"] = json!(index + 1);
    if index + 1 >= roster.len() {
        world["regional_graph"]["day_work"]
            .as_object_mut()
            .unwrap()
            .remove("survival_work");
        crate::economy::journeys::dispatch(world, day)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

fn deliver(world: &mut Value, group_id: &str, day: i64) -> Value {
    let trip = world["society"]["groups"][group_id]["commerce"].clone();
    let target_id = s(&trip["target"]).to_owned();
    let batch = s(&trip["batch"]).to_owned();
    let order_id = s(&trip["order"]["id"]).to_owned();
    let order = world["society"]["commerce"]["orders"][&order_id].clone();
    let Ok(index) = world["regional_graph"]["sites"]
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .position(|s| crate::util::s(&s["id"]) == target_id)
        .ok_or(())
    else {
        return json!({"outcome":"delivery_unavailable"});
    };
    let target = world["regional_graph"]["sites"][index].clone();
    let valid = s(&order["status"]) == "open"
        && s(&order["buyer"]) == s(&trip["order"]["buyer"])
        && i(&order["bid"]) == i(&trip["order"]["bid"])
        && day <= i(&order["expires"])
        && home_owner(&world["society"], &target_id) == s(&order["buyer"])
        && i(&target["population"]) > 0
        && !["abandoned", "ruined"].contains(&s(&target["status"]));
    let cargo = i(&world["regional_graph"]["groups"]
        .as_array()
        .and_then(|g| g.iter().find(|g| s(&g["id"]) == group_id))
        .unwrap_or(&Value::Null)["provision_batches"][&batch]);
    let qty = if valid {
        cargo
            .min(i(&order["remaining"]))
            .min(i(&order["escrow"]) / i(&order["bid"]).max(1))
    } else {
        0
    };
    let paid = qty * i(&order["bid"]);
    if qty > 0 {
        let trip_copy = world["society"]["groups"][group_id]["commerce"].clone();
        if let Some(g) = world["regional_graph"]["groups"]
            .as_array_mut()
            .and_then(|g| g.iter_mut().find(|g| s(&g["id"]) == group_id))
        {
            consume_batch(g, &trip_copy, qty);
        }
        crate::economy::food_support::record(
            &mut world["society"],
            &target_id,
            "imports",
            day,
            qty,
        );
        world["regional_graph"]["sites"][index]["food_reserve"] =
            json!(i(&target["food_reserve"]) + qty);
        world["regional_graph"]["sites"][index]["ledger_received"] =
            json!(i(&target["ledger_received"]) + qty);
        world["society"]["commerce"]["orders"][&order_id]["remaining"] =
            json!(i(&order["remaining"]) - qty);
        world["society"]["commerce"]["orders"][&order_id]["delivered"] =
            json!(i(&order["delivered"]) + qty);
        world["society"]["commerce"]["orders"][&order_id]["paid"] = json!(i(&order["paid"]) + paid);
        world["society"]["commerce"]["orders"][&order_id]["escrow"] =
            json!(i(&order["escrow"]) - paid);
        if i(&order["remaining"]) == qty {
            world["society"]["commerce"]["orders"][&order_id]["status"] = json!("fulfilled");
            world["society"]["commerce"]["orders"][&order_id]["closed_day"] = json!(day);
        }
        let buyer = s(&order["buyer"]).to_owned();
        world["society"]["commerce"]["wallets"][&buyer]["spent"] =
            json!(i(&world["society"]["commerce"]["wallets"][&buyer]["spent"]) + paid);
        let person = s(&trip["person_id"]).to_owned();
        world["society"]["people"][&person]["merchant_purse"]["coins"] =
            json!(i(&world["society"]["people"][&person]["merchant_purse"]["coins"]) + paid);
        world["society"]["people"][&person]["merchant_purse"]["received"] =
            json!(i(&world["society"]["people"][&person]["merchant_purse"]["received"]) + paid);
    }
    let delivered = i(&world["society"]["groups"][group_id]["commerce"]["delivered"]) + qty;
    world["society"]["groups"][group_id]["commerce"]["delivered"] = json!(delivered);
    world["society"]["groups"][group_id]["commerce"]["earned"] =
        json!(i(&world["society"]["groups"][group_id]["commerce"]["earned"]) + paid);
    world["society"]["groups"][group_id]["commerce"]["phase"] = json!("returning");
    let mut result = json!({"outcome":if qty>0{"accepted"}else{"rejected"},"order_id":order_id,"delivered":qty,"paid":paid,"cargo_remaining":i(&world["regional_graph"]["groups"].as_array().and_then(|g|g.iter().find(|g|s(&g["id"])==group_id)).unwrap_or(&Value::Null)["provision_batches"][&batch])});
    if valid {
        if let Some(mat) = crate::materials::unload(world, group_id) {
            result["timber_received"] = mat;
        }
    }
    if trip["routing"].get("plan").is_some() {
        let person = s(&trip["person_id"]).to_owned();
        let observer = world["society"]["people"][&person].clone();
        let target = world["regional_graph"]["sites"][index].clone();
        let mut observation =
            crate::economy::knowledge::facts(&target, &observer, day, "local_market_notice");
        super::knowledge::attach_work(&world["society"], &target, day, &mut observation);
        let notice = advertisement(&world["society"], &target_id, day);
        if notice.as_object().map_or(false, |m| !m.is_empty()) {
            observation["market"] = notice;
        }
        crate::economy::knowledge::learn(
            &mut world["society"]["people"][&person],
            &observation,
            day,
            &person,
        );
        result["observation"] = observation;
    }
    result
}

/// Advance caravans in stable ID order, consuming their own rations batch and
/// applying delivery/return transfers without creating food or coin.
pub fn advance_caravan_group(world: &mut Value, id: &str, day: i64) -> Result<(), String> {
    let id = id.to_owned();

    let mut group = crate::util::find(&world["regional_graph"]["groups"], &id)
        .cloned()
        .unwrap_or(Value::Null);
    let mut trip = world["society"]["groups"][&id]["commerce"].clone();
    let support_enabled = crate::economy::food_support::enabled(&world["society"]);
    let spoil = if support_enabled {
        crate::economy::food_support::spoil_cargo(&mut group, &mut trip, day)
    } else {
        0
    };
    let ix = world["regional_graph"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .position(|g| s(&g["id"]) == id)
        .unwrap();
    world["regional_graph"]["groups"][ix] = group.clone();
    if support_enabled {
        world["society"]["groups"][&id]["commerce"]["spoilage"] = trip["spoilage"].clone();
    }
    if spoil > 0 {
        crate::history::record(
            world,
            "commerce",
            "cargo_spoiled",
            &id,
            json!({"quantity":spoil,"remaining":group["provisions"]}),
            day,
            "cargo_decay",
            json!([]),
        );
    }
    prepare_mobile_group_supply(world, &id, day)?;
    group = crate::util::find(&world["regional_graph"]["groups"], &id)
        .cloned()
        .unwrap_or(Value::Null);
    let meal_id = format!(
        "{}/regional/group-consumption/{id}/day/{day}/daily",
        s(&world["regional_graph"]["world"])
    );
    if world["regional_graph"]["committed_actions"]
        .get(&meal_id)
        .is_none()
    {
        if i(&group["provisions"]) > 0 {
            if let Err(e) =
                crate::actions::claim_action(&mut world["regional_graph"], &meal_id, day)
            {
                if !crate::actions::is_refusal(&e) {
                    return Err(e);
                }
                return Ok(());
            }
            let cargo_before = i(&group["provision_batches"][s(&trip["batch"])]);
            let mut actual = crate::util::find_mut(&mut world["regional_graph"]["groups"], &id)
                .ok_or("missing_caravan")?;
            let eaten = consume_batch(&mut actual, &trip, 1);
            let receipt = crate::history::record(
                world,
                "group",
                "provision_consumption",
                &id,
                json!({"action_id":meal_id,"phase":"daily","quantity":eaten,"cause":"merchant_subsistence","location":group["location"]}),
                day,
                "merchant_subsistence",
                json!([]),
            );
            crate::actions::complete_action(&mut world["regional_graph"], &meal_id, receipt);
            let cargo_after = crate::util::find(&world["regional_graph"]["groups"], &id)
                .map(|g| i(&g["provision_batches"][s(&trip["batch"])]))
                .unwrap_or(0);
            world["society"]["groups"][&id]["commerce"]["eaten"] = json!(
                i(&world["society"]["groups"][&id]["commerce"]["eaten"]) + cargo_before
                    - cargo_after
            );
            group = crate::util::find(&world["regional_graph"]["groups"], &id)
                .cloned()
                .unwrap_or(Value::Null);
        } else {
            return Ok(());
        }
    }
    let idx = i(&group["route_index"]) + 1;
    let traveling = idx < crate::util::array(&group["route"]).len() as i64;
    let mut days = STEP_DAYS;
    if trip["routing"].get("plan").is_some() {
        days = crate::economy::routes::leg_days(&trip, i(&group["route_index"]).max(0) as usize);
    }
    if day - i(&group["last_step_day"]) < days {
        return Ok(());
    }
    if !traveling && s(&trip["phase"]) == "returning" {
        let home = s(&trip["home"]).to_owned();
        let home_site = site(&world["regional_graph"], &home)
            .cloned()
            .unwrap_or(Value::Null);
        if home_owner(&world["society"], &home)
            == s(&world["society"]["people"][s(&trip["person_id"])]["household_id"])
            && !["abandoned", "ruined"].contains(&s(&home_site["status"]))
        {
            let leftover = i(&group["provisions"]);
            crate::economy::food_support::record(
                &mut world["society"],
                &home,
                "returns",
                day,
                leftover,
            );
            if let Some(h) = world["regional_graph"]["sites"]
                .as_array_mut()
                .and_then(|a| a.iter_mut().find(|v| s(&v["id"]) == home))
            {
                h["food_reserve"] = json!(i(&h["food_reserve"]) + leftover);
                h["ledger_received"] = json!(i(&h["ledger_received"]) + leftover);
            }
            world["society"]["groups"][&id]["commerce"]["gifted"] =
                json!(i(&trip["gifted"]) + i(&group["provision_batches"][s(&trip["batch"])]));
            world["regional_graph"]["groups"][ix]["provisions"] = json!(0);
            world["regional_graph"]["groups"][ix]["provision_batches"] = json!({});
            if i(&home_site["population"]) >= i(&home_site["housing_capacity"]) {
                world["regional_graph"]["groups"][ix]["status"] = json!("stranded");
                world["society"]["groups"][&id]["commerce"]["phase"] = json!("stranded");
            } else {
                if let Some(h) = world["regional_graph"]["sites"]
                    .as_array_mut()
                    .and_then(|a| a.iter_mut().find(|v| s(&v["id"]) == home))
                {
                    h["population"] = json!(i(&h["population"]) + 1);
                }
                world["society"]["people"][s(&trip["person_id"])]["location"] = json!(home);
                world["regional_graph"]["groups"][ix]["population"] = json!(0);
                world["regional_graph"]["groups"][ix]["status"] = json!("dissolved");
                world["society"]["groups"][&id]["commerce"]["phase"] = json!("complete");
            }
        } else {
            world["regional_graph"]["groups"][ix]["status"] = json!("stranded");
            world["society"]["groups"][&id]["commerce"]["phase"] = json!("stranded");
        }
    }
    if !traveling {
        return Ok(());
    }
    let next = s(&group["route"][idx as usize]).to_owned();
    let road = crate::util::array(&world["regional_graph"]["roads"])
        .iter()
        .find(|r| {
            ((s(&r["from"]) == s(&group["location"]) && s(&r["to"]) == next)
                || (s(&r["to"]) == s(&group["location"]) && s(&r["from"]) == next))
                && i(&r["condition"]) > 0
        });
    if road.is_none() {
        let proposal = crate::economy::routes::freight_replan(
            &world["society"],
            &world["regional_graph"],
            &id,
            day,
            &crate::campaign::crossings::discounted_roads(world),
        );
        if proposal.as_object().map_or(false, |m| !m.is_empty()) {
            let _ = crate::economy::routes::commit_replan(world, &proposal)?;
        }
        return Ok(());
    }
    let origin = s(&group["location"]).to_owned();
    let aid = format!(
        "{}/regional/group-travel/{id}/day/{day}",
        s(&world["regional_graph"]["world"])
    );
    if let Err(e) = crate::actions::claim_action(&mut world["regional_graph"], &aid, day) {
        if crate::actions::is_refusal(&e) {
            return Ok(());
        }
        return Err(e);
    }
    world["regional_graph"]["groups"][ix]["route_index"] = json!(idx);
    world["regional_graph"]["groups"][ix]["location"] = json!(next);
    world["regional_graph"]["groups"][ix]["last_step_day"] = json!(day);
    if idx == crate::economy::routes::delivery(&trip) && s(&trip["phase"]) == "outbound" {
        let outcome = deliver(world, &id, day);
        let outcome_kind = s(&outcome["outcome"]).to_owned();
        crate::history::record(
            world,
            "commerce",
            &outcome_kind,
            &id,
            outcome,
            day,
            "merchant_delivery_journey",
            json!([]),
        );
    }
    if idx + 1 == crate::util::array(&group["route"]).len() as i64
        && s(&world["society"]["groups"][&id]["commerce"]["phase"]) == "returning"
    {
        let home = s(&trip["home"]).to_owned();
        let home_site = site(&world["regional_graph"], &home)
            .cloned()
            .unwrap_or(Value::Null);
        let person = s(&trip["person_id"]).to_owned();
        let leftover = i(&world["regional_graph"]["groups"][ix]["provisions"]);
        let available = home_owner(&world["society"], &home)
            == s(&world["society"]["people"][&person]["household_id"])
            && !["abandoned", "ruined"].contains(&s(&home_site["status"]));
        if available {
            crate::economy::food_support::record(
                &mut world["society"],
                &home,
                "returns",
                day,
                leftover,
            );
            if let Some(h) = world["regional_graph"]["sites"]
                .as_array_mut()
                .and_then(|a| a.iter_mut().find(|v| s(&v["id"]) == home))
            {
                h["food_reserve"] = json!(i(&h["food_reserve"]) + leftover);
                h["ledger_received"] = json!(i(&h["ledger_received"]) + leftover);
            }
            let gift =
                i(&world["regional_graph"]["groups"][ix]["provision_batches"][s(&trip["batch"])]);
            world["society"]["groups"][&id]["commerce"]["gifted"] =
                json!(i(&trip["gifted"]) + gift);
            world["regional_graph"]["groups"][ix]["provisions"] = json!(0);
            world["regional_graph"]["groups"][ix]["provision_batches"] = json!({});
            if i(&home_site["population"]) >= i(&home_site["housing_capacity"]) {
                world["regional_graph"]["groups"][ix]["status"] = json!("stranded");
                world["society"]["groups"][&id]["commerce"]["phase"] = json!("stranded");
            } else {
                if let Some(h) = world["regional_graph"]["sites"]
                    .as_array_mut()
                    .and_then(|a| a.iter_mut().find(|v| s(&v["id"]) == home))
                {
                    h["population"] = json!(i(&h["population"]) + 1);
                }
                world["society"]["people"][&person]["location"] = json!(home);
                world["regional_graph"]["groups"][ix]["population"] = json!(0);
                world["regional_graph"]["groups"][ix]["status"] = json!("dissolved");
                world["society"]["groups"][&id]["commerce"]["phase"] = json!("complete");
            }
        } else {
            world["regional_graph"]["groups"][ix]["status"] = json!("stranded");
            world["society"]["groups"][&id]["commerce"]["phase"] = json!("stranded");
        }
    }
    let receipt = crate::history::record(
        world,
        "group",
        "travel",
        &id,
        json!({"action_id":aid,"from":origin,"location":next,"route_index":idx,"destination":group["destination"],"population":group["population"]}),
        day,
        "merchant_delivery_journey",
        json!([]),
    );
    crate::actions::complete_action(&mut world["regional_graph"], &aid, receipt);
    let mut pair = [origin.clone(), next.clone()];
    pair.sort();
    let key = format!("{}|{}", pair[0], pair[1]);
    for channel in ["commerce", "all"] {
        if !world["regional_graph"]["day_work"]["traffic"][channel].is_object() {
            world["regional_graph"]["day_work"]["traffic"][channel] = json!({});
        }
        if world["regional_graph"]["day_work"]["traffic"][channel]
            .get(&key)
            .is_none()
        {
            world["regional_graph"]["day_work"]["traffic"][channel][&key] =
                json!({"population":0,"receipts":[]});
        }
        let traffic = &mut world["regional_graph"]["day_work"]["traffic"][channel][&key];
        traffic["population"] = json!(i(&traffic["population"]) + 1);
        traffic["receipts"]
            .as_array_mut()
            .map(|a| a.push(json!(format!("history/{receipt}"))));
    }
    Ok(())
}

pub fn prepare_caravan_roster(world: &mut Value) {
    if world["regional_graph"]["day_work"]["caravan_work"].is_object() {
        return;
    }
    let mut roster: Vec<String> = crate::util::array(&world["regional_graph"]["groups"])
        .iter()
        .filter(|g| s(&g["kind"]) == "caravan" && s(&g["status"]) != "dissolved")
        .map(|g| s(&g["id"]).to_owned())
        .collect();
    roster.sort();
    world["regional_graph"]["day_work"]["caravan_work"] =
        json!({"version":1,"index":0,"roster":roster});
}

/// Process one captured caravan entry. `false` means another roster item remains.
pub fn process_caravan_job(world: &mut Value, day: i64) -> Result<bool, String> {
    if i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Ok(true);
    }
    if world["society"]["commerce"].is_null() {
        if let Some(work) = world["regional_graph"]["day_work"].as_object_mut() {
            work.remove("caravan_work");
        }
        return Ok(true);
    }
    if !world["regional_graph"]["day_work"]["caravan_work"].is_object() {
        return Err("caravan_work cursor was not prepared".into());
    }
    let work = world["regional_graph"]["day_work"]["caravan_work"].clone();
    let roster = crate::util::array(&work["roster"]);
    let index = i(&work["index"]).max(0) as usize;
    if index >= roster.len() {
        world["regional_graph"]["day_work"]
            .as_object_mut()
            .unwrap()
            .remove("caravan_work");
        return Ok(true);
    }
    let id = s(&roster[index]).to_owned();
    advance_caravan_group(world, &id, day)?;
    world["regional_graph"]["day_work"]["caravan_work"]["index"] = json!(index + 1);
    if index + 1 >= roster.len() {
        world["regional_graph"]["day_work"]
            .as_object_mut()
            .unwrap()
            .remove("caravan_work");
        Ok(true)
    } else {
        Ok(false)
    }
}

pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if world["society"]["commerce"].is_null()
        || i(&world["regional_graph"]["simulation_day"]) != day - 1
    {
        return Ok(());
    }
    prepare_caravan_roster(world);
    while !process_caravan_job(world, day)? {}
    Ok(())
}

pub fn validate(state: &Value, graph: &Value) -> Vec<String> {
    let Some(c) = state.get("commerce") else {
        if crate::util::array(&graph["groups"])
            .iter()
            .any(|g| s(&g["kind"]) == "caravan")
            || state["people"].as_object().map_or(false, |ps| {
                ps.values().any(|p| p.get("merchant_purse").is_some())
            })
        {
            return vec!["Merchant has no commerce ledger".into()];
        }
        return vec![];
    };
    if !c.is_object()
        || ![1, 2, 3].contains(&i(&c["version"]))
        || !c["wallets"].is_object()
        || !c["orders"].is_object()
        || c["orders"].as_object().map_or(0, |m| m.len()) > ORDER_LIMIT
    {
        return vec!["Invalid commercial ledger".into()];
    }
    let travel_errors = crate::economy::travel::validate(state, graph);
    if !travel_errors.is_empty() {
        return travel_errors;
    }
    let route_errors = crate::economy::routes::validate(state, graph);
    if !route_errors.is_empty() {
        return route_errors;
    }
    if !crate::util::whole(&c["opening_coins"], 0, 100_000_000)
        || !crate::util::whole(&c["sequence"], 0, 100_000_000)
    {
        return vec!["Invalid regional currency opening".into()];
    }
    let mut opening_sum = 0;
    let mut cash = 0;
    let mut escrow = std::collections::BTreeMap::<String, i64>::new();
    for (owner, w) in c["wallets"].as_object().unwrap() {
        if s(&w["owner"]) != owner || !w["location"].is_string() || !w["source"].is_string() {
            return vec![format!("Invalid wallet {owner}")];
        }
        for k in ["opening", "coins", "received", "spent"] {
            if !crate::util::whole(&w[k], 0, 100_000_000) {
                return vec![format!("Invalid wallet {owner}")];
            }
        }
        opening_sum += i(&w["opening"]);
        cash += i(&w["coins"]);
    }
    for (id, o) in c["orders"].as_object().unwrap() {
        if s(&o["id"]) != id
            || !["open", "fulfilled", "expired", "cancelled"].contains(&s(&o["status"]))
            || c["wallets"].get(s(&o["buyer"])).is_none()
            || state["people"].get(s(&o["issuer_id"])).is_none()
            || [
                "site",
                "buyer",
                "issuer_id",
                "issuer_name",
                "action_id",
                "reason",
            ]
            .iter()
            .any(|k| o.get(k).is_none())
            || !crate::util::whole(&o["quantity"], 1, CAPACITY)
            || !crate::util::whole(&o["remaining"], 0, CAPACITY)
            || !crate::util::whole(&o["delivered"], 0, CAPACITY)
            || !crate::util::whole(&o["bid"], 2, 3)
            || !crate::util::whole(&o["escrow"], 0, 100_000_000)
            || !crate::util::whole(&o["paid"], 0, 100_000_000)
        {
            return vec![format!("Invalid food order {id}")];
        }
        if i(&o["remaining"]) + i(&o["delivered"]) != i(&o["quantity"]) {
            return vec![format!("Order {id} quantity is not conserved")];
        }
        if i(&o["paid"]) != i(&o["delivered"]) * i(&o["bid"])
            || (s(&o["status"]) == "open"
                && (i(&o["escrow"]) != i(&o["remaining"]) * i(&o["bid"])
                    || i(&o["closed_day"]) != -1))
            || (s(&o["status"]) != "open" && i(&o["escrow"]) != 0)
        {
            return vec![format!("Order {id} funding is not conserved")];
        }
        let buyer = s(&o["buyer"]).to_owned();
        *escrow.entry(buyer).or_default() += i(&o["escrow"]);
        cash += i(&o["escrow"]);
    }
    for (owner, w) in c["wallets"].as_object().unwrap() {
        if i(&w["coins"]) + escrow.get(owner).copied().unwrap_or(0)
            != i(&w["opening"]) + i(&w["received"]) - i(&w["spent"])
        {
            return vec![format!("Wallet {owner} is not conserved")];
        }
    }
    if let Some(people) = state["people"].as_object() {
        for person in people.values() {
            let p = person.get("merchant_purse");
            if p.is_none() {
                continue;
            }
            let p = p.unwrap();
            for k in ["opening", "coins", "received", "spent"] {
                if !crate::util::whole(&p[k], 0, 100_000_000) {
                    return vec!["Invalid merchant capital".into()];
                }
            }
            if i(&p["coins"]) != i(&p["opening"]) + i(&p["received"]) - i(&p["spent"]) {
                return vec!["Merchant capital is not conserved".into()];
            }
            opening_sum += i(&p["opening"]);
            cash += i(&p["coins"]);
        }
    }
    let public = public_cash(state);
    if public["valid"] != true {
        return vec!["Invalid public currency ledger".into()];
    }
    cash += i(&public["total"]);
    // Coins now carried by the adventurer remain part of regional currency.
    let Some(exported) = crate::textiles::exported(state, graph) else {
        return vec!["Invalid textile commission ledger".into()];
    };
    cash += exported;
    cash += i(&c["campaign_net"]);
    if opening_sum != i(&c["opening_coins"]) || cash != opening_sum {
        return vec!["Regional currency has been created or lost".into()];
    }
    for group in crate::util::array(&graph["groups"])
        .iter()
        .filter(|g| s(&g["kind"]) == "caravan")
    {
        let id = s(&group["id"]);
        let t = &state["groups"][id]["commerce"];
        if !t.is_object()
            || [
                "person_id",
                "seller",
                "ask",
                "home",
                "target",
                "order",
                "batch",
                "loaded",
                "delivered",
                "gifted",
                "eaten",
                "paid",
                "earned",
                "phase",
                "departed_day",
            ]
            .iter()
            .any(|k| t.get(k).is_none())
            || state["people"].get(s(&t["person_id"])).is_none()
            || !t["batch"].is_string()
            || !["outbound", "returning", "stranded", "complete", "lost"].contains(&s(&t["phase"]))
        {
            return vec![format!("Invalid merchant trip {id}")];
        }
        let cargo = i(&group["provision_batches"][s(&t["batch"])]);
        let lost = i(&t["spoilage"]["lost"]);
        let rations = crate::economy::routes::rations(t);
        if !crate::util::whole(&t["loaded"], 1, CAPACITY)
            || i(&t["loaded"])
                != cargo + i(&t["delivered"]) + i(&t["gifted"]) + i(&t["eaten"]) + lost
            || i(&t["paid"]) != (i(&t["loaded"]) + rations) * i(&t["ask"])
            || i(&t["earned"]) != i(&t["delivered"]) * i(&t["order"]["bid"])
            || s(&t["batch"]) != format!("10-cargo/{id}")
            || s(&group["source"]) != s(&t["home"])
            || s(&group["destination"]) != s(&t["home"])
        {
            return vec![format!(
                "Merchant shipment stock or funding is not conserved: {id}"
            )];
        }
        let total: i64 = crate::util::object(&group["provision_batches"])
            .into_iter()
            .flat_map(|m| m.values())
            .map(i)
            .sum();
        if total != i(&group["provisions"]) {
            return vec![format!("Merchant ration batches do not balance: {id}")];
        }
        if s(&group["status"]) != "dissolved"
            && (i(&group["population"]) != 1
                || state["people"][s(&t["person_id"])]["alive"] != true
                || s(&state["people"][s(&t["person_id"])]["location"]) != id)
        {
            return vec![format!("Merchant identity does not match caravan: {id}")];
        }
    }
    vec![]
}

/// Include institution treasuries in the source commerce currency invariant.
/// Public opening capital is zero; contributions transfer existing currency.
fn public_cash(state: &Value) -> Value {
    let Some(root) = state.get("institutions") else {
        return json!({"valid":true,"total":0});
    };
    if !root.is_object() {
        return json!({"valid":false,"total":0});
    }
    let Some(treasuries) = root.get("treasuries") else {
        return json!({"valid":true,"total":0});
    };
    let Some(rows) = treasuries.as_object() else {
        return json!({"valid":false,"total":0});
    };
    let mut total = 0;
    for wallet in rows.values() {
        if !wallet.is_object()
            || [
                "owner", "location", "opening", "coins", "escrow", "received", "spent",
            ]
            .iter()
            .any(|key| wallet.get(key).is_none())
            || ["opening", "coins", "escrow", "received", "spent"]
                .iter()
                .any(|key| !crate::util::whole(&wallet[key], 0, 100_000_000))
            || i(&wallet["opening"]) != 0
            || i(&wallet["coins"]) + i(&wallet["escrow"])
                != i(&wallet["received"]) - i(&wallet["spent"])
        {
            return json!({"valid":false,"total":0});
        }
        total += i(&wallet["coins"]) + i(&wallet["escrow"]);
    }
    json!({"valid":true,"total":total})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_contributions_remain_in_the_regional_currency_total() {
        let state = json!({"institutions":{"treasuries":{"polity/s":{"owner":"polity/s","location":"s","opening":0,"coins":1,"escrow":2,"received":3,"spent":0}}}});
        assert_eq!(public_cash(&state), json!({"valid":true,"total":3}));
        let invalid = json!({"institutions":{"treasuries":{"polity/s":{"owner":"polity/s","location":"s","opening":0,"coins":1,"escrow":2,"received":2,"spent":0}}}});
        assert_eq!(public_cash(&invalid), json!({"valid":false,"total":0}));
    }

    #[test]
    fn ruined_site_group_arrival_uses_a_separate_named_action() {
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":0,
                "groups":[{"id":"g","kind":"migrant","status":"traveling","location":"b","destination":"b","route":["a","b"],"route_index":1,"population":1,"created_day":0,"source":"a","provisions":3}],
                "sites":[{"id":"b","kind":"settlement","status":"ruined","condition":30,"frontier_claim":"","occupant_group":"","chunk":[1,0]}],
                "roads":[{"id":"r","from":"a","to":"b","condition":100}],"committed_actions":{}},
            "society":{"seed":7,"people":{"p":{"alive":true,"location":"g","born_day":-6000,"name":"P","weights":{"travel":100,"wait":0},"decision_counter":0}},"groups":{"g":{"name":"Travelers"}}},
            "setting_history":crate::history::empty("w")
        });
        commit_group_arrival(&mut world, "g", 1, "history/12").unwrap();
        assert_eq!(world["regional_graph"]["groups"][0]["status"], "settled");
        assert_eq!(world["regional_graph"]["sites"][0]["occupant_group"], "g");
        assert_eq!(
            world["regional_graph"]["committed_actions"]["w/regional/group-arrival/g/day/1"]
                .as_i64()
                .unwrap()
                > 0,
            true
        );
        let occupied = world["setting_history"]["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|event| event["kind"] == "occupied")
            .unwrap();
        assert_eq!(occupied["domain"], "ruin");
        assert_eq!(occupied["cause"], "history/12");
    }

    #[test]
    fn displaced_group_route_chooses_best_open_reachable_ruin() {
        let world = json!({
            "regional_graph":{"sites":[
                {"id":"home","kind":"settlement","status":"active"},
                {"id":"plain","kind":"settlement","status":"ruined","condition":50,"biomes":["grassland"],"elevation":0.4,"forage_capacity":72,"occupant_group":"","frontier_claim":""},
                {"id":"mountain","kind":"settlement","status":"ruined","condition":90,"biomes":["mountains"],"elevation":0.9,"forage_capacity":18,"occupant_group":"","frontier_claim":""}
            ],"roads":[
                {"from":"home","to":"plain","condition":80},
                {"from":"home","to":"mountain","condition":80}
            ],"groups":[]},
            "society":{}
        });
        let group = json!({"id":"g","kind":"displaced","location":"home","destination":"missing","raid_target":""});
        let plan = plan_mobile_group_route(&world, &group);
        assert_eq!(plan["destination"], "plain");
        assert_eq!(plan["route"], json!(["home", "plain"]));
    }

    #[test]
    fn mobile_survival_captures_the_opening_hungry_roster() {
        let mut world = json!({"regional_graph":{"day_work":{"version":15},"groups":[
            {"id":"g2","status":"traveling","created_day":3,"location":"s","population":2,"provisions":1},
            {"id":"g1","status":"dissolved","created_day":1,"location":"s","population":2,"provisions":0},
            {"id":"g3","status":"traveling","created_day":4,"location":"s","population":1,"provisions":0}
        ],"sites":[{"id":"s","forage_stock":7,"forage_last_day":2,"food_reserve":9,"status":"stable","occupant_group":""}]},"rust_execution":{}});
        prepare_mobile_survival_roster(&mut world, 4);
        assert_eq!(
            world["regional_graph"]["day_work"]["survival_work"]["roster"],
            json!(["g2"])
        );
        assert_eq!(
            world["regional_graph"]["day_work"]["survival_work"]["observations"]["g2"],
            json!({"location":"s","population":2,"provisions":1,"forage":7,"salvage":0,"forage_day":2})
        );
    }

    #[test]
    fn no_commerce_completes_the_cursor_but_a_stale_calendar_cannot_remove_it() {
        let mut world = json!({"society":{},"regional_graph":{"simulation_day":3,"day_work":{"day":4,"stage":12,"caravan_work":{"version":1,"index":0,"roster":[]}}}});
        let before = world.clone();
        assert!(process_caravan_job(&mut world, 5).unwrap());
        assert_eq!(world, before);
        assert!(process_caravan_job(&mut world, 4).unwrap());
        assert!(world["regional_graph"]["day_work"].get("caravan_work").is_none());
        assert_eq!(world["regional_graph"]["simulation_day"], 3);
        assert_eq!(world["regional_graph"]["day_work"]["stage"], 12);
    }

    #[test]
    fn caravan_work_cursor_advances_one_captured_merchant_per_call() {
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":3,"day_work":{"version":17,"day":4,"traffic":{"commerce":{},"scout":{},"all":{}},"caravan_work":{"version":1,"index":0,"roster":["c1","c2"]}},"groups":[
                {"id":"c1","kind":"caravan","status":"traveling","location":"s","route":["s","t"],"route_index":0,"last_step_day":3,"created_day":1,"population":1,"provisions":0,"provision_batches":{}},
                {"id":"c2","kind":"caravan","status":"traveling","location":"s","route":["s","t"],"route_index":0,"last_step_day":3,"created_day":1,"population":1,"provisions":0,"provision_batches":{}}
            ],"sites":[],"roads":[],"committed_actions":{}},
            "society":{"commerce":{"version":1},"groups":{"c1":{"commerce":{"batch":"cargo"}},"c2":{"commerce":{"batch":"cargo"}}}},
            "setting_history":crate::history::empty("w")
        });
        assert!(!process_caravan_job(&mut world, 4).unwrap());
        assert_eq!(
            world["regional_graph"]["day_work"]["caravan_work"]["index"],
            1
        );
        assert!(process_caravan_job(&mut world, 4).unwrap());
        assert!(world["regional_graph"]["day_work"]
            .get("caravan_work")
            .is_none());
    }

    #[test]
    fn mobile_survival_work_cursor_processes_each_frozen_member_once() {
        let empty_observation = json!({"location":"missing","population":1,"provisions":0,"forage":0,"salvage":0,"forage_day":-1});
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":3,"day_work":{"version":17,"day":4,"survival_work":{"version":1,"index":0,"roster":["g1","g2"],"observations":{"g1":empty_observation,"g2":empty_observation},"attempts":{}},"causes":{},"traffic":{"commerce":{},"scout":{},"all":{}}},"groups":[
                {"id":"g1","kind":"migrant","status":"traveling","location":"missing","created_day":1,"population":1,"provisions":0,"provision_batches":{}},
                {"id":"g2","kind":"migrant","status":"traveling","location":"missing","created_day":1,"population":1,"provisions":0,"provision_batches":{}}
            ],"sites":[],"roads":[],"committed_actions":{}},
            "society":{"people":{},"groups":{},"commerce":{}},
            "setting_history":crate::history::empty("w")
        });
        assert!(!process_mobile_survival_job(&mut world, 4).unwrap());
        assert_eq!(
            world["regional_graph"]["day_work"]["survival_work"]["index"],
            1
        );
        assert!(process_mobile_survival_job(&mut world, 4).unwrap());
        assert!(world["regional_graph"]["day_work"]
            .get("survival_work")
            .is_none());
    }

    #[test]
    fn resident_departures_dispatch_journeys_without_a_survival_cursor() {
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":9,"day_work":{"version":14},"sites":[],"roads":[],"groups":[]},
            "society":{"people":{},"groups":{},"decisions":{}},
            "setting_history":crate::history::empty("w")
        });
        assert!(process_mobile_survival_job(&mut world, 10).unwrap());
        assert!(world["regional_graph"]["day_work"]
            .get("survival_work")
            .is_none());
    }

    #[test]
    fn empty_survival_cursor_completes_and_dispatches_journeys() {
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":9,"day_work":{"version":15,"survival_work":{"version":1,"index":0,"roster":[],"observations":{},"attempts":{}}},"sites":[],"roads":[],"groups":[]},
            "society":{"people":{},"groups":{},"decisions":{}},
            "setting_history":crate::history::empty("w")
        });
        assert!(process_mobile_survival_job(&mut world, 10).unwrap());
        assert!(world["regional_graph"]["day_work"]
            .get("survival_work")
            .is_none());
    }

    #[test]
    fn declared_household_coins_are_finite_and_opening_is_counted() {
        let mut state = json!({"people":{"a":{"alive":true,"born_day":-20*365,"name":"Ada"},"b":{"alive":true,"born_day":-20*365,"name":"Ben"},"c":{"alive":true,"born_day":-10*365,"name":"Cal"}},"commerce":{"version":1,"wallets":{},"orders":{},"sequence":0,"opening_coins":0}});
        let party = json!({"id":"h","household_members":["a","b","c"],"settlement_id":"s"});
        initialize_household(&mut state, &party);
        assert_eq!(state["commerce"]["wallets"]["h"]["coins"], 100);
        assert_eq!(state["commerce"]["opening_coins"], 200);
        assert!(state["people"]["a"].get("merchant_purse").is_some());
        assert!(state["people"]["c"].get("merchant_purse").is_none());
    }

    #[test]
    fn market_order_escrow_and_recovery_refund_conserve_coin() {
        let mut world = json!({"regional_plan":{},"regional_graph":{"world":"w","simulation_day":0,"sites":[{"id":"s","kind":"settlement","name":"Home","status":"stable","population":4,"food_reserve":5,"housing_capacity":5,"stress_days":0,"chunk":[0,0]}],"roads":[{"id":"r","from":"s","to":"x","condition":100}],"groups":[]},"society":{"seed":1,"people":{"p":{"id":"p","name":"Ada","alive":true,"born_day":-20*365,"location":"s","household_id":"h","weights":{"work":100,"construction":100,"wait":0},"decision_counter":0}},"sites":{"s":{"name":"Home"}},"groups":{},"frontier":{"parties":{"h":{"id":"h","status":"established","settlement_id":"s"}}},"commerce":{"version":1,"wallets":{"h":{"owner":"h","location":"s","opening":100,"coins":100,"received":0,"spent":0,"source":"declared"}},"orders":{},"sequence":0,"opening_coins":100},"labor":{"day":0,"claims":{}},"decisions":{},"decision_order":[],"pending":{}}});
        let p = propose_order(
            &world["society"],
            &world["regional_graph"],
            &world["regional_graph"]["sites"][0],
            1,
        );
        assert_eq!(p["kind"], "commerce_order");
        let posted = commit_order(&mut world, &p).unwrap();
        assert_eq!(posted["committed"], true);
        let oid = s(&posted["order_id"]).to_owned();
        assert_eq!(world["society"]["commerce"]["wallets"]["h"]["coins"], 52);
        assert_eq!(
            i(&world["society"]["commerce"]["orders"][&oid]["escrow"]),
            48
        );
        assert!(validate(&world["society"], &world["regional_graph"]).is_empty());
        world["regional_graph"]["simulation_day"] = json!(1);
        world["regional_graph"]["sites"][0]["food_reserve"] = json!(240);
        run_order_stage(&mut world, 2).unwrap();
        assert_eq!(world["society"]["commerce"]["wallets"]["h"]["coins"], 100);
        assert_eq!(
            world["society"]["commerce"]["orders"][&oid]["status"],
            "cancelled"
        );
        assert!(validate(&world["society"], &world["regional_graph"]).is_empty());
    }

    #[test]
    fn named_merchant_departure_requires_a_fresh_profitable_notice_and_rations() {
        let state = json!({"people":{"m":{"id":"m","name":"Mira","alive":true,"born_day":-30*365,"location":"home","household_id":"h","weights":{"work":100},"merchant_purse":{"opening":100,"coins":100,"spent":0,"received":0},"knowledge":{"target":{"site_id":"target","observed_day":1,"market":{"id":"order/1","buyer":"buyer","remaining":16,"bid":3,"expires":30}}}},"helper":{"id":"helper","alive":true,"born_day":-25*365,"location":"home","household_id":"h","weights":{"work":100}},"buyer":{"id":"buyer","alive":true,"born_day":-25*365,"location":"target","household_id":"b"}},"commerce":{"version":1,"wallets":{"h":{"location":"home","coins":100},"b":{"location":"target","coins":100}},"orders":{}},"frontier":{"parties":{"h":{"status":"established","settlement_id":"home"},"b":{"status":"established","settlement_id":"target"}}}});
        let graph = json!({"world":"w","simulation_day":1,"sites":[{"id":"home","kind":"settlement","status":"stable","population":5,"food_reserve":1000,"controller":"","chunk":[0,0]},{"id":"target","kind":"settlement","status":"stable","population":4,"food_reserve":5,"controller":"","chunk":[1,0]}],"roads":[{"id":"r","from":"home","to":"target","condition":100}],"groups":[]});
        let proposal = propose_departure(&state, &graph, "m", "target", 2, &json!({"events":[]}));
        assert_eq!(proposal["kind"], "commerce_departure");
        assert_eq!(proposal["quantity"], 16);
        assert_eq!(proposal["eligible_workers"], json!(["m"]));
        assert!(expected_profit(&proposal) > 0);
        let mut stale = state.clone();
        stale["people"]["m"]["knowledge"]["target"]["market"]["expires"] = json!(4);
        assert_eq!(
            propose_departure(&stale, &graph, "m", "target", 2, &json!({"events":[]})),
            json!({})
        );
    }

    #[test]
    fn merchant_departure_uses_that_merchants_own_named_knowledge() {
        let mut state = json!({"people":{"m":{"id":"m","name":"Mira","alive":true,"born_day":-30*365,"location":"home","household_id":"h","weights":{"work":100},"merchant_purse":{"opening":100,"coins":100,"spent":0,"received":0}},"helper":{"id":"helper","alive":true,"born_day":-25*365,"location":"home","household_id":"h","weights":{"work":100},"knowledge":{"target":{"site_id":"target","observed_day":1,"market":{"id":"order/1","buyer":"buyer","remaining":16,"bid":3,"expires":30}}}},"buyer":{"id":"buyer","alive":true,"born_day":-25*365,"location":"target","household_id":"b"}},"commerce":{"version":1,"wallets":{"h":{"location":"home","coins":100},"b":{"location":"target","coins":100}},"orders":{}},"frontier":{"parties":{"h":{"status":"established","settlement_id":"home"},"b":{"status":"established","settlement_id":"target"}}}});
        let graph = json!({"world":"w","simulation_day":1,"sites":[{"id":"home","kind":"settlement","status":"stable","population":5,"food_reserve":1000,"controller":"","chunk":[0,0]},{"id":"target","kind":"settlement","status":"stable","population":4,"food_reserve":5,"controller":"","chunk":[1,0]}],"roads":[{"id":"r","from":"home","to":"target","condition":100}],"groups":[]});
        assert_eq!(
            propose_departure(&state, &graph, "m", "target", 2, &json!({"events":[]})),
            json!({})
        );
        state["people"]["m"]["knowledge"] = state["people"]["helper"]["knowledge"].clone();
        assert_eq!(
            propose_departure(&state, &graph, "m", "target", 2, &json!({"events":[]}))["kind"],
            "commerce_departure"
        );
        state["labor"] = json!({"day":2,"claims":{"helper":{"kind":"connection_survey"}}});
        assert_eq!(
            propose_departure(&state, &graph, "m", "target", 2, &json!({"events":[]})),
            json!({})
        );
    }

    #[test]
    fn refused_merchant_departure_is_nonfatal_and_leaves_only_the_action_lease() {
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":1,"sites":[{"id":"home","kind":"settlement","status":"stable","population":5,"food_reserve":1000,"controller":"","chunk":[0,0]},{"id":"target","kind":"settlement","status":"stable","population":4,"food_reserve":5,"controller":"","chunk":[1,0]}],"roads":[{"id":"r","from":"home","to":"target","condition":100}],"groups":[],"committed_actions":{}},
            "society":{"seed":1,"people":{"m":{"id":"m","name":"Mira","alive":true,"born_day":-30*365,"location":"home","household_id":"h","weights":{"work":100,"trade":0,"wait":100000},"merchant_purse":{"opening":100,"coins":100,"spent":0,"received":0},"knowledge":{"target":{"site_id":"target","observed_day":1,"market":{"id":"order/1","buyer":"buyer","remaining":16,"bid":3,"expires":30}}}},"helper":{"id":"helper","alive":true,"born_day":-25*365,"location":"home","household_id":"h","weights":{"work":100}},"buyer":{"id":"buyer","alive":true,"born_day":-25*365,"location":"target","household_id":"b"}},"commerce":{"version":1,"wallets":{"h":{"location":"home","coins":100},"b":{"location":"target","coins":100}},"orders":{}},"frontier":{"parties":{"h":{"status":"established","settlement_id":"home"},"b":{"status":"established","settlement_id":"target"}}},"decisions":{},"decision_order":[],"pending":{},"labor":{"day":-1,"claims":{},"actions":{}}},
            "setting_history":crate::history::empty("w")
        });
        let proposal = propose_departure(
            &world["society"],
            &world["regional_graph"],
            "m",
            "target",
            2,
            &world["setting_history"],
        );
        let action_id = s(&proposal["action_id"]).to_owned();
        let result = commit_departure(&mut world, &proposal).unwrap();
        assert_eq!(result["committed"], false);
        assert_eq!(result["reason"], "decision_declined");
        assert_eq!(
            world["regional_graph"]["groups"].as_array().unwrap().len(),
            0
        );
        assert_eq!(world["regional_graph"]["committed_actions"][action_id], 0);
    }

    #[test]
    fn refused_bandit_raid_is_nonfatal_and_preserves_food() {
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":1,"sites":[{"id":"target","kind":"settlement","status":"stable","population":1,"food_reserve":100,"ledger_transferred":0,"chunk":[0,0]}],"groups":[{"id":"bandits","kind":"bandit","status":"traveling","location":"target","raid_target":"target","population":1,"provisions":0,"provision_batches":{}}],"committed_actions":{}},
            "society":{"seed":1,"people":{"raider":{"id":"raider","name":"Rae","alive":true,"born_day":-30*365,"location":"bandits","weights":{"work":100,"wait":100000}}},"groups":{"bandits":{"name":"Bandits"}},"decisions":{},"decision_order":[],"pending":{},"labor":{"day":-1,"claims":{},"actions":{}}},
            "setting_history":crate::history::empty("w")
        });
        let proposal = propose_bandit_raid(
            &world["regional_graph"]["groups"][0],
            &world["regional_graph"]["sites"][0],
            1,
            2,
            "w",
            false,
        );
        assert_eq!(proposal["kind"], "bandit_food_raid");
        let result = commit_bandit_raid(&mut world, &proposal, false).unwrap();
        assert_eq!(result["committed"], false);
        assert_eq!(result["reason"], "decision_declined");
        assert_eq!(world["regional_graph"]["sites"][0]["food_reserve"], 100);
        assert_eq!(world["regional_graph"]["groups"][0]["provisions"], 0);
        let action_id = s(&proposal["action_id"]).to_owned();
        assert_eq!(world["regional_graph"]["committed_actions"][action_id], 0);
    }

    #[test]
    fn provision_proposal_and_commit_conserve_stock_and_record_batch_sources() {
        let mut world = json!({"regional_graph":{"world":"w","simulation_day":0,"sites":[{"id":"s","food_reserve":10,"ledger_transferred":0,"chunk":[0,0]}],"groups":[{"id":"g","kind":"bandit","status":"traveling","location":"s","population":1,"provisions":2,"provision_batches":{"old":2}}],"committed_actions":{}},"society":{"world":"w","seed":1,"people":{"p":{"id":"p","name":"Pax","alive":true,"born_day":-6000,"location":"g","weights":{"work":100000,"wait":0}},"q":{"id":"q","name":"Quin","alive":true,"born_day":-6000,"location":"g","weights":{"work":100000,"wait":0}}},"groups":{"g":{"name":"Bandits"}},"decisions":{},"decision_order":[],"pending":{}},"setting_history":crate::history::empty("w")});
        let proposal = propose_stock_to_group(
            &world["regional_graph"]["groups"][0],
            &world["regional_graph"]["sites"][0],
            0,
            1,
            "w",
            "bandit_supply",
            "food_reserve",
            "ledger_transferred",
            5,
            "camp/s",
            "group",
            "provisions_added",
            "g",
            &json!({"plan":"p"}),
        );
        assert_eq!(proposal["quantity"], 5);
        commit_stock_to_group(&mut world, &proposal).unwrap();
        assert_eq!(world["regional_graph"]["sites"][0]["food_reserve"], 5);
        assert_eq!(world["regional_graph"]["sites"][0]["ledger_transferred"], 5);
        assert_eq!(world["regional_graph"]["groups"][0]["provisions"], 7);
        assert_eq!(
            world["regional_graph"]["groups"][0]["provision_batches"]["camp/s"],
            5
        );

        world["regional_graph"]["simulation_day"] = json!(1);
        world["regional_graph"]["groups"][0]["provision_batches"]["a"] = json!(3);
        world["regional_graph"]["groups"][0]["provision_batches"]["z"] = json!(2);
        world["regional_graph"]["groups"][0]["provisions"] = json!(12);
        let meal = propose_group_provision_consumption(
            &world["regional_graph"]["groups"][0],
            1,
            2,
            "w",
            "daily",
            4,
            "survival",
        );
        let result = commit_group_provision_consumption(&mut world, &meal).unwrap();
        assert_eq!(result["sources"], json!({"a":3,"camp/s":1}));
        assert_eq!(world["regional_graph"]["groups"][0]["provisions"], 8);
        let total: i64 =
            crate::util::object(&world["regional_graph"]["groups"][0]["provision_batches"])
                .unwrap()
                .values()
                .map(crate::util::i)
                .sum();
        assert_eq!(total, 8);
    }

    #[test]
    fn group_meal_receipt_updates_named_political_food_evidence() {
        let mut world = json!({
            "regional_graph":{"world":"w","simulation_day":0,"groups":[{"id":"scout/home/1","kind":"scout","status":"traveling","location":"scout/home/1","population":1,"provisions":2,"provision_batches":{"scout allocation":2}}],"sites":[],"committed_actions":{}},
            "society":{"world":"w","seed":1,"people":{"p":{"id":"p","name":"Pax","alive":true,"born_day":-6000,"location":"scout/home/1","weights":{"work":100,"wait":0}}},"groups":{"scout/home/1":{"name":"Pax scouting party"}},"decisions":{},"decision_order":[],"pending":{},"labor":{"day":-1,"claims":{},"actions":{}}},
            "setting_history":crate::history::empty("w")
        });
        crate::residents::politics::initialize(&mut world["society"], 0);
        let meal = propose_group_provision_consumption(
            &world["regional_graph"]["groups"][0],
            0,
            1,
            "w",
            "daily",
            1,
            "scout_subsistence",
        );
        let result = commit_group_provision_consumption(&mut world, &meal).unwrap();
        assert_eq!(result["committed"], true);
        assert_eq!(
            world["society"]["people"]["p"]["politics"]["observations"]["food"]["day"],
            1
        );
        assert_eq!(
            world["society"]["people"]["p"]["politics"]["observations"]["food"]["received"],
            1.0
        );
        assert_eq!(
            world["society"]["people"]["p"]["politics"]["observations"]["food"]["cause"],
            format!("history/{}", result["receipt"].as_i64().unwrap())
        );
    }
}
