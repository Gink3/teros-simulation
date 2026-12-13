//! A weekly hunt in the pack's home sector or an adjacent one. Wildlife and
//! monster victims are debited immediately, before the next predator chooses.
use super::*;

fn threat(c: &Value) -> i64 {
    let base = match s(&c["species"]) {
        "waterfowl" => 1,
        "deer" => 3,
        "caribou" => 4,
        "boar" => 5,
        "wolf" => 7,
        id => rules().get(id).map_or(0, |r| i(&r["threat"])),
    };
    base + i(&c["population"]).min(16) / 4
}

pub(crate) fn hunt(world: &mut Value, day: i64) {
    if world.get("infestations").is_none() || i(&world["infestations"]["day"]) + 1 != day {
        return;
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
                if i(&p["population"]) == 0 || !array(diet).contains(&p["species"]) {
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
            geography::wildlife::yield_per_animal(s(&victim["species"]))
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_threat_food_and_extinction() {
        let mut w = json!({"regional_plan":{"chunk_grid":[5,1],"seed":2},
            "infestations":{"day":6,"packs":[colony("giant_spider",json!([0,0]),2,"",0,0),colony("wisp",json!([3,0]),1,"",1,0)]},
            "regional_wildlife":{"cohorts":[{"id":"d","species":"deer","population":16,"chunk":[0,0]}]}});
        for seed in 0..32 {
            w["regional_plan"]["seed"] = json!(seed);
            hunt(&mut w, 7);
            assert_eq!(w["regional_wildlife"]["cohorts"][0]["population"], 16);
            assert_eq!(w["infestations"]["packs"][1]["population"], 1);
        }
        w["infestations"]["packs"][0]["population"] = json!(22);
        for seed in 0..32 {
            w["regional_plan"]["seed"] = json!(seed);
            hunt(&mut w, 7);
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
            hunt(&mut w, 14);
            if w["infestations"]["packs"][1]["population"] == 0 {
                break;
            }
        }
        assert_eq!(w["infestations"]["extinct"], json!(["wisp"]));
        assert_eq!(w["infestations"]["packs"][1]["monster_losses"], 1);
        assert_eq!(w["infestations"]["packs"][0]["pack_kills"], 1);
    }
}
