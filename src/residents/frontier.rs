//! Explicit founding households and local finite habitat stocks.
use super::{integer, strv};
use serde_json::{json, Map, Value};
fn sea(chunk: &Value) -> bool {
    chunk["biomes"]
        .as_array()
        .is_some_and(|a| a.iter().any(|v| strv(v) == "ocean"))
}
pub fn facts(plan: &Value, x: usize, y: usize) -> Value {
    if crate::geography::watershed::active(plan) {
        let h=crate::geography::watershed::habitat(plan,x,y);
        let rate=(integer(&h["daily_milli"],0)+999)/1000;
        let temp=h["temperature"].as_f64().unwrap_or_default();
        let e=plan["chunks"][y*integer(&plan["chunk_grid"][0],1) as usize+x]["elevation"].as_f64().unwrap_or_default();
        return json!({"chunk":[x,y],"water":h["water"],"food_rate":rate,"timber":h["timber"],
            "temperature_c_x100":(temp*100.).round() as i64,"elevation_x10000":(e*10000.).round() as i64,
            "viable":h["viable"],"score":rate*10+integer(&h["timber"],0)-(temp-16.).abs() as i64});
    }
    let cols = integer(&plan["chunk_grid"][0], 1).max(1) as usize;
    let idx = y * cols + x;
    let chunk = &plan["chunks"][idx];
    let mut moisture = 0.0;
    let mut temperature = 0.0;
    for dy in 0..2 {
        for dx in 0..2 {
            let cell = &plan["cells"][(y * 2 + dy) * cols * 2 + x * 2 + dx];
            moisture += cell["moisture"].as_f64().unwrap_or(0.0) / 4.0;
            temperature += cell["temperature_c"].as_f64().unwrap_or(15.0) / 4.0;
        }
    }
    let mut water = moisture >= 0.45;
    for edge in chunk["edges"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        let seam = &plan["seams"][strv(edge)];
        water |= seam["rivers"].as_array().is_some_and(|a| !a.is_empty())
            || seam["lakes"].as_array().is_some_and(|a| !a.is_empty());
    }
    let forest = chunk["biomes"].as_array().is_some_and(|a| {
        a.iter()
            .any(|v| ["woodland", "dense_woods", "rainforest"].contains(&strv(v)))
    });
    let mut rate = crate::geography::regional_graph::forage_profile(
        &chunk["biomes"],
        integer(&plan["seed"], 0),
        &format!("{x},{y}"),
    )
    .2;
    if forest {
        rate = rate.max(4)
    }
    let elevation = chunk["elevation"].as_f64().unwrap_or(0.5);
    let viable =
        !sea(chunk) && water && rate > 0 && forest && temperature > 0.0 && elevation < 0.72;
    json!({"chunk":[x,y],"water":water,"food_rate":rate,"timber":if forest{24}else{0},"temperature_c_x100":(temperature*100.0).round()as i64,"elevation_x10000":(elevation*10000.0).round()as i64,"viable":viable,"score":rate*10+if water{20}else{0}+if forest{10}else{0}-(temperature-16.0).abs()as i64})
}
fn named_person(state: &mut Value, id: &str, location: &str, born: i64, day: i64) -> String {
    let seed = integer(&state["seed"], 0);
    let name = crate::geography::names::character(seed, id);
    let mut nm = name.clone();
    let mut n = 2;
    while state["used_names"].get(&nm).is_some() {
        nm = format!("{name} {n}");
        n += 1
    }
    state["used_names"][&nm] = json!(true);
    let mut weights = Map::new();
    for (k, b, r) in [
        ("work", 75, 26),
        ("travel", 65, 36),
        ("migration", 60, 41),
        ("construction", 70, 31),
        ("raid", 50, 51),
        ("settle", 80, 21),
        ("wait", 5, 16),
        ("organize", 10, 21),
        ("associate", 60, 31),
        ("political_exit", 30, 1),
        ("contribute", 20, 1),
        ("family", 40, 41),
    ] {
        weights.insert(k.into(), json!(b + crate::geography::roll(seed, id, k, r)));
    }
    let mut genes = Map::new();
    for t in super::reproduction::TRAITS {
        genes.insert(
            t.into(),
            json!([
                30 + crate::geography::roll(seed, id, &format!("{t}/a"), 41),
                30 + crate::geography::roll(seed, id, &format!("{t}/b"), 41)
            ]),
        );
    }
    let sex = if crate::geography::roll(seed, id, "sex", 2) == 0 {
        "female"
    } else {
        "male"
    };
    state["people"][id] = json!({"id":id,"name":nm,"location":location,"origin":location,"alive":true,"born_day":born,"decision_counter":0,"weights":weights,"sex":sex,"sex_source":"opening simulation assignment","genes":genes,"reproductive":{"supported_days":0,"last_birth_day":-10000,"attempt_counter":0,"pregnancy":{}}});
    super::politics::new_person(state, id, day);
    id.to_owned()
}
pub fn opening_household_size(seed: i64, household: &str, varied: bool) -> usize {
    if varied {
        3 + crate::geography::roll(seed, household, "opening-household-size/v1", 6)
    } else {
        4
    }
}

fn opening_birth_days(size: usize) -> Vec<i64> {
    let mut ages = [8, 5, 11, 3, 13, 1][..size - 2].to_vec();
    ages.sort_unstable_by(|left, right| right.cmp(left));
    // Larger families can include an eleven- or thirteen-year-old. Keep both
    // biological parents adult at every child's birth without changing the
    // legacy fixed-four ages or the declared children's age distribution.
    let mother_age = 28.max(ages[0] + 18);
    [mother_age, mother_age + 2]
        .into_iter()
        .chain(ages)
        .map(|age| -age * 365)
        .collect()
}

pub fn initialize(world: &mut Value) -> Result<(), String> {
    if strv(&world["initialization"]) != "settlers" {
        return Ok(());
    }
    let settings = world["generation_settings"].clone();
    let plan = &world["regional_plan"];
    let grid = &plan["chunk_grid"];
    let cols = integer(&grid[0], 0);
    let rows = integer(&grid[1], 0);
    if cols <= 0 || rows <= 0 {
        return Err("settler initialization requires a valid chunk grid".into());
    }
    let count = integer(&settings["settler_parties"], 16);
    if !(1..=3584).contains(&count) {
        return Err("settler_parties must be between 1 and 3584".into());
    }
    let mut land = vec![];
    let mut suitable = vec![];
    for idx in 0..(cols * rows) as usize {
        let x = idx % cols as usize;
        let y = idx / cols as usize;
        let chunk = &plan["chunks"][idx];
        if crate::geography::watershed::blocked(chunk) {
            continue;
        }
        land.push(idx);
        let f = facts(plan, x, y);
        if f["viable"] == true && integer(&f["food_rate"], 0) >= 4 {
            suitable.push(idx)
        }
    }
    if !suitable.is_empty() {
        land = suitable
    }
    if land.is_empty() {
        return Err("settler initialization found no non-ocean arrival land".into());
    }
    let state = &mut world["society"];
    state["frontier"] = json!({"version":2,"parties":{},"patches":{},"pending_departures":{},"labor_claims":{"day":0,"people":{}}});
    if settings["founding_spacing"] == "local_claims_v1" {
        state["frontier"]["founding_spacing"] = settings["founding_spacing"].clone();
    }
    super::organizations::initialize(state, 0);
    let layout = strv(&settings["arrival_layout"]);
    if !["clustered", "scattered"].contains(&layout) {
        return Err("arrival_layout must be clustered or scattered".into());
    }
    if !["catchment", "legacy"].contains(&strv(&settings["food_support"])) {
        return Err("food_support must be catchment or legacy".into());
    }
    let varied = settings["founding_households"] == "varied_v1";
    let mut arrivals = Map::new();
    let mut used = std::collections::BTreeSet::new();
    let seed = integer(&state["seed"], 0);
    let mut party_ids = vec![];
    for n in 0..count {
        let id = format!("founders/{n}");
        let gi = n / 4;
        let mut tile = land[crate::geography::roll(seed, &id, "arrival", land.len())];
        if layout == "clustered" {
            let group = format!("arrival-group/{gi}");
            if !arrivals.contains_key(&gi.to_string()) {
                let start = crate::geography::roll(seed, &group, "anchor", land.len());
                for offset in 0..land.len() {
                    let c = land[(start + offset) % land.len()];
                    if !used.contains(&c) || used.len() == land.len() {
                        arrivals.insert(gi.to_string(), json!(c));
                        used.insert(c);
                        break;
                    }
                }
            }
            tile = integer(&arrivals[&gi.to_string()], tile as i64) as usize;
        }
        let x = tile % cols as usize;
        let y = tile / cols as usize;
        let chunk = json!([x, y]);
        let size = opening_household_size(seed, &id, varied);
        let born = opening_birth_days(size);
        let food = size as i64 * 14;
        let mut party = json!({"id":id,"name":"","chunk":chunk,"status":"searching","food":food,"timber":0,"tools":{"axe":1},"tool_uses":40,"fatigue":0,"hunger":0,"known":{},"visited":{},"camp_day":-1,"project":{"reserved_timber":0,"labor":0,"completed":false},"travel":{},"last_day":0,"decision_counter":0,"household_members":[],"journey":0,"review_day":0,"ledger":{"initial_food":food,"initial_axe":1,"initial_tool_uses":40,"gathered_food":0,"consumed_food":0,"gathered_timber":0,"construction_timber":0,"labor":0,"travel_days":0,"tool_uses":0},"source":"declared initial migrant household; productive arrival habitat when available","connections_enabled":true});
        if layout == "clustered" {
            party["arrival_group"] = json!(format!("arrival/{gi}"))
        }
        let mut adults = vec![];
        for (member, &birth_day) in born.iter().enumerate() {
            let pid = format!("person/founder/{n}/{member}");
            let age = named_person(state, &pid, &id, birth_day, 0);
            if member < 2 {
                state["people"][&age]["sex"] =
                    json!(if member % 2 == 0 { "female" } else { "male" })
            }
            state["people"][&age]["household_id"] = json!(id);
            state["people"][&age]["skills"] = json!({"foraging":1,"woodcutting":1,"building":1});
            if member == 1 {
                state["people"][&age]["skills"]["farming"] = json!(1);
                state["people"][&age]["farming"] = json!({"version":1,"source":"declared initial farmer kit","hoe":1,"uses":80,"seeds":8,"opening_uses":80,"opening_seeds":8,"spent_uses":0,"sown_seeds":0,"harvested_seeds":0,"food_contributed":0})
            }
            if member < 2 {
                adults.push(age.clone())
            }
            party["household_members"]
                .as_array_mut()
                .unwrap()
                .push(json!(age));
        }
        let related = super::reproduction::kinship(state, &adults[0], &adults[1]);
        for member in 2..size {
            let child = party["household_members"][member]
                .as_str()
                .unwrap()
                .to_owned();
            super::reproduction::inherit(
                state,
                &child,
                &adults[0],
                &adults[1],
                &json!({"id":format!("opening-family/{id}/{member}"),"relatedness":related,"mutation_bps":super::reproduction::mutation_rate(&state["reproduction"]["rules"],&related)}),
            )?;
            state["people"][&child]["sex_source"] =
                json!("declared initial child; biological sex assigned for simulation");
            state["people"][&child]["inheritance"]["origin"] =
                json!("declared opening family; no past conception or birth decision inferred");
            state["people"][&child]["caregiver_ids"] = json!([adults[0], adults[1]]);
        }
        state["people"][&adults[0]]["reproductive"]["last_birth_day"] = json!(born.last().expect("opening families have at least one child"));
        let surname = state["people"][&adults[0]]["name"]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .unwrap_or("")
            .to_owned();
        party["name"] = json!(format!("{surname} household"));
        state["groups"][&id] = json!({"name":party["name"]});
        state["frontier"]["parties"][&id] = party;
        if !state["commerce"].is_object() {
            state["commerce"] =
                json!({"version":1,"wallets":{},"orders":{},"sequence":0,"opening_coins":0});
        }
        let household = &state["frontier"]["parties"][&id]["household_members"];
        let adults: Vec<String> = household
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| {
                let pid = strv(v);
                let p = &state["people"][pid];
                (p["alive"] == true && -integer(&p["born_day"], 0) >= 16 * 365)
                    .then_some(pid.to_owned())
            })
            .collect();
        if !adults.is_empty() {
            let preferred = household[2].as_str().unwrap_or("");
            let merchant = if adults.iter().any(|x| x == preferred) {
                preferred.to_owned()
            } else {
                adults[0].clone()
            };
            state["people"][&merchant]["merchant_purse"] = json!({"opening":100,"coins":100,"received":0,"spent":0,"source":"declared initial merchant capital"});
            state["commerce"]["wallets"][&id] = json!({"owner":id,"location":state["frontier"]["parties"][&id].get("settlement_id").cloned().unwrap_or(json!(id)),"opening":100,"coins":100,"received":0,"spent":0,"source":"declared initial household treasury"});
            state["commerce"]["opening_coins"] =
                json!(integer(&state["commerce"]["opening_coins"], 0) + 200);
        }
        party_ids.push(id.clone());
        let contacts = state["frontier"]["parties"][&id]["household_members"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap_or("").to_owned())
            .collect::<Vec<_>>();
        super::organizations::opening_contacts(state, &contacts, 0, &id);
    }
    if strv(&settings["food_support"]) == "catchment" {
        let rules: Value =
            serde_json::from_str(crate::economy::food_support::RULES).map_err(|e| e.to_string())?;
        state["food_support"] = json!({"version":2,"started_day":0,"rules":rules,"sites":{},"origin":"finite food support begins here; no past production or imports inferred"});
    }
    if layout == "clustered" {
        let mut by_group = std::collections::BTreeMap::<String, Vec<String>>::new();
        for id in party_ids {
            let group = strv(&state["frontier"]["parties"][&id]["arrival_group"]).to_owned();
            by_group.entry(group).or_default().extend(
                state["frontier"]["parties"][&id]["household_members"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap_or("").to_owned()),
            );
        }
        for (group, ids) in by_group {
            super::organizations::opening_contacts(state, &ids, 0, &group)
        }
        state["frontier"]["arrivals"] = json!({"layout":"clustered","families_per_group":4,"source":"declared co-arriving households; settlement and admissions still require decisions"});
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_household_sizes_and_birth_days_are_deterministic() {
        let mut seen = std::collections::BTreeSet::new();
        for n in 0..128 {
            let id = format!("founders/{n}");
            let size = opening_household_size(42, &id, true);
            seen.insert(size);
            assert_eq!(size, opening_household_size(42, &id, true));
            let born = opening_birth_days(size);
            assert!(born[0] <= -28 * 365);
            assert_eq!(born[1], born[0] - 2 * 365);
            for child in &born[2..] {
                for parent in &born[..2] {
                    assert!(child - parent >= 18 * 365);
                }
            }
            assert_eq!(born.len(), size);
            assert!(born[2..].iter().all(|&day| day > -16 * 365 && day < 0));
            assert!(born[2..].windows(2).all(|pair| pair[0] < pair[1]));
            assert_eq!(opening_household_size(42, &id, false),4);
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), (3..=8).collect::<Vec<_>>());
        assert_eq!(opening_birth_days(4), vec![-28 * 365, -30 * 365, -8 * 365, -5 * 365]);
    }


    #[test]
    fn generates_exact_declared_founders_with_care_and_opening_assets() {
        let chunks: Vec<Value> = (0..4)
            .map(
                |i| json!({"id":format!("{i},0"),"biomes":["woodland"],"elevation":0.5,"edges":{}}),
            )
            .collect();
        let cells: Vec<Value> = (0..16)
            .map(|_| json!({"moisture":0.6,"temperature_c":16.0}))
            .collect();
        let mut world = json!({"world":"test","seed":42,"initialization":"settlers","generation_settings":{"settler_parties":16,"arrival_layout":"clustered","food_support":"legacy"},"regional_plan":{"seed":42,"chunk_grid":[4,1],"chunks":chunks,"cells":cells,"seams":{}},"regional_graph":{"world":"test","seed":42,"simulation_day":0,"sites":[],"groups":[],"factions":[]},"society":{}});
        super::super::initialize(&mut world).unwrap();
        assert_eq!(
            world["society"]["frontier"]["parties"]
                .as_object()
                .unwrap()
                .len(),
            16
        );
        assert_eq!(world["society"]["people"].as_object().unwrap().len(), 64);
        assert_eq!(world["generation_settings"]["initial_residents"], 64);
        for party in world["society"]["frontier"]["parties"]
            .as_object()
            .unwrap()
            .values()
        {
            let ids = party["household_members"].as_array().unwrap();
            assert_eq!(ids.len(), 4);
            let mother = &world["society"]["people"][ids[0].as_str().unwrap()];
            let father = &world["society"]["people"][ids[1].as_str().unwrap()];
            assert_eq!(mother["sex"], "female");
            assert_eq!(father["sex"], "male");
            for child_id in &ids[2..] {
                let child = &world["society"]["people"][child_id.as_str().unwrap()];
                assert_eq!(child["parent_ids"], json!([mother["id"], father["id"]]));
                assert_eq!(child["caregiver_ids"], child["parent_ids"]);
                assert_eq!(
                    child["inheritance"]["origin"],
                    "declared opening family; no past conception or birth decision inferred"
                );
                assert!(child["born_day"].as_i64().unwrap() > -16 * 365);
            }
        }
        assert!(super::super::validate(&world).is_empty());
    }
    #[test]
    fn founder_household_roster_can_grow_after_a_named_birth() {
        let chunks: Vec<Value> = (0..1)
            .map(
                |i| json!({"id":format!("{i},0"),"biomes":["woodland"],"elevation":0.5,"edges":{}}),
            )
            .collect();
        let cells: Vec<Value> = (0..4)
            .map(|_| json!({"moisture":0.6,"temperature_c":16.0}))
            .collect();
        let mut world = json!({"world":"test","seed":42,"initialization":"settlers","generation_settings":{"settler_parties":1,"arrival_layout":"scattered","food_support":"legacy"},"regional_plan":{"seed":42,"chunk_grid":[1,1],"chunks":chunks,"cells":cells,"seams":{}},"regional_graph":{"world":"test","seed":42,"simulation_day":0,"sites":[],"groups":[],"factions":[]},"society":{}});
        super::super::initialize(&mut world).unwrap();
        let owner = "founders/0";
        let mut newborn = world["society"]["people"]["person/founder/0/2"].clone();
        newborn["id"] = json!("person/birth/test");
        newborn["name"] = json!("Tamsin Newborn");
        newborn["born_day"] = json!(0);
        newborn["household_id"] = json!(owner);
        newborn.as_object_mut().unwrap().remove("parent_ids");
        newborn.as_object_mut().unwrap().remove("inheritance");
        world["society"]["people"]["person/birth/test"] = newborn;
        world["society"]["frontier"]["parties"][owner]["household_members"]
            .as_array_mut()
            .unwrap()
            .push(json!("person/birth/test"));
        assert!(super::super::validate(&world).is_empty());
    }
}
