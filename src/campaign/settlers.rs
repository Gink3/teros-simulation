//! Concrete links from a tactical conversation to the frontier household.
//! Tactical inventory belongs to the client. Only a current household need
//! can change the regional stores. Receipts stay on the expedition branch.
use super::*;

fn family(w: &Value, id: &str, day: i64) -> Value {
    let people = &w["society"]["people"];
    let p = &people[id];
    let parents: Vec<_> = array(&p["parent_ids"])
        .iter()
        .filter_map(|v| people[s(v)]["name"].as_str())
        .take(2)
        .collect();
    let age = (day - i(&p["born_day"])).max(0) / 365;
    let kin = s(&p["household_id"]);
    let home = &w["society"]["frontier"]["parties"][kin];
    json!({"id":id,"age":age,"parents":parents,"house":s(&home["name"]),"household":kin})
}

pub(crate) fn members<'a>(w: &'a Value, party: &'a Value) -> Vec<&'a str> {
    array(&party["household_members"])
        .iter()
        .filter_map(|v| {
            let id = v.as_str()?;
            let p = &w["society"]["people"][id];
            (p["location"] == party["id"] && p["alive"] == true).then_some(id)
        })
        .collect()
}

fn need(p: &Value, count: usize) -> &'static str {
    if i(&p["food"]) < count as i64 {
        "food"
    } else if i(&p["timber"]) + i(&p["project"]["reserved_timber"])
        < p["project"]["required_timber"].as_i64().unwrap_or(4)
    {
        "timber"
    } else {
        ""
    }
}

fn stranded<'a>(w: &'a Value, p: &'a Value, roster: &[&'a str]) -> Option<&'a str> {
    if i(&p["fatigue"]) < 5 || roster.len() < 2 {
        return None;
    }
    let day = i(&w["regional_graph"]["simulation_day"]);
    roster
        .iter()
        .copied()
        .find(|&id| day - i(&w["society"]["people"][id]["born_day"]) >= 16 * 365)
}

pub(crate) fn describe(w: &Value, p: &Value, roster: &[&str], id: &str, row: &mut Value) {
    row["family"] = family(w, id, i(&w["regional_graph"]["simulation_day"]));
    row["family"]["household"] = p["id"].clone();
    row["family"]["house"] = p["name"].clone();
    row["need"] = json!(need(p, roster.len()));
    row["stranded"] = json!(stranded(w, p, roster) == Some(id));
}

pub(crate) fn project(w: &Value, atlas: &mut Value) {
    let day = i(&w["regional_graph"]["simulation_day"]);
    let parties = &w["society"]["frontier"]["parties"];
    for camp in atlas["camps"]
        .as_object_mut()
        .into_iter()
        .flat_map(|m| m.values_mut())
    {
        for row in camp["people"].as_array_mut().into_iter().flatten() {
            let id = s(&row["id"]).to_owned();
            let p = &parties[s(&w["society"]["people"][&id]["location"])];
            if p["status"] != "camped" {
                continue;
            }
            describe(w, p, &members(w, p), &id, row);
        }
    }
    // Match the stable resident IDs used by adventure.gd. A former child
    // keeps the same identity on reaching working age or moving house.
    let mut roster = json!({});
    for party in parties.as_object().into_iter().flat_map(|m| m.values()) {
        if party["status"] != "established" {
            continue;
        }
        for v in array(&party["household_members"]) {
            let id = s(v);
            let person = &w["society"]["people"][id];
            if person["alive"] != true || person["location"] != party["settlement_id"] {
                continue;
            }
            let key = format!(
                "local:{:.20}",
                format!("{:x}", Sha256::digest(id.as_bytes()))
            );
            let mut f = family(w, id, day);
            f["name"] = person["name"].clone();
            f["site"] = person["location"].clone();
            roster[key] = f;
        }
    }
    if roster.as_object().is_some_and(|m| !m.is_empty()) {
        atlas["families"] = roster;
    }
}

// Same opening goods as scripts/world/settlers.gd. Household resources are
// unaffected. Each receipt is also the current personal slot, so storage grows
// with the number of distinct traders, not with the number of transactions.
const PACK: [[&str; 4]; 2] = [
    [
        "guild:bread",
        "guild:biscuit",
        "teros:cooked_meat",
        "guild:flatbread",
    ],
    [
        "teros:plank",
        "teros:plant_fibre",
        "guild:flax",
        "teros:iron_nail",
    ],
];

fn opening(id: &str, slot: usize) -> &'static str {
    PACK[slot][usize::from(Sha256::digest(id.as_bytes())[slot]) % PACK[slot].len()]
}

fn trades(w: &Value, old: &Value, ow: &Value) -> Result<()> {
    let field = "settler_trades";
    if old[field] == ow[field] {
        return Ok(());
    }
    let rows = ow[field].as_object().ok_or("Missing personal packs")?;
    if rows.len() > 32768
        || old[field]
            .as_object()
            .is_some_and(|m| m.keys().any(|k| !rows.contains_key(k)))
    {
        return Err("Conflicting personal packs".into());
    }
    let day = i(&w["regional_graph"]["simulation_day"]);
    for (k, t) in rows {
        let prev = &old[field][k];
        if prev == t && !prev.is_null() {
            continue;
        }
        let id = s(&t["person"]);
        let party = s(&t["household"]);
        let p = &w["society"]["frontier"]["parties"][party];
        let slot = t["slot"]
            .as_u64()
            .filter(|v| *v < 2)
            .ok_or("Unknown pack slot")? as usize;
        let roster = members(w, p);
        if k != &format!("{slot}:{id}")
            || t["day"] != day
            || !matches!(s(&p["status"]), "camped" | "searching")
            || p["id"] != party
            || t["sector"] != format!("{},{}", p["chunk"][0], p["chunk"][1])
            || !roster.contains(&id)
            || day - i(&w["society"]["people"][id]["born_day"]) < 16 * 365
            || (stranded(w, p, &roster) == Some(id)
                && ow["settler_help"][format!("{day}:rescue:{party}")]["person"] != id)
        {
            return Err("Settler cannot trade here".into());
        }
        let offered = if prev.is_null() {
            opening(id, slot)
        } else {
            if i(&prev["day"]) >= day {
                return Err("Pack slot already traded today".into());
            }
            s(&prev["received"])
        };
        let wanted = if PACK[0].contains(&offered) {
            &PACK[1]
        } else {
            &PACK[0]
        };
        if t["gave"] != offered || !wanted.contains(&s(&t["received"])) {
            return Err("Conflicting barter goods".into());
        }
    }
    Ok(())
}

pub(crate) fn settle(w: &mut Value, old: &Value, ow: &Value) -> Result<()> {
    trades(w, old, ow)?;
    const FIELD: &str = "settler_help";
    if old[FIELD] == ow[FIELD] {
        return Ok(());
    }
    let entries = ow[FIELD].as_object().ok_or("Missing settler journal")?;
    if entries.len() > 16384
        || old[FIELD]
            .as_object()
            .into_iter()
            .flatten()
            .any(|(k, v)| entries.get(k) != Some(v))
    {
        return Err("Conflicting settler journal".into());
    }
    let day = i(&w["regional_graph"]["simulation_day"]);
    let mut changes = vec![];
    for (key, row) in entries {
        if old[FIELD].get(key).is_some() {
            continue;
        }
        let party = s(&row["household"]);
        let id = s(&row["person"]);
        let kind = s(&row["kind"]);
        let p = &w["society"]["frontier"]["parties"][party];
        let roster = members(w, p);
        if !matches!(s(&p["status"]), "camped" | "searching")
            || p["id"] != party
            || !roster.contains(&id)
            || row["day"] != day
            || row["sector"] != format!("{},{}", p["chunk"][0], p["chunk"][1])
            || *key != format!("{day}:{kind}:{party}")
        {
            return Err("Settler has moved or the offer expired".into());
        }
        let destination = s(&row["town"]);
        let contact = match kind {
            "food" | "timber" if need(p, roster.len()) == kind && destination.is_empty() => None,
            "rescue" if stranded(w, p, &roster) == Some(id) && destination.is_empty() => None,
            "introduce" => {
                let town = site(w, destination)
                    .filter(|t| i(&t["population"]) > 0)
                    .ok_or("Unknown sponsor")?;
                let c = &town["chunk"];
                let k = format!("{},{}", c[0], c[1]);
                if p["known"].get(&k).is_none()
                    && p["known"].as_object().is_some_and(|m| m.len() >= 128)
                {
                    return Err("Household survey is full".into());
                }
                let mut facts = crate::residents::frontier::facts(
                    &w["regional_plan"],
                    i(&c[0]) as usize,
                    i(&c[1]) as usize,
                );
                facts["observed_day"] = json!(day);
                facts["ruin"] = crate::residents::ruins::observed(&w["regional_graph"], c);
                Some((k, facts))
            }
            _ => return Err("Invalid frontier aid".into()),
        };
        changes.push((party, kind, contact));
    }
    for (party, kind, contact) in changes {
        let p = &mut w["society"]["frontier"]["parties"][party];
        if let Some((k, facts)) = contact {
            p["known"][k] = facts;
        } else if kind == "rescue" {
            p["fatigue"] = json!((i(&p["fatigue"]) - 3).max(0));
        } else {
            let received = format!("received_{kind}");
            p[kind] = json!(i(&p[kind]) + 1);
            p["ledger"][&received] = json!(i(&p["ledger"][&received]) + 1);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn personal_pack_trades_follow_the_person_and_conserve_slots() {
        let mut w = json!({"regional_graph":{"simulation_day":4},"society":{"frontier":{"parties":{"h":{"status":"camped","id":"h","household_members":["p"],"chunk":[1,2]}}},"people":{"p":{"location":"h","alive":true,"born_day":-8000}}}});
        let old = json!({});
        let trade = json!({"settler_trades":{"0:p":{"person":"p","household":"h","sector":"1,2","day":4,"slot":0,"gave":opening("p",0),"received":"teros:plank"}}});
        let before = w.clone();
        settle(&mut w, &old, &trade).unwrap();
        settle(&mut w, &trade, &trade).unwrap();
        assert_eq!(w, before);
        assert!(settle(&mut w, &trade, &old).is_err());
        for (k, v) in [
            ("person", json!("q")),
            ("sector", json!("2,2")),
            ("slot", json!(2)),
            ("gave", json!("guild:flax")),
            ("received", json!("guild:bread")),
        ] {
            let mut bad = trade.clone();
            bad["settler_trades"]["0:p"][k] = v;
            assert!(settle(&mut w, &old, &bad).is_err());
        }
        let mut next = trade.clone();
        next["settler_trades"]["0:p"]["gave"] = json!("teros:plank");
        next["settler_trades"]["0:p"]["received"] = json!("guild:bread");
        assert!(settle(&mut w, &trade, &next).is_err());
        w["regional_graph"]["simulation_day"] = json!(5);
        next["settler_trades"]["0:p"]["day"] = json!(5);
        settle(&mut w, &trade, &next).unwrap();
        w["society"]["people"]["p"]["born_day"] = json!(0);
        assert!(settle(&mut w, &trade, &next).is_err());
    }

    #[test]
    fn aid_is_bound_to_the_live_household_and_replay_safe() {
        let mut w = json!({"regional_graph":{"simulation_day":4},"society":{"frontier":{"parties":{"h":{"status":"camped","id":"h","name":"Hill","household_members":["p","q"],"chunk":[1,2],"food":0,"fatigue":6,"ledger":{}}}},"people":{"p":{"location":"h","alive":true,"born_day":-8000,"name":"P"},"q":{"location":"h","alive":true,"born_day":0,"parent_ids":["p"]}}}});
        let mut a = json!({"camps":{"1,2":{"people":[{"id":"p"},{"id":"q"}]}}});
        project(&w, &mut a);
        assert_eq!(a["camps"]["1,2"]["people"][0]["stranded"], true);
        assert_eq!(
            a["camps"]["1,2"]["people"][1]["family"]["parents"],
            json!(["P"])
        );
        let request = json!({"settler_help":{"4:food:h":{"household":"h","person":"q","day":4,"kind":"food","sector":"1,2"},"4:rescue:h":{"household":"h","person":"p","day":4,"kind":"rescue","sector":"1,2"}}});
        let mut bad = request.clone();
        bad["settler_help"]["4:rescue:h"]["person"] = json!("q");
        assert!(settle(&mut w, &json!({}), &bad).is_err());
        assert_eq!(w["society"]["frontier"]["parties"]["h"]["food"], 0);
        settle(&mut w, &json!({}), &request).unwrap();
        settle(&mut w, &request, &request).unwrap();
        let h = &w["society"]["frontier"]["parties"]["h"];
        assert_eq!(h["food"], 1);
        assert_eq!(h["ledger"]["received_food"], 1);
        assert_eq!(h["fatigue"], 3);
        assert!(settle(&mut w, &request, &json!({})).is_err());
    }
}
