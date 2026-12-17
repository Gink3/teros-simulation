//! One local campaign per simulation branch. Cumulative counters also make
//! retries safe after a checkpoint has already incorporated a save.
use super::*;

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
    let suspended = save["interior_state"]["instances"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .map(|v| &v["scenario"]);
    let mut matched = false;
    for (index, scene) in std::iter::once(&save["fixture"])
        .chain(suspended)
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
            if !whole(&entry["slain"], 0, 1000000) {
                return Err("Invalid player kill count".into());
            }
            let total = i(&entry["slain"]);
            let delta = total - i(&pack["player_kills"]);
            if delta <= 0 {
                continue;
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
    sources.commit(world);
    pending.commit(world);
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
