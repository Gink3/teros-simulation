//! A weekly hunt in the pack's home sector or an adjacent one. Wildlife and
//! monster victims are debited immediately, before the next predator chooses.
use super::*;

pub(crate) fn web() -> &'static Value {
    static TABLE: OnceLock<Value> = OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("../../data/food_web.json")).unwrap())
}

pub(super) fn threat(c: &Value) -> i64 {
    let id = s(&c["species"]);
    let base = rules()
        .get(id)
        .map_or_else(|| geography::wildlife::prey(id).0, |r| i(&r["threat"]));
    base + i(&c["population"]).min(16) / 4
}

pub(crate) fn hunt(world: &mut Value, day: i64) -> Result<()> {
    if world.get("infestations").is_none() || i(&world["infestations"]["day"]) + 1 != day {
        return Ok(());
    }
    let mut model = world["infestations"].take();
    let packs = model["packs"].as_array_mut().unwrap();
    let seed = i(&world["regional_plan"]["seed"]);
    // Only index locations. Always consult live counts when selecting prey.
    let mut sectors = BTreeMap::<(i64, i64), Vec<usize>>::new();
    let width = i(&world["regional_plan"]["chunk_grid"][0]);
    let wraps = geography::wraps(&world["regional_plan"]);
    for (j, c) in array(&world["regional_wildlife"]["cohorts"])
        .iter()
        .chain(packs.iter())
        .enumerate()
    {
        if i(&c["population"]) > 0 {
            sectors
                .entry((i(&c["chunk"][0]), i(&c["chunk"][1])))
                .or_default()
                .push(j);
        }
    }
    for idx in 0..packs.len() {
        let predator = &packs[idx];
        if predator["population"] == 0 {
            continue;
        }
        let strength = threat(predator);
        packs[idx]["threat"] = json!(strength);
        let predator = &packs[idx];
        let diet = &rules()[s(&predator["species"])]["prey"];
        if array(diet).is_empty() || (day + idx as i64) % 7 != 0 || i(&predator["meals"]) > 0 {
            continue;
        }
        let rows = array(&world["regional_wildlife"]["cohorts"]);
        let (x, y) = (i(&predator["chunk"][0]), i(&predator["chunk"][1]));
        let selected = [(x, y), (x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
            .into_iter()
            .filter_map(|(a, b)| sectors.get(&(if wraps { a.rem_euclid(width) } else { a }, b)))
            .flatten()
            .filter_map(|&j| {
                let p = if j < rows.len() {
                    &rows[j]
                } else {
                    &packs[j - rows.len()]
                };
                let category = if j < rows.len() {
                    "wildlife"
                } else {
                    "monster"
                };
                if i(&p["population"]) == 0
                    || p["species"] == predator["species"]
                    || !array(diet).iter().any(|k| k == category)
                {
                    return None;
                }
                let range = distance(&world["regional_plan"], &predator["chunk"], &p["chunk"]);
                let margin = strength - threat(p) - range;
                if range > 1 || margin <= 0 {
                    return None;
                }
                let score = margin * 3 + i(&p["population"]).min(12) - range * 4;
                Some((score, j, margin))
            })
            .max();
        let Some((_, j, margin)) = selected else {
            if array(diet).iter().any(|v| v == "resident") {
                raid(world, &mut packs[idx], day)?;
            }
            continue;
        };
        let key = format!("hunt/{day}/{}/{}", predator["id"], j);
        if roll(seed, &key) % 100 >= (20 + margin * 8 + i(&predator["hunger"]) * 3).min(90) {
            continue;
        }
        let wild = j < rows.len();
        let victim = if wild {
            &mut world["regional_wildlife"]["cohorts"][j]
        } else {
            &mut packs[j - rows.len()]
        };
        let meals = if wild {
            geography::wildlife::prey(s(&victim["species"])).1
        } else {
            i(&rules()[s(&victim["species"])]["yield"])
        };
        let receipt = json!({"day":day,"prey":victim["id"],"species":victim["species"],"chunk":victim["chunk"],"meals":meals});
        victim["population"] = json!(i(&victim["population"]) - 1);
        victim["monster_losses"] = json!(i(&victim["monster_losses"]) + 1);
        if !wild && victim["population"] == 0 {
            victim["extinct_day"] = json!(day);
        }
        let pack = &mut packs[idx];
        let counter = if wild { "wildlife_kills" } else { "pack_kills" };
        pack[counter] = json!(i(&pack[counter]) + 1);
        pack["last_prey"] = receipt;
        pack["meals"] = json!(meals);
    }
    model["extinct"] = extinction(packs);
    world["infestations"] = model;
    Ok(())
}

// Exposed settlements are a last resort. Never charge a resident action
// or award a second player drop for a monster's kill.
fn raid(world: &mut Value, pack: &mut Value, day: i64) -> Result<()> {
    let Some(site) = nearby(world, &pack["chunk"]) else {
        return Ok(());
    };
    let id = s(&site);
    let seed = i(&world["regional_plan"]["seed"]);
    let sites = array(&world["regional_graph"]["sites"]);
    let index = sites.iter().position(|v| v["id"] == site).unwrap();
    let town = &sites[index];
    let defense = distance(&world["regional_plan"], &town["chunk"], &pack["chunk"])
        + i(&town["population"]).min(24) / 4
        + if crate::residents::works::has(&world["society"], id, "hall") {
            3
        } else {
            0
        };
    let power = threat(pack) - defense;
    if power <= 0 || day - i(&town["last_predation"]) < 30 {
        return Ok(());
    }
    let mut targets = crate::residents::members_in_state(&world["society"], id);
    targets.retain(|pid| {
        let p = &world["society"]["people"][pid];
        let race = p["race_id"].as_str().unwrap_or("human");
        let risk = web()["residents"][race]["threat"].as_i64().unwrap_or(5)
            + i(&p["skills"]["combat"]) / 10;
        !crate::residents::adventuring(&world["society"], pid)
            && day - i(&p["born_day"]) >= 16 * 365 && power > risk
    });
    if targets.is_empty() {
        return Ok(());
    }
    let key = format!("raid/{day}/{}/{}", s(&pack["id"]), id);
    if roll(seed, &key) % 100 >= (power + i(&pack["hunger"]) * 2).min(25) {
        return Ok(());
    }
    let victim = &targets[roll(seed, &format!("{key}/victim")) as usize % targets.len()];
    let p = &mut world["society"]["people"][victim];
    let race = p["race_id"].as_str().unwrap_or("human").to_owned();
    p["alive"] = json!(false);
    p["died_day"] = json!(day);
    p["predator"] = pack["id"].clone();
    let site = &mut world["regional_graph"]["sites"][index];
    site["population"] = json!(i(&site["population"]) - 1);
    site["last_predation"] = json!(day);
    let chunk = site["chunk"].clone();
    pack["resident_kills"] = json!(i(&pack["resident_kills"]) + 1);
    pack["meals"] = json!(6);
    pack["last_prey"] = json!({"day":day,"prey":victim,"species":race,"chunk":chunk,"meals":6,"pack":pack["id"],"site":id});
    crate::history::record(
        world,
        "ecology",
        "monster_predation",
        id,
        pack["last_prey"].clone(),
        day,
        "settlement_raid",
        chunk,
    );
    crate::government::reconcile(world, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_resident_predation_and_defenses() {
        for race in ["human", "elf", "dwarf", "new_race"] {
            let mut w = json!({"regional_plan":{"chunk_grid":[1,1],"seed":0},
                "regional_graph":{"world":"w","sites":[{"id":"s","kind":"settlement","population":1,"chunk":[0,0]}]},
                "society":{"people":{"a":{"alive":true,"location":"s","born_day":-8000,"race_id":race,"skills":{"combat":100}}}}});
            let mut troll = colony("troll", json!([0, 0]), 8, "", 0, 0);
            for seed in 0..100 {
                w["regional_plan"]["seed"] = json!(seed);
                raid(&mut w, &mut troll, 42).unwrap();
            }
            assert_eq!(w["society"]["people"]["a"]["alive"], true);
            w["society"]["people"]["a"]["skills"]["combat"] = json!(0);
            for seed in 0..100 {
                w["regional_plan"]["seed"] = json!(seed);
                raid(&mut w, &mut troll, 42).unwrap();
            }
            assert_eq!(w["society"]["people"]["a"]["alive"], false);
            assert_eq!(w["regional_graph"]["sites"][0]["population"], 0);
            assert_eq!(troll["resident_kills"], 1);
            assert_eq!(troll["last_prey"]["species"], race);
        }
    }
    #[test]
    fn local_threat_food_and_extinction() {
        let mut w = json!({"regional_plan":{"chunk_grid":[5,1],"seed":2},
            "infestations":{"day":6,"packs":[colony("giant_spider",json!([0,0]),2,"",0,0),colony("wisp",json!([3,0]),1,"",1,0)]},
            "regional_wildlife":{"cohorts":[{"id":"d","species":"deer","population":16,"chunk":[0,0]}]}});
        for seed in 0..32 {
            w["regional_plan"]["seed"] = json!(seed);
            hunt(&mut w, 7).unwrap();
            assert_eq!(w["regional_wildlife"]["cohorts"][0]["population"], 16);
            assert_eq!(w["infestations"]["packs"][1]["population"], 1);
        }
        w["infestations"]["packs"][0]["population"] = json!(22);
        for seed in 0..32 {
            w["regional_plan"]["seed"] = json!(seed);
            hunt(&mut w, 7).unwrap();
            if w["infestations"]["packs"][0]["wildlife_kills"] == 1 {
                break;
            }
        }
        assert_eq!(w["regional_wildlife"]["cohorts"][0]["population"], 15);
        assert_eq!(w["infestations"]["packs"][0]["meals"], 12);
        // The herd moves out of range and a smaller target moves in.
        w["regional_wildlife"]["cohorts"][0]["chunk"] = json!([4, 0]);
        w["infestations"]["packs"][1]["chunk"] = json!([1, 0]);
        w["infestations"]["packs"][0]["meals"] = json!(0);
        w["infestations"]["day"] = json!(13);
        for seed in 0..32 {
            w["regional_plan"]["seed"] = json!(seed);
            hunt(&mut w, 14).unwrap();
            if w["infestations"]["packs"][1]["population"] == 0 {
                break;
            }
        }
        assert_eq!(w["infestations"]["extinct"], json!(["wisp"]));
        assert_eq!(w["infestations"]["packs"][1]["monster_losses"], 1);
        assert_eq!(w["infestations"]["packs"][0]["pack_kills"], 1);
    }
}
