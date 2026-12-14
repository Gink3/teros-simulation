//! Opt-in resident ancestry. It has no effect on faction or conduct.
use crate::util::{array, i, s};
use serde_json::{json, Value};
use std::collections::BTreeMap;
type Weights = BTreeMap<String, u32>;

fn validate(weights: &Weights) -> bool {
    !weights.is_empty()
        && weights.len() <= 32
        && weights.iter().all(|(k, n)| {
            (1..=10000).contains(n)
                && !k.is_empty()
                && k.len() <= 64
                && k.bytes()
                    .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'_')
        })
}

pub fn enable(world: &mut Value, config: &str) -> crate::Result<()> {
    let mut weights = Weights::new();
    for entry in config.split(',') {
        let (name, n) = entry
            .split_once(':')
            .ok_or("Expected --resident-races=human:8,elf:1,dwarf:1")?;
        if weights
            .insert(name.into(), n.parse().map_err(|_| "Invalid race weight")?)
            .is_some()
        {
            return Err("Repeated resident race".into());
        }
    }
    if !validate(&weights) {
        return Err("Use 1–32 lowercase race IDs with weights 1–10000".into());
    }
    world["generation_settings"]["resident_races"] = json!(weights);
    sync(world)
}

fn rules(world: &Value) -> Option<Weights> {
    serde_json::from_value::<Weights>(world["generation_settings"]["resident_races"].clone())
        .ok()
        .filter(validate)
}

pub fn sync(world: &mut Value) -> crate::Result<()> {
    if world["generation_settings"].get("resident_races").is_none() {
        return Ok(());
    }
    let weights = rules(world).ok_or("Invalid resident race weights")?;
    let seed = i(&world["regional_plan"]["seed"]);
    // Resolve only unassigned residents. Parentage wins over habitat.
    let people = &world["society"]["people"];
    if !people
        .as_object()
        .is_some_and(|m| m.values().any(|p| p.get("race_id").is_none()))
    {
        return Ok(());
    }
    let mut local = BTreeMap::new();
    let plan = &world["regional_plan"];
    for place in array(&world["regional_graph"]["sites"])
        .iter()
        .filter(|site| site["kind"] == "settlement")
        .chain(
            world["society"]["frontier"]["parties"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values()),
        )
    {
        let chunk = &place["chunk"];
        let pos = i(&chunk[1]) * i(&plan["chunk_grid"][0]) + i(&chunk[0]);
        let biomes = array(&plan["chunks"][pos as usize]["biomes"]);
        let mut preferences = weights.clone();
        for (race, n) in &mut preferences {
            if array(&crate::infestations::food::web()["residents"][race]["homelands"])
                .iter()
                .any(|b| biomes.contains(b))
            {
                *n *= 2;
            }
        }
        local.insert(s(&place["id"]).to_owned(), preferences);
    }
    let Some(people) = world["society"]["people"].as_object_mut() else {
        return Ok(());
    };
    let mut pending: Vec<_> = people
        .iter()
        .filter(|(_, p)| p.get("race_id").is_none())
        .map(|(id, p)| (i(&p["born_day"]), id.clone()))
        .collect();
    pending.sort();
    for (_, id) in pending {
        let roll = crate::geography::geography_seed(seed, &format!("ancestry/{id}"));
        let weights = local.get(s(&people[&id]["location"])).unwrap_or(&weights);
        let mut draw = roll % weights.values().sum::<u32>();
        let inherited: Vec<_> = array(&people[&id]["parent_ids"])
            .iter()
            .filter_map(|p| people.get(s(p))?.get("race_id")?.as_str())
            .collect();
        let chosen = if inherited.is_empty() {
            weights
                .iter()
                .find_map(|(k, n)| {
                    if draw < *n {
                        Some(k.as_str())
                    } else {
                        draw -= n;
                        None
                    }
                })
                .unwrap()
        } else {
            inherited[roll as usize % inherited.len()]
        };
        let race = json!(chosen);
        people.get_mut(&id).unwrap()["race_id"] = race;
    }
    Ok(())
}

pub fn errors(world: &Value) -> Vec<String> {
    if world["generation_settings"].get("resident_races").is_none() {
        return vec![];
    }
    let Some(weights) = rules(world) else {
        return vec!["Invalid resident race weights".into()];
    };
    let people = &world["society"]["people"];
    for (id, p) in people.as_object().into_iter().flatten() {
        let race = s(&p["race_id"]);
        let mut parents = array(&p["parent_ids"])
            .iter()
            .filter_map(|key| people[s(key)]["race_id"].as_str())
            .peekable();
        if !weights.contains_key(race) || (parents.peek().is_some() && !parents.any(|r| r == race))
        {
            return vec![format!("Invalid resident race for {id}")];
        }
    }
    vec![]
}

pub fn census(world: &Value, id: &str) -> Value {
    let mut counts = BTreeMap::<&str, u32>::new();
    for p in world["society"]["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .filter(|p| p["alive"] == true && p["location"] == id)
    {
        *counts
            .entry(p["race_id"].as_str().unwrap_or("human"))
            .or_default() += 1;
    }
    json!(counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inheritance_and_resume() {
        let mut w = json!({"regional_plan":{"seed":32},"society":{"people":{"p":{"alive":true,"location":"x"}}}});
        for bad in ["", "elf:0", "human:1,human:1", "elf:10001"] {
            assert!(enable(&mut w, bad).is_err());
        }
        enable(&mut w, "elf:1,dwarf:3").unwrap();
        w["society"]["people"]["child"] =
            json!({"parent_ids":["p"],"born_day":42,"alive":true,"location":"x"});
        sync(&mut w).unwrap();
        assert!(errors(&w).is_empty());
        let p = &w["society"]["people"]["p"]["race_id"];
        assert_eq!(census(&w, "x")[s(p)], 2);
        let mut next = serde_json::from_str(&w.to_string()).unwrap();
        sync(&mut next).unwrap();
        assert_eq!(w, next);
        next["society"]["people"]["child"]["race_id"] = json!("bogus");
        assert!(!errors(&next).is_empty());
    }
}
