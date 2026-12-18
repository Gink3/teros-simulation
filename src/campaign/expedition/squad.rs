//! The selected contract remains in party for single-companion save compatibility.
//! Additional contracts belong to retinue. Labor reservations ignore HUD selection.
use super::*;

pub(super) fn contracts(ow: &Value) -> Result<Vec<&Value>> {
    let mut entries = vec![];
    if ow["party"].as_object().is_some_and(|p| !p.is_empty()) {
        entries.push(&ow["party"]);
    }
    if let Some(extra) = ow.get("retinue") {
        let rows = extra.as_array().ok_or("Invalid travelling companions")?;
        if rows.len() > 2 || (entries.is_empty() && !rows.is_empty()) {
            return Err("A travelling group needs a leader and at most two others".into());
        }
        entries.extend(rows);
    }
    entries.sort_by_key(|p| s(&p["person"]));
    for (n, p) in entries.iter().enumerate() {
        let person = s(&p["person"]);
        let local = format!("{:x}", Sha256::digest(person.as_bytes()));
        if person.is_empty()
            || s(&p["site"]).is_empty()
            || p["id"] != format!("local:{}", &local[..20])
            || p.get("transit").is_some()
            || (n > 0 && entries[n - 1]["person"] == p["person"])
            || ow["fallen"].get(person).is_some()
        {
            return Err("Invalid, duplicate, fallen or mid-transfer hunter".into());
        }
    }
    Ok(entries)
}

pub(super) fn reservation(contracts: &[&Value]) -> Value {
    match contracts {
        [] => Value::Null,
        [one] => one["person"].clone(),
        many => Value::Array(many.iter().map(|p| p["person"].clone()).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract(id: &str) -> Value {
        let local = format!("{:x}", Sha256::digest(id.as_bytes()));
        json!({"id":format!("local:{}", &local[..20]),"person":id,"site":"home"})
    }

    #[test]
    fn partners_share_labor_exclusion_and_release_individually() {
        let mut w = json!({
            "regional_graph":{"world":"region","simulation_day":2,"sites":[{"kind":"settlement","id":"home","population":4}]},
            "society":{"people":{}}
        });
        for id in ["a", "b", "c", "d"] {
            w["society"]["people"][id] = json!({"alive":true,"location":"home","born_day":-9000});
        }
        let mut request = json!({"ow":{"generation":1,"mode":"explorer","branch":"a".repeat(32),
            "party":contract("b"),"retinue":[contract("c"),contract("a")]}});
        let mut book = json!({});
        settle(&mut w, &mut book, &request).unwrap();
        assert!(saved(&w, &book));
        assert_eq!(w["society"]["adventuring"], json!(["a", "b", "c"]));
        for id in ["a", "b", "c", "d"] {
            assert_eq!(
                crate::residents::worker_available_in_state(&w["society"], id, "home", 3, "hunt"),
                id == "d"
            );
            assert_eq!(
                crate::residents::reserve_labor_in_state(
                    &mut w["society"],
                    3,
                    id,
                    "hunt",
                    "home",
                    &[id.to_string()]
                ),
                id == "d"
            );
        }
        let snapshot = w.clone();
        for wrong in [
            json!([contract("a"), contract("a")]),
            json!([contract("a"), contract("c"), contract("d")]),
            json!([contract("b")]),
        ] {
            request["ow"]["retinue"] = wrong;
            assert!(settle(&mut w, &mut book, &request).is_err());
            assert_eq!(w, snapshot);
        }
        request["ow"]["retinue"] = json!([]);
        request["ow"]["fallen"] = json!({"c":{"site":"home","at":"home","day":2}});
        settle(&mut w, &mut book, &request).unwrap();
        assert_eq!(w["society"]["adventuring"], "b");
        assert!(crate::residents::worker_available_in_state(
            &w["society"],
            "a",
            "home",
            3,
            "hunt"
        ));
        assert_eq!(w["society"]["people"]["c"]["alive"], false);
        assert!(saved(&w, &book));
        settle(&mut w, &mut book, &request).unwrap();
        assert_eq!(w["regional_graph"]["sites"][0]["population"], 3);
    }
}
