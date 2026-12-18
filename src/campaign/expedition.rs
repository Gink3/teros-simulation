//! The client owns tactical state (gear, furniture, graves, local exploration).
//! The simulator arbitrates its links into land rights, labor and population.
mod squad;
mod structures;
use super::*;
use crate::util::whole;

fn shape(ow: &Value) -> bool {
    let branch = s(&ow["branch"]);
    branch.len() == 32
        && branch
            .bytes()
            .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
        && matches!(s(&ow["mode"]), "legacy" | "explorer")
        && whole(&ow["generation"], 1, 10000)
        && ["homes", "fallen", "party", "graves", "standing"]
            .iter()
            .all(|k| ow.get(*k).map_or(true, Value::is_object))
}

pub(super) fn saved(w: &Value, book: &Value) -> bool {
    let Some(ow) = book.get("ow") else {
        return true;
    };
    shape(ow)
        && homes(w, ow, book).is_ok()
        && squad::contracts(ow).is_ok_and(|all| {
            w["society"]["adventuring"] == squad::reservation(&all)
                && all
                    .iter()
                    .all(|p| w["society"]["people"][s(&p["person"])]["alive"] == true)
        })
        && ow["fallen"]
            .as_object()
            .into_iter()
            .flatten()
            .all(|(id, _)| w["society"]["people"][id]["alive"] == false)
}

fn verify_person(w: &Value, person: &str, site_id: &str, book: &Value) -> Result<()> {
    let day = i(&w["regional_graph"]["simulation_day"]);
    let p = &w["society"]["people"][person];
    let estate = &book["estates"][site_id];
    if person.is_empty()
        || p["alive"] != true
        || p["location"] != site_id
        || day - i(&p["born_day"]) < 16 * 365
        || !site(w, site_id).is_some_and(|v| i(&v["population"]) > 0)
        || (estate["worker"] == person && i(&estate["paid"]) > day)
        || !crate::conflict::militia::permits(&w["society"], person, "adventuring")
    {
        return Err(format!("Hunter {person} unavailable at {site_id}"));
    }
    Ok(())
}

fn homes(w: &Value, ow: &Value, book: &Value) -> Result<()> {
    if ow.get("stairs").is_some() {
        return Err("Return downstairs before synchronizing".into());
    }
    structures::bridges(w, ow)?;
    let mut mounted = BTreeSet::new();
    let mut occupied = std::collections::BTreeMap::<&str, Vec<[i64; 4]>>::new();
    for (key, h) in ow["homes"].as_object().into_iter().flatten() {
        let id = h.get("site").and_then(Value::as_str).unwrap_or(key);
        if !matches!(
            h.get("type").and_then(Value::as_str).unwrap_or("cottage"),
            "cottage" | "workshop" | "barn" | "hall" | "lodge"
        ) {
            return Err("Unknown building blueprint".into());
        }
        let bounds = array(&h["bounds"]);
        if site(w, id).is_none()
            || bounds.len() != 4
            || !bounds.iter().all(|x| whole(x, 0, 384))
            || !whole(&h["stage"], 0, 4)
            || !h["furniture"].is_array()
            || !whole(&h["until"], 0, 1000001)
        {
            return Err(format!("Invalid dwelling at {id}"));
        }
        // Legacy saves keyed their single building directly by settlement.
        // Additional deeds carry the site's stable ID and the local parcel origin.
        let [x, y, width, height] = std::array::from_fn(|n| i(&bounds[n]));
        let lots = occupied.entry(id).or_default();
        if (key != id && key != &format!("{id}@{x},{y}"))
            || !(3..=12).contains(&width)
            || !(3..=12).contains(&height)
            || x + width > 384
            || y + height > 384
            || lots.len() >= 32
            || lots
                .iter()
                .any(|&[a, b, w, h]| x < a + w && a < x + width && y < b + h && b < y + height)
        {
            return Err(format!("Invalid or overlapping parcel at {id}"));
        }
        structures::levels(ow, h, [x, y, width, height], &mut mounted)?;
        lots.push([x, y, width, height]);
        match s(&h["source"]) {
            "common" => {}
            "estate" => {
                let e = &book["estates"][id];
                if e["built"] == true
                    || !bounds
                        .iter()
                        .map(i)
                        .eq(array(&e["plot"]["bounds"]).iter().map(i))
                {
                    return Err(format!("Dwelling outside its assigned plot at {id}"));
                }
            }
            _ => return Err("Unknown property source".into()),
        }
    }
    Ok(())
}

pub(super) fn settle(w: &mut Value, book: &mut Value, request: &Value) -> Result<()> {
    let Some(ow) = request.get("ow") else {
        if book.get("ow").is_some() {
            return Err("This branch requires its expedition save".into());
        }
        return Ok(());
    };
    let old = &book["ow"];
    if !shape(ow)
        || (!old.is_null()
            && (old["branch"] != ow["branch"]
                || i(&old["generation"]) > i(&ow["generation"])
                || (old["mode"] == "legacy" && ow["mode"] != "legacy")))
    {
        return Err("Unrelated or invalid expedition lineage".into());
    }
    homes(w, ow, book)?;
    structures::spans::verify(w, old, ow)?;
    let day = i(&w["regional_graph"]["simulation_day"]);
    let contracts = squad::contracts(ow)?;
    for contract in &contracts {
        verify_person(w, s(&contract["person"]), s(&contract["site"]), book)?;
    }
    for (id, death) in old["fallen"].as_object().into_iter().flatten() {
        if ow["fallen"][id] != *death {
            return Err("Conflicting fallen hunter history".into());
        }
    }
    let mut losses = vec![];
    for (id, death) in ow["fallen"].as_object().into_iter().flatten() {
        if old["fallen"].get(id).is_some() {
            continue;
        }
        let home = s(&death["site"]);
        verify_person(w, id, home, book)?;
        if site(w, s(&death["at"])).is_none() || !whole(&death["day"], 0, day) {
            return Err("Invalid hunter casualty".into());
        }
        losses.push((id, home, death));
    }
    super::settlers::settle(w, old, ow)?;
    super::armies::settle(w, old, ow)?;
    super::recovery::settle(w, old, ow)?;
    super::charters::settle(w, book, ow)?;
    let wildlife = crate::live_zones::wildlife::prepare(w, &book["ow"], ow)?;
    super::occupation::settle(w, &book["ow"], ow)?;
    crate::live_zones::wildlife::commit(w, wildlife);
    // Only infallible mutations follow. The caller restores the staged
    // ledgers if a claim or order above was refused.
    if contracts.is_empty() {
        if let Some(state) = w["society"].as_object_mut() {
            state.remove("adventuring");
        }
    } else {
        w["society"]["adventuring"] = squad::reservation(&contracts);
    }
    for (id, home, death) in losses {
        let person = &mut w["society"]["people"][id];
        person["alive"] = json!(false);
        person["died_day"] = json!(i(&death["day"]));
        let site = crate::util::find_mut(&mut w["regional_graph"]["sites"], home).unwrap();
        site["population"] = json!((i(&site["population"]) - 1).max(0));
        crate::history::record(
            w,
            "population",
            "expedition_casualty",
            id,
            json!({"person_id":id,"home":home,"at":death["at"],"person_name":w["society"]["people"][id]["name"]}),
            day,
            s(&ow["branch"]),
            json!([]),
        );
    }
    book["ow"] = ow.clone();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> Value {
        json!({
            "regional_graph":{"world":"region","simulation_day":2,"sites":[{"kind":"settlement","id":"town","population":2}]},
            "society":{"commerce":{},"people":{"hunter":{"alive":true,"location":"town","born_day":-9900}}}
        })
    }
    fn request(w: &Value) -> Value {
        json!({"kind":"teros_save","format_version":1,"playable_region":{"campaign":{
            "schema":"teros_adventure_v1","version":1,"world":"region","revision":checkpoint(w),
            "trail":{},"ack":0,"events":[],
            "ow":{"branch":"b".repeat(32),"generation":1,"mode":"legacy",
                "party":{"site":"town","person":"hunter","id":format!("local:{:.20}",format!("{:x}",Sha256::digest(b"hunter")))},
                "homes":{"town":{"source":"common","stage":4,"bounds":[4,6,5,5],"until":12,"furniture":[{"kind":"bed"}]}}}
        }}})
    }
    #[test]
    fn late_casualty_rejection_rolls_back_frontier_commitments() {
        let mut w = world();
        w["regional_graph"]["sites"][0]["overlord"] = json!("lord");
        w["regional_graph"]["sites"][0]["occupied_day"] = json!(1);
        w["recovery"] = json!({"town":{"state":"occupied","since":1,"lord":"lord","organizer":"hunter","support":1}});
        let mut save = request(&w);
        let ow = &mut save["playable_region"]["campaign"]["ow"];
        ow["resistance"] = json!({"town@1":{"site":"town","since":1,"day":2}});
        ow["poi_defeats"] = json!({"invented":"4,3"});
        let before = w.clone();
        assert!(crate::infestations::player::apply(&mut w, &save).is_err());
        assert_eq!(w, before);
        save["playable_region"]["campaign"]["ow"]
            .as_object_mut()
            .unwrap()
            .remove("poi_defeats");
        crate::infestations::player::apply(&mut w, &save).unwrap();
        assert_eq!(w["recovery"]["town"]["support"], 3);
    }

    #[test]
    fn event_free_replay_conflict_and_release() {
        let mut w = world();
        let first = request(&w);
        crate::infestations::player::apply(&mut w, &first).unwrap();
        let checked = w.clone();
        assert!(!crate::residents::worker_available_in_state(
            &w["society"],
            "hunter",
            "town",
            3,
            "hunt"
        ));
        assert_eq!(w["adventure"]["ow"]["homes"]["town"]["stage"], 4);
        assert!(errors(&w).is_empty());
        crate::infestations::player::apply(&mut w, &first).unwrap();
        assert_eq!(w, checked);
        let mut revised = first.clone();
        revised["playable_region"]["campaign"]["ow"]["party"] = json!({});
        assert!(crate::infestations::player::apply(&mut w, &revised).is_err());
        assert_eq!(w, checked);
        revised["playable_region"]["campaign"]["revision"] = json!(checkpoint(&w));
        crate::infestations::player::apply(&mut w, &revised).unwrap();
        assert!(crate::residents::worker_available_in_state(
            &w["society"],
            "hunter",
            "town",
            3,
            "hunt"
        ));
        let mut foreign = request(&w);
        foreign["playable_region"]["campaign"]["ow"]["branch"] = json!("a".repeat(32));
        assert!(crate::infestations::player::apply(&mut w, &foreign).is_err());
    }
    #[test]
    fn independent_parcels_cannot_overlap_or_double_build() {
        let w = world();
        let mut ow = request(&w)["playable_region"]["campaign"]["ow"].clone();
        let mut book = json!({"estates":{"town":{"plot":{"bounds":[10,6,4,5]}}}});
        ow["homes"]["town@10,6"] = json!({"site":"town","type":"barn","source":"estate",
            "stage":2,"bounds":[10,6,4,5],"until":99,"furniture":[]});
        assert!(homes(&w, &ow, &book).is_ok());
        book["estates"]["town"]["built"] = json!(true);
        assert!(homes(&w, &ow, &book).is_err());
        ow["homes"]["town@10,6"]["source"] = json!("common");
        ow["homes"]["town"]["bounds"] = json!([7, 6, 6, 6]);
        assert!(homes(&w, &ow, &book).is_err());
    }

    #[test]
    fn false_deed_and_duplicate_hunter_refused_atomically() {
        let mut w = world();
        let snapshot = w.clone();
        let mut save = request(&w);
        save["playable_region"]["campaign"]["ow"]["homes"]["town"]["source"] = json!("estate");
        assert!(crate::infestations::player::apply(&mut w, &save).is_err());
        assert_eq!(w, snapshot);
        save = request(&w);
        save["playable_region"]["campaign"]["ow"]["fallen"] =
            json!({"hunter":{"site":"town","at":"town","day":2}});
        assert!(crate::infestations::player::apply(&mut w, &save).is_err());
        assert_eq!(w, snapshot);
    }
}
