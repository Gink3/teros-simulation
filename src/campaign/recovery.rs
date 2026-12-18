//! A household keeps its claim during flight. Military occupation does not
//! rewrite the founding roster or the civil title of a settlement.
use super::*;
use crate::util::find_mut;

fn remember(book: &mut Value, day: i64, what: &str, name: &str, who: &str) {
    if !book["events"].is_array() {
        book["events"] = json!([]);
    }
    book["events"]
        .as_array_mut()
        .unwrap()
        .push(json!({"day":day,"kind":what,"name":name,"who":who}));
}

fn record_flight(
    w: &mut Value,
    home: &str,
    party: &str,
    day: i64,
    members: &Value,
    destination: &str,
) {
    if home.is_empty() || members.as_array().is_none_or(Vec::is_empty) {
        return;
    }
    let Some(t) = site(w, home) else { return };
    let town = s(&t["name"]).to_owned();
    let people: Vec<_> = array(members)
        .iter()
        .map(|id| json!({"id":id,"name":w["society"]["people"][s(id)]["name"]}))
        .collect();
    let key = format!("{party}@{day}");
    let book = &mut w["recovery"][home];
    if book["flights"].get(&key).is_some() {
        return;
    }
    book["flights"][key] =
        json!({"day":day,"party":party,"destination":destination,"members":people});
    remember(book, day, "flight", &town, party);
}

pub(crate) fn daily(w: &mut Value, day: i64) -> Result<()> {
    let mut flights = vec![];
    for g in array(&w["regional_graph"]["groups"]) {
        if g["kind"] != "displaced" || g["created_day"] != day {
            continue;
        }
        let id = s(&g["id"]);
        let action = format!(
            "{}/regional/group-departure/{id}/day/{day}",
            s(&w["regional_graph"]["world"])
        );
        flights.push((
            s(&g["source"]).to_owned(),
            id.to_owned(),
            w["society"]["decisions"][action]["member_ids"].clone(),
            s(&g["destination"]).to_owned(),
        ));
    }
    for (id, p) in w["society"]["frontier"]["parties"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let Some(j) = array(&p["journey_history"]).last() else {
            continue;
        };
        if j["departed_day"] != day {
            continue;
        }
        let home = s(&j["home"]);
        if matches!(s(&j["reason"]), "flee occupation" | "siege evacuation")
            || site(w, home).is_some_and(|t| {
                t["overlord"].is_string()
                    || matches!(s(&t["status"]), "stressed" | "abandoned" | "ruined")
            })
        {
            flights.push((
                home.to_owned(),
                id.clone(),
                j["members"].clone(),
                String::new(),
            ));
        }
    }
    for (home, party, members, dest) in flights {
        record_flight(w, &home, &party, day, &members, &dest);
        if let Some(p) = w["society"]["frontier"]["parties"].get(&party) {
            if p["status"] == "searching" {
                w["society"]["frontier"]["parties"][&party]["refuge_from"] = json!(home);
            }
        }
    }
    let ids: Vec<_> = array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|t| {
            t["kind"] == "settlement"
                && (t.get("overlord").is_some()
                    || t["refounded_day"] == day
                    || matches!(s(&t["status"]), "abandoned" | "ruined")
                    || w["recovery"].get(s(&t["id"])).is_some())
        })
        .map(|t| s(&t["id"]).to_owned())
        .collect();
    for id in ids {
        let town = site(w, &id).unwrap();
        let name = s(&town["name"]).to_owned();
        let lord = s(&town["overlord"]).to_owned();
        let title = s(&town["owner_household"]).to_owned();
        let pop = i(&town["population"]);
        let last = &w["recovery"][&id];
        let state = if town["status"] == "ruined" {
            "ruined"
        } else if pop == 0 {
            "abandoned"
        } else if !lord.is_empty() {
            "occupied"
        } else {
            "free"
        };
        let mark = if town["refounded_day"] == day {
            "refounded"
        } else if state == "free" && last["state"] == "occupied" {
            "liberated"
        } else {
            state
        };
        let transition = last["state"] != state
            || s(&last["lord"]) != lord
            || last["name"] != name
            || mark == "refounded";
        let chunk = town["chunk"].clone();
        let since = i(&town["occupied_day"]);
        let mut book = w["recovery"][&id].take();
        if transition {
            remember(
                &mut book,
                day,
                mark,
                &name,
                if lord.is_empty() { &title } else { &lord },
            );
            book["name"] = json!(name);
            book["state"] = json!(state);
            book["lord"] = json!(lord);
            book["title"] = json!(title);
            book["support"] = json!(0);
            book["since"] = json!(since);
            book["founders"] = site(w, &id).unwrap()["founder_ids"].clone();
            for k in ["plaque", "statue"] {
                let art = &w["society"]["works"]["sites"][&id]["buildings"][k];
                if art["completed"].is_number() {
                    let key = format!("{k}/{}", art["completed"]);
                    book["monuments"][key] =
                        json!({"kind":k,"day":art["completed"],"maker":art["builder"]});
                }
            }
        }
        if state == "occupied" {
            // A local cell needs a living adult. A weekly meeting builds support,
            // a successful expedition intervention advances it by two meetings.
            let organizer = crate::residents::members_in_state(&w["society"], &id)
                .into_iter()
                .find(|pid| {
                    let p = &w["society"]["people"][pid];
                    p["alive"] == true && day - i(&p["born_day"]) >= 5840
                });
            if let Some(pid) = organizer {
                book["organizer"] = json!(pid);
                if day > since && (day - since) % 7 == 0 {
                    book["support"] = json!(i(&book["support"]) + 1);
                }
                if i(&book["support"]) >= 4 {
                    let t = find_mut(&mut w["regional_graph"]["sites"], &id)
                        .unwrap()
                        .as_object_mut()
                        .unwrap();
                    t.remove("overlord");
                    t.remove("occupied_day");
                    book["state"] = json!("free");
                    book["lord"] = json!("");
                    remember(&mut book, day, "liberated", &name, &pid);
                    crate::history::record(
                        w,
                        "settlement",
                        "resistance_succeeded",
                        &id,
                        json!({"person_id":pid,"from":lord}),
                        day,
                        "local_resistance",
                        chunk,
                    );
                }
            } else {
                book["organizer"] = Value::Null;
            }
        }
        w["recovery"][&id] = book;
    }
    Ok(())
}

pub(crate) fn project(w: &Value, atlas: &mut Value) {
    for (id, book) in w["recovery"].as_object().into_iter().flatten() {
        if !atlas["towns"].is_object() || atlas["towns"].get(id).is_none() {
            continue;
        }
        let mut people = vec![];
        for row in book["flights"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
        {
            for member in array(&row["members"]) {
                let p = &w["society"]["people"][s(&member["id"])];
                let place = s(&p["location"]);
                let shelter = if p["alive"] != true {
                    "Deceased"
                } else if place == id {
                    "Returned"
                } else {
                    site(w, place)
                        .map(|t| s(&t["name"]))
                        .unwrap_or("On the road")
                };
                people.push(json!({"id":member["id"],"party":row["party"],"name":member["name"],"place":shelter,"day":row["day"]}));
            }
        }
        // Flight keys contain party IDs, so map order is not a chronology.
        people.sort_by_key(|p| std::cmp::Reverse(i(&p["day"])));
        let events: Vec<_> = array(&book["events"]).iter().rev().collect();
        let mut memorials: Vec<_> = book["monuments"].as_object().into_iter().flat_map(|m|m.values())
            .map(|m|json!({"kind":m["kind"],"day":m["day"],"maker":s(&w["society"]["people"][s(&m["maker"])]["name"])})).collect();
        memorials.sort_by_key(|m| std::cmp::Reverse(i(&m["day"])));
        atlas["recovery"][id] = json!({"events":events,"people":people,"memorials":memorials,
            "support":i(&book["support"]),"since":i(&book["since"]),"state":book["state"],"leader":s(&w["society"]["people"][s(&book["organizer"])]["name"]),
            "monuments":book["monuments"].as_object().map_or(0,|m|m.len()),"title":s(&book["title"])});
    }
}

pub(crate) fn settle(w: &mut Value, old: &Value, ow: &Value) -> Result<()> {
    if old["resistance"] == ow["resistance"] {
        return Ok(());
    }
    let rows = ow["resistance"]
        .as_object()
        .ok_or("Missing resistance ledger")?;
    if rows.len() > 16384
        || old["resistance"]
            .as_object()
            .into_iter()
            .flatten()
            .any(|(k, v)| rows.get(k) != Some(v))
    {
        return Err("Conflicting resistance ledger".into());
    }
    let day = i(&w["regional_graph"]["simulation_day"]);
    for (key, row) in rows {
        if old["resistance"].get(key).is_some() {
            continue;
        }
        let id = s(&row["site"]);
        let b = &w["recovery"][id];
        if b["state"] != "occupied"
            || !b["organizer"].is_string()
            || row["day"].as_f64() != Some(day as f64)
            || row["since"].as_f64() != Some(i(&b["since"]) as f64)
            || key != &format!("{id}@{}", i(&b["since"]))
            || b["aided"] == b["since"]
            || !site(w, id)
                .is_some_and(|t| t["overlord"] == b["lord"] && t["occupied_day"] == b["since"])
        {
            return Err("Stale resistance request".into());
        }
        let b = &mut w["recovery"][id];
        b["aided"] = b["since"].clone();
        b["support"] = json!(i(&b["support"]) + 2);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn occupied() -> Value {
        json!({"regional_graph":{"world":"test","simulation_day":2,"sites":[
            {"kind":"settlement","name":"Willow","id":"town","owner_household":"family","occupied_day":2,"overlord":"enemy","status":"stressed","population":1,"chunk":[0,0],"founder_ids":["elder"]}]},
            "society":{"people":{"elder":{"name":"Anna","born_day":-8000,"alive":true,"location":"town"},
            "child":{"name":"Ollie","alive":true,"location":"flee"}},"works":{"sites":{"town":{"buildings":{"statue":{"completed":1,"builder":"elder"}}}}},
            "frontier":{"parties":{"flee":{"status":"searching","journey_history":[{"home":"town","members":["child"],"departed_day":2}]}}}}})
    }

    #[test]
    fn liberated_after_replay_without_double_credit() {
        let mut w = occupied();
        daily(&mut w, 2).unwrap();
        let ow = json!({"resistance":{"town@2":{"site":"town","since":2,"day":2}}});
        settle(&mut w, &Value::Null, &ow).unwrap();
        assert!(settle(&mut w, &Value::Null, &ow).is_err());
        settle(&mut w, &ow, &ow).unwrap();
        assert_eq!(w["recovery"]["town"]["support"], 2);
        let mut w: Value = serde_json::from_slice(&serde_json::to_vec(&w).unwrap()).unwrap();
        for day in 3..16 {
            daily(&mut w, day).unwrap();
        }
        assert_eq!(site(&w, "town").unwrap()["overlord"], "enemy");
        daily(&mut w, 16).unwrap();
        assert!(site(&w, "town").unwrap().get("overlord").is_none());
        assert_eq!(w["recovery"]["town"]["state"], "free");
    }

    #[test]
    fn full_chronicle_and_named_memorials() {
        let mut w = occupied();
        daily(&mut w, 2).unwrap();
        for day in 3..33 {
            record_flight(
                &mut w,
                "town",
                &format!("party{}", 33 - day),
                day,
                &json!(["child"]),
                "host",
            );
        }
        let mut atlas = json!({"towns":{"town":{}}});
        project(&w, &mut atlas);
        let row = &atlas["recovery"]["town"];
        assert_eq!(array(&row["people"]).len(), 31);
        assert_eq!(row["people"][0]["day"], 32);
        assert_eq!(row["people"][30]["id"], "child");
        assert_eq!(array(&row["events"]).len(), 32);
        assert_eq!(row["memorials"][0]["maker"], "Anna");
    }

    #[test]
    fn returning_people_monuments_and_old_titles_survive_refounding() {
        let mut w = occupied();
        daily(&mut w, 2).unwrap();
        assert_eq!(
            w["society"]["frontier"]["parties"]["flee"]["refuge_from"],
            "town"
        );
        let t = &mut w["regional_graph"]["sites"][0];
        t["status"] = json!("ruined");
        t["population"] = json!(0);
        t.as_object_mut().unwrap().remove("overlord");
        w["society"]["works"] = json!({});
        daily(&mut w, 3).unwrap();
        let t = &mut w["regional_graph"]["sites"][0];
        t["name"] = json!("New Willow");
        t["population"] = json!(2);
        t["status"] = json!("founded");
        t["refounded_day"] = json!(4);
        t["owner_household"] = json!("flee");
        w["society"]["people"]["child"]["location"] = json!("town");
        daily(&mut w, 4).unwrap();
        let mut atlas = json!({"towns":{"town":{}}});
        project(&w, &mut atlas);
        let b = &atlas["recovery"]["town"];
        assert_eq!(b["monuments"], 1);
        assert_eq!(b["events"][0]["kind"], "refounded");
        assert_eq!(b["events"][1]["name"], "Willow");
        assert_eq!(b["events"][1]["who"], "family");
        assert_eq!(b["people"][0]["place"], "Returned");
    }
}
