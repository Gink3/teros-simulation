//! Selected breeding lines at inhabited settlements. Capturing a founding
//! pair transfers two living animals from the actual local cohort. A keeper
//! must then sustain two captive-born generations to establish a domestic line.
mod management;
use crate::util::{array, i, s, whole};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn add(h: &mut Value, key: &str, n: i64) {
    h[key] = json!(i(&h[key]) + n);
}

pub fn collect(state: &mut Value, id: &str, need: i64, day: i64) -> i64 {
    let h = &state["husbandry"]["sites"][id];
    let n = need.min(i(&h["food"]));
    if n <= 0 || day < i(&h["last_collection"]) {
        return 0;
    }
    let h = &mut state["husbandry"]["sites"][id];
    add(h, "food", -n);
    add(h, "collected", n);
    h["last_collection"] = json!(day);
    n
}

pub fn manure(state: &mut Value, id: &str, need: i64) -> i64 {
    let n = need.min(i(&state["husbandry"]["sites"][id]["manure"]));
    if n <= 0 {
        return 0;
    }
    let h = &mut state["husbandry"]["sites"][id];
    add(h, "manure", -n);
    add(h, "manure_used", n);
    n
}

// Days from mating to first delivery, then time to breeding maturity.
// A cohort represents breeding pairs and dependants rather than individuals.
fn cycle(species: &str) -> Option<(i64, i64, &'static str)> {
    match species {
        "waterfowl" => Some((30, 150, "eggs")),
        "boar" => Some((115, 210, "pork")),
        "caribou" | "deer" => Some((220, 540, "milk")),
        _ => None,
    }
}

fn keeper(w: &mut Value, id: &str, day: i64, preferred: &str) -> Option<String> {
    let kind = "animal_husbandry";
    let state = &mut w["society"];
    let worker = crate::residents::available_workers_in_state(state, id, day, kind)
        .into_iter()
        .max_by_key(|p| (p == preferred, i(&state["people"][p]["skills"]["farming"])))?;
    let action = format!("husbandry/{id}/{day}");
    crate::residents::reserve_labor_in_state(
        state,
        day,
        &action,
        kind,
        id,
        std::slice::from_ref(&worker),
    )
    .then_some(worker)
}

fn capture(w: &mut Value, site: usize, day: i64) -> Option<Value> {
    let town = &w["regional_graph"]["sites"][site];
    let id = s(&town["id"]).to_owned();
    if i(&town["population"]) <= 0
        || i(&town["food_reserve"]) < i(&town["population"])
        || i(&town["forage_stock"]) < 2
    {
        return None;
    }
    let idx = array(&w["regional_wildlife"]["cohorts"])
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            i(&c["population"]) >= 4
                && c["chunk"] == town["chunk"]
                && cycle(s(&c["species"])).is_some()
        })
        .min_by_key(|(_, c)| cycle(s(&c["species"])).unwrap().0)?
        .0;
    let worker = keeper(w, &id, day, "")?;
    let c = &mut w["regional_wildlife"]["cohorts"][idx];
    add(c, "population", -2);
    add(c, "captured", 2);
    let (gestation, _, product) = cycle(s(&c["species"]))?;
    Some(
        json!({"species":c["species"],"source":c["id"],"capture_chunk":c["chunk"],"capture_day":day,
      "founder":worker,"keeper":worker,"wild_captures":2,"population":2,"births":0,"deaths":0,
      "status":"captive","generation":0,"lineage":[],"next_birth":day+gestation,"last_birth":0,
      "care_days":1,"last_care":day,"hunger":0,"grazed":0,"feed_due":0,"slaughtered":0,
      "product":product,"food":0,"produced":0,"collected":0,"last_collection":0,"spoiled":0,
      "manure":0,"manure_produced":0,"manure_used":0,"composted":0}),
    )
}

/// Fractional demand is in fifths of a ration per animal-day.
fn feed(town: &mut Value, h: &mut Value, day: i64, barn: bool, pasture: bool) {
    let demand = i(&h["feed_due"]) + i(&h["population"]);
    h["feed_due"] = json!(demand % 5);
    let due = demand / 5;
    let n = if h.get("management").is_some() {
        management::ration(town, h, day, due, barn, pasture)
    } else {
        let n = due.min(i(&town["forage_stock"]));
        if n > 0 {
            add(town, "forage_stock", -n);
            if i(&town["forage_ledger_period"]) >= 0 {
                add(town, "forage_ledger_gathered", n);
            }
        }
        n
    };
    if n > 0 {
        add(town, "livestock_grazed", n);
        add(h, "grazed", n);
    }
    h["hunger"] = json!((i(&h["hunger"]) + due - 2 * n).clamp(0, 30));
    let gap = day - i(&h["last_care"]);
    if i(&h["hunger"]) >= 5 || gap >= 21 && gap % 7 == 0 {
        add(h, "population", -1);
        add(h, "deaths", 1);
        h["hunger"] = json!(0);
        if h["population"] == 0 {
            h["status"] = json!("lost");
        }
    }
}

/// A keeper selects a captive-born breeding pair and waits for it to mature.
fn tend(h: &mut Value, day: i64, worker: &str, seed: i64) {
    let (gestation, maturity, _) = cycle(s(&h["species"])).unwrap();
    h["keeper"] = json!(worker);
    h["last_care"] = json!(day);
    add(h, "care_days", 1);
    let recovered = i(&h["grazed"]) / 3 - i(&h["manure_produced"]);
    add(h, "manure_produced", recovered);
    add(h, "manure", recovered);
    let surplus = (i(&h["manure"]) - 40).max(0);
    add(h, "manure", -surplus);
    add(h, "composted", surplus);
    if let Some(m) = h.get_mut("management") {
        m["health"] = json!((i(&m["health"]) + 6).min(100));
        if i(&m["health"]) < 50 || day <= i(&m["illness_until"]) {
            return;
        }
    }
    if i(&h["hunger"]) > 0 || i(&h["population"]) < 2 {
        return;
    }
    if day >= i(&h["next_birth"]) && i(&h["population"]) <= 10 {
        add(h, "births", 2);
        add(h, "population", 2);
        h["last_birth"] = json!(day);
        if h.get("management").is_some() {
            management::breed(h, seed, day);
        }
        if i(&h["generation"]) < 2 {
            add(h, "generation", 1);
            let gen = i(&h["generation"]);
            h["lineage"]
                .as_array_mut()
                .unwrap()
                .push(json!({"day":day,"generation":gen,"keeper":worker}));
            h["status"] = json!(if gen == 1 { "managed" } else { "domestic" });
        }
        h["next_birth"] = json!(day + maturity + gestation);
    }
    if h["generation"] != 2 {
        return;
    }
    let allowance = i(&h["grazed"]) / 2 - i(&h["produced"]);
    let bonus = i64::from(i(&h["management"]["traits"]["yield"]) >= 60);
    let output = match s(&h["product"]) {
        "eggs" => ((i(&h["population"]) - 2) / 2 + bonus).min(allowance),
        "milk" if day - i(&h["last_birth"]) <= 90 => (1 + bonus).min(allowance),
        "pork" if i(&h["population"]) > 4 && allowance >= 8 => {
            add(h, "slaughtered", 1);
            add(h, "population", -1);
            8
        }
        _ => 0,
    };
    add(h, "food", output);
    add(h, "produced", output);
}
fn receipt(
    w: &mut Value,
    id: &str,
    h: &Value,
    day: i64,
    kind: &str,
    quantity: i64,
) -> Result<(), String> {
    let data = json!({"site":id,"actor_id":h["keeper"],"species":h["species"],"source":h["source"],
        "population":h["population"],"generation":h["generation"],"quantity":quantity,"product":h["product"]});
    let sequence = crate::history::record(
        w,
        "animal_husbandry",
        kind,
        id,
        data,
        day,
        &format!("husbandry/{id}/{day}"),
        h["capture_chunk"].clone(),
    );
    if sequence == 0 {
        return Err("Cannot record animal husbandry".into());
    }
    Ok(())
}

pub fn advance(w: &mut Value, day: i64) -> Result<(), String> {
    if !super::agrarian(&w["regional_plan"]) {
        return Ok(());
    }
    let last = i(&w["society"]["husbandry"]["day"]);
    if last == day {
        return Ok(());
    }
    if day != last + 1 {
        return Err("Invalid livestock calendar".into());
    }
    if last == 0 {
        w["society"]["husbandry"] = json!({"day":0,"version":1,"sites":{}});
    }
    let developed = super::developed(&w["regional_plan"]);
    let seed = i(&w["regional_plan"]["seed"]);
    let sites: Vec<_> = array(&w["regional_graph"]["sites"])
        .iter()
        .enumerate()
        .filter(|(_, r)| r["kind"] == "settlement")
        .map(|(n, r)| (n, s(&r["id"]).to_owned()))
        .collect();
    for (idx, id) in sites {
        if w["society"]["husbandry"]["sites"].get(&id).is_none() {
            if let Some(mut h) = capture(w, idx, day) {
                if developed {
                    management::initialize(&mut h, seed);
                }
                receipt(w, &id, &h, day, "livestock_capture", 2)?;
                w["society"]["husbandry"]["sites"][&id] = h;
            }
            continue;
        }
        if developed {
            management::deliver(w, idx, &id, day)?;
        }
        let barn = developed && crate::residents::works::has(&w["society"], &id, "barn");
        let pasture = developed && crate::residents::works::has(&w["society"], &id, "pasture");
        let mut h = w["society"]["husbandry"]["sites"][&id].take();
        let town = &mut w["regional_graph"]["sites"][idx];
        let spoil = (i(&h["food"]) + 6) / 7;
        add(&mut h, "food", -spoil);
        add(&mut h, "spoiled", spoil);
        if i(&h["population"]) > 0 {
            feed(town, &mut h, day, barn, pasture);
            let inhabited = i(&town["population"]) > 0;
            if developed {
                management::health(town, &mut h, day, seed, barn, pasture);
            }
            if inhabited && i(&h["population"]) > 0 && day - i(&h["last_care"]) >= 7 {
                if let Some(worker) = keeper(w, &id, day, s(&h["keeper"])) {
                    let before = i(&h["produced"]);
                    let births = i(&h["births"]);
                    tend(&mut h, day, &worker, seed);
                    if i(&h["births"]) > births {
                        receipt(
                            w,
                            &id,
                            &h,
                            day,
                            if births == 2 {
                                "livestock_domesticated"
                            } else {
                                "livestock_birth"
                            },
                            2,
                        )?;
                    }
                    if i(&h["produced"]) > before {
                        receipt(
                            w,
                            &id,
                            &h,
                            day,
                            "livestock_harvest",
                            i(&h["produced"]) - before,
                        )?;
                    }
                }
            }
        }
        if developed && i(&h["population"]) > 0 {
            management::cut(w, idx, &id, &mut h, day);
        }
        w["society"]["husbandry"]["sites"][&id] = h;
    }
    if developed {
        management::exchange(w, day)?;
    }
    w["society"]["husbandry"]["day"] = json!(day);
    Ok(())
}

fn valid(w: &Value, id: &str, h: &Value, day: i64, today: i64) -> bool {
    let Some(town) = array(&w["regional_graph"]["sites"])
        .iter()
        .find(|v| v["kind"] == "settlement" && v["id"] == id)
    else {
        return false;
    };
    let Some((gestation, maturity, product)) = cycle(s(&h["species"])) else {
        return false;
    };
    let state = &w["society"];
    let capture = i(&h["capture_day"]);
    let gen = i(&h["generation"]);
    let pop = i(&h["population"]);
    let last = i(&h["last_care"]);
    if !whole(&h["capture_day"], 1, day)
        || !whole(&h["generation"], 0, 2)
        || !whole(&h["population"], 0, 12)
        || !whole(&h["last_care"], capture, day)
        || !whole(&h["care_days"], 1, 1 + (last - capture) / 7)
        || !whole(&h["feed_due"], 0, 4)
        || !whole(&h["hunger"], 0, 30)
        || !whole(&h["last_collection"], 0, today)
        || h["capture_chunk"] != town["chunk"]
        || h["product"] != product
        || h["wild_captures"] != 2
        || h["status"]
            != if pop == 0 {
                "lost"
            } else {
                ["captive", "managed", "domestic"][gen as usize]
            }
        || !state["people"][s(&h["keeper"])].is_object()
        || !state["people"][s(&h["founder"])].is_object()
        || !array(&w["regional_wildlife"]["cohorts"])
            .iter()
            .any(|c| c["id"] == h["source"] && c["species"] == h["species"])
    {
        return false;
    }
    for key in [
        "births",
        "deaths",
        "slaughtered",
        "food",
        "spoiled",
        "produced",
        "collected",
        "grazed",
        "manure",
        "manure_produced",
        "manure_used",
        "composted",
    ] {
        if !whole(&h[key], 0, 3 * (day - capture)) {
            return false;
        }
    }
    let births = i(&h["births"]);
    let slaughter = i(&h["slaughtered"]);
    if births % 2 != 0
        || gen != (births / 2).min(2)
        || pop != 2 + births - i(&h["deaths"]) - slaughter
        || i(&h["produced"]) != i(&h["food"]) + i(&h["collected"]) + i(&h["spoiled"])
        || i(&h["manure_produced"]) != i(&h["manure"]) + i(&h["manure_used"]) + i(&h["composted"])
        || i(&h["grazed"]) != i(&town["livestock_grazed"])
        || i(&h["manure_produced"]) > i(&h["grazed"]) / 3
        || i(&h["produced"]) > i(&h["grazed"]) / 2
        || (gen < 2 && i(&h["produced"]) > 0)
        || (product == "pork" && i(&h["produced"]) != 8 * slaughter)
        || (product != "pork" && slaughter != 0)
        || !h["lineage"].is_array()
        || array(&h["lineage"]).len() != gen as usize
    {
        return false;
    }
    if super::developed(&w["regional_plan"]) {
        if !management::valid(w, town, h, day) {
            return false;
        }
    } else if h.get("management").is_some() {
        return false;
    }
    let mut earliest = capture + gestation;
    for (j, b) in array(&h["lineage"]).iter().enumerate() {
        if b["generation"] != j + 1
            || !whole(&b["day"], earliest, last)
            || !state["people"][s(&b["keeper"])].is_object()
        {
            return false;
        }
        earliest = i(&b["day"]) + maturity + gestation;
    }
    let birth = i(&h["last_birth"]);
    if births == 0 {
        return h["last_birth"] == 0 && h["next_birth"] == capture + gestation;
    }
    let elapsed = births / 2 - gen;
    let base = earliest - maturity - gestation;
    whole(
        &h["last_birth"],
        base + elapsed * (maturity + gestation),
        last,
    ) && (elapsed > 0 || birth == base)
        && h["next_birth"] == birth + maturity + gestation
}

pub fn errors(w: &Value) -> Vec<String> {
    let book = &w["society"]["husbandry"];
    if !super::agrarian(&w["regional_plan"]) {
        return if book.is_null() {
            vec![]
        } else {
            vec!["Livestock requires an agrarian landscape".into()]
        };
    }
    let graph = &w["regional_graph"];
    let completed = i(&graph["simulation_day"]);
    let today = completed + i64::from(graph.get("day_work").is_some());
    let phase = i(&graph["day_work"]["stage"]);
    let after_meals = crate::scheduler::STAGES
        .iter()
        .position(|x| *x == "subsistence")
        .unwrap() as i64;
    let day = completed + i64::from(phase > after_meals);
    if day == 0 && book.is_null() {
        return vec![];
    }
    if book["version"] != 1 || book["day"] != day || !book["sites"].is_object() {
        return vec!["Invalid livestock calendar".into()];
    }
    let mut captured = BTreeMap::new();
    for (id, h) in book["sites"].as_object().unwrap() {
        if !valid(w, id, h, day, today) {
            return vec![format!("Invalid livestock ledger at {id}")];
        }
        *captured.entry(s(&h["source"])).or_insert(0i64) += 2;
    }
    for c in array(&w["regional_wildlife"]["cohorts"]) {
        if captured.remove(s(&c["id"])).unwrap_or(0) != i(&c["captured"]) {
            return vec!["Wild and captive animal counts disagree".into()];
        }
    }
    if !captured.is_empty() {
        return vec!["Unknown livestock source".into()];
    }
    vec![]
}
