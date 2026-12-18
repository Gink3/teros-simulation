//! One local campaign per simulation branch. Cumulative counters also make
//! retries safe after a checkpoint has already incorporated a save.
use super::*;

// In the field the active fixture carries the mobile kill ledger. Harvest and
// textile receipts still live in the suspended home, whose kill log is stale.
fn field_home(save: &Value) -> Result<Option<Value>> {
    use base64::Engine;
    use std::io::Read;
    let ow = &save["playable_region"]["campaign"]["ow"];
    let wild = &ow["wild"];
    let Some(active) = wild.get("active") else {
        return Ok(None);
    };
    let window = &save["fixture"]["floor"]["rendering"]["construction_window"];
    let id = s(&window["window"]["site"]);
    let block = &wild[id]["floors"]["0,0"];
    let data = s(&block["data"]);
    if s(active).is_empty()
        || active == "0,0"
        || id.is_empty()
        || !whole(&block["size"], 1, 32_000_000)
        || data.len() > 64_000_000
        || ow.get("poi_level").is_some()
    {
        return Err("Expected a surface expedition with a suspended settlement".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| "Invalid town archive")?;
    let mut raw = Vec::new();
    let size = i(&block["size"]) as u64;
    flate2::read::ZlibDecoder::new(&bytes[..])
        .take(size + 1)
        .read_to_end(&mut raw)
        .map_err(|_| "Corrupt town archive")?;
    if raw.len() as u64 != size {
        return Err("Invalid town size".into());
    }
    let mut state: Value = serde_json::from_slice(&raw).map_err(|_| "Invalid town snapshot")?;
    let rendering = state
        .pointer_mut("/scenario/floor/rendering")
        .ok_or("Missing suspended town")?;
    if rendering["construction_window"]["window"]["site"] != id {
        return Err("Wrong suspended town".into());
    }
    rendering.as_object_mut().unwrap().remove("pack_history");
    Ok(Some(state["scenario"].take()))
}

pub fn apply(world: &mut Value, save: &Value) -> Result<()> {
    let graph = &world["regional_graph"];
    let day = i(&graph["simulation_day"]);
    if graph.get("day_work").is_some() {
        return Err("Player saves need a completed day".into());
    }
    if save["kind"] != "teros_save" || save["format_version"] != 1 {
        return Err("Expected a Teros save slot".into());
    }
    let mut sources = crate::industry::sources::Pending::default();
    let mut pending = crate::textiles::Pending::default();
    let mut updates = BTreeMap::new();
    let home = field_home(save)?;
    let suspended = save["interior_state"]["instances"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .map(|v| &v["scenario"]);
    let mut matched = save["playable_region"].get("campaign").is_some();
    for (index, scene) in std::iter::once(&save["fixture"])
        .chain(suspended)
        .chain(home.iter())
        .enumerate()
    {
        let rendering = &scene["floor"]["rendering"];
        let order = rendering.get("textile_commission");
        let log = rendering["pack_history"].as_object();
        let harvest = rendering.get("resource_harvest");
        let surveys = rendering.get("prospect_history");
        if order.is_none() && log.is_none() && harvest.is_none() && surveys.is_none() {
            continue;
        };
        let window = &rendering["construction_window"];
        if window["world_id"] != graph["world"]
            || window["world_seed"] != world["regional_plan"]["seed"]
        {
            return Err("Player save belongs to a different world".into());
        }
        if harvest.is_some() || surveys.is_some() {
            sources.collect(
                world,
                window,
                harvest.unwrap_or(&json!({})),
                surveys.unwrap_or(&json!({})),
            )?;
            matched = true;
        }
        if let Some(receipt) = order {
            let residents = if index == 0 {
                &save["residents"]
            } else {
                &scene["floor"]["residents"]
            };
            pending.collect(world, window, residents, receipt)?;
            matched = true;
        }
        let Some(log) = log else { continue };
        if !world["infestations"]["packs"].is_array() {
            if log.is_empty() {
                continue;
            }
            return Err("Player save references absent packs".into());
        }
        matched = true;
        for (id, entry) in log {
            let pack = crate::util::find(&world["infestations"]["packs"], id)
                .ok_or("Unknown player pack")?;
            if pack.get("landmark").is_some() {
                return Err("Use the landmark casualty ledger".into());
            }
            if !whole(&entry["slain"], 0, 1000000) {
                return Err("Invalid player kill count".into());
            }
            let total = i(&entry["slain"]);
            let delta = total - i(&pack["player_kills"]);
            if delta <= 0 {
                continue;
            }
            if save["playable_region"]["campaign"]["ow"]["wild_harvest"][id]
                != world["adventure"]["ow"]["wild_harvest"][id]
            {
                return Err("Duplicate wilderness and settlement pack losses".into());
            }
            if !whole(&entry["source_day"], i(&pack["founded"]), day)
                || entry["source_chunk"] != pack["chunk"]
                || entry["source_start"] != world["infestations"]["started_day"]
                || delta > i(&pack["population"])
                || updates.insert(id, delta).is_some()
            {
                return Err(format!(
                    "Conflicting or outdated campaign for {id}. Use its matching world checkpoint."
                ));
            }
        }
    }
    if !matched {
        return Err("No imported pack, harvest or textile receipt in this save".into());
    }
    if save["playable_region"].get("campaign").is_some() {
        // Harvest and delivery can touch the same lot. Stage legacy receipts first
        // and roll back just the mutable ledgers on any adventure conflict.
        let revision = crate::campaign::checkpoint(world);
        let old_industry = world.get("industry").cloned();
        let old_commerce = world["society"].get("commerce").cloned();
        let old_sites = world["society"].get("sites").cloned();
        // Frontier contracts are settled together. A later rejection (including
        // an obsolete POI casualty) must undo every earlier delivery or order.
        let parties = world["society"]["frontier"].get("parties").cloned();
        let armies = world.get("regional_armies").cloned();
        let recovery = world.get("recovery").cloned();
        sources.commit(world);
        pending.commit(world);
        if let Err(error) = crate::campaign::apply(world, save, &revision) {
            fn restore(target: &mut Value, key: &str, prior: Option<Value>) {
                if let Some(value) = prior {
                    target[key] = value;
                } else if let Some(map) = target.as_object_mut() {
                    map.remove(key);
                }
            }
            restore(world, "industry", old_industry);
            restore(&mut world["society"], "commerce", old_commerce);
            restore(&mut world["society"], "sites", old_sites);
            if let Some(frontier) = world["society"].get_mut("frontier") {
                restore(frontier, "parties", parties);
            }
            restore(world, "regional_armies", armies);
            restore(world, "recovery", recovery);
            return Err(error);
        }
    } else {
        sources.commit(world);
        pending.commit(world);
    }
    if updates.is_empty() {
        return Ok(());
    }
    let packs = world["infestations"]["packs"].as_array_mut().unwrap();
    for pack in packs.iter_mut() {
        if let Some(delta) = updates.get(&s(&pack["id"]).to_owned()) {
            pack["player_kills"] = json!(i(&pack["player_kills"]) + delta);
            pack["population"] = json!(i(&pack["population"]) - delta);
            if pack["population"] == 0 {
                pack["extinct_day"] = json!(day);
            }
        }
    }
    world["infestations"]["extinct"] = extinction(packs);
    Ok(())
}

#[cfg(test)]
mod field_tests {
    use super::*;
    use base64::Engine;
    use std::io::Write;

    fn block(raw: &[u8]) -> Value {
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(raw).unwrap();
        json!({"size":raw.len(),"data":base64::engine::general_purpose::STANDARD.encode(e.finish().unwrap())})
    }

    #[test]
    fn suspended_receipts_do_not_replay_kills_or_accept_corrupt_towns() {
        let mut save = json!({"fixture":{"floor":{"rendering":{"construction_window":{"window":{"site":"home"}}}}},
            "playable_region":{"campaign":{"ow":{"wild":{"active":"1,0"}}}}});
        let path = "/playable_region/campaign/ow/wild";
        let state = json!({"scenario":{"floor":{"rendering":{"construction_window":{"window":{"site":"home"}},
            "pack_history":{"stale":{}},"resource_harvest":{"oak":2}}}}});
        let raw = serde_json::to_vec(&state).unwrap();
        save.pointer_mut(path).unwrap()["home"]["floors"]["0,0"] = block(&raw);
        let home = field_home(&save).unwrap().unwrap();
        assert!(home["floor"]["rendering"].get("pack_history").is_none());
        assert_eq!(home["floor"]["rendering"]["resource_harvest"]["oak"], 2);
        for bad in [block(b"[]"), block(b"{}"), json!({"size":1,"data":"!"})] {
            save.pointer_mut(path).unwrap()["home"]["floors"]["0,0"] = bad;
            assert!(field_home(&save).is_err());
        }
    }
}
