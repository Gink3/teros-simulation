//! Fairy-tale populations. Seed exactly once, then conserve every individual
//! across family splits. Food competes with human gathering and wildlife.
use crate::{
    geography::{self, watershed},
    util::{array, i, s, whole},
    Result,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

pub(crate) mod dens;
pub(crate) mod food;
pub mod player;
const DEFAULT_PACKS: usize = 96;
const MAX_PACKS: usize = 512;

fn limit(model: &Value) -> usize {
    model["pack_limit"]
        .as_u64()
        .map_or(DEFAULT_PACKS, |v| v as usize)
}

pub fn set_limit(world: &mut Value, value: i64) -> Result<()> {
    if !world["infestations"].is_object()
        || world["regional_graph"].get("day_work").is_some()
        || !(DEFAULT_PACKS as i64..=MAX_PACKS as i64).contains(&value)
        || value < array(&world["infestations"]["packs"]).len() as i64
    {
        return Err("Set --pack-limit=96..512 on a completed infestation day, at least as high as the number of recorded packs".into());
    }
    world["infestations"]["pack_limit"] = json!(value);
    Ok(())
}
const DROP_LIMIT: usize = 256;

fn rules() -> &'static serde_json::Map<String, Value> {
    static RULES: OnceLock<serde_json::Map<String, Value>> = OnceLock::new();
    RULES.get_or_init(|| {
        let mut all: serde_json::Map<String, Value> =
            serde_json::from_str(include_str!("../data/infestations.json"))
                .expect("infestation catalogue");
        let extra: serde_json::Map<String, Value> =
            serde_json::from_str(include_str!("../data/landmark_species.json"))
                .expect("landmark species");
        all.extend(extra);
        all
    })
}
fn roll(seed: i64, key: &str) -> i64 {
    i64::from(geography::geography_seed(seed, key))
}
fn suitable(chunk: &Value, rule: &Value) -> bool {
    !watershed::blocked(chunk)
        && array(&chunk["biomes"])
            .iter()
            .any(|v| array(&rule["biomes"]).contains(v))
}
fn colony(species: &str, location: Value, n: i64, parent: &str, index: usize, day: i64) -> Value {
    let open = if parent.is_empty() { n } else { 0 };
    json!({"id":format!("pack/{species}/{index}"),"species":species,"chunk":location,
 "population":n,"opening_population":open,"parent":parent,"arrivals":n-open,"departures":0,
 "births":0,"hunted":0,"starved":0,"demand":0,"food_consumed":0,"hunger":0,"fed_days":0,
 "founded":day,"last_day":day,"extinct_day":-1})
}
fn opening(plan: &Value, day: i64) -> Vec<Value> {
    let mut packs = vec![];
    let width = i(&plan["chunk_grid"][0]).max(1) as usize;
    let seed = i(&plan["seed"]);
    for (species, rule) in rules() {
        if array(&rule["biomes"]).is_empty() {
            continue;
        }
        let mut places: Vec<_> = array(&plan["chunks"])
            .iter()
            .enumerate()
            .filter(|(_, c)| suitable(c, rule))
            .map(|(k, _)| k)
            .collect();
        if places.is_empty() {
            continue;
        }
        let groups = places.len().div_ceil(40).min(12);
        // Select without replacement in O(number of sectors).
        for n in 0..groups {
            let r = roll(seed, &format!("monster/{species}/start/{n}"));
            let pos = places.swap_remove(r as usize % places.len());
            let count = i(&rule["min"]) + (r / 256) % (1 + i(&rule["max"]) - i(&rule["min"]));
            packs.push(colony(
                species,
                json!([pos % width, pos / width]),
                count,
                "",
                packs.len(),
                day,
            ));
        }
    }
    packs
}

pub fn enable(world: &mut Value) -> Result<()> {
    if !geography::developed(&world["regional_plan"])
        || world["regional_graph"].get("day_work").is_some()
    {
        return Err("Infestations require a completed living_v3 day".into());
    }
    if world.get("infestations").is_none() {
        let day = i(&world["regional_graph"]["simulation_day"]);
        world["infestations"] = json!({"version":1,"started_day":day,"day":day,"packs":opening(&world["regional_plan"],day),"drops":[],"extinct":[]});
    }
    Ok(())
}
fn distance(plan: &Value, a: &Value, b: &Value) -> i64 {
    let mut dx = (i(&a[0]) - i(&b[0])).abs();
    if geography::wraps(plan) {
        dx = dx.min(i(&plan["chunk_grid"][0]) - dx);
    }
    dx + (i(&a[1]) - i(&b[1])).abs()
}
pub(crate) fn nearby(world: &Value, chunk: &Value) -> Option<Value> {
    array(&world["regional_graph"]["sites"])
        .iter()
        .filter(|site| {
            site["kind"] == "settlement"
                && i(&site["population"]) > 0
                && !matches!(s(&site["status"]), "abandoned" | "ruined")
        })
        .map(|site| {
            (
                distance(&world["regional_plan"], chunk, &site["chunk"]),
                s(&site["id"]),
            )
        })
        .filter(|(d, _)| *d <= 1)
        .min()
        .map(|(_, id)| json!(id))
}
pub fn request(world: &mut Value, id: &str) -> Result<()> {
    if world["regional_graph"].get("day_work").is_some() {
        return Err("Request a hunt between days".into());
    }
    let pack =
        crate::util::find(&world["infestations"]["packs"], id).ok_or("Choose a tracked pack")?;
    if pack.get("landmark").is_some() {
        return Err("Hunt this group at its landmark".into());
    }
    if i(&pack["population"]) <= 0 {
        return Err("That pack is extinct".into());
    }
    if nearby(world, &pack["chunk"]).is_none() {
        return Err("Hunts need an inhabited settlement in the same or an adjacent sector".into());
    }
    world["infestations"]["request"] = json!(id);
    Ok(())
}

pub(crate) fn extinction(packs: &[Value]) -> Value {
    Value::Array(
        rules()
            .keys()
            .filter(|k| {
                packs.iter().any(|p| p["species"] == **k)
                    && !packs
                        .iter()
                        .any(|p| p["species"] == **k && i(&p["population"]) > 0)
            })
            .map(|k| json!(k))
            .collect(),
    )
}

fn hunt(world: &mut Value, model: &mut Value, index: usize, day: i64, site: &str) -> Result<bool> {
    let pack = &model["packs"][index];
    let id = s(&pack["id"]);
    let species = s(&pack["species"]);
    let action = format!(
        "{}/monster_hunt/{site}/{day}",
        s(&world["regional_graph"]["world"])
    );
    let militia = pack.get("landmark").is_some();
    let workers = if militia { 2 } else { 1 };
    let proposal = json!({"action_id":action,"kind":"monster_hunt","workers":workers,"day":day,"site":site,"pack":id});
    match crate::actions::claim(world, &proposal) {
        Ok(()) => {}
        Err(e) if crate::actions::is_refusal(&e) => return Ok(false),
        Err(e) => return Err(e),
    }
    let hunter = s(&world["society"]["decisions"][&action]["labor"]["workers"][0]);
    if hunter.is_empty() {
        return Err("Monster hunt missing named worker".into());
    }
    let rule = &rules()[species];
    let score = roll(
        i(&world["regional_plan"]["seed"]),
        &format!("{id}/loot/{}", i(&pack["hunted"])),
    );
    let drop = if !militia && score % 100 < i(&rule["drop_percent"]) {
        rule["drop"].clone()
    } else {
        Value::Null
    };
    let mut event = json!({"action_id":action,"pack":id,"species":species,"site":site,"day":day,"hunter":hunter,"item":drop,"remaining":i(&pack["population"])-1});
    let parts = if militia {
        event["militia"] = world["society"]["decisions"][&action]["labor"]["workers"].clone();
        event["landmark"] = pack["landmark"].clone();
        vec![]
    } else {
        crate::industry::field::harvest(world, &event)?
    };
    if !parts.is_empty() {
        event["parts"] = json!(parts);
    }
    let seq = crate::history::record(
        world,
        "ecology",
        "monster_hunted",
        site,
        event.clone(),
        day,
        "local_infestation",
        pack["chunk"].clone(),
    );
    if seq == 0 {
        return Err("Could not record monster hunt".into());
    }
    crate::actions::complete(world, &action, seq)?;
    if !drop.is_null() {
        let mut item = event.clone();
        item["ordinal"] = pack["hunted"].clone();
        item["id"] = json!(format!("{id}/drop/{}", pack["hunted"]));
        let drops = model["drops"]
            .as_array_mut()
            .ok_or("Invalid monster drops")?;
        if drops.len() >= DROP_LIMIT {
            drops.remove(0);
        }
        drops.push(item);
    }
    let pack = &mut model["packs"][index];
    pack["population"] = event["remaining"].clone();
    pack["hunted"] = json!(i(&pack["hunted"]) + 1);
    if pack["population"] == 0 {
        pack["extinct_day"] = json!(day);
    }
    if militia {
        let host = &mut world["landmark_hosts"][s(&pack["landmark"])];
        host["members"]
            .as_array_mut()
            .ok_or("Missing garrison")?
            .pop();
        host["patrol"] = json!({"town":site,"day":day,"workers":event["militia"]});
        if pack["population"] == 0 {
            host["secured_by"] = json!(site);
            host["secured_day"] = json!(day);
        }
    }
    pack["last_hunt"] = event;
    Ok(true)
}

/// Hunts occupy one worker-day and landmark patrols require two. A requested hunt replaces that day's
/// local patrol. A failed resident choice never creates a kill or reward.
pub(crate) fn patrol(world: &mut Value, day: i64) -> Result<()> {
    if world.get("infestations").is_none()
        || day % 30 != 0 && day % 7 != 0 && world["infestations"].get("request").is_none()
    {
        return Ok(());
    }
    let mut model = world["infestations"].take();
    let request = model.as_object_mut().unwrap().remove("request");
    let mut occupied = BTreeSet::new();
    for index in 0..array(&model["packs"]).len() {
        let pack = &model["packs"][index];
        let militia = pack.get("landmark").is_some();
        if (if militia {
            day % 7 != 0 || request.is_some()
        } else {
            day % 30 != 0 && request.is_none()
        }) || i(&pack["population"]) == 0
            || request.as_ref().is_some_and(|id| pack["id"] != *id)
        {
            continue;
        }
        let town = if militia {
            array(&world["regional_graph"]["sites"])
                .iter()
                .filter(|t| {
                    t["kind"] == "settlement"
                        && i(&t["population"]) >= 8
                        && i(&t["food_reserve"]) >= i(&t["population"])
                        && !matches!(s(&t["status"]), "abandoned" | "ruined" | "stressed")
                        && distance(&world["regional_plan"], &t["chunk"], &pack["chunk"]) <= 2
                })
                .min_by_key(|t| {
                    (
                        distance(&world["regional_plan"], &t["chunk"], &pack["chunk"]),
                        s(&t["id"]),
                    )
                })
                .map(|t| t["id"].clone())
        } else {
            nearby(world, &pack["chunk"])
        };
        let Some(site) = town else {
            continue;
        };
        if !occupied.insert(site.to_string()) {
            continue;
        }
        let success = match hunt(world, &mut model, index, day, s(&site)) {
            Ok(success) => success,
            Err(error) => {
                world["infestations"] = model;
                return Err(error);
            }
        };
        if request.is_some() && !success {
            world["infestations"] = model;
            return Err("Hunt declined or no eligible resident available".into());
        }
    }
    model["extinct"] = extinction(array(&model["packs"]));
    world["infestations"] = model;
    Ok(())
}

fn feed(pack: &mut Value, rule: &Value, day: i64, demand: i64, eaten: i64) {
    pack["demand"] = json!(i(&pack["demand"]) + demand);
    pack["food_consumed"] = json!(i(&pack["food_consumed"]) + eaten);
    pack["last_day"] = json!(day);
    if eaten < demand {
        pack["fed_days"] = json!(0);
        pack["hunger"] = json!(i(&pack["hunger"]) + 1);
        if i(&pack["hunger"]) >= i(&rule["starvation_days"]) {
            pack["hunger"] = json!(0);
            pack["starved"] = json!(i(&pack["starved"]) + 1);
            pack["population"] = json!(i(&pack["population"]) - 1);
            if pack["population"] == 0 {
                pack["extinct_day"] = json!(day);
            }
        }
    } else {
        if eaten > 0 {
            pack["hunger"] = json!(0);
        }
        if i(&pack["population"]) >= 2 {
            let days = i(&pack["fed_days"]) + 1;
            if days >= i(&rule["birth_days"]) {
                let capacity = if pack.get("landmark").is_some() {
                    pack["capacity"].as_i64().unwrap_or(8)
                } else {
                    2 * i(&rule["max"])
                };
                if i(&pack["population"]) < capacity {
                    pack["births"] = json!(i(&pack["births"]) + 1);
                    pack["population"] = json!(i(&pack["population"]) + 1);
                }
                pack["fed_days"] = json!(0);
            } else {
                pack["fed_days"] = json!(days);
            }
        }
    }
}

fn neighbor(plan: &Value, packs: &[Value], p: &Value, day: i64) -> Option<Value> {
    let (width, height) = (i(&plan["chunk_grid"][0]), i(&plan["chunk_grid"][1]));
    let offset = roll(i(&plan["seed"]), &format!("{}/split/{day}", s(&p["id"])));
    let deltas = [(1, 0), (-1, 0), (0, -1), (0, 1)];
    for j in 0..4 {
        let (dx, dy) = deltas[(offset as usize + j) % 4];
        let mut x = i(&p["chunk"][0]) + dx;
        let y = i(&p["chunk"][1]) + dy;
        if geography::wraps(plan) {
            x = x.rem_euclid(width);
        }
        if x < 0 || x >= width || y < 0 || y >= height {
            continue;
        }
        let chunk = json!([x, y]);
        if suitable(
            &plan["chunks"][(y * width + x) as usize],
            &rules()[s(&p["species"])],
        ) && !packs
            .iter()
            .any(|other| other["species"] == p["species"] && other["chunk"] == chunk)
        {
            return Some(chunk);
        }
    }
    None
}

pub(crate) fn advance(world: &mut Value, day: i64) -> Result<()> {
    if world.get("infestations").is_none() {
        return Ok(());
    }
    let mut model = world["infestations"].take();
    if i(&model["day"]) + 1 != day {
        return Err("Infestation calendar gap".into());
    }
    let capacity = limit(&model);
    let packs = model["packs"]
        .as_array_mut()
        .ok_or("Missing monster packs")?;
    let count = packs.len();
    for index in 0..count {
        let p = &mut packs[index];
        let n = i(&p["population"]);
        if n == 0 {
            continue;
        }
        let rule = &rules()[s(&p["species"])];
        let period = i(&rule["meal_days"]);
        let demand = (n + (day + index as i64) % period) / period;
        let point = (i(&p["chunk"][0]) as usize, i(&p["chunk"][1]) as usize);
        let meat = demand.min(i(&p["meals"]));
        p["meals"] = json!(i(&p["meals"]) - meat);
        let eaten = meat + watershed::graze(world, point, day, demand - meat);
        feed(p, rule, day, demand, eaten);
        if p.get("landmark").is_some()
            || packs.len() >= capacity
            || day % 90 != 0
            || i(&packs[index]["population"]) < i(&rule["split"])
            || eaten < demand
            || i(&packs[index]["hunger"]) != 0
        {
            continue;
        }
        if let Some(chunk) = neighbor(&world["regional_plan"], packs, &packs[index], day) {
            let next = packs.len();
            let p = &mut packs[index];
            let emigrants = i(&p["population"]) / 3;
            p["departures"] = json!(i(&p["departures"]) + emigrants);
            p["population"] = json!(i(&p["population"]) - emigrants);
            let child = colony(s(&p["species"]), chunk, emigrants, s(&p["id"]), next, day);
            packs.push(child);
        }
    }
    model["extinct"] = extinction(packs);
    model["day"] = json!(day);
    world["infestations"] = model;
    Ok(())
}

pub(crate) fn errors(world: &Value) -> Vec<String> {
    let Some(model) = world.get("infestations") else {
        return vec![];
    };
    let plan = &world["regional_plan"];
    let day = i(&world["regional_graph"]["simulation_day"]);
    let today = day + i64::from(world["regional_graph"].get("day_work").is_some());
    let start = i(&model["started_day"]);
    let packs = array(&model["packs"]);
    let invalid = || vec!["Invalid monster population ledger".into()];
    if !geography::developed(plan)
        || model.get("request").is_some()
        || model["version"] != 1
        || model["day"] != day
        || !whole(&model["started_day"], 0, day)
        || !model["packs"].is_array()
        || model.get("pack_limit").is_some()
            && !whole(&model["pack_limit"], DEFAULT_PACKS as i64, MAX_PACKS as i64)
        || packs.len() > limit(model)
        || model["extinct"] != extinction(packs)
        || !model["drops"].is_array()
        || array(&model["drops"]).len() > DROP_LIMIT
    {
        return invalid();
    }
    let initial = opening(plan, start);
    if packs.len() < initial.len() {
        return invalid();
    }
    let (width, height) = (i(&plan["chunk_grid"][0]), i(&plan["chunk_grid"][1]));
    let mut departures = BTreeMap::new();
    let mut occupied = BTreeSet::new();
    for (idx, p) in packs.iter().enumerate() {
        let species = s(&p["species"]);
        let Some(rule) = rules().get(species) else {
            return invalid();
        };
        let k = &p["chunk"];
        if p["id"] != format!("pack/{species}/{idx}")
            || !whole(&k[0], 0, width - 1)
            || !whole(&k[1], 0, height - 1)
            || array(k).len() != 2
            || p.get("landmark").is_none()
                && (!occupied.insert((species, i(&k[0]), i(&k[1])))
                    || !suitable(
                        &plan["chunks"][(i(&k[1]) * width + i(&k[0])) as usize],
                        rule,
                    ))
            || !whole(&p["founded"], start, day)
        {
            return invalid();
        }
        if idx < initial.len() {
            if p.get("landmark").is_some() {
                return invalid();
            }
            if [
                "species",
                "chunk",
                "opening_population",
                "arrivals",
                "parent",
                "founded",
            ]
            .iter()
            .any(|key| p[*key] != initial[idx][*key])
            {
                return invalid();
            }
        } else if let Some(id) = p.get("landmark") {
            if id != &json!(format!("{},{}", k[0], k[1]))
                || p.get("capacity").is_some_and(|v| !whole(v, 5, 32))
            {
                return invalid();
            }
            if p["parent"] == "" {
                if !whole(&p["opening_population"], 1, 8) || p["arrivals"] != 0 {
                    return invalid();
                }
            } else {
                let Some(parent) = crate::util::find(&model["packs"], s(&p["parent"])) else {
                    return invalid();
                };
                if parent["species"] != p["species"]
                    || i(&p["founded"]) <= i(&parent["founded"])
                    || i(&p["founded"]) % 7 != 0
                    || distance(plan, k, &parent["chunk"]) > 12
                    || p["opening_population"] != 0
                    || !whole(&p["arrivals"], 2, 4)
                {
                    return invalid();
                }
                *departures.entry(s(&p["parent"])).or_insert(0i64) += i(&p["arrivals"]);
            }
            let host = &world["landmark_hosts"][s(id)];
            if i(&p["population"]) > 0
                && (host["pack"] != p["id"]
                    || host["species"] != p["species"]
                    || array(&host["members"]).len() as i64 != i(&p["population"]))
            {
                return invalid();
            }
        } else {
            let Some(parent) = crate::util::find(&model["packs"], s(&p["parent"])) else {
                return invalid();
            };
            if i(&p["founded"]) <= i(&parent["founded"])
                || i(&p["founded"]) % 90 != 0
                || parent["species"] != species
                || distance(plan, k, &parent["chunk"]) != 1
                || p["opening_population"] != 0
                || !whole(
                    &p["arrivals"],
                    i(&rule["split"]) / 3,
                    2 * i(&rule["max"]) / 3,
                )
            {
                return invalid();
            }
            *departures.entry(s(&p["parent"])).or_insert(0i64) += i(&p["arrivals"]);
        }
        let elapsed = today - i(&p["founded"]);
        let live = i(&p["population"]);
        let bound = if p.get("landmark").is_some() {
            p["capacity"].as_i64().unwrap_or(8).max(8)
        } else {
            2 * i(&rule["max"])
        };
        if [
            "resident_kills",
            "pack_kills",
            "wildlife_kills",
            "monster_losses",
            "player_kills",
            "meals",
        ]
        .iter()
        .any(|key| {
            p.get(*key).is_some()
                && !whole(
                    &p[*key],
                    0,
                    match *key {
                        "meals" => 12,
                        "player_kills" | "monster_losses" => 1000000,
                        _ => (elapsed + 6) / 7,
                    },
                )
        }) || !whole(&p["population"], 0, bound)
            || !whole(&p["hunted"], 0, elapsed)
            || i(&p["hunted"]) > 0
                && (p["last_hunt"]["pack"] != p["id"]
                    || p["last_hunt"]["species"] != p["species"]
                    || !whole(&p["last_hunt"]["day"], i(&p["founded"]) + 1, today)
                    || !world["society"]["people"][s(&p["last_hunt"]["hunter"])].is_object())
            || !whole(&p["starved"], 0, elapsed / i(&rule["starvation_days"]))
            || !whole(&p["births"], 0, elapsed / i(&rule["birth_days"]))
            || !whole(&p["fed_days"], 0, i(&rule["birth_days"]) - 1)
            || !whole(&p["hunger"], 0, i(&rule["starvation_days"]) - 1)
            || !whole(&p["demand"], 0, elapsed * bound)
            || !whole(&p["food_consumed"], 0, i(&p["demand"]))
            || i(&p["births"]) > 0 && i(&p["food_consumed"]) == 0
            || !whole(&p["departures"], 0, 2000)
            || live
                != i(&p["opening_population"]) + i(&p["arrivals"]) + i(&p["births"])
                    - i(&p["monster_losses"])
                    - i(&p["player_kills"])
                    - i(&p["starved"])
                    - i(&p["hunted"])
                    - i(&p["departures"])
            || if live == 0 {
                !whole(
                    &p["extinct_day"],
                    i(&p["founded"]) + i64::from(i(&p["player_kills"]) == 0),
                    today,
                )
            } else {
                p["extinct_day"] != -1 || p["last_day"] != day
            }
        {
            return invalid();
        }
    }
    if packs
        .iter()
        .any(|p| i(&p["departures"]) != departures.get(s(&p["id"])).copied().unwrap_or(0))
    {
        return invalid();
    }
    if !dens::valid(world) {
        return invalid();
    }
    let sum = |key: &str| packs.iter().map(|p| i(&p[key])).sum::<i64>();
    let mut victims = BTreeMap::new();
    for person in world["society"]["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if let Some(pack) = person.get("predator") {
            if person["alive"] != false || !whole(&person["died_day"], start + 1, today) {
                return invalid();
            }
            *victims.entry(s(pack)).or_insert(0i64) += 1;
        }
    }
    if packs
        .iter()
        .any(|p| victims.remove(s(&p["id"])).unwrap_or(0) != i(&p["resident_kills"]))
        || !victims.is_empty()
    {
        return invalid();
    }
    if sum("pack_kills") != sum("monster_losses")
        || sum("wildlife_kills")
            != array(&world["regional_wildlife"]["cohorts"])
                .iter()
                .map(|c| i(&c["monster_losses"]))
                .sum::<i64>()
    {
        return invalid();
    }
    let mut drops = BTreeSet::new();
    for d in array(&model["drops"]) {
        let Some(p) = crate::util::find(&model["packs"], s(&d["pack"])) else {
            return invalid();
        };
        if d["species"] != p["species"]
            || d["item"] != rules()[s(&p["species"])]["drop"]
            || !whole(&d["ordinal"], 0, i(&p["hunted"]) - 1)
            || d["id"] != format!("{}/drop/{}", s(&p["id"]), i(&d["ordinal"]))
            || roll(
                i(&plan["seed"]),
                &format!("{}/loot/{}", s(&p["id"]), i(&d["ordinal"])),
            ) % 100
                >= i(&rules()[s(&p["species"])]["drop_percent"])
            || !drops.insert(s(&d["id"]))
            || s(&d["id"]).is_empty()
            || !whole(&d["day"], i(&p["founded"]) + 1, today)
            || i(&p["hunted"]) == 0
            || !world["society"]["people"][s(&d["hunter"])].is_object()
            || crate::util::find(&world["regional_graph"]["sites"], s(&d["site"])).is_none()
        {
            return invalid();
        }
    }
    vec![]
}

pub(crate) fn project(world: &Value, site: &Value, bundle: &mut Value) {
    let Some(model) = world.get("infestations") else {
        return;
    };
    let plan = &world["regional_plan"];
    let packs: Vec<_> = array(&model["packs"])
        .iter()
        .filter(|p| p.get("landmark").is_none())
        // A ruined site still projects the pack in its own chunk. Keep
        // settlement patrol eligibility independent of map ownership.
        .filter(|p| {
            let exact = array(&world["regional_graph"]["sites"])
                .iter()
                .filter(|v| v["kind"] == "settlement" && v["chunk"] == p["chunk"])
                .map(|v| &v["id"])
                .min_by_key(|v| s(v));
            exact.map_or_else(
                || nearby(world, &p["chunk"]).as_ref() == Some(&site["id"]),
                |id| *id == site["id"],
            )
        })
        .collect();
    let drops: Vec<_> = array(&model["drops"])
        .iter()
        .filter(|d| d["site"] == site["id"])
        .collect();
    bundle["infestations"] = json!({"version":1,"started_day":model["started_day"],"packs":packs,"drops":drops,"extinct":model["extinct"]});
    let mut gems = vec![];
    for (item, biomes) in [
        ("teros:ember_opal", ["desert", "savanna"]),
        ("teros:storm_quartz", ["mountains", "hills"]),
    ] {
        let id = format!("{}/find/{item}", s(&site["id"]));
        if array(&site["biomes"])
            .iter()
            .any(|b| biomes.contains(&s(b)))
            && roll(i(&plan["seed"]), &id) % 100 < 7
        {
            gems.push(json!({"id":id,"item":item}));
        }
    }
    bundle["rare_finds"] = Value::Array(gems);
}
#[cfg(test)]
mod tests {
    use super::*;
    fn world(seed: i64, biome: &str, food: i64) -> Value {
        let mut w = json!({"regional_plan":{"seed":seed,"climate":{"landscape":"living_v3"},"chunk_grid":[2,1],"chunks":vec![json!({"biomes":[biome],"dry_cells":4});2]},
 "regional_graph":{"world":"w","simulation_day":0,"sites":[{"id":"town","kind":"settlement","chunk":[0,0],"population":5,"forage_stock":food},{"id":"vacant","kind":"settlement","chunk":[1,0],"population":0,"forage_stock":food}]},
 "society":{"world":"w","seed":seed,"people":{"a":{"name":"Ada","alive":true,"location":"town","born_day":-7400,"weights":{"work":100,"wait":0}}}}});
        enable(&mut w).unwrap();
        w
    }
    fn run(w: &mut Value, d: i64) {
        w["regional_graph"]["simulation_day"] = json!(d);
        advance(w, d).unwrap();
        assert_eq!(errors(w), Vec::<String>::new());
    }
    #[test]
    fn player_save_and_limits() {
        let mut w = world(42, "hills", 10000);
        assert!(set_limit(&mut w, 513).is_err());
        set_limit(&mut w, 256).unwrap();
        let p = &w["infestations"]["packs"][0];
        let mut save = json!({"kind":"teros_save","format_version":1,
        "interior_state":{"instances":{"town":{"scenario":{"floor":{"rendering":{
            "construction_window":{"world_id":"w","world_seed":42},
            "pack_history":{(s(&p["id"])):{"slain":p["population"],"source_start":0,"source_chunk":p["chunk"],"source_day":0}}
        }}}}}}});
        player::apply(&mut w, &save).unwrap();
        let applied = w.clone();
        player::apply(&mut w, &save).unwrap();
        assert_eq!(applied, w);
        assert_eq!(w["infestations"]["extinct"], json!(["troll"]));
        assert!(errors(&w).is_empty());
        save["interior_state"]["instances"]["town"]["scenario"]["floor"]["rendering"]
            ["construction_window"]["world_id"] = json!("other");
        assert!(player::apply(&mut w, &save).is_err());
        run(&mut w, 1);
        assert_eq!(limit(&w["infestations"]), 256);
    }
    #[test]
    fn feeding_and_starvation() {
        let mut w = world(42, "hills", 20000);
        assert_eq!(w["infestations"]["packs"][0]["species"], "troll");
        for d in 1..480 {
            run(&mut w, d);
        }
        assert_eq!(w["infestations"]["packs"][0]["births"], 0);
        run(&mut w, 480);
        let p = array(&w["infestations"]["packs"]);
        assert_eq!(p[0]["births"], 1);
        let used: i64 = p.iter().map(|v| i(&v["food_consumed"])).sum();
        assert_eq!(
            used + array(&w["regional_graph"]["sites"])
                .iter()
                .map(|s| i(&s["forage_stock"]))
                .sum::<i64>(),
            40000
        );
        let mut dry = world(42, "hills", 0);
        for d in 1..=480 {
            run(&mut dry, d);
        }
        assert_eq!(dry["infestations"]["extinct"], json!(["troll"]));
    }
    #[test]
    fn splinters_conserve_population() {
        let mut w = (0..100)
            .map(|seed| world(seed, "woodland", 10000))
            .find(|w| i(&w["infestations"]["packs"][0]["population"]) >= 12)
            .unwrap();
        let n = i(&w["infestations"]["packs"][0]["population"]);
        for d in 1..=90 {
            run(&mut w, d);
        }
        let mut saved: Value = serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
        run(&mut saved, 91);
        run(&mut w, 91);
        assert_eq!(w, saved);
        let p = array(&w["infestations"]["packs"]);
        assert_eq!(p.len(), 2);
        assert_ne!(p[0]["chunk"], p[1]["chunk"]);
        assert_eq!(i(&p[0]["population"]) + i(&p[1]["population"]), n);
        assert_eq!(p[0]["departures"], p[1]["arrivals"]);
        w["infestations"]["packs"][0]["departures"] = json!(0);
        assert!(!errors(&w).is_empty());
    }
    #[test]
    fn hunts_use_labor_and_reenable_never_respawns() {
        let mut w = (0..100)
            .map(|seed| world(seed, "woodland", 10000))
            .find(|w| roll(i(&w["regional_plan"]["seed"]), "pack/giant_spider/0/loot/0") % 100 < 15)
            .unwrap();
        let id = "pack/giant_spider/0";
        let n = i(&w["infestations"]["packs"][0]["population"]);
        for day in 1..=n {
            request(&mut w, id).unwrap();
            patrol(&mut w, day).unwrap();
            assert!(crate::residents::available_workers(&w, "town", day).is_empty());
            run(&mut w, day);
        }
        assert!(request(&mut w, id).is_err());
        enable(&mut w).unwrap();
        for day in n + 1..=365 {
            run(&mut w, day);
        }
        assert_eq!(w["infestations"]["extinct"], json!(["giant_spider"]));
        let mut b = json!({});
        project(&w, &w["regional_graph"]["sites"][0], &mut b);
        assert_eq!(b["infestations"]["drops"][0]["item"], "teros:spider_silk");
        assert_eq!(b["infestations"]["drops"][0]["hunter"], "a");
        let produced = &w["industry"]["town"]["produced"];
        assert_eq!(i(&produced["carapace"]), n);
        assert_eq!(i(&produced["spider_fang"]) + i(&produced["spider_mask"]), n);
        assert_eq!(w["industry"]["town"]["stock"]["carapace"]["maker"], "a");
        assert!(i(&w["industry"]["town"]["prices"]["carapace"]) > 0);
        w["infestations"]["drops"][0]["ordinal"] = json!(999);
        assert!(!errors(&w).is_empty());
    }
    #[test]
    fn watch_commits_two_workers_and_secures_last_kill() {
        let mut w = world(1, "woodland", 500);
        w["regional_graph"]["sites"][0]["population"] = json!(9);
        w["regional_graph"]["sites"][0]["food_reserve"] = json!(18);
        w["society"]["people"]["b"] = w["society"]["people"]["a"].clone();
        let p = &mut w["infestations"]["packs"][0];
        p["landmark"] = json!("1,0");
        p["population"] = json!(1);
        w["landmark_hosts"] = json!({"1,0":{"members":["m"]}});
        patrol(&mut w, 7).unwrap();
        let h = &w["landmark_hosts"]["1,0"];
        assert_eq!(h["secured_by"], "town");
        assert_eq!(array(&h["patrol"]["workers"]).len(), 2);
        assert!(array(&h["members"]).is_empty());
        assert_eq!(w["infestations"]["packs"][0]["hunted"], 1);
    }
    #[test]
    fn rare_stones_require_local_biomes() {
        let mut w = world(1, "desert", 0);
        let mut site = json!({"id":"s","chunk":[0,0],"biomes":["desert"]});
        let mut b = json!({});
        for seed in 1..200 {
            w["regional_plan"]["seed"] = json!(seed);
            project(&w, &site, &mut b);
            if !array(&b["rare_finds"]).is_empty() {
                break;
            }
        }
        assert_eq!(b["rare_finds"][0]["item"], "teros:ember_opal");
        let first = b.clone();
        project(&w, &site, &mut b);
        assert_eq!(first, b);
        site["biomes"] = json!(["grassland"]);
        project(&w, &site, &mut b);
        assert_eq!(b["rare_finds"], json!([]));
    }
}
