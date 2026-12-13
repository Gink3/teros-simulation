//! Living V3 herd management. Selection creates no additional animals.
use super::{add, array, i, json, s, whole, Value};
use crate::geography::roll;
use crate::residents::works::has;
const TRAITS: [&str; 3] = ["hardiness", "resistance", "yield"];
fn mean(pair: &Value) -> Value {
    let mut out = json!({});
    for key in TRAITS {
        out[key] = json!((i(&pair[0][key]) + i(&pair[1][key])) / 2);
    }
    out
}
fn founders(seed: i64, source: &str) -> Value {
    let mut pair = json!([{}, {}]);
    for n in 0..2 {
        for key in TRAITS {
            pair[n][key] = json!(30 + roll(seed, source, &format!("founder/{n}/{key}"), 41));
        }
    }
    pair
}
pub(super) fn initialize(h: &mut Value, seed: i64) {
    let pair = founders(seed, s(&h["source"]));
    h["management"] = json!({"breeders":pair,"traits":mean(&pair),"generations":0,
        "selection":"founders","last_selection":{},"health":100,"illness_until":0,
        "illnesses":0,"sick_days":0,"disease_deaths":0,"last_illness":0,
        "fodder":0,"fodder_cut":0,"fodder_fed":0,"fodder_spoiled":0,
        "pasture_days":0,"sheltered_days":0,"last_cut":0,"last_cutter":"",
        "exchanges":0,"last_exchange":{},"delivered":0,"last_delivery":{}});
}

fn select(seed: i64, source: &str, parents: &Value, generation: i64, goal: &str) -> Value {
    let mut offspring = json!([{}, {}]);
    let avg = mean(parents);
    for n in 0..2 {
        for key in TRAITS {
            let variation = roll(
                seed,
                source,
                &format!("offspring/{generation}/{n}/{key}"),
                25,
            ) as i64
                - 12;
            offspring[n][key] = json!((i(&avg[key]) + variation).clamp(0, 100));
        }
    }
    let score = |c: &Value| 3 * i(&c[goal]) + TRAITS.iter().map(|k| i(&c[*k])).sum::<i64>();
    // Require a juvenile. The second breeder can be a parent or its sibling.
    let first = usize::from(score(&offspring[1]) > score(&offspring[0]));
    let second = [&parents[0], &parents[1], &offspring[1 - first]]
        .into_iter()
        .max_by_key(|v| score(v))
        .unwrap();
    json!([offspring[first], second])
}

pub(super) fn breed(h: &mut Value, seed: i64, day: i64) {
    let source = s(&h["source"]).to_owned();
    let worker = h["keeper"].clone();
    let m = &mut h["management"];
    let goal = if i(&m["sick_days"]) > 0 {
        "resistance"
    } else if i(&m["health"]) < 85 || i(&m["fodder_fed"]) > 0 {
        "hardiness"
    } else {
        "yield"
    };
    add(m, "generations", 1);
    let pair = select(seed, &source, &m["breeders"], i(&m["generations"]), goal);
    m["last_selection"] =
        json!({"day":day,"keeper":worker,"parents":m["breeders"],"selected":pair});
    m["breeders"] = pair;
    m["traits"] = mean(&m["breeders"]);
    m["selection"] = json!(goal);
}

fn temperature(town: &Value, day: i64) -> f64 {
    let ecology = &town["food_ecology"];
    let latitude = ecology["latitude"].as_f64().unwrap_or_default();
    let base = ecology["temperature"].as_f64().unwrap_or(12.);
    base + 12.
        * latitude.to_radians().sin()
        * (std::f64::consts::TAU * (day as f64 - 172.) / 365.).cos()
}

fn debit(town: &mut Value, n: i64) {
    add(town, "forage_stock", -n);
    if i(&town["forage_ledger_period"]) >= 0 {
        add(town, "forage_ledger_gathered", n);
    }
}

fn worker(state: &mut Value, id: &str, day: i64, kind: &str) -> Option<String> {
    let worker = crate::residents::available_workers_in_state(state, id, day, kind)
        .into_iter()
        .next()?;
    let action = format!("{kind}/{id}/{day}");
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

/// Hay comes from the same standing forage as daily browsing. Cutting uses
/// a separate worker and preserves at least a day's forage for residents.
pub(super) fn cut(w: &mut Value, idx: usize, id: &str, h: &mut Value, day: i64) {
    let m = &mut h["management"];
    let t = &w["regional_graph"]["sites"][idx];
    if day - i(&m["last_cut"]) < 7 || temperature(t, day) < 6. || i(&t["population"]) <= 0 {
        return;
    }
    let free = i(&t["forage_stock"]) - i(&t["population"]);
    let state = &mut w["society"];
    let capacity = if has(state, id, "barn") { 144 } else { 36 };
    let labor = if has(state, id, "pasture") { 8 } else { 4 };
    let n = (capacity - i(&m["fodder"])).min(labor).min(free);
    if n <= 0 {
        return;
    }
    let Some(actor) = worker(state, id, day, "cut_fodder") else {
        return;
    };
    let t = &mut w["regional_graph"]["sites"][idx];
    debit(t, n);
    add(t, "livestock_hay_cut", n);
    add(m, "fodder", n);
    add(m, "fodder_cut", n);
    m["last_cut"] = json!(day);
    m["last_cutter"] = json!(actor);
}

pub(super) fn ration(
    town: &mut Value,
    h: &mut Value,
    day: i64,
    due: i64,
    barn: bool,
    pasture: bool,
) -> i64 {
    let temp = temperature(town, day);
    let m = &mut h["management"];
    if barn {
        add(m, "sheltered_days", 1);
    }
    if pasture {
        add(m, "pasture_days", 1);
    }
    if day % 30 == 0 {
        let spoiled = i(&m["fodder"]) / if barn { 24 } else { 6 };
        add(m, "fodder_spoiled", spoiled);
        add(m, "fodder", -spoiled);
    }
    let cold = temp < 2.;
    let available = if cold && !pasture {
        i(&town["forage_stock"]).min(due / 2)
    } else {
        i(&town["forage_stock"])
    };
    let hay = if cold { due } else { (due - available).max(0) }.min(i(&m["fodder"]));
    let fresh = (due - hay).min(available);
    debit(town, fresh);
    add(m, "fodder", -hay);
    add(m, "fodder_fed", hay);
    fresh + hay
}

pub(super) fn health(town: &Value, h: &mut Value, day: i64, seed: i64, barn: bool, pasture: bool) {
    let population = i(&h["population"]);
    if population == 0 {
        return;
    }
    let starved = i(&h["hunger"]) > 0;
    let source = s(&h["source"]).to_string();
    let cold_breed = matches!(s(&h["species"]), "deer" | "caribou");
    let m = &mut h["management"];
    let cold = temperature(town, day) < if cold_breed { -15. } else { 0. };
    let resistance = i(&m["traits"]["resistance"]);
    let risk = (12 + population * 2 + (if pasture { 0 } else { 7 }) - resistance / 4).max(1);
    if day % 30 == 0 && roll(seed, &source, &format!("illness/{day}"), 100) < risk as usize {
        add(m, "illnesses", 1);
        m["last_illness"] = json!(day);
        m["illness_until"] = json!(day + 13);
    }
    let ill = day <= i(&m["illness_until"]);
    if ill {
        add(m, "sick_days", 1);
    }
    let exposed = cold
        && !barn
        && roll(seed, &source, &format!("cold/{day}"), 100)
            >= i(&m["traits"]["hardiness"]) as usize;
    let delta = if ill {
        -4
    } else if starved {
        -2
    } else if exposed {
        -1
    } else {
        1
    };
    let health = (i(&m["health"]) + delta).clamp(0, 100);
    m["health"] = json!(health);
    if health == 0 {
        if ill {
            add(m, "disease_deaths", 1);
        }
        m["health"] = json!(50);
        add(h, "population", -1);
        add(h, "deaths", 1);
        if h["population"] == 0 {
            h["status"] = json!("lost");
        }
    }
}

/// Ordinary food crews get first choice. A different worker may carry
/// remaining perishables into the town reserve before nightly spoilage.
pub(super) fn deliver(w: &mut Value, idx: usize, id: &str, day: i64) -> Result<(), String> {
    let state = &w["society"];
    let town = &w["regional_graph"]["sites"][idx];
    let n = i(&state["husbandry"]["sites"][id]["food"])
        .min(4)
        .min(i(&town["population"]) * 30 - i(&town["food_reserve"]));
    if n <= 0 {
        return Ok(());
    }
    let state = &mut w["society"];
    let Some(actor) = worker(state, id, day, "collect_livestock") else {
        return Ok(());
    };
    let quantity = super::collect(state, id, n, day);
    if quantity != n {
        return Err("Changed livestock collection stock".into());
    }

    let m = &mut state["husbandry"]["sites"][id]["management"];
    add(m, "delivered", n);
    m["last_delivery"] = json!({"day":day,"worker":actor,"quantity":n});
    let town = &mut w["regional_graph"]["sites"][idx];
    add(town, "food_reserve", n);
    add(town, "ledger_harvested", n);
    let chunk = town["chunk"].clone();
    if crate::history::record(
        w,
        "animal_husbandry",
        "livestock_collection",
        id,
        json!({"actor_id":actor,"quantity":n,"site":id}),
        day,
        &format!("collect_livestock/{id}/{day}"),
        chunk,
    ) == 0
    {
        return Err("Cannot record livestock collection".into());
    }
    Ok(())
}

fn valid_pair(pair: &Value) -> bool {
    array(pair).len() == 2
        && array(pair)
            .iter()
            .all(|p| TRAITS.iter().all(|k| whole(&p[*k], 0, 100)))
}

pub(super) fn valid(w: &Value, town: &Value, h: &Value, day: i64) -> bool {
    let m = &h["management"];
    let elapsed = day - i(&h["capture_day"]);
    let seed = i(&w["regional_plan"]["seed"]);
    let source = s(&h["source"]);
    let people = &w["society"]["people"];
    if !whole(&m["health"], 1, 100)
        || !whole(&m["fodder"], 0, 144)
        || !whole(&m["fodder_cut"], 0, elapsed * 8)
        || !whole(&m["fodder_spoiled"], 0, i(&m["fodder_cut"]))
        || !whole(&m["fodder_fed"], 0, i(&h["grazed"]))
        || i(&town["livestock_hay_cut"]) != i(&m["fodder_cut"])
        || i(&m["fodder"]) + i(&m["fodder_fed"]) + i(&m["fodder_spoiled"]) != i(&m["fodder_cut"])
        || !whole(&m["last_cut"], 0, day)
        || (i(&m["fodder_cut"]) > 0
            && (!people[s(&m["last_cutter"])].is_object()
                || i(&m["last_cut"]) <= i(&h["capture_day"])))
        || !whole(&m["delivered"], 0, i(&h["collected"]))
        || (i(&m["delivered"]) > 0
            && (!whole(&m["last_delivery"]["day"], 1, day)
                || !whole(&m["last_delivery"]["quantity"], 1, 4)
                || !people[s(&m["last_delivery"]["worker"])].is_object()))
        || !whole(&m["illnesses"], 0, day / 30)
        || !whole(&m["last_illness"], 0, day)
        || !whole(&m["sick_days"], i(&m["illnesses"]), 14 * i(&m["illnesses"]))
        || !whole(&m["disease_deaths"], 0, i(&h["deaths"]))
        || m["illness_until"]
            != if i(&m["illnesses"]) > 0 {
                i(&m["last_illness"]) + 13
            } else {
                0
            }
        || !whole(&m["pasture_days"], 0, elapsed)
        || !whole(&m["sheltered_days"], 0, elapsed)
        || !valid_pair(&m["breeders"])
        || m["traits"] != mean(&m["breeders"])
        || m["generations"] != i(&h["births"]) / 2
    {
        return false;
    }
    if !whole(&m["exchanges"], 0, 1) {
        return false;
    }
    let exchange = &m["last_exchange"];
    if m["exchanges"] == 1 {
        let other = &w["society"]["husbandry"]["sites"][s(&exchange["partner"])]["management"]
            ["last_exchange"];
        if exchange["site"] != town["id"]
            || exchange["partner"] == town["id"]
            || other["partner"] != town["id"]
            || other["day"] != exchange["day"]
            || other["received"] != exchange["sent"]
            || other["sent"] != exchange["received"]
            || !whole(&exchange["day"], 1, day)
            || !people[s(&exchange["actor_id"])].is_object()
        {
            return false;
        }
    } else if exchange != &json!({}) {
        return false;
    }
    let last = &m["last_selection"];
    if m["generations"] == 0 {
        return m["breeders"] == founders(seed, source) && m["selection"] == "founders";
    }
    let goal = s(&m["selection"]);
    if !TRAITS.contains(&goal)
        || !valid_pair(&last["parents"])
        || last["day"] != h["last_birth"]
        || !people[s(&last["keeper"])].is_object()
        || last["selected"] != select(seed, source, &last["parents"], i(&m["generations"]), goal)
    {
        return false;
    }
    if i(&exchange["day"]) > i(&last["day"]) {
        m["breeders"][0] == last["selected"][0]
            && m["breeders"][1] == exchange["received"]
            && exchange["sent"] == last["selected"][1]
    } else {
        m["breeders"] == last["selected"]
    }
}

/// On a monthly market day, two keepers meet halfway along a one-day road.
/// Each sends one adult of the pair and returns with an unrelated breeder.
/// A line may participate only once, preserving reciprocal exchange records.
pub(super) fn exchange(w: &mut Value, day: i64) -> Result<(), String> {
    use crate::economy::travel;
    if day % 30 != 0 {
        return Ok(());
    }
    let graph = &w["regional_graph"];
    let policy = &w["society"]["commerce"]["travel_policy"];
    if policy["model"] != "metric" {
        return Ok(());
    }
    let mut roads = Vec::new();
    for r in array(&graph["roads"]) {
        let condition = i(&r["condition"]);
        if condition <= 0 || r["from"] == r["to"] {
            continue;
        }
        let distance = travel::distance(r, policy, i(&graph["chunk_grid"][1]));
        if distance > 0 && travel::days(distance, condition, policy) == 1 {
            roads.push((distance, s(&r["from"]).to_owned(), s(&r["to"]).to_owned()));
        }
    }
    roads.sort();
    for (distance, a, b) in roads {
        let state = &w["society"];
        let herds = &state["husbandry"]["sites"];
        let ready = |id: &str| {
            let h = &herds[id];
            let m = &h["management"];
            h["status"] == "domestic"
                && i(&h["population"]) >= 4
                && i(&m["health"]) >= 75
                && i(&m["illness_until"]) < day
                && m["exchanges"] == 0
                && day - i(&h["last_birth"]) >= super::cycle(s(&h["species"])).unwrap().1
                && crate::residents::worker_available_in_state(
                    state,
                    s(&h["keeper"]),
                    id,
                    day,
                    "exchange_breeder",
                )
        };
        if !ready(&a)
            || !ready(&b)
            || herds[&a]["species"] != herds[&b]["species"]
            || herds[&a]["source"] == herds[&b]["source"]
        {
            continue;
        }
        let pair = |id: &str| herds[id]["management"]["breeders"][1].clone();
        let left = pair(&a);
        let right = pair(&b);
        for (home, other, received, sent) in [(&a, &b, &right, &left), (&b, &a, &left, &right)] {
            let actor = s(&w["society"]["husbandry"]["sites"][home]["keeper"]).to_owned();
            let action = format!("exchange_breeder/{home}/{day}");
            if !crate::residents::reserve_labor_in_state(
                &mut w["society"],
                day,
                &action,
                "exchange_breeder",
                home,
                std::slice::from_ref(&actor),
            ) {
                return Err("Breeder exchange lost a keeper".to_owned());
            }
            let h = &mut w["society"]["husbandry"]["sites"][home];
            let receipt = json!({"site":home,"partner":other,"actor_id":actor,"day":day,"species":h["species"],"metres":distance,"received":received,"sent":sent});
            let chunk = h["capture_chunk"].clone();
            let m = &mut h["management"];
            m["exchanges"] = json!(1);
            m["last_exchange"] = receipt.clone();
            m["breeders"][1] = received.clone();
            m["traits"] = mean(&m["breeders"]);
            if crate::history::record(
                w,
                "animal_husbandry",
                "breeder_exchange",
                home,
                receipt,
                day,
                &action,
                chunk,
            ) == 0
            {
                return Err("Cannot record breeder exchange".to_owned());
            }
        }
    }
    Ok(())
}
