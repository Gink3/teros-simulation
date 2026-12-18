//! Nearby projections are hints. The regional ledger owns the animals and
//! validates every delta before any population changes are committed.
use super::*;
use crate::util::whole;
use crate::Result;

fn available(w: &Value, group: &Value, pack: bool) -> bool {
    if i(&group["population"]) <= 0 {
        return false;
    }
    if pack {
        // Settlements and POIs already have their own tactical actors.
        group.get("landmark").is_none()
            && crate::infestations::nearby(w, &group["chunk"]).is_none()
            && !array(&w["regional_graph"]["sites"])
                .iter()
                .any(|v| v["kind"] == "settlement" && v["chunk"] == group["chunk"])
    } else {
        group.get("hunted").is_some()
            && i(&w["regional_graph"]["simulation_day"]) > i(&w["regional_wildlife"]["started_day"])
    }
}

fn source(pack: bool) -> (&'static str, &'static str) {
    if pack {
        ("infestations", "packs")
    } else {
        ("regional_wildlife", "cohorts")
    }
}

pub(crate) fn project(w: &Value, center: (i64, i64), width: i64, z: &mut Value) {
    let mut rows = Vec::new();
    let mut counts = BTreeMap::new();
    for pack in [true, false] {
        let (model, list) = source(pack);
        for g in array(&w[model][list]) {
            let c = &g["chunk"];
            if distance(center, c, width) > 1 {
                continue;
            }
            let n = counts.entry((i(&c[0]), i(&c[1]), pack)).or_insert(0);
            if *n >= 4 || !available(w, g, pack) {
                continue;
            }
            *n += 1;
            let id = s(&g["id"]);
            rows.push(json!({"id":id,"chunk":c,"species":g["species"],"pack":pack,"population":g["population"],
            "claimed":i(&w["adventure"]["ow"]["wild_harvest"][id]["total"])}));
        }
    }
    z["wildlife"] = Value::Array(rows);
}

pub(crate) struct Loss {
    pack: bool,
    index: usize,
    delta: i64,
}

pub(crate) fn prepare(w: &Value, old: &Value, ow: &Value) -> Result<Vec<Loss>> {
    let prior = &old["wild_harvest"];
    let new = &ow["wild_harvest"];
    if (ow.get("wild_harvest").is_some() && !new.is_object())
        || prior
            .as_object()
            .into_iter()
            .flatten()
            .any(|(id, _)| new.get(id).is_none())
    {
        return Err("Missing field hunt records".into());
    }
    let mut changes = vec![];
    for (id, row) in new.as_object().into_iter().flatten() {
        if prior.get(id) == Some(row) {
            continue;
        }
        let pack = row["pack"].as_bool().ok_or("Invalid wildlife type")?;
        let (model, list) = source(pack);
        let (index, g) = array(&w[model][list])
            .iter()
            .enumerate()
            .find(|(_, g)| g["id"] == *id)
            .ok_or("Unknown wildlife group")?;
        if !whole(&row["total"], 1, 1000000)
            || !available(w, g, pack)
            || row["day"] != w["regional_graph"]["simulation_day"]
            || row["chunk"] != g["chunk"]
            || row["species"] != g["species"]
        {
            return Err("Stale field hunt. Use the matching world checkpoint.".into());
        }
        let delta = i(&row["total"]) - i(&prior[id]["total"]);
        if delta <= 0 || delta > i(&g["population"]) {
            return Err("Conflicting wildlife losses".into());
        }
        changes.push(Loss { pack, index, delta });
    }
    Ok(changes)
}

pub(crate) fn commit(w: &mut Value, changes: Vec<Loss>) {
    let day = i(&w["regional_graph"]["simulation_day"]);
    let mut packs = false;
    for Loss { pack, index, delta } in changes {
        packs |= pack;
        let (model, list) = source(pack);
        let g = &mut w[model][list][index];
        let field = if pack { "player_kills" } else { "player_hunts" };
        g[field] = json!(i(&g[field]) + delta);
        g["population"] = json!(i(&g["population"]) - delta);
        if g["population"] == 0 {
            g["extinct_day"] = json!(day);
            if !pack {
                // Unlike a daily food-web loss, a field hunt is resolved after movement.
                g["player_extinct"] = json!(true);
                g["journey"] = json!({});
            }
        }
    }
    if packs {
        w["infestations"]["extinct"] =
            crate::infestations::extinction(array(&w["infestations"]["packs"]));
    }
}

#[test]
fn roaming_receipts_are_finite_and_idempotent() {
    let mut w = json!({"regional_graph":{"simulation_day":3,"sites":[{"kind":"settlement","chunk":[2,0]}]},
    "regional_wildlife":{"cohorts":[{"id":"a","species":"deer","population":2,"chunk":[9,0],"hunted":0}]},
    "infestations":{"packs":[{"id":"b","species":"troll","population":1,"chunk":[1,0]},
    {"id":"c","population":2,"chunk":[0,0],"landmark":"crypt"},{"id":"d","population":2,"chunk":[2,0]}]}});
    let mut z = json!({});
    project(&w, (0, 0), 10, &mut z);
    assert_eq!(array(&z["wildlife"]).len(), 2);
    let ow = json!({"wild_harvest":{"a":{"species":"deer","day":3,"chunk":[9,0],"pack":false,"total":1},
    "b":{"species":"troll","day":3,"chunk":[1,0],"pack":true,"total":1}}});
    let losses = prepare(&w, &Value::Null, &ow).unwrap();
    commit(&mut w, losses);
    assert_eq!(w["regional_wildlife"]["cohorts"][0]["population"], 1);
    assert_eq!(w["infestations"]["packs"][0]["extinct_day"], 3);
    assert!(prepare(&w, &ow, &ow).unwrap().is_empty());
    assert!(prepare(&w, &ow, &Value::Null).is_err());
    let mut conflict = ow.clone();
    conflict["wild_harvest"]["a"]["total"] = json!(3);
    assert!(prepare(&w, &ow, &conflict).is_err());
    conflict["wild_harvest"]["a"]["total"] = json!(2);
    conflict["wild_harvest"]["a"]["chunk"] = json!([3, 0]);
    assert!(prepare(&w, &ow, &conflict).is_err());
    conflict["wild_harvest"]["a"]["chunk"] = json!([9, 0]);
    let last = prepare(&w, &ow, &conflict).unwrap();
    commit(&mut w, last);
    assert_eq!(w["regional_wildlife"]["cohorts"][0]["player_extinct"], true);
}

#[test]
fn roaming_extinction_survives_the_next_daily_migration() {
    use crate::geography::{regional_world, wildlife};
    let cfg = json!({"version":1,"scope":"region","chunk_grid":[8,8],"width_km":64,
        "region_biome":"tundra","landscape":"living_v1"});
    let plan = regional_world::build(42, &cfg, "wildlife");
    let mut model = wildlife::initialize(&plan, 0);
    wildlife::advance(&mut model, &plan, 1);
    let c = &model["cohorts"][0];
    let ow = json!({"wild_harvest":{s(&c["id"]):{"pack":false,"day":1,"chunk":c["chunk"],"species":c["species"],"total":c["population"]}}});
    let mut w = json!({"regional_graph":{"simulation_day":1},"regional_wildlife":model});
    let changes = prepare(&w, &Value::Null, &ow).unwrap();
    commit(&mut w, changes);
    let model = &mut w["regional_wildlife"];
    assert_eq!(wildlife::errors(model, &plan, 1), Vec::<String>::new());
    wildlife::advance(model, &plan, 2);
    assert_eq!(model["cohorts"][0]["population"], 0);
    assert_eq!(wildlife::errors(model, &plan, 2), Vec::<String>::new());
}
