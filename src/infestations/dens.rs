//! A landmark host is a tactical view of one pack. Dead packs remain in
//! the regional ledger, so a later occupation always has a new identity.
use super::*;

fn point(id: &str) -> Value {
    let (x, y) = id.split_once(',').unwrap();
    json!([x.parse::<i64>().unwrap(), y.parse::<i64>().unwrap()])
}

fn project(host: &mut Value, p: &Value, day: i64) {
    let count = i(&p["population"]) as usize;
    let members = host["members"].as_array_mut().unwrap();
    members.truncate(count);
    while members.len() < count {
        members.push(json!(format!(
            "p{}d{day}n{}",
            s(&p["id"]).rsplit('/').next().unwrap(),
            members.len()
        )));
    }
    host["pack"] = p["id"].clone();
    host["hunger"] = json!(i(&p["hunger"]));
    host["threat"] = json!(food::threat(p));
    host["strength"] = json!(((food::threat(p) + 1) / 2 - i(&p["hunger"]) / 3).clamp(1, 5));
}

// Called after feeding. Enrol newly discovered sites once, including
// pre-integration saved rosters. Empty sites wait for real emigrants.
pub(crate) fn update(w: &mut Value, day: i64) {
    let towns = array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|v| v["kind"] == "settlement")
        .count();
    let discover = w["infestations"].get("sized").is_none()
        || day % 7 == 0
        || w["infestations"]["dens"] != towns;
    let atlas = if discover {
        crate::campaign::atlas::index(w).ok()
    } else {
        None
    };
    let model = &w["infestations"];
    let cap = limit(model);
    let extinct = model["extinct"].clone();
    let mut hosts = w["landmark_hosts"].take();
    if !hosts.is_object() {
        hosts = json!({});
    }
    let mut model = w["infestations"].take();
    let upgrading = model.get("dens").is_none();
    let packs = model["packs"].as_array_mut().unwrap();
    if let Some(atlas) = atlas.as_ref() {
        for (id, row) in atlas["landmarks"].as_object().unwrap() {
            if hosts[id].get("enrolled").is_some() {
                continue;
            }
            let legacy = hosts[id].is_object() && upgrading;
            let mut host = row["host"].clone();
            let species = s(&host["species"]).to_owned();
            let n = array(&host["members"]).len() as i64;
            // Wild species enter new sites by splitting, never by spawning
            // a second copy of the region's initial infestation.
            if n > 0
                && packs.len() < cap
                && !array(&extinct).contains(&host["species"])
                && (legacy || matches!(species.as_str(), "bandit" | "skeleton"))
            {
                let mut p = colony(&species, point(id), n, "", packs.len(), day);
                p["landmark"] = json!(id);
                p["capacity"] = row["capacity"].clone();
                project(&mut host, &p, day);
                packs.push(p);
            } else {
                host["members"] = json!([]);
            }
            host["enrolled"] = json!(true);
            hosts[id] = host;
        }
    }
    for p in packs.iter_mut() {
        if let (Some(a), Some(id)) = (atlas.as_ref(), p["landmark"].as_str()) {
            if let Some(capacity) = a["landmarks"][id].get("capacity") {
                p["capacity"] = capacity.clone();
            }
        }
        if let Some(id) = p["landmark"].as_str() {
            if hosts[id]["pack"] == p["id"] {
                project(&mut hosts[id], p, day);
            }
        }
    }
    if day % 7 == 0 && packs.len() < cap {
        if let Some(atlas) = atlas.as_ref() {
            colonize(
                &w["regional_plan"],
                packs,
                &mut hosts,
                &atlas["landmarks"],
                day,
                cap,
            );
        }
    }
    w["landmark_hosts"] = hosts;
    if discover && atlas.is_some() {
        model["sized"] = json!(true);
    }
    model["dens"] = json!(towns);
    w["infestations"] = model;
    refresh(w);
}

fn colonize(
    plan: &Value,
    packs: &mut Vec<Value>,
    hosts: &mut Value,
    sites: &Value,
    day: i64,
    cap: usize,
) {
    // Match distinct parents and destinations once per week. Prefer local, well-fed groups. The new
    // pack is charged to the parent's departures exactly like a wild split.
    let mut options = Vec::new();
    for (id, _) in sites.as_object().unwrap() {
        if hosts[id].get("secured_by").is_some() || !array(&hosts[id]["members"]).is_empty() {
            continue;
        }
        let dest = point(id);
        for (idx, p) in packs.iter().enumerate() {
            let n = i(&p["population"]);
            if n < 4
                || i(&p["hunger"]) > 0
                || i(&p["food_consumed"]) == 0
                || i(&p["founded"]) >= day
            {
                continue;
            }
            let d = distance(plan, &p["chunk"], &dest);
            if d > 12 {
                continue;
            }
            options.push((d, -n, idx, id));
        }
    }
    options.sort_unstable();
    let mut sent = BTreeSet::new();
    for (_, _, idx, id) in options {
        if packs.len() >= cap {
            break;
        }
        if !array(&hosts[id]["members"]).is_empty() || !sent.insert(idx) {
            continue;
        }
        let next = packs.len();
        let src = &mut packs[idx];
        let n = (i(&src["population"]) / 2).min(4);
        let mut child = colony(s(&src["species"]), point(id), n, s(&src["id"]), next, day);
        child["landmark"] = json!(id);
        child["capacity"] = json!(sites[id]["capacity"].as_i64().unwrap_or(8));
        src["departures"] = json!(i(&src["departures"]) + n);
        src["population"] = json!(i(&src["population"]) - n);
        let from = format!("{},{}", src["chunk"][0], src["chunk"][1]);
        let members = if let Some(origin) = src["landmark"].as_str() {
            let moved = hosts[origin]["members"]
                .as_array_mut()
                .unwrap()
                .split_off(i(&src["population"]) as usize);
            project(&mut hosts[origin], src, day);
            moved
        } else {
            vec![]
        };
        hosts[id] = json!({"enrolled":true,"species":child["species"],"members":members,"from":from,"since":day});
        project(&mut hosts[id], &child, day);
        packs.push(child);
    }
}

fn refresh(w: &mut Value) {
    w["infestations"]["extinct"] = extinction(array(&w["infestations"]["packs"]));
}

// All claims are checked against a staged atlas by the caller.
pub(crate) fn losses(w: &mut Value, sites: &mut Value) {
    let day = i(&w["regional_graph"]["simulation_day"]);
    let Some(packs) = w
        .get_mut("infestations")
        .and_then(|m| m.get_mut("packs"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for p in packs {
        let Some(id) = p["landmark"].as_str() else {
            continue;
        };
        let Some(row) = sites.get_mut(id) else {
            continue;
        };
        let host = &mut row["host"];
        if host["pack"] != p["id"] {
            continue;
        }
        let count = array(&host["members"]).len() as i64;
        let delta = i(&p["population"]) - count;
        if delta > 0 {
            p["player_kills"] = json!(i(&p["player_kills"]) + delta);
            p["population"] = json!(count);
            if count == 0 {
                p["extinct_day"] = json!(day);
            }
            project(host, p, day);
        }
    }
    refresh(w);
}

pub(super) fn valid(w: &Value) -> bool {
    if w["infestations"].get("dens").is_none() {
        return true;
    }
    let packs: BTreeMap<_, _> = array(&w["infestations"]["packs"])
        .iter()
        .map(|p| (s(&p["id"]), p))
        .collect();
    let mut seen = BTreeSet::new();
    for (key, h) in w["landmark_hosts"].as_object().into_iter().flatten() {
        let members = array(&h["members"]);
        if h.get("secured_by").is_some()
            && (!members.is_empty() || s(&h["secured_by"]).is_empty() || i(&h["secured_day"]) < 1)
        {
            return false;
        }
        if !h["members"].is_array()
            || members
                .iter()
                .any(|m| s(m).is_empty() || !seen.insert(s(m)))
        {
            return false;
        }
        if let Some(id) = h.get("pack") {
            let Some(p) = packs.get(s(id)) else {
                return false;
            };
            if p["landmark"] != *key
                || p["species"] != h["species"]
                || i(&p["population"]) != members.len() as i64
            {
                return false;
            }
        } else if !members.is_empty() {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiple_groups_skip_sealed_sites_and_grow_to_floor_capacity() {
        let mut packs = vec![];
        for n in 0..2 {
            let mut p = colony("troll", json!([n, 0]), 8, "", n, 0);
            p["food_consumed"] = json!(2);
            packs.push(p);
        }
        let sites = json!({"0,0":{"capacity":5},"1,0":{"capacity":6},"2,0":{"capacity":24}});
        let mut hosts = json!({"0,0":{"members":[],"secured_by":"a"},"1,0":{"members":[]},"2,0":{"members":[]}});
        colonize(&json!({}), &mut packs, &mut hosts, &sites, 7, 96);
        assert_eq!(packs.len(), 4);
        assert_eq!(hosts["0,0"]["members"], json!([]));
        assert_ne!(packs[2]["parent"], packs[3]["parent"]);
        for p in &mut packs[2..] {
            for day in 8..45 {
                feed(p, &json!({"birth_days":1}), day, 1, 1);
            }
            assert_eq!(p["population"], sites[s(&p["landmark"])]["capacity"]);
        }
    }
    #[test]
    fn occupation_conserves_emigrants_and_does_not_reseed() {
        let mut parent = colony("troll", json!([0, 0]), 8, "", 0, 0);
        parent["food_consumed"] = json!(4);
        let mut packs = vec![parent];
        let mut hosts = json!({"1,0":{"members":[]}});
        let sites = json!({"1,0":{}});
        colonize(&json!({}), &mut packs, &mut hosts, &sites, 7, 96);
        assert_eq!(packs[0]["population"], 4);
        assert_eq!(packs[1]["arrivals"], packs[0]["departures"]);
        assert_eq!(packs[1]["species"], "troll");
        assert_eq!(array(&hosts["1,0"]["members"]).len(), 4);
        let mut w = json!({"regional_graph":{"simulation_day":8},"infestations":{"packs":packs,"dens":1},"landmark_hosts":hosts});
        assert!(valid(&w));
        let mut staged = json!({"1,0":{"host":hosts["1,0"]}});
        staged["1,0"]["host"]["members"] = json!([]);
        losses(&mut w, &mut staged);
        assert_eq!(w["infestations"]["packs"][1]["player_kills"], 4);
        assert_eq!(w["infestations"]["packs"][1]["extinct_day"], 8);
        assert!(!valid(&w));
        w["landmark_hosts"]["1,0"] = staged["1,0"]["host"].clone();
        assert!(valid(&w));
        update(&mut w, 9);
        assert_eq!(w["landmark_hosts"]["1,0"]["members"], json!([]));
    }
    #[test]
    fn bandits_hunt_real_wildlife_and_bank_meals() {
        let mut den = colony("bandit", json!([1, 0]), 4, "", 0, 0);
        den["landmark"] = json!("1,0");
        let mut w = json!({"regional_plan":{"chunk_grid":[3,2]},"infestations":{"day":6,"packs":[den]},
            "regional_wildlife":{"cohorts":[{"id":"deer","species":"deer","population":1,"chunk":[1,0]}]}});
        for seed in 0..64 {
            w["regional_plan"]["seed"] = json!(seed);
            food::hunt(&mut w, 7).unwrap();
            if w["infestations"]["packs"][0]["wildlife_kills"] == 1 {
                break;
            }
        }
        assert_eq!(w["regional_wildlife"]["cohorts"][0]["population"], 0);
        assert_eq!(w["regional_wildlife"]["cohorts"][0]["monster_losses"], 1);
        advance(&mut w, 7).unwrap();
        assert_eq!(w["infestations"]["packs"][0]["food_consumed"], 2);
        assert_eq!(w["infestations"]["packs"][0]["meals"], 10);
    }

    #[test]
    fn regional_hunter_eats_a_landmark_group_and_uses_the_meal() {
        let mut victim = colony("skeleton", json!([1, 0]), 1, "", 1, 0);
        victim["landmark"] = json!("1,0");
        let mut w = json!({"regional_plan":{"chunk_grid":[2,1]},"regional_graph":{"simulation_day":7},
        "infestations":{"day":6,"packs":[colony("troll",json!([0,0]),3,"",0,0),victim]},
        "landmark_hosts":{"1,0":{"pack":"pack/skeleton/1","members":["a"],"species":"skeleton"}}});
        for seed in 0..64 {
            w["regional_plan"]["seed"] = json!(seed);
            food::hunt(&mut w, 7).unwrap();
            if w["infestations"]["packs"][1]["population"] == 0 {
                break;
            }
        }
        assert_eq!(w["infestations"]["packs"][0]["pack_kills"], 1);
        advance(&mut w, 7).unwrap();
        update(&mut w, 7);
        assert_eq!(w["infestations"]["packs"][0]["food_consumed"], 1);
        assert_eq!(w["landmark_hosts"]["1,0"]["members"], json!([]));
        assert_eq!(w["infestations"]["extinct"], json!(["skeleton"]));
    }
    #[test]
    fn den_starvation_and_birth_use_normal_feeding() {
        let mut p = colony("bandit", json!([1, 1]), 3, "", 0, 0);
        p["landmark"] = json!("1,1");
        for day in 1..=18 {
            feed(&mut p, &rules()["bandit"], day, 1, 0);
        }
        assert_eq!(p["starved"], 1);
        assert_eq!(p["population"], 2);
        for day in 19..=198 {
            feed(&mut p, &rules()["bandit"], day, 1, 1);
        }
        assert_eq!(p["births"], 1);
        assert_eq!(p["population"], 3);
    }
}
