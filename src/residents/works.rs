//! Earthen and stone works. Plots have stable slots in the playable settlement.
use crate::materials::{self, Source};
use crate::util::{array, i, s, whole};
use serde_json::{json, Value};
const TYPES: [&str; 18] = [
    "well",
    "granary",
    "pasture",
    "barn",
    "canal",
    "reservoir",
    "cellar",
    "smokehouse",
    "workshop",
    "market",
    "hall",
    "warehouse",
    "administration",
    "inn",
    "paving",
    "windows",
    "plaque",
    "statue",
];
const COST: [i64; 18] = [3, 4, 2, 5, 4, 6, 3, 3, 5, 6, 8, 8, 12, 5, 4, 2, 1, 3];

pub fn has(state: &Value, id: &str, kind: &str) -> bool {
    state["works"]["sites"][id]["buildings"][kind]["status"] == "complete"
}

fn capacity(site: &Value) -> i64 {
    // Excavatable clay and stone. Rocky sites have a larger local quarry.
    if array(&site["biomes"])
        .iter()
        .any(|b| matches!(s(b), "hills" | "mountains"))
    {
        111
    } else {
        87
    }
}

pub fn tier(state: &Value, site: &Value) -> &'static str {
    let id = s(&site["id"]);
    let built = |k| has(state, id, k);
    let pop = i(&site["population"]);
    if site["status"] == "ruined" {
        return "ruins";
    }
    if pop <= 0 || site["status"] == "abandoned" {
        return "abandoned";
    }
    if !built("well") && !built("granary") {
        return "encampment";
    }
    if pop < 6 || !built("well") || !built("granary") {
        return "homestead";
    }
    if pop < 12 || !built("workshop") || !built("market") {
        return "hamlet";
    }
    if pop < 32 || !built("hall") || !built("warehouse") {
        return "village";
    }
    if pop < 100 || !built("administration") {
        return "town";
    }
    "city"
}

fn next(state: &Value, site: &Value) -> Option<usize> {
    let id = s(&site["id"]);
    let buildings = &state["works"]["sites"][id]["buildings"];
    let pop = i(&site["population"]);
    let animals = i(&state["husbandry"]["sites"][id]["population"]) > 0;
    let crops = !array(&state["sites"][id]["farming"]["plots"]).is_empty();
    if let Some(n) = TYPES
        .iter()
        .position(|k| buildings[*k]["status"] == "foundation")
    {
        return Some(n);
    }
    TYPES.iter().position(|k| {
        buildings[*k]["status"] != "complete"
            && match *k {
                "pasture" | "barn" => animals,
                "canal" | "reservoir" => crops && has(state, id, "well"),
                "cellar" => crops || animals || i(&site["food_reserve"]) > pop * 7,
                "smokehouse" => animals || i(&site["food_reserve"]) > pop * 10,
                "inn" => {
                    pop >= 4 && has(state, id, "granary") && i(&site["food_reserve"]) >= pop * 3
                }
                "paving" => pop >= 4 && has(state, id, "well"),
                "windows" => !array(&site["structures"]).is_empty(),
                "plaque" => has(state, id, "paving"),
                "statue" => pop >= 5 && has(state, id, "plaque"),
                "workshop" => pop >= 8,
                "market" => pop >= 12 && has(state, id, "workshop"),
                "hall" => pop >= 20 && has(state, id, "market"),
                "warehouse" => pop >= 32 && has(state, id, "hall"),
                "administration" => pop >= 100 && has(state, id, "warehouse"),
                _ => true,
            }
    })
}

fn receipt(
    w: &mut Value,
    idx: usize,
    day: i64,
    kind: &str,
    event: &str,
    action: &str,
) -> crate::Result<i64> {
    let site = &w["regional_graph"]["sites"][idx];
    let id = s(&site["id"]).to_owned();
    let chunk = site["chunk"].clone();
    let b = &w["society"]["works"]["sites"][&id]["buildings"][kind];
    let mut data = json!({"action_id":action,"facility":kind,"labor":b["labor"],"material":b["material"],"status":b["status"]});
    let timber = materials::material(materials::local(w, &id), b);
    if timber.is_object() {
        data["timber"] = timber["id"].clone();
        data["reclaimed"] = json!(i(&b["reclaimed"]));
    }
    let seq = crate::history::record(
        w,
        "development",
        event,
        &id,
        data,
        day,
        "settlement_needs",
        chunk,
    );
    if seq == 0 {
        return Err("Could not record settlement works".into());
    }
    Ok(seq)
}
pub fn advance(w: &mut Value, day: i64) -> crate::Result<()> {
    if !crate::geography::developed(&w["regional_plan"]) {
        return Ok(());
    }
    let last = i(&w["society"]["works"]["day"]);
    if last == day {
        return Ok(());
    }
    if last + 1 != day {
        return Err("Missing settlement work day".into());
    }
    if last == 0 {
        w["society"]["works"] = json!({"version":1,"sites":{},"day":0});
    }
    let sites: Vec<_> = array(&w["regional_graph"]["sites"])
        .iter()
        .enumerate()
        .filter(|(_, site)| site["kind"] == "settlement")
        .map(|(n, site)| (n, s(&site["id"]).to_owned()))
        .collect();
    for (idx, id) in sites {
        let site = &w["regional_graph"]["sites"][idx];
        let state = &w["society"];
        let pop = i(&site["population"]);
        if pop <= 0 || matches!(s(&site["status"]), "abandoned" | "ruined") {
            if let Some(row) = w["society"]["works"]["sites"].get(&id) {
                let days = i(&row["vacant_days"]) + 1;

                let craft = &w["settlement_layouts"]["sites"][&id]["craftsmanship"];
                if days >= 90 && days % 30 == 0 {
                    if let Some(k) = TYPES.iter().rev().find(|k| {
                        let b = &row["buildings"][**k];
                        b["status"] == "complete"
                            && days >= materials::lost_after(materials::material(craft, b))
                    }) {
                        let row = &mut w["society"]["works"]["sites"][&id];
                        row["buildings"][*k]["status"] = json!("ruined");
                        row["buildings"][*k]["ruin_day"] = json!(day);
                        receipt(w, idx, day, k, "works_ruined", "")?;
                    }
                }
                w["society"]["works"]["sites"][&id]["vacant_days"] = json!(days);
            }
            continue;
        }
        let cap = capacity(site);
        let homes = array(&site["structures"]).len();
        let choice = next(state, site);
        let fed = i(&site["food_reserve"]) >= pop;
        if let Some(row) = w["society"]["works"]["sites"].get_mut(&id) {
            row["vacant_days"] = json!(0);
        }
        let Some(n) = choice else {
            continue;
        };
        if !fed || day % 3 != 0 {
            continue;
        }
        let kind = TYPES[n];
        let state = &w["society"];
        let row = &state["works"]["sites"][&id];
        let craft = materials::local(w, &id);
        let source = materials::choose(craft, &row["buildings"][kind], day);
        if i(&row["extracted"]) >= cap && matches!(source, Source::Local) {
            continue;
        }
        let Some(worker) = super::available_workers_in_state(state, &id, day, "settlement_build")
            .into_iter()
            .max_by_key(|p| {
                (
                    i(&state["people"][p]["skills"]["building"]),
                    i(&craft["experience"][p]),
                )
            })
        else {
            continue;
        };
        let action = format!("{}/works/{id}/{kind}/{day}", s(&state["world"]));
        let proposal = json!({"kind":"settlement_build","action_id":action,"day":day,"site":id,
            "household_id":state["people"][&worker]["household_id"],"workers":1,"eligible_workers":[worker],"facility":kind});
        if crate::actions::claim(w, &proposal).is_err() {
            continue;
        }
        let actor = &w["society"]["decisions"][&action]["labor"]["workers"][0];
        if actor != &worker {
            return Err("Construction claim changed builder".into());
        }
        materials::record(w, &id, &worker, &source);
        let row = &mut w["society"]["works"]["sites"][&id];
        if row.is_null() {
            *row = json!({"extracted":0,"vacant_days":0,"buildings":{}});
        }
        if matches!(source, Source::Local) {
            row["extracted"] = json!(i(&row["extracted"]) + 1);
        }
        let b = &mut row["buildings"][kind];
        if b.is_null() {
            *b = json!({"started":day,"labor":0,"material":0,"slot":n,"status":"foundation","repairs":0});
        }
        if kind == "inn" && b.get("lot").is_none() {
            // Reserve a permanent lot after existing homes and the farm belt.
            b["lot"] = json!(35 + homes.saturating_sub(13));
            b["proprietor"] = json!(worker);
        }
        match source {
            Source::Imported(site) => b["timber_supplier"] = json!(site),
            Source::Reclaimed => b["reclaimed"] = json!(i(&b["reclaimed"]) + 1),
            Source::Local => {}
        }
        let repair = b["status"] == "ruined";
        let labor = i(&b["labor"]) + 1;
        b["labor"] = json!(labor);
        b["material"] = json!(labor);
        b["builder"] = json!(worker);
        b["last_day"] = json!(day);
        if repair {
            b["repairs"] = json!(i(&b["repairs"]) + 1);
        }
        let event = if labor >= COST[n] {
            b["status"] = json!("complete");
            b["completed"] = json!(day);
            if repair {
                "works_repaired"
            } else {
                "works_completed"
            }
        } else {
            "works_progress"
        };
        let seq = receipt(w, idx, day, kind, event, &action)?;
        crate::actions::complete(w, &action, seq)?;
    }
    w["society"]["works"]["day"] = json!(day);
    Ok(())
}

pub fn errors(w: &Value) -> Vec<String> {
    let book = &w["society"]["works"];
    if !crate::geography::developed(&w["regional_plan"]) {
        return if book.is_null() {
            vec![]
        } else {
            vec!["Unexpected settlement works".into()]
        };
    }
    let graph = &w["regional_graph"];
    let shelter = crate::scheduler::STAGES
        .iter()
        .position(|x| *x == "shelter")
        .unwrap() as i64;
    let day = i(&graph["simulation_day"]) + i64::from(i(&graph["day_work"]["stage"]) > shelter);
    if day == 0 && book.is_null() {
        return vec![];
    }
    if book["version"] != 1 || book["day"] != day || !book["sites"].is_object() {
        return vec!["Invalid works calendar".into()];
    }
    for (id, row) in book["sites"].as_object().unwrap() {
        let Some(site) = array(&graph["sites"])
            .iter()
            .find(|v| v["id"] == *id && v["kind"] == "settlement")
        else {
            return vec!["Unknown works site".into()];
        };
        let Some(buildings) = row["buildings"].as_object() else {
            return vec!["Missing building ledger".into()];
        };
        let mut spent = 0;
        let mut other = 0;
        let mut unfinished = 0;
        for (kind, b) in buildings {
            let Some(n) = TYPES.iter().position(|k| k == kind) else {
                return vec!["Unknown facility".into()];
            };
            let labor = i(&b["labor"]);
            let last = i(&b["last_day"]);
            let start = i(&b["started"]);
            let repair = i(&b["repairs"]);
            let broken = b["status"] == "ruined";
            if b["slot"] != n
                || kind == "inn"
                    && (!whole(&b["lot"], 35, 10000)
                        || !w["society"]["people"][s(&b["proprietor"])].is_object())
                || b.get("reclaimed").is_some_and(|v| !whole(v, 1, repair))
                || b.get("timber_supplier").is_some_and(|v| s(v).is_empty())
                || !whole(&b["material"], 1, day / 3)
                || b["material"] != b["labor"]
                || !whole(&b["repairs"], 0, day / 3)
                || !whole(&b["started"], 1, day)
                || !whole(&b["last_day"], start, day)
                || last % 3 != 0
                || start % 3 != 0
                || labor > 1 + (last - start) / 3
                || !w["society"]["people"][s(&b["builder"])].is_object()
                || if labor < COST[n] {
                    unfinished += 1;
                    b["status"] != "foundation"
                        || repair != 0
                        || b.get("completed").is_some()
                        || b.get("ruin_day").is_some()
                } else {
                    labor != COST[n] + repair
                        || b["completed"] != last
                        || if broken {
                            !whole(&b["ruin_day"], last + 90, day)
                        } else {
                            b["status"] != "complete"
                                || if repair > 0 {
                                    !whole(&b["ruin_day"], start + 90, last - 1)
                                } else {
                                    b.get("ruin_day").is_some()
                                }
                        }
                }
            {
                return vec![format!("Invalid {kind} ledger at {id}")];
            }
            spent += labor;
            other += i(&b["reclaimed"]) + i64::from(b.get("timber_supplier").is_some());
        }
        if buildings.is_empty()
            || unfinished > 1
            || row["extracted"] != spent - other
            || (other > 0 && !materials::local(w, id).is_object())
            || spent - other > capacity(site)
            || spent > day / 3
            || !whole(&row["vacant_days"], 0, day)
        {
            return vec![format!("Invalid construction totals at {id}")];
        }
    }
    vec![]
}
