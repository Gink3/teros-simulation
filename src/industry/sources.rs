//! The same local reserves back resident workshops and expedition harvests.
use super::*;
use crate::util::whole;
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Node {
    pub(super) method: String,
    remaining: i64,
    pub(super) capacity: i64,
    pub(super) hidden: bool,
    taken: i64,
    pub(super) affinity: f64,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Lore {
    pub(super) density: i64,
    pub(super) sites: Map<String, Node>,
    pub(super) known_spells: Vec<String>,
    pub(super) traces: Vec<Value>,
    pub(super) opportunities: Vec<Value>,
    pub(super) discoveries: i64,
    pub(super) manuscripts: i64,
    pub(super) casts: i64,
    pub(super) spoiled: i64,
    pub(super) preservation: Counts,
}
impl Lore {
    pub(super) fn trace(&mut self, event: Value) {
        if self.traces.len() >= 24 {
            self.traces.remove(0);
        }
        self.traces.push(event)
    }
}
pub(super) fn survey(t: &mut Town, w: &Value, site: &str, biomes: &Value, day: i64) {
    let seed = i(&w["regional_plan"]["seed"]);
    t.lore.density = (roll(seed, &format!("aether/{site}")) % 100 + 1) as i64;
    let herd = &w["society"]["husbandry"]["sites"][site];
    for (k, g) in catalog() {
        if !g
            .biomes
            .iter()
            .any(|b| array(biomes).iter().any(|a| a == b))
        {
            continue;
        }
        let method = g.method.as_str();
        let terrain = roll(seed, &format!("source/{site}/{k}"));
        let uncommon = g.price >= 7;
        if g.wild_source && uncommon && terrain % 9 != 0 && !t.deposits.contains_key(k) {
            continue;
        }
        let finite = matches!(method, "mine" | "quarry" | "dig");
        let capacity = if uncommon {
            4 + (terrain % 9) as i64
        } else {
            24 + (terrain % 25) as i64
        };
        let node = t.lore.sites.entry(k.clone()).or_insert_with(|| {
            let hidden = finite && uncommon && terrain % 3 == 0;
            let affinity = if uncommon || terrain % 5 == 0 {
                1. + (3 + t.lore.density / 12) as f64 / 100.
            } else {
                1.
            };
            Node {
                capacity: capacity.max(count(&t.deposits, k)),
                method: method.into(),
                hidden,
                affinity,
                ..Default::default()
            }
        });
        let reserve = t.deposits.entry(k.clone()).or_insert(node.capacity);
        match method {
            // Animals are never a passive pile of raw commodities.
            "hunt" => *reserve = 0,
            "milk" | "shear" => {
                let fed = i(&herd["population"]) > 0 && i(&herd["hunger"]) == 0;
                let eligible = if method == "milk" {
                    herd["species"] == "goat"
                        && i(&herd["last_birth"]) > 0
                        && day - i(&herd["last_birth"]) <= 60
                } else {
                    herd["species"] == "sheep"
                };
                if !fed || !eligible {
                    *reserve = 0
                } else if node.method == "milk" || day % 91 == 2 {
                    *reserve = i(&herd["population"]).min(node.capacity)
                } else {
                    *reserve = (*reserve).min(i(&herd["population"]))
                }
            }
            _ if node.hidden => *reserve = 0,
            _ if !finite => {
                let period = match method {
                    "log" => 364,
                    "farm" => 91,
                    "apiary" => 91,
                    _ => 56,
                };
                if day % period == 2 {
                    *reserve = (*reserve + if uncommon { 1 } else { 4 }).min(node.capacity)
                }
            }
            _ => (),
        }
        node.remaining = *reserve;
    }
}
pub(super) fn refresh(t: &mut Town, site: &str, day: i64) {
    let mut offers = vec![];
    if let Some(order) = &t.order {
        offers.push(json!({"kind":"commission","product":order.product,"person":order.buyer,"site":site,"day":order.day,"price":order.price}));
    }
    for (k, node) in &mut t.lore.sites {
        node.remaining = count(&t.deposits, k);
        if node.hidden {
            offers.push(json!({"kind":"prospect","product":k,"site":site,"day":day,"person":""}));
        }
    }
    for (trade, shop) in &t.shops {
        if shop.closed || shop.level == 0 {
            continue;
        }
        if shop.orders >= 3 {
            offers.push(json!({"kind":"apprenticeship","person":shop.owner,"product":trade,"site":site,"day":day}));
        }
    }
    offers.truncate(12);
    t.lore.opportunities = offers;
}
pub(super) fn valid(t: &Town) -> bool {
    let l = &t.lore;
    (0..=100).contains(&l.density)
        && l.traces.len() <= 24
        && l.opportunities.len() <= 12
        && l.sites.iter().all(|(k, v)| {
            catalog()
                .get(k)
                .is_some_and(|g| !g.biomes.is_empty() && g.method == v.method)
                && (1..=1000).contains(&v.capacity)
                && (0..=v.capacity).contains(&v.remaining)
                && v.remaining == count(&t.deposits, k)
                && (!v.hidden || v.remaining == 0)
                && (0..=10_000_000).contains(&v.taken)
                && (1.0..=1.2).contains(&v.affinity)
        })
}
pub(super) fn grow(t: &mut Town) -> Option<String> {
    let (k, node) = t.lore.sites.iter().find(|(k, v)| {
        matches!(v.method.as_str(), "farm" | "forage") && count(&t.deposits, k) < v.capacity
    })?;
    let k = k.clone();
    let amount = (node.capacity - count(&t.deposits, &k)).min(2);
    add(&mut t.deposits, &k, amount);
    Some(k)
}
pub(super) fn reveal(t: &mut Town) -> Option<String> {
    let (k, node) = t.lore.sites.iter_mut().find(|(_, v)| v.hidden)?;
    node.hidden = false;
    t.deposits.insert(k.clone(), node.capacity);
    t.lore.discoveries += 1;
    Some(k.clone())
}
pub(crate) fn project(w: &Value, site: &Value, bundle: &mut Value) -> Result<()> {
    let id = s(&site["id"]);
    if i(&site["population"]) > 0 && crate::geography::developed(&w["regional_plan"]) {
        let trainers = super::martial::trainers(w, id);
        if !trainers.is_empty() {
            bundle["trainers"] = json!(trainers);
        }
    }
    if let Some(saved) = w["industry"].get(id) {
        bundle["industry"] = saved.clone();
    }
    if !crate::geography::developed(&w["regional_plan"])
        || i(&site["population"]) == 0
        || bundle["industry"]["lore"].is_object()
    {
        return Ok(());
    }
    // A freshly generated region may not have seen its first workweek.
    let mut t = town(w, id)?;
    survey(&mut t, w, id, &site["biomes"], i(&bundle["day"]));
    refresh(&mut t, id, i(&bundle["day"]));
    bundle["industry"] = json!(t);
    Ok(())
}
pub(super) fn town(w: &Value, id: &str) -> Result<Town> {
    match w["industry"].get(id) {
        None => Ok(Town::default()),
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| e.to_string()),
    }
}
#[derive(Default)]
pub(crate) struct Pending(Map<String, Town>);
impl Pending {
    pub(crate) fn collect(
        &mut self,
        w: &Value,
        window: &Value,
        harvest: &Value,
        surveys: &Value,
    ) -> Result<()> {
        let id = s(&window["window"]["site"]);
        let site =
            crate::util::find(&w["regional_graph"]["sites"], id).ok_or("Unknown harvest site")?;
        let day = i(&w["regional_graph"]["simulation_day"]);
        if !crate::geography::developed(&w["regional_plan"]) || self.0.contains_key(id) {
            return Err("Invalid or duplicate harvest map".into());
        }
        let mut t = town(w, id)?;
        if t.lore.sites.is_empty() {
            survey(&mut t, w, id, &site["biomes"], day);
        }
        let mut changed = false;
        for (k, when) in surveys.as_object().ok_or("Invalid prospect ledger")? {
            let node = t.lore.sites.get_mut(k).ok_or("Unknown prospect")?;
            if !whole(when, 0, day) {
                return Err("Invalid prospect day".into());
            }
            if !node.hidden {
                continue;
            }
            if i(when) != day || i(&site["population"]) == 0 {
                return Err("Stale prospect".into());
            }
            node.hidden = false;
            node.remaining = node.capacity;
            t.deposits.insert(k.clone(), node.capacity);
            t.lore.discoveries += 1;
            t.lore
                .trace(json!({"kind":"discovery","person":"player","product":k,"day":day}));
            changed = true;
        }
        for (k, v) in harvest.as_object().ok_or("Invalid harvest ledger")? {
            let node = t.lore.sites.get_mut(k).ok_or("Unknown local source")?;
            if !whole(&v["quantity"], 0, 10_000_000) || !whole(&v["day"], 0, day) {
                return Err("Invalid harvest quantity or day".into());
            }
            let delta = i(&v["quantity"]) - node.taken;
            if delta <= 0 {
                continue;
            }
            if i(&v["day"]) != day
                || i(&site["population"]) == 0
                || node.hidden
                || delta > node.remaining
                || delta > count(&t.deposits, k)
            {
                return Err(format!("Stale or excessive player harvest of {k} at {id}"));
            }
            node.taken += delta;
            add(&mut t.deposits, k, -delta);
            record(
                &mut t,
                json!({"operation":"player_harvest","product":k,"day":day,"quantity":delta}),
            );
            changed = true;
        }
        if changed {
            refresh(&mut t, id, day);
            update_prices(&mut t, day);
            self.0.insert(id.into(), t);
        }
        Ok(())
    }
    pub(crate) fn commit(self, w: &mut Value) {
        for (id, t) in self.0 {
            w["industry"][id] = json!(t)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn player_discovery_and_harvest_are_atomic_and_cumulative() {
        let mut w = json!({"regional_plan":{"seed":4,"climate":{"landscape":"living_v3"}},"regional_graph":{"simulation_day":10,"world":"test","sites":[{"id":"a","population":2,"biomes":["savanna","grassland"]}]}});
        let mut t = Town::default();
        survey(&mut t, &w, "a", &json!(["savanna", "grassland"]), 10);
        assert_eq!(count(&t.deposits, "goat_milk"), 0);
        let node = t.lore.sites.get_mut("sunstone").unwrap();
        node.hidden = true;
        node.remaining = 0;
        let quantity = node.capacity;
        assert!(node.affinity > 1.);
        t.deposits.insert("sunstone".into(), 0);
        w["industry"]["a"] = json!(t);
        let save = |day, qty| json!({"kind":"teros_save","format_version":1,"fixture":{"floor":{"rendering":{"construction_window":{"world_id":"test","world_seed":4,"window":{"site":"a"}},"prospect_history":{"sunstone":day},"resource_harvest":{"sunstone":{"day":day,"quantity":qty}}}}}});
        use crate::infestations::player::apply;
        let before = w.clone();
        assert!(apply(&mut w, &save(10, quantity + 1)).is_err());
        assert!(apply(&mut w, &save(9, 1)).is_err());
        assert_eq!(w, before);
        apply(&mut w, &save(10, quantity)).unwrap();
        let after = w.clone();
        apply(&mut w, &save(10, quantity)).unwrap();
        assert_eq!(w, after);
        let mut t = town(&w, "a").unwrap();
        survey(&mut t, &w, "a", &json!(["savanna", "grassland"]), 93);
        assert!(valid(&t));
        assert_eq!(count(&t.deposits, "sunstone"), 0);
        assert_eq!(t.lore.discoveries, 1);
    }
}
