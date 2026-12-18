//! A playable window samples neighboring source chunks directly. Never add a
//! road to the macro graph or let a freight contract use a walking route.
use super::*;
use crate::geography::regional_graph::{road, terrain_path};

pub(super) fn neighbors(w: &Value, v: &Value) -> Value {
    let p = &w["regional_plan"];
    let width = i(&p["chunk_grid"][0]);
    let height = i(&p["chunk_grid"][1]);
    if width < 1 || height < 1 {
        return json!([]);
    }
    let mut fields = vec![];
    for dy in -1..=1 {
        let y = i(&v["chunk"][1]) + dy;
        if !(0..height).contains(&y) {
            continue;
        }
        for dx in -1..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let x = (i(&v["chunk"][0]) + dx).rem_euclid(width);
            let chunk = &p["chunks"][(y * width + x) as usize];
            let Some(biome) = chunk["biomes"][0].as_str() else {
                continue;
            };
            let river = chunk["edges"]
                .as_object()
                .into_iter()
                .flatten()
                .any(|(_, edge)| {
                    let seam = &p["seams"][s(edge)];
                    !array(&seam["rivers"]).is_empty() || !array(&seam["lakes"]).is_empty()
                });
            fields.push(json!({"offset":[dx,dy],"chunk":[x,y],"biome":biome,
                "biomes":chunk["biomes"],"seed":chunk["seed"],"river":river,
                "sources":crate::industry::wild_sources(i(&chunk["seed"]),biome)}));
        }
    }
    Value::Array(fields)
}

pub(super) fn footpath(w: &Value, page: &mut Value, start: &str) -> Result<()> {
    if !array(&page["roads"]).is_empty() {
        return Ok(());
    }
    let plan = &w["regional_plan"];
    let width = i(&plan["chunk_grid"][0]);
    let height = i(&plan["chunk_grid"][1]);
    let position = |v: &Value| (i(&v["chunk"][0]), i(&v["chunk"][1]));
    let here = position(site(w, start).ok_or("Unknown trailhead")?);
    let mut choices = array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|v| v["kind"] == "settlement" && v["id"] != start && i(&v["population"]) > 0)
        .collect::<Vec<_>>();
    choices.sort_by_key(|v| {
        let (x, y) = position(v);
        let dx = (x - here.0).abs();
        (dx.min(width - dx) + (y - here.1).abs(), s(&v["id"]))
    });
    for other in choices {
        let to = s(&other["id"]);
        let dest = position(other);
        let (a, b, origin, end) = if start < to {
            (start, to, here, dest)
        } else {
            (to, start, dest, here)
        };
        let steps = terrain_path(plan, origin, end);
        if steps.len() < 2 {
            continue;
        }
        let points = steps
            .iter()
            .map(|p| (p[0] as usize, p[1] as usize))
            .collect::<Vec<_>>();
        let track = road(a, b, &points, plan, width as usize, height as usize, "foot");
        let mut trail = super::trail(w, &track, a);
        trail["mode"] = json!("foot");
        trail["id"] = json!(s(&track["id"]).replacen("road/", "foot/", 1));
        // A pair of chunks per walking day, plus unbridged crossings.
        let days = steps.len() / 2 + array(&track["crossings"]).len();
        page["settlements"][to] = crate::projection::export_layout(w, to, false, true)?;
        page["roads"] = json!([{"from":a,"to":b,"days":days,"trail":trail,"offers":{}}]);
        break;
    }
    Ok(())
}
