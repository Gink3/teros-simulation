//! Living v3 settlement stores. Only completed, usable buildings provide
//! protection. All quantities are bounded per site or plot, not daily logs.
use super::{SEED, TENDS};
use crate::economy::food_support::node_mut;
use crate::{
    residents::works::has,
    util::{i, s, whole},
};
use serde_json::{json, Value};

pub(crate) fn prepare(state: &mut Value, site: &Value, day: i64, harvest: &mut Value) {
    let id = s(&site["id"]);
    if i(&site["population"]) <= 0 || !harvest["storage_policy"].is_object() {
        return;
    }
    // Fixed slots limit the number of meals protected from ambient decay.
    // The same housing limit still applies to public and private food.
    let policy = &mut harvest["storage_policy"];
    let mut slots = 0;
    for (kind, capacity) in [
        ("granary", 360),
        ("cellar", 240),
        ("smokehouse", 120),
        ("barn", 120),
    ] {
        if has(state, id, kind) {
            slots += capacity;
        }
    }
    if slots > 0 {
        policy["protected_slots"] = json!(slots);
        let ambient = i(&policy["decay_bps"]);
        policy["protected_bps"] = json!((ambient / 4).max(1));
        node_mut(state, id)["preservation"] = json!({"day":day,"slots":slots,"ambient_bps":ambient,"protected_bps":policy["protected_bps"]});
    } else if let Some(node) = state["food_support"]["sites"]
        .get_mut(id)
        .and_then(Value::as_object_mut)
    {
        node.remove("preservation");
    }
    let well = has(state, id, "well");
    let canal = has(state, id, "canal");
    let reservoir = has(state, id, "reservoir");
    if !well
        && !canal
        && !reservoir
        && state["food_support"]["sites"][id]
            .get("irrigation")
            .is_none()
    {
        return;
    }
    let month = ((day - 1).rem_euclid(365) / 30).min(11) as usize;
    let cycle = i(&site["food_ecology"]["water_cycle"][month]).clamp(0, 1000);
    // Wells reach a small groundwater supply. Canal diversion and reservoir
    // recharge depend on seasonal liquid water. Dry periods draw down stores.
    let supply = if well && site["food_ecology"]["water"] == true {
        1
    } else {
        0
    } + if canal { cycle / 250 } else { 0 }
        + if reservoir { cycle / 500 } else { 0 };
    let capacity = 12 * i64::from(well) + 24 * i64::from(canal) + 120 * i64::from(reservoir);
    let row = &mut node_mut(state, id)["irrigation"];
    if i(&row["day"]) >= day {
        return;
    }
    let available = i(&row["stored"]) + supply;
    *row = json!({"day":day,"capacity":capacity,"stored":available.min(capacity),
        "inflow":i(&row["inflow"])+supply,"withdrawn":i(&row["withdrawn"]),
        "overflow":i(&row["overflow"])+(available-capacity).max(0)});
}

pub(super) fn irrigate(state: &mut Value, id: &str) -> i64 {
    let limit = if has(state, id, "canal") {
        24
    } else if has(state, id, "well") || has(state, id, "reservoir") {
        12
    } else {
        return 0;
    };
    let amount = i(&state["food_support"]["sites"][id]["irrigation"]["stored"]).min(limit);
    if amount <= 0 {
        return 0;
    }
    let row = &mut node_mut(state, id)["irrigation"];
    row["stored"] = json!(i(&row["stored"]) - amount);
    row["withdrawn"] = json!(i(&row["withdrawn"]) + amount);
    amount
}

pub(crate) fn valid(node: &Value, day: i64) -> bool {
    if let Some(p) = node.get("preservation") {
        if !whole(&p["day"], 1, day + 1)
            || !whole(&p["slots"], 120, 840)
            || i(&p["slots"]) % 120 != 0
            || !whole(&p["ambient_bps"], 1, 150)
            || p["protected_bps"] != (i(&p["ambient_bps"]) / 4).max(1)
        {
            return false;
        }
    }
    let Some(w) = node.get("irrigation") else {
        return true;
    };
    whole(&w["day"], 1, day + 1)
        && whole(&w["capacity"], 0, 156)
        && whole(&w["stored"], 0, i(&w["capacity"]))
        && ["inflow", "overflow", "withdrawn"]
            .iter()
            .all(|k| whole(&w[*k], 0, 7 * i(&w["day"])))
        && i(&w["inflow"]) == i(&w["stored"]) + i(&w["overflow"]) + i(&w["withdrawn"])
}

pub(super) fn valid_plot(p: &Value) -> bool {
    let cycle = i(&p["cycle"]);
    let reserve = i(&p["seed_reserve"]);
    let used = i(&p["reserve_used"]);
    whole(&p["seed_reserve"], 0, SEED)
        && reserve % SEED == 0
        && whole(&p["reserve_used"], 0, (cycle - 1) * SEED)
        && used % SEED == 0
        && used + reserve <= i(&p["harvest_count"]) * SEED
        && whole(&p["irrigation"], 0, 24 * (1 + i(&p["tends"])))
        && whole(
            &p["irrigation_total"],
            i(&p["irrigation"]),
            24 * (1 + TENDS) * cycle,
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::{farming, food_support};

    #[test]
    fn irrigation_draws_once_and_storage_has_a_finite_benefit() {
        let mut state = json!({"works":{"sites":{"s":{"buildings":{
            "well":{"status":"complete"},"canal":{"status":"complete"},
            "reservoir":{"status":"complete"},"granary":{"status":"complete"},
            "cellar":{"status":"foundation"}
        }}}}});
        let site = json!({"id":"s","kind":"settlement","population":1,"food_reserve":1001,
            "food_ecology":{"water":true,"water_cycle":[1000,0]}});
        let mut harvest = json!({"quantity":0,"work_allowed":false,"storage_policy":{"capacity":1001,"decay_bps":100}});
        let none = food_support::propose_settlement_food_day(&site, 0, 1, "w", &harvest);
        assert_eq!(none["effects"]["storage_spoilage"], 10);
        for day in 1..=30 {
            prepare(&mut state, &site, day, &mut harvest);
        }
        let protected = food_support::propose_settlement_food_day(&site, 0, 1, "w", &harvest);
        assert_eq!(protected["effects"]["storage_spoilage"], 7);
        assert_eq!(protected["effects"]["food_closing"], 993);
        assert_eq!(irrigate(&mut state, "s"), 24);
        prepare(&mut state, &site, 30, &mut harvest);
        prepare(&mut state, &site, 31, &mut harvest);
        let node = node_mut(&mut state, "s");
        assert_eq!(node["irrigation"]["stored"], 133);
        assert_eq!(node["irrigation"]["overflow"], 54);
        assert!(valid(node, 31));
        node["irrigation"]["withdrawn"] = json!(25);
        assert!(!valid(node, 31));
    }

    #[test]
    fn rotation_and_emergency_sowing_conserve_biomass_and_seed() {
        let mut person = json!({});
        farming::initial_kit(&mut person);
        let mut plot = farming::empty_plot("owner", "field");
        let climate = json!({"crop":"millet","developed":true,"watershed":true,"moisture":0.5});
        let work = |kit: &mut Value, p: &mut Value, kind, day| {
            farming::work_crop(kit, p, kind, day, 0, &climate, "owner", 0).unwrap()
        };
        let kit = &mut person["farming"];
        kit["opening_seeds"] = json!(4);
        kit["seeds"] = json!(4);
        work(kit, &mut plot, "farm_prepare", 1);
        work(kit, &mut plot, "farm_prepare", 2);
        work(kit, &mut plot, "farm_sow", 3);
        for day in [17, 31, 45, 59] {
            work(kit, &mut plot, "farm_tend", day);
        }
        farming::apply_season(&mut plot, 78, Some(1.));
        farming::grow_crop(&mut plot, 78).unwrap();
        let harvest = work(kit, &mut plot, "farm_harvest", 79);
        assert_eq!(plot["seed_reserve"], 4);
        assert_eq!(i(&harvest["food"]) + 8, i(&plot["grown_biomass"]));
        work(kit, &mut plot, "farm_sow", 109);
        assert_eq!(plot["crop"], "cowpea");
        assert_eq!(plot["rotation_bonus"], 70);
        farming::apply_season(&mut plot, 184, Some(0.));
        farming::grow_crop(&mut plot, 184).unwrap();
        farming::grow_crop(&mut plot, 215).unwrap();
        assert_eq!(kit["seeds"], 0);
        let emergency = work(kit, &mut plot, "farm_sow", 245);
        assert_eq!(emergency["from_reserve"], 4);
        assert_eq!(plot["seed_reserve"], 0);
        assert_eq!(plot["crop"], "millet");
        let mut state = json!({"people":{"owner":person},"sites":{"s":{"farming":{"version":1,"plots":[plot]}}}});
        let graph = json!({"simulation_day":245,"sites":[{"id":"s","kind":"settlement"}]});
        assert_eq!(farming::validate(&state, &graph), Vec::<String>::new());
        state["sites"]["s"]["farming"]["plots"][0]["seed_reserve"] = json!(4);
        assert!(!farming::validate(&state, &graph).is_empty());
    }
}
