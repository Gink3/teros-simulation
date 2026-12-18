//! Local military influence is separate from constitutional government.
//! A watch cannot replace a chartered polity or destroy a live household.
use super::*;

fn tier(t: &Value) -> &str {
    let n = i(&t["population"]);
    let homes = i(&t["housing_capacity"]);
    match s(&t["settlement_type"]) {
        "hamlet" if n >= 12 && homes >= n => "village",
        "village" if n >= 30 && homes >= n => "town",
        old => old,
    }
}

pub(super) fn census(w: &mut Value, day: i64) {
    let independent: BTreeSet<_> = array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|t| {
            t["kind"] == "settlement" && i(&t["population"]) > 0 && t.get("overlord").is_none()
        })
        .map(|t| s(&t["id"]).to_owned())
        .collect();
    let mut changes = vec![];
    for t in w["regional_graph"]["sites"]
        .as_array_mut()
        .into_iter()
        .flatten()
    {
        if let Some(lord) = t["overlord"].as_str() {
            if !independent.contains(lord)
                || !s(&t["controller"]).is_empty()
                || t["status"] == "ruined"
            {
                t.as_object_mut().unwrap().remove("overlord");
                t.as_object_mut().unwrap().remove("occupied_day");
            }
        }
        if t["kind"] != "settlement" || !matches!(s(&t["status"]), "stable" | "growing") {
            continue;
        }
        let new = tier(t).to_owned();
        if t["settlement_type"] != new && !new.is_empty() {
            changes.push((
                t["id"].clone(),
                t["chunk"].clone(),
                json!({"from":t["settlement_type"],"to":new,"population":t["population"]}),
            ));
            t["settlement_type"] = json!(new);
        }
    }
    for (id, pos, event) in changes {
        crate::history::record(
            w,
            "settlement",
            "settlement_promoted",
            s(&id),
            event,
            day,
            "housing_and_population",
            pos,
        );
    }
}

// One expedition per prosperous centre. Occupation is limited to nearby,
// outnumbered, distressed towns. Abandoned holdings can be razed later.
pub(crate) fn expeditions(w: &mut Value, day: i64) -> Result<()> {
    if day % 30 != 0 || !crate::geography::living(&w["regional_plan"]) {
        return Ok(());
    }
    let sites = array(&w["regional_graph"]["sites"]);
    let mut candidates = vec![];
    let width = i(&w["regional_plan"]["chunk_grid"][0]);
    for home in sites.iter().filter(|h| {
        h["kind"] == "settlement"
            && i(&h["population"]) >= 16
            && matches!(s(&h["status"]), "stable" | "growing")
            && i(&h["food_reserve"]) >= i(&h["population"]) * 7
            && h.get("overlord").is_none()
    }) {
        for (idx, t) in sites.iter().enumerate() {
            if t["kind"] != "settlement"
                || !s(&t["controller"]).is_empty()
                || !s(&t["frontier_claim"]).is_empty()
                || !s(&t["occupant_group"]).is_empty()
                || i(&t["population"]) * 3 > i(&home["population"])
            {
                continue;
            }
            let raze =
                t["status"] == "abandoned" && t["population"] == 0 && t["overlord"] == home["id"];
            if !raze
                && !(t["status"] == "stressed"
                    && i(&t["population"]) > 0
                    && t.get("overlord").is_none())
            {
                continue;
            }
            let dx = (i(&home["chunk"][0]) - i(&t["chunk"][0])).abs();
            let d = if crate::geography::wraps(&w["regional_plan"]) {
                dx.min(width - dx)
            } else {
                dx
            };
            let distance = d + (i(&home["chunk"][1]) - i(&t["chunk"][1])).abs();
            if distance <= 2 {
                candidates.push((
                    distance,
                    s(&home["id"]).to_owned(),
                    s(&t["id"]).to_owned(),
                    idx,
                    raze,
                ));
            }
        }
    }
    candidates.sort();
    let mut sent = BTreeSet::new();
    let mut taken = BTreeSet::new();
    for (_, home, target, idx, raze) in candidates {
        if taken.contains(&idx) || !sent.insert(home.clone()) {
            continue;
        }
        let action = format!(
            "{}/expedition/{home}/{day}",
            s(&w["regional_graph"]["world"])
        );
        let proposal = json!({"action_id":action,"kind":"regional_expedition","workers":3,"day":day,"site":home,"target":target});
        match crate::actions::claim(w, &proposal) {
            Ok(()) => {}
            Err(e) if crate::actions::is_refusal(&e) => continue,
            Err(e) => return Err(e),
        }
        let workers = w["society"]["decisions"][&action]["labor"]["workers"].clone();
        let t = &mut w["regional_graph"]["sites"][idx];
        let pos = t["chunk"].clone();
        if raze {
            t["razed_day"] = json!(day);
        } else {
            t["overlord"] = json!(home);
            t["occupied_day"] = json!(day);
        }
        taken.insert(idx);
        let receipt = crate::history::record(
            w,
            "settlement",
            if raze {
                "settlement_razed"
            } else {
                "settlement_occupied"
            },
            &target,
            json!({"action_id":action,"home":home,"workers":workers}),
            day,
            "regional_expedition",
            pos,
        );
        crate::actions::complete(w, &action, receipt)?;
    }
    Ok(())
}

pub(super) fn project(w: &Value, atlas: &mut Value) {
    let people = &w["society"]["people"];
    let day = i(&w["regional_graph"]["simulation_day"]);
    let mut camps = json!({});
    for party in w["society"]["frontier"]["parties"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if party["status"] != "camped" {
            continue;
        }
        let key = format!("{},{}", party["chunk"][0], party["chunk"][1]);
        if atlas["sites"].get(&key).is_some() {
            continue;
        }
        let mut settlers = vec![];
        for id in array(&party["household_members"]) {
            let person = &people[s(id)];
            if person["alive"] == true && person["location"] == party["id"] {
                settlers.push(json!({"id":id,"name":person["name"],"sex":s(&person["sex"]),"child":day-i(&person["born_day"])<16*365}));
            }
        }
        if settlers.is_empty() {
            continue;
        }
        if camps.get(&key).is_none() {
            camps[&key] = json!({"people":[],"labor":0,"timber":0,"since":party["camp_day"],"name":party["name"]});
        }
        let camp = &mut camps[&key];
        camp["people"].as_array_mut().unwrap().extend(settlers);
        for (field, resource) in [("labor", "labor"), ("timber", "reserved_timber")] {
            camp[field] = json!(i(&camp[field]) + i(&party["project"][resource]));
        }
    }
    atlas["camps"] = camps;
    atlas["towns"] = json!({});
    for t in array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|t| t["kind"] == "settlement")
    {
        let id = s(&t["id"]);
        let mut children = 0;
        let mut newcomers = 0;
        for pid in crate::residents::members_in_state(&w["society"], id) {
            let p = &people[&pid];
            if p["alive"] != true {
                continue;
            }
            if day - i(&p["born_day"]) < 16 * 365 {
                children += 1;
            } else if t["founder_ids"].is_array()
                && !array(&t["founder_ids"]).contains(&json!(pid))
                && i(&p["born_day"]) < i(&t["founding_day"])
            {
                newcomers += 1;
            }
        }
        let owner = t["overlord"]
            .as_str()
            .and_then(|id| site(w, id))
            .filter(|h| i(&h["population"]) > 0)
            .map(|h| s(&h["name"]))
            .unwrap_or("");
        atlas["towns"][id] = json!({"tier":t["settlement_type"],"population":t["population"],"children":children,"arrivals":newcomers,"buildings":array(&t["structures"]).len(),"since":t["founding_day"],"status":t["status"],"overlord":owner,"razed":t["razed_day"].is_number() && t["status"]=="ruined"});
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn promote_and_occupy_then_raze_only_after_evacuation() {
        let mut w = json!({"regional_plan":{"climate":{"landscape":"living_v3"},"chunk_grid":[8,8]},"regional_graph":{"world":"w","simulation_day":29,"sites":[
        {"id":"a","kind":"settlement","name":"Ash","population":32,"housing_capacity":32,"food_reserve":400,"status":"stable","chunk":[0,0],"settlement_type":"village"},
        {"id":"b","kind":"settlement","population":5,"status":"stressed","chunk":[1,0],"settlement_type":"hamlet"}]},
        "society":{"world":"w","seed":1,"people":{}}});
        for id in ["p", "q", "r"] {
            w["society"]["people"][id] = json!({"alive":true,"name":id,"location":"a","born_day":-8000,"weights":{"work":100,"wait":0}});
        }
        census(&mut w, 29);
        assert_eq!(w["regional_graph"]["sites"][0]["settlement_type"], "town");
        expeditions(&mut w, 30).unwrap();
        let t = &mut w["regional_graph"]["sites"][1];
        assert_eq!(t["overlord"], "a");
        assert!(t.get("razed_day").is_none());
        t["population"] = json!(0);
        t["status"] = json!("abandoned");
        w["regional_graph"]["simulation_day"] = json!(59);
        expeditions(&mut w, 60).unwrap();
        assert_eq!(w["regional_graph"]["sites"][1]["razed_day"], 60);
        crate::economy::food_support::advance_settlement_loss_for(&mut w, "b", 60).unwrap();
        let ruined = &w["regional_graph"]["sites"][1];
        assert_eq!(ruined["status"], "ruined");
        assert_eq!(ruined["ruin_since_day"], 60);
        assert!(i(&ruined["ruin_event_id"]) > 0);
        census(&mut w, 60);
        assert!(w["regional_graph"]["sites"][1].get("overlord").is_none());
    }
}
