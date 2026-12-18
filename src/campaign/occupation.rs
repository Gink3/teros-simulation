//! Weekly census. Rosters, including empty ones, survive checkpoint reload.
//! Migration transfers existing identities. Only surviving groups can recruit.
use super::*;
use std::collections::BTreeMap;

fn numbers(host: &Value) -> usize {
    array(&host["members"]).len()
}

pub(super) fn weekly(w: &mut Value, day: i64) {
    if w["infestations"]["packs"].is_array() {
        crate::infestations::dens::update(w, day);
        return;
    }
    if day % 7 != 0
        || !array(&w["regional_graph"]["sites"])
            .iter()
            .any(|v| v["kind"] == "settlement")
    {
        return;
    }
    let Ok(atlas) = atlas::index(w) else { return };
    let supplies: BTreeMap<_, _> = array(&w["regional_graph"]["sites"])
        .iter()
        .map(|v| (s(&v["id"]), i(&v["food_reserve"]) - i(&v["population"])))
        .collect();
    let mut hosts = json!({});
    for (id, row) in atlas["landmarks"].as_object().unwrap() {
        let mut host = row["host"].clone();
        let count = numbers(&host);
        if count > 0 {
            let phase = (day / 7 + id.bytes().map(i64::from).sum::<i64>()) % 5;
            let rich = supplies.get(s(&row["town"])).copied().unwrap_or_default() > 0;
            let capacity = i(&row["capacity"]) - if rich { 0 } else { 2 };
            if count as i64 > capacity || phase == 0 && !rich {
                host["members"].as_array_mut().unwrap().pop();
            } else if (count as i64) < capacity && (phase == 1 || rich && phase == 3) {
                host["members"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(format!("{}d{day}", id.replace(',', "x"))));
            }
            let shift = if phase == 0 || !rich && phase == 2 {
                -1
            } else if phase == 1 || rich && phase == 4 {
                1
            } else {
                0
            };
            host["strength"] = json!((i(&host["strength"]) + shift).clamp(1, 5));
        }
        host["capacity"] = row["capacity"].clone();
        hosts[id] = host;
    }
    migrate(&mut hosts, i(&atlas["grid"][0]), day);
    w["landmark_hosts"] = hosts;
}

// Each original group can depart once. Newly established groups wait a week.
fn migrate(hosts: &mut Value, width: i64, day: i64) {
    let mut sources: Vec<_> = hosts
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, h)| numbers(h) >= 3)
        .map(|(id, h)| (-(numbers(h) as i64 * i(&h["strength"])), id.clone()))
        .collect();
    sources.sort();
    for (_, source) in sources {
        let rows = hosts.as_object().unwrap();
        let party = &rows[&source];
        let coords = |key: &str| -> Option<(i64, i64)> {
            let (x, y) = key.split_once(',')?;
            Some((x.parse().ok()?, y.parse().ok()?))
        };
        let Some((x, y)) = coords(&source) else {
            return;
        };
        let dest = rows
            .iter()
            .filter_map(|(id, h)| {
                let (a, b) = coords(id)?;
                let dx = (x - a).abs();
                let distance = dx.min(width - dx) + (y - b).abs();
                if h["since"] == day
                    || h.get("secured_by").is_some()
                    || distance > 12
                    || numbers(h) > 2
                    || numbers(h) > 0
                        && (day % 21 != 0 || i(&h["strength"]) >= i(&party["strength"]))
                {
                    return None;
                }
                Some((numbers(h), distance, id.clone()))
            })
            .min();
        let Some((_, _, dest)) = dest else { continue };
        let mut incoming = party.clone();
        let cap = rows[&dest]["capacity"].as_u64().unwrap_or(8) as usize;
        incoming["capacity"] = json!(cap);
        let n = (numbers(party) / 2).min(cap);
        let moved = hosts[&source]["members"]
            .as_array_mut()
            .unwrap()
            .split_off(numbers(&incoming) - n);
        incoming["members"] = json!(moved);
        incoming["from"] = json!(source);
        incoming["since"] = json!(day);
        hosts[dest] = incoming;
    }
}

pub(super) fn settle(w: &mut Value, old: &Value, ow: &Value) -> Result<()> {
    if old["poi_defeats"] == ow["poi_defeats"] {
        return Ok(());
    }
    let claims = ow["poi_defeats"]
        .as_object()
        .ok_or("Missing landmark casualty ledger")?;
    if claims.len() > 131072
        || old["poi_defeats"]
            .as_object()
            .into_iter()
            .flatten()
            .any(|(key, v)| claims.get(key) != Some(v))
    {
        return Err("Changed landmark casualties".into());
    }
    let mut atlas = atlas::index(w)?;
    for (key, id) in claims {
        if old["poi_defeats"].get(key).is_some() {
            continue;
        }
        let members = atlas["landmarks"]
            .get_mut(s(id))
            .and_then(|r| r["host"]["members"].as_array_mut())
            .ok_or("Unknown occupation")?;
        let n = members
            .iter()
            .position(|v| v == key)
            .ok_or("Unknown landmark casualty")?;
        members.remove(n);
    }
    crate::infestations::dens::losses(w, &mut atlas["landmarks"]);
    for (id, row) in atlas["landmarks"].as_object().unwrap() {
        w["landmark_hosts"][id] = row["host"].clone();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settlers_cross_seam_without_duplication() {
        let mut h = json!({"0,0":{"species":"bandit","members":["a","b","c","d"],"strength":4},"19,0":{"members":[]},"15,1":{"members":[]}});
        migrate(&mut h, 20, 7);
        assert_eq!(h["19,0"]["members"], json!(["c", "d"]));
        assert_eq!(h["0,0"]["members"], json!(["a", "b"]));
        assert_eq!(h["19,0"]["since"], 7);
        assert_eq!(h["15,1"]["members"], json!([]));
    }
    #[test]
    fn census_and_casualties() {
        let chunks = vec![json!({"seed":12,"biomes":["hills"]}); 16];
        let mut w = json!({"regional_plan":{"chunk_grid":[4,4],"chunks":chunks},
        "regional_graph":{"sites":[{"kind":"settlement","chunk":[1,1],"id":"a","food_reserve":30,"population":2}]}});
        weekly(&mut w, 7);
        let (key, h) = w["landmark_hosts"]
            .as_object()
            .unwrap()
            .iter()
            .next()
            .unwrap();
        let key = key.clone();
        let start = h.clone();
        for day in [14, 21, 28, 35] {
            weekly(&mut w, day);
        }
        assert_ne!(w["landmark_hosts"][&key], start);
        let claims: BTreeMap<_, _> = array(&w["landmark_hosts"][&key]["members"])
            .iter()
            .map(|m| (s(m).to_string(), key.clone()))
            .collect();
        let ow = json!({"poi_defeats":claims});
        assert!(settle(&mut w, &json!({}), &json!({"poi_defeats":{"fake":key}})).is_err());
        settle(&mut w, &json!({}), &ow).unwrap();
        weekly(&mut w, 42);
        assert_eq!(numbers(&w["landmark_hosts"][&key]), 0);
        assert!(atlas::index(&w).unwrap()["landmarks"][&key]["occupant"].is_null());
        assert!(settle(&mut w, &ow, &json!({})).is_err());
    }
}
