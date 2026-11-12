//! Versioned structural capacity derived from real atlas locations, not town count.
use crate::{
    util::{array, canonical, i, s, whole},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    id: String,
    resource: String,
    chunk: [i64; 2],
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    version: i64,
    started_day: i64,
    chunk_grid: [i64; 2],
    resource_anchors: Vec<Anchor>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Limits {
    pub sites: usize,
    pub roads: usize,
}
pub fn enabled(graph: &Value) -> bool {
    graph.get("entity_capacity").is_some()
}
fn grid(graph: &Value) -> Result<([i64; 2], usize)> {
    let g = &graph["chunk_grid"];
    if array(g).len() != 2 || !whole(&g[0], 1, 131072) || !whole(&g[1], 1, 131072) {
        return Err("Invalid atlas capacity grid".into());
    }
    let xy = [i(&g[0]), i(&g[1])];
    let count = xy[0]
        .checked_mul(xy[1])
        .ok_or("Atlas capacity grid overflow")?;
    if count > 131072 {
        return Err("Atlas capacity exceeds the supported atlas sector budget".into());
    }
    Ok((xy, count as usize))
}
fn footprints(graph: &Value, xy: [i64; 2]) -> Result<Vec<Anchor>> {
    let mut settlements = BTreeSet::new();
    let mut resources = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut anchors = Vec::new();
    for site in graph["sites"]
        .as_array()
        .ok_or("Atlas capacity requires graph sites")?
    {
        let c = &site["chunk"];
        if array(c).len() != 2
            || !whole(&c[0], 0, xy[0] - 1)
            || !whole(&c[1], 0, xy[1] - 1)
            || s(&site["id"]).is_empty()
            || !ids.insert(s(&site["id"]))
        {
            return Err("Invalid atlas site identity or location".into());
        }
        let chunk = [i(&c[0]), i(&c[1])];
        match s(&site["kind"]) {
            "settlement" => {
                if !settlements.insert(chunk) {
                    return Err("Multiple settlements occupy one atlas sector".into());
                }
            }
            "resource" => {
                if !resources.insert(chunk) || s(&site["resource"]).is_empty() {
                    return Err("Invalid duplicate resource anchor".into());
                }
                anchors.push(Anchor {
                    id: s(&site["id"]).into(),
                    resource: s(&site["resource"]).into(),
                    chunk,
                });
            }
            _ => return Err("Invalid atlas site kind".into()),
        }
    }
    anchors.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(anchors)
}
fn check(graph: &Value, p: &Policy) -> Result<Limits> {
    let (xy, count) = grid(graph)?;
    if p.version != 1
        || p.chunk_grid != xy
        || p.started_day < 0
        || p.started_day > i(&graph["simulation_day"])
        || p.resource_anchors.len() > count
    {
        return Err("Invalid atlas capacity policy".into());
    }
    if footprints(graph, xy)? != p.resource_anchors {
        return Err("Atlas resource anchors differ from their capacity baseline".into());
    }
    let nodes = array(&graph["sites"]).len();
    let pairs = if nodes % 2 == 0 {
        (nodes / 2).saturating_mul(nodes.saturating_sub(1))
    } else {
        nodes.saturating_mul(nodes.saturating_sub(1) / 2)
    };
    Ok(Limits {
        sites: count + p.resource_anchors.len(),
        roads: pairs.max(512),
    })
}
/// Graph19 requires the policy. Legacy graphs retain exactly their old bounds.
pub fn limits(graph: &Value) -> Result<Limits> {
    let Some(raw) = graph.get("entity_capacity") else {
        if i(&graph["version"]) >= 19 {
            return Err("Graph19 lost its atlas capacity policy".into());
        }
        return Ok(Limits {
            sites: 256,
            roads: 512,
        });
    };
    if i(&graph["version"]) != 19 {
        return Err("Atlas capacity requires graph version19".into());
    }
    let policy: Policy = serde_json::from_value(canonical(raw))
        .map_err(|e| format!("Invalid atlas capacity policy: {e}"))?;
    check(graph, &policy)
}
/// Activate only on a valid completed-day copy. Preserve people, stocks and history.
pub fn enable(world: &mut Value) -> Result<()> {
    let graph = &world["regional_graph"];
    if graph.get("day_work").is_some() {
        return Err("Enable atlas capacity only at a completed-day boundary".into());
    }
    if enabled(graph) {
        limits(graph)?;
        return Ok(());
    }
    if !whole(&graph["version"], 1, 18) {
        return Err("Unsupported graph version for atlas capacity upgrade".into());
    }
    let (xy, _) = grid(graph)?;
    let policy = Policy {
        version: 1,
        started_day: i(&graph["simulation_day"]),
        chunk_grid: xy,
        resource_anchors: footprints(graph, xy)?,
    };
    check(graph, &policy)?;
    world["regional_graph"]["entity_capacity"] = serde_json::to_value(policy).unwrap();
    world["regional_graph"]["version"] = json!(19);
    Ok(())
}
