//! Frozen playable pages, with authoritative settlement of local campaign actions.
pub(crate) mod atlas;
pub(crate) mod armies;
pub(crate) mod charters;
pub(crate) mod districts;
pub(crate) mod plots;
pub(crate) mod recovery;
pub(crate) mod settlers;
pub(crate) mod frontier;
pub(crate) mod crossings;
mod expedition;
mod outdoors;
mod occupation;
pub mod requests;
use crate::{
    util::{array, i, s},
    Result,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

fn digest(v: &Value) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(v).unwrap()))
}
pub(crate) fn checkpoint(w: &Value) -> String {
    let g = &w["regional_graph"];
    // Stream borrowed records, avoiding another copy of the regional atlas.
    let mut hash = Sha256::new();
    serde_json::to_writer(
        &mut hash,
        &[
            &g["world"],
            &g["simulation_day"],
            &w["setting_history"]["sequence"],
            &w["regional_plan"]["seed"],
            &w["regional_plan"]["profile_id"],
            &g["roads"],
            &g["sites"],
            &w["industry"],
            &w["society"]["sites"],
            &w["society"]["people"],
            &w["infestations"]["packs"],
            &w["settlement_layouts"]["sites"],
            &w["society"]["commerce"],
            &w["adventure"],
        ],
    )
    .expect("JSON checkpoint fields");
    if let Some(hosts)=w.get("landmark_hosts") {
        serde_json::to_writer(&mut hash,hosts).expect("landmark occupations");
    }
    format!("{hash:x}", hash = hash.finalize())
}
fn site<'a>(w: &'a Value, id: &str) -> Option<&'a Value> {
    array(&w["regional_graph"]["sites"])
        .iter()
        .find(|v| v["kind"] == "settlement" && v["id"] == id)
}
fn score(v: &Value) -> i64 {
    let food = i(&v["food_reserve"]);
    let population = i(&v["population"]);
    20 * i(&v["condition"])
        + food.min(100)
        + population.min(50)
        + 100 * i64::from(v["food_ecology"]["water"] == true)
}
fn rating(w: &Value, v: &Value) -> i64 {
    let id = s(&v["id"]);
    let work = &w["society"]["works"]["sites"][id]["buildings"];
    let roads = array(&w["regional_graph"]["roads"])
        .iter()
        .filter(|row| (row["from"] == id || row["to"] == id) && i(&row["condition"]) > 0)
        .count() as i64;
    score(v)
        + 100 * roads.min(4)
        + 150 * i64::from(work.get("inn").is_some())
        + 80 * i64::from(work.get("workshop").is_some())
        + 60 * i64::from(w["industry"][id]["order"].is_object())
}
fn owner(w: &Value, id: &str) -> String {
    crate::economy::commerce::home_owner(&w["society"], id)
}
fn ledger(w: &Value) -> Value {
    w.get("adventure")
        .cloned()
        .unwrap_or_else(|| json!({"version":1,"ack":0,"estates":{},"relics":{},"net":0,"last":""}))
}
fn route<'a>(w: &'a Value, a: &str, b: &str) -> Option<&'a Value> {
    let links = array(&w["regional_graph"]["roads"]).iter().filter(|r| {
        i(&r["condition"]) > 0
            && ((r["from"] == a && r["to"] == b) || (r["from"] == b && r["to"] == a))
    });
    // Preserve the original trail selection for campaigns without crossings.
    if !links.clone().any(|r| crossings::benefits(w, r)) {
        return links.max_by_key(|r| i(&r["condition"]));
    }
    let policy = crate::economy::travel::policy(&w["regional_plan"], 0, false);
    links.min_by_key(|r| crate::projection::road_quote(w, r, &policy).rank())
}
fn trail(w: &Value, r: &Value, a: &str) -> Value {
    let mut path = array(&r["path"]).to_vec();
    if r["from"] != a {
        path.reverse();
    }
    let p = &w["regional_plan"];
    let stride = i(&p["chunk_grid"][0]) * 2;
    let terrain:Vec<_>=path.iter().map(|q|{
        let cell=&p["cells"][((i(&q[1])*stride+i(&q[0]))*2) as usize];
        json!({"chunk":q,"biome":cell["biome"],"river":!s(&cell["river"]).is_empty() || !s(&cell["lake"]).is_empty()})
    }).collect();
    json!({"id":r["id"],"path":terrain,"crossings":r["crossings"],"condition":r["condition"]})
}
fn offer(w: &Value, a: &str, b: &str, bridged: bool) -> Option<Value> {
    if site(w, a)?["population"] == 0 || site(w, b)?["population"] == 0 {
        return None;
    }
    let src = &w["industry"][a];
    let dst = &w["industry"][b];
    let (item, _) = src["stock"]
        .as_object()?
        .iter()
        // Cover shortages first. Reliable bridge links can also replenish a
        // final unit when the shipper can retain two after delivery.
        .filter(|(k, v)| {
            let stock = i(&dst["stock"][k]["quantity"]);
            let available = i(&v["quantity"]);
            (available >= 2 && stock == 0) || (bridged && available >= 3 && stock == 1)
        })
        .max_by_key(|(k, _)| {
            (
                i(&dst["stock"][k]["quantity"]) == 0,
                dst["order"]["product"] == k.as_str(),
                i(&dst["prices"][k]),
            )
        })?;
    let mut contract = json!({"item":item,"reward":reward(w,b),"to":b});
    if bridged {
        contract["bridge"] = json!(true);
    }
    Some(contract)
}
fn reward(w: &Value, id: &str) -> i64 {
    let o = owner(w, id);
    if !o.is_empty() && i(&w["society"]["commerce"]["wallets"][&o]["coins"]) >= 4 {
        4
    } else {
        0
    }
}
fn describe(w: &Value, v: &Value, bundle: &mut Value) {
    let id = s(&v["id"]);
    let day = i(&w["regional_graph"]["simulation_day"]);
    let hunters: BTreeSet<_> = array(&bundle["infestations"]["packs"])
        .iter()
        .filter_map(|p| p["last_hunt"]["hunter"].as_str())
        .collect();
    let residents: Vec<_> = crate::residents::members_in_state(&w["society"], id)
        .iter()
        .filter_map(|pid| {
            let p = &w["society"]["people"][pid];
            if day - i(&p["born_day"]) < 16 * 365 || p["alive"] != true {
                return None;
            }
            // Recorded participation supplies evidence of a novice hunter
            // even in runs without an explicit tactical proficiency.
            let mut skills = p["skills"].clone();
            if hunters.contains(pid.as_str()) && i(&skills["hunting"]) < 1 {
                crate::util::ensure_object(&mut skills).insert("hunting".into(), json!(1));
            }
            Some(json!({"id":pid,"household":p["household_id"],"name":p["name"],
                "skills":skills,"race":p["race"]}))
        })
        .take(24)
        .collect();
    let water = v["food_ecology"]["water"] == true;
    let payer = owner(w, id);
    bundle["adventure"] = json!({"wild":outdoors::neighbors(w,v),"score":rating(w,v),"water":water,"residents":residents,
        "plot":array(&w["settlement_layouts"]["sites"][id]["map"]["plots"]).iter().find(|p|p["kind"]=="field"),
        "landlord":payer,"funds":i(&w["society"]["commerce"]["wallets"][&payer]["coins"]),
        "trees":i(&w["society"]["sites"][id]["standing_timber"]),"timber":i(&w["society"]["sites"][id]["timber"]),"order":w["industry"][id]["order"],"food":v["food_reserve"],
        "risk":if i(&v["population"])==0 {"Deserted"} else if !water {"Check water supply"} else if i(&v["food_reserve"])<i(&v["population"]) {"Food shortage"} else {"Provisioned"}});
}
pub fn export(w: &Value, start: &str) -> Result<Value> {
    let g = &w["regional_graph"];
    let day = i(&g["simulation_day"]);
    let mut options: Vec<_> = array(&g["sites"])
        .iter()
        .filter(|v| v["kind"] == "settlement" && i(&v["population"]) > 0)
        .collect();
    if start == "auto" {
        options.sort_by_cached_key(|v| (std::cmp::Reverse(rating(w, v)), s(&v["id"])));
    }
    let selected = if start == "auto" {
        s(&options.first().ok_or("No inhabited start")?["id"])
    } else {
        start
    };
    let mut page = crate::projection::export_layout(w, selected, true, true)?;
    outdoors::footpath(w, &mut page, selected)?;
    let mut boundary = BTreeSet::new();
    for r in array(&g["roads"]).iter().filter(|v| i(&v["condition"]) > 0) {
        for (a, b) in [("from", "to"), ("to", "from")] {
            if page["settlements"].get(s(&r[a])).is_some()
                && page["settlements"].get(s(&r[b])).is_none()
                && site(w, s(&r[b])).is_some()
            {
                boundary.insert((s(&r[a]), s(&r[b])));
            }
        }
    }
    for (id, bundle) in page["settlements"].as_object_mut().unwrap() {
        describe(w, site(w, id).ok_or("Missing settlement")?, bundle);
    }
    page["atlas"] = atlas::project(w, &page["settlements"])?;
    for road in page["roads"].as_array_mut().unwrap() {
        if road["trail"]["mode"] == "foot" {
            continue;
        }
        let a = s(&road["from"]).to_owned();
        let b = s(&road["to"]).to_owned();
        let link = route(w, &a, &b).ok_or("Missing physical road")?;
        road["trail"] = trail(w, link, &a);
        road["offers"] = json!({});
        let bridged = road.get("bridge").is_some();
        for (src, dst) in [(&a, &b), (&b, &a)] {
            if let Some(contract) = offer(w, src, dst, bridged) {
                road["offers"][src] = contract;
            }
        }
    }
    let mut book = ledger(w);
    book["schema"] = json!("teros_adventure_v1");
    book["origin"] = json!({"seed":w["regional_plan"]["seed"],"profile":w["regional_plan"]["profile_id"],"sequence":w["setting_history"]["sequence"]});
    book["events"] = json!([]);
    book["trail"] = json!({});
    book["revision"] = json!(checkpoint(w));
    book["world"] = g["world"].clone();
    book["day"] = json!(day);
    book["boundary"] = json!(boundary);
    book["content"] = json!(digest(&json!([
        include_str!("../data/textiles.json"),
        include_str!("../data/infestations.json")
    ])));
    page["campaign"] = book;
    if serde_json::to_vec(&page).map_err(|e| e.to_string())?.len() > 32 * 1024 * 1024 {
        return Err("Atlas page exceeds 32 MiB. Export a smaller region or compact the expedition archive.".into());
    }
    Ok(page)
}

fn transfer(w: &mut Value, book: &mut Value, id: &str, amount: i64) -> Result<()> {
    let h = owner(w, id);
    let wallet = &mut w["society"]["commerce"]["wallets"][&h];
    if h.is_empty() || !wallet.is_object() || i(&wallet["coins"]) < amount {
        return Err("No funded local household".into());
    }
    let key = if amount > 0 { "spent" } else { "received" };
    wallet["coins"] = json!(i(&wallet["coins"]) - amount);
    wallet[key] = json!(i(&wallet[key]) + amount.abs());
    book["net"] = json!(i(&book["net"]) + amount);
    w["society"]["commerce"]["campaign_net"] = book["net"].clone();
    Ok(())
}
fn action(w: &mut Value, book: &mut Value, event: &Value) -> Result<()> {
    let id = s(&event["site"]);
    let g = site(w, id).ok_or("Unknown site")?;
    let day = i(&w["regional_graph"]["simulation_day"]);
    match s(&event["action"]) {
        "district_trade" => districts::trade(w, book, event)?,
        "woodcut" => {
            let site = &w["society"]["sites"][id];
            if i(&site["standing_timber"]) < 1 || book["worked"][id] == day {
                return Err("No available timber work today".into());
            }
            transfer(w, book, id, 5)?;
            let site = &mut w["society"]["sites"][id];
            for (key, change) in [
                ("standing_timber", -1),
                ("standing_timber_gathered", 1),
                ("timber", 1),
            ] {
                site[key] = json!(i(&site[key]) + change);
            }
            book["worked"][id] = json!(day);
        }
        "consign" => {
            if i(&g["population"]) <= 0 {
                return Err("No workshop in an empty settlement".into());
            }
            crate::industry::field::consign(w, event, day)?;
        }
        "delivery" => {
            let from = s(&event["from"]);
            let item = s(&event["item"]);
            // Recompute from the committed world, never from client road metadata.
            let link = route(w, from, id).ok_or("Shipment no longer available")?;
            let contract = offer(w, from, id, crossings::benefits(w, link))
                .ok_or("Shipment no longer available")?;
            if from == id
                || contract["item"] != item
                || i(&event["reward"]) != i(&contract["reward"])
            {
                return Err("Shipment no longer available".into());
            }
            if i(&event["reward"]) > 0 {
                transfer(w, book, id, i(&contract["reward"]))?;
            }
            crate::industry::deliver(w, from, id, item, day)?;
        }
        "recover" => {
            let item = s(&event["item"]);
            if !matches!(s(&g["status"]), "abandoned" | "ruined")
                || book["relics"].get(item).is_some()
            {
                return Err("Relic already claimed or still held".into());
            }
            if !array(&w["settlement_layouts"]["sites"][id]["map"]["ruins"])
                .iter()
                .any(|p| p["reclaimed"] == false)
            {
                return Err("These ruins have already been reclaimed".into());
            }
            let relic = array(&w["settlement_layouts"]["sites"][id]["artifacts"])
                .iter()
                .find(|a| a["id"] == item)
                .ok_or("Unknown relic")?;
            book["relics"][item] = json!({"site":id,"day":day,"object":relic});
        }
        "memorial" => {
            let item = s(&event["item"]);
            if book["relics"][item]["site"] != id || book["relics"][item].get("memorial").is_some()
            {
                return Err("Missing recovered object".into());
            }
            book["relics"][item]["memorial"] = json!(day);
        }
        "collect" => {
            let e = &mut book["estates"][id];
            if i(&e["until"]) <= day || e["lost"] == true || i(&e["grain"]) < 1 {
                return Err("Empty storehouse".into());
            }
            e["grain"] = json!(i(&e["grain"]) - 1);
        }
        "lease" | "buy" => {
            let permanent = event["action"] == "buy";
            if i(&g["population"]) < 1 || i(&book["estates"][id]["until"]) > day {
                return Err("Property unavailable".into());
            }
            let plot = array(&w["settlement_layouts"]["sites"][id]["map"]["plots"])
                .iter()
                .find(|p| p["kind"] == "field")
                .ok_or("No recorded field available")?
                .clone();
            let landlord = owner(w, id);
            transfer(w, book, id, if permanent { -20 } else { -3 })?;
            book["estates"][id] = json!({"plot":plot,"until":if permanent{1000001}else{day+7},"owner":landlord,"built":false,"grain":0,"worker":"","paid":0,"lost":false});
        }
        "build" | "hire" => {
            let estate = &book["estates"][id];
            if i(&estate["until"]) <= day || estate["lost"] == true {
                return Err("No active plot".into());
            }
            if event["action"] == "build" {
                if estate["built"] == true || i(&w["society"]["sites"][id]["timber"]) < 1 {
                    return Err("Need one town timber".into());
                }
                transfer(w, book, id, -2)?;
                let stock = &mut w["society"]["sites"][id]["timber"];
                *stock = json!(i(stock) - 1);
                book["estates"][id]["built"] = json!(true);
            } else {
                let worker = s(&event["worker"]);
                let person = &w["society"]["people"][worker];
                if estate["built"] != true
                    || i(&estate["paid"]) > day
                    || person["alive"] != true
                    || person["location"] != id
                    || day - i(&person["born_day"]) < 5840
                    || person["household_id"] != estate["owner"]
                {
                    return Err("Worker unavailable".into());
                }
                transfer(w, book, id, -5)?;
                book["estates"][id]["worker"] = json!(worker);
                book["estates"][id]["paid"] = json!(day + 5);
            }
        }
        _ => return Err("Unknown adventure action".into()),
    }
    Ok(())
}
pub(crate) fn apply(w: &mut Value, save: &Value, revision: &str) -> Result<bool> {
    let Some(request) = save["playable_region"].get("campaign") else {
        return Ok(false);
    };
    let mut book = ledger(w);
    let events = request["events"].as_array().ok_or("Missing event list")?;
    if request["version"] != 1
        || request["schema"] != "teros_adventure_v1"
        || request["ack"]
            .as_f64()
            .is_none_or(|x| x < 0. || x.fract() != 0.)
        || (!events.is_empty() && s(&request["batch"]).len() != 64)
        || request["world"] != w["regional_graph"]["world"]
        || events.len() > 256
    {
        return Err("Wrong campaign or event limit".into());
    }
    if !request["trail"].as_object().is_some_and(|v| v.is_empty())
        || request.get("cargo").is_some()
        || request.get("room").is_some()
        || request["ow"].get("poi_level").is_some()
        || request["ow"].get("army_battle").is_some()
    {
        return Err(
            "Finish the encounter, return to the surface and settle or release cargo before syncing"
                .into(),
        );
    }
    let receipt = if request.get("ow").is_some() {
        // Event-free local changes (including kills recorded on suspended
        // floors) must not share a receipt with an earlier expedition.
        let mut hash = Sha256::new();
        serde_json::to_writer(&mut hash, save).expect("JSON expedition");
        format!("{:x}", hash.finalize())
    } else {
        digest(&json!([request["revision"], i(&request["ack"]), events]))
    };
    if book["last"] == receipt {
        return Ok(true);
    }
    if request["revision"] != revision || i(&request["ack"]) != i(&book["ack"]) {
        return Err("Stale campaign. Restore its checkpoint or refresh first".into());
    }
    crate::industry::field::check_consignments(&book["ow"], &request["ow"], events)?;
    let mut landmarks = None;
    for event in events {
        if event["seq"].as_f64() != Some((i(&book["ack"]) + 1) as f64) {
            return Err("Out of sequence campaign event".into());
        }
        if event["action"] == "request" {
            requests::act(w, &mut book, event, &request["ow"], &mut landmarks)?;
        } else {
            action(w, &mut book, event)?;
        }
        book["ack"] = json!(i(&event["seq"]));
    }
    expedition::settle(w, &mut book, request)?;
    book["last"] = json!(receipt);
    book["parent"] = request["revision"].clone();
    book["confirmed"] = request["batch"].clone();
    w["adventure"] = book;
    requests::refresh(w, i(&w["regional_graph"]["simulation_day"]));
    Ok(true)
}

pub(crate) fn daily(w: &mut Value, day: i64) -> Result<()> {
    charters::daily(w, day)?;
    recovery::daily(w, day)?;
    frontier::census(w,day);
    occupation::weekly(w,day);
    if w.get("adventure").is_none() {
        return Ok(());
    }
    requests::refresh(w, day);
    let mut estates = w["adventure"]["estates"].take();
    if let Some(rows) = estates.as_object_mut() {
        for (id, e) in rows {
            let Some(v) = site(w, id) else { continue };
            if i(&v["population"]) == 0
                || !array(&w["settlement_layouts"]["sites"][id]["map"]["plots"])
                    .iter()
                    .any(|p| p["bounds"] == e["plot"]["bounds"] && p["kind"] == "field")
            {
                e["lost"] = json!(true);
            }
            if e["owner"] != owner(w, id) && !owner(w, id).is_empty() {
                e["owner"] = json!(owner(w, id));
                e["worker"] = json!("");
                e["paid"] = json!(0);
            }
            if e["lost"] == true || day > i(&e["until"]) || day > i(&e["paid"]) {
                continue;
            }
            let p = &w["society"]["people"][s(&e["worker"])];
            if p["alive"] != true || p["location"] != *id {
                e["worker"] = json!("");
                e["paid"] = json!(0);
                continue;
            }
            if day % 2 == 0 && i(&v["food_reserve"]) > i(&v["population"]) && i(&e["grain"]) < 10 {
                let worker = s(&e["worker"]).to_owned();
                if !crate::residents::reserve_labor_in_state(
                    &mut w["society"],
                    day,
                    &format!("adventure/{id}/storehouse/{day}"),
                    "storehouse",
                    id,
                    &[worker],
                ) {
                    continue;
                }
                // Every fifth collected unit stays in the public reserve as the plot tithe.
                e["workdays"] = json!(i(&e["workdays"]) + 1);
                if i(&e["workdays"]) % 5 == 0 {
                    e["tithe"] = json!(i(&e["tithe"]) + 1);
                    continue;
                }
                let v = w["regional_graph"]["sites"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|v| v["id"] == *id)
                    .unwrap();
                v["food_reserve"] = json!(i(&v["food_reserve"]) - 1);
                e["grain"] = json!(i(&e["grain"]) + 1);
            }
        }
    }
    w["adventure"]["estates"] = estates;
    Ok(())
}

pub(crate) fn errors(w: &Value) -> Vec<String> {
    if !charters::valid(w) { return vec!["Invalid frontier charter ledger".into()]; }
    let Some(book) = w.get("adventure") else {
        return if i(&w["society"]["commerce"]["campaign_net"]) != 0 {
            vec!["Missing adventure ledger".into()]
        } else {
            vec![]
        };
    };
    let mut errors = vec![];
    if crate::industry::field::check_consignments(&book["ow"], &book["ow"], &[]).is_err()
        || !expedition::saved(w, book)
        || book["version"] != 1
        || book["ack"].as_u64().is_none()
        || !book["relics"].is_object()
        || !book["estates"].is_object()
        || s(&book["last"]).len() != 64
        || s(&book["parent"]).len() != 64
        || book["net"].as_i64().is_none()
        || i(&book["net"]) != i(&w["society"]["commerce"]["campaign_net"])
    {
        errors.push("Invalid adventure checkpoint".into());
    }
    for (id, e) in book["estates"].as_object().into_iter().flatten() {
        if site(w, id).is_none()
            || s(&e["owner"]).is_empty()
            || array(&e["plot"]["bounds"]).len() != 4
            || !e["built"].is_boolean()
            || !e["lost"].is_boolean()
            || !matches!(e["grain"].as_u64(), Some(0..=10))
            || !matches!(e["until"].as_u64(), Some(1..=1000007))
        {
            errors.push("Invalid adventure property".into());
        }
    }
    for (id, r) in book["relics"].as_object().into_iter().flatten() {
        if r["object"]["id"] != *id || site(w, s(&r["site"])).is_none() {
            errors.push("Unknown adventure relic".into());
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge_quotes_and_low_stock_offers_require_a_real_open_link() {
        let (a, b) = ("settlement/0/10", "settlement/2/2");
        let mut w = json!({"regional_graph":{"chunk_grid":[32,16],"sites":[
            {"kind":"settlement","id":a,"chunk":[0,10],"population":4},
            {"kind":"settlement","id":b,"chunk":[2,2],"population":4}],
            "roads":[{"id":"road/a","from":a,"to":b,"condition":100,
                "path":[[0,10],[0,9],[0,8],[0,7],[0,6],[0,5],[1,5],[1,4],[1,3],[2,3],[2,2]]}]},
            "industry":{(a):{"stock":{"oak_log":{"quantity":3}}},
                (b):{"stock":{"oak_log":{"quantity":1}}}}});
        let quote = |w: &Value, policy: Value| {
            let link = route(w, b, a).unwrap();
            crate::projection::road_quote(w, link, &policy).export(a, b)
        };
        assert_eq!(quote(&w, json!({})), json!({"from":a,"to":b,"days":7}));
        assert!(offer(&w, a, b, false).is_none());
        let forged = json!({"action":"delivery","site":b,"from":a,"item":"oak_log","reward":0,"bridge":true});
        assert_eq!(
            action(&mut w, &mut json!({}), &forged).unwrap_err(),
            "Shipment no longer available"
        );

        w["adventure"]["ow"]["bridges"][a] = json!([
            {"start":[62,11],"length":8,"axis":"y","kit":"guild:rope_bridge"}]);
        assert_eq!(
            quote(&w, json!({})),
            json!({"from":a,"to":b,"days":6,
            "bridge":{"base_days":7,"saved_days":1}})
        );
        let short = quote(
            &w,
            json!({"model":"metric","speed_m_day":24000,"cell_m":[1,1]}),
        );
        assert_eq!(short["days"], 1);
        assert_eq!(short["bridge"]["saved_days"], 0);
        assert_eq!(
            offer(&w, a, b, true).unwrap(),
            json!({"item":"oak_log","reward":0,"to":b,"bridge":true})
        );
        w["industry"][a]["stock"]["oak_log"]["quantity"] = json!(2);
        assert!(offer(&w, a, b, true).is_none());
        w["industry"][a]["stock"]["oak_log"]["quantity"] = json!(3);
        w["industry"][a]["stock"]["stone"]["quantity"] = json!(2);
        assert_eq!(offer(&w, a, b, true).unwrap()["item"], "stone");
        assert_eq!(
            offer(&w, a, b, false).unwrap(),
            json!({"item":"stone","reward":0,"to":b})
        );
        w["regional_graph"]["roads"][0]["condition"] = json!(0);
        assert!(route(&w, a, b).is_none());
    }

    fn fixture() -> Value {
        json!({"regional_graph":{"world":"demo","simulation_day":32,"sites":[
           {"id":"s","kind":"settlement","status":"ruined","population":0}]},
           "settlement_layouts":{"sites":{"s":{"map":{"ruins":[{"reclaimed":false}]},"artifacts":[{"id":"a","value":90}]}}},
           "society":{"sites":{},"commerce":{}}})
    }
    fn request(w: &Value, events: Value) -> Value {
        json!({"kind":"teros_save","format_version":1,"playable_region":{"campaign":{
            "version":1,"schema":"teros_adventure_v1","ack":0,"world":"demo","revision":checkpoint(w),
            "events":events,"trail":{},"batch":"a".repeat(64)}}})
    }
    #[test]
    fn a_donated_goblin_supplies_a_single_head_and_body() {
        let mut w = fixture();
        w["regional_graph"]["sites"][0]["population"] = json!(3);
        w["regional_graph"]["sites"][0]["status"] = json!("active");
        let mut save = request(
            &w,
            json!([
                {"seq":1,"action":"consign","site":"s","specimen":"123456789abcdef0123456789abcdef0","item":"guild:goblin_fang"},
                {"seq":2,"action":"consign","site":"s","specimen":"123456789abcdef0123456789abcdef0","item":"guild:goblin_sinew"}
            ]),
        );
        save["playable_region"]["campaign"]["ow"] = json!({
            "mode":"legacy","branch":"a".repeat(32),"generation":1,
            "harvested":{"123456789abcdef0123456789abcdef0":3},
            "harvest_records":{"123456789abcdef0123456789abcdef0":{"species":"goblin","head":"guild:goblin_fang","body":"guild:goblin_sinew"}},
            "consignments":{"123456789abcdef0123456789abcdef0":{"head":"guild:goblin_fang","body":"guild:goblin_sinew"}}
        });
        let apply = crate::infestations::player::apply;
        let mut bad = save.clone();
        bad["playable_region"]["campaign"]["ow"]["harvested"]["123456789abcdef0123456789abcdef0"] = json!(2);
        assert!(apply(&mut w, &bad).is_err());
        bad = save.clone();
        bad["playable_region"]["campaign"]["ow"]["harvest_records"]["123456789abcdef0123456789abcdef0"]["species"] = json!("rat");
        assert!(apply(&mut w, &bad).is_err());
        apply(&mut w, &save).unwrap();
        let after = w.clone();
        apply(&mut w, &save).unwrap();
        assert_eq!(after, w);
        for part in ["goblin_fang", "goblin_sinew"] {
            assert_eq!(w["industry"]["s"]["stock"][part]["quantity"], 1);
        }
        assert!(errors(&w).is_empty());
        let book = &mut save["playable_region"]["campaign"];
        book["revision"] = json!(checkpoint(&w));
        book["ack"] = json!(2);
        book["events"] = json!([{"seq":3,"action":"consign","site":"s","specimen":"123456789abcdef0123456789abcdef0","item":"guild:goblin_mask"}]);
        assert!(apply(&mut w, &save).is_err());
        save["playable_region"]["campaign"]["events"] = json!([]);
        save["playable_region"]["campaign"]["ow"]["consignments"] = json!({});
        assert!(apply(&mut w, &save).is_err());
        assert_eq!(after, w);
    }
    #[test]
    fn recover_once_and_replay() {
        let mut w = fixture();
        let save = request(
            &w,
            json!([{"seq":1,"item":"a","action":"recover","site":"s"},
                                   {"seq":2,"item":"a","action":"memorial","site":"s"}]),
        );
        crate::infestations::player::apply(&mut w, &save).unwrap();
        let first = w.clone();
        crate::infestations::player::apply(&mut w, &save).unwrap();
        assert_eq!(w, first);
        assert_eq!(w["adventure"]["relics"]["a"]["object"]["value"], 90);
        assert_eq!(w["adventure"]["ack"], 2);
        assert!(errors(&w).is_empty());
    }
    #[test]
    fn stale_and_partial_orders_are_atomic() {
        let mut w = fixture();
        let save = request(
            &w,
            json!([{"seq":1,"item":"a","action":"recover","site":"s"},
                                    {"seq":2,"item":"a","action":"recover","site":"s"}]),
        );
        let first = w.clone();
        assert!(crate::infestations::player::apply(&mut w, &save).is_err());
        assert_eq!(w, first);
        let wrong = request(&w, json!([]));
        w["regional_graph"]["simulation_day"] = json!(33);
        assert!(crate::infestations::player::apply(&mut w, &wrong).is_err());
    }
}
