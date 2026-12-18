//! Local decks improve existing roads only. Settlement approaches use the
//! same edge midpoints as projection/gateways.rs. Wilderness dirt corridors
//! run through the centre of each sector. Deck terrain and custody are
//! validated separately when the expedition enters the simulation.
use super::*;

fn nearby(span: &Value, horizontal: bool, side: i64, gateway: Option<i64>) -> bool {
    let axis = if horizontal { "x" } else { "y" };
    if span["axis"] != axis {
        return false;
    }
    let start = &span["start"];
    let (along, across) = if horizontal {
        (i(&start[0]), i(&start[1]))
    } else {
        (i(&start[1]), i(&start[0]))
    };
    // Allow short detours along a bank. Ignore a crossing on the far
    // side of town or a bridge running across the route.
    let end = along + i(&span["length"]) - 1;
    (across - side / 2).abs() <= 8
        && match gateway {
            Some(edge) => along <= edge + 24 && end >= edge - 24,
            None => along <= 72 && end >= 56,
        }
}

pub(crate) fn benefits(w: &Value, road: &Value) -> bool {
    let Some(bridges) = w["adventure"]["ow"]["bridges"].as_object() else {
        return false;
    };
    let path = array(&road["path"]);
    if bridges.is_empty() || i(&road["condition"]) <= 0 || path.len() < 2 {
        return false;
    }
    let width = i(&w["regional_graph"]["chunk_grid"][0]);
    let mut endpoints = [s(&road["from"]), s(&road["to"])];
    // Some imported paths are stored in the opposite direction from the
    // endpoint identifiers. Use chunk coordinates to orient both gateways.
    if endpoints.iter().any(|id| bridges.contains_key(*id)) {
        if site(w, endpoints[0]).is_some_and(|r| r["chunk"] == path[path.len() - 1])
            || site(w, endpoints[1]).is_some_and(|r| r["chunk"] == path[0])
        {
            endpoints.swap(0, 1);
        }
    }
    for (index, pair) in path.windows(2).enumerate() {
        let mut dx = i(&pair[1][0]) - i(&pair[0][0]);
        let dy = i(&pair[1][1]) - i(&pair[0][1]);
        if width > 2 && dx.abs() == width - 1 {
            dx = -dx.signum();
        }
        if dx.abs() + dy.abs() != 1 {
            continue;
        }
        for (offset, p) in pair.iter().enumerate() {
            let n = index + offset;
            let (key, side, edge) = if n == 0 || n == path.len() - 1 {
                let key = endpoints[usize::from(n != 0)];
                if !bridges.contains_key(key) {
                    continue;
                }
                let dir = if n == 0 { dx + dy } else { -dx - dy };
                let side = match i(&w["settlement_layouts"]["sites"][key]["map"]["dimensions"][0]) {
                    384 => 384,
                    256 => 256,
                    _ => 128,
                };
                (
                    key.to_owned(),
                    side,
                    Some(if dir < 0 { 0 } else { side - 1 }),
                )
            } else {
                (format!("atlas@{},{}", i(&p[0]), i(&p[1])), 128, None)
            };
            if bridges.get(&key).is_some_and(|v| {
                array(v)
                    .iter()
                    .any(|span| nearby(span, dx != 0, side, edge))
            }) {
                return true;
            }
        }
    }
    false
}

/// At most one saved day per road, regardless of how many bridges it passes.
pub(crate) fn adjusted_days(w: &Value, road: &Value, base: i64) -> i64 {
    if base > 1 && benefits(w, road) {
        base - 1
    } else {
        base
    }
}

/// Compute once per dispatch. A trip records its own quote so adding a
/// bridge tomorrow cannot retroactively refund supplies already spent.
pub(crate) fn discounted_roads(w: &Value) -> BTreeSet<String> {
    if !w["adventure"]["ow"]["bridges"]
        .as_object()
        .is_some_and(|m| !m.is_empty())
    {
        return BTreeSet::new();
    }
    array(&w["regional_graph"]["roads"])
        .iter()
        .filter(|road| benefits(w, road) && !s(&road["id"]).is_empty())
        .map(|road| s(&road["id"]).to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_approaches_to_the_matching_gate_qualify() {
        let mut w = json!({"regional_graph":{"chunk_grid":[8,8],
            "sites":[{"id":"a","kind":"settlement","chunk":[2,2]}]},
            "adventure":{"ow":{"bridges":{"a":[{"start":[62,11],"axis":"y","length":8}]}}}});
        let mut road = json!({"from":"a","to":"b","condition":100,"path":[[2,2],[2,1]]});
        assert_eq!(adjusted_days(&w, &road, 4), 3);
        assert_eq!(adjusted_days(&w, &road, 1), 1);
        road["path"] = json!([[2, 1], [2, 2]]);
        assert!(benefits(&w, &road));
        road["path"] = json!([[2, 2], [2, 3]]);
        assert!(!benefits(&w, &road));
        for side in [128, 256, 384] {
            w["settlement_layouts"]["sites"]["a"]["map"]["dimensions"] = json!([side, side]);
            w["adventure"]["ow"]["bridges"]["a"][0]["start"] = json!([side / 2, side - 20]);
            assert!(benefits(&w, &road));
            w["adventure"]["ow"]["bridges"]["a"][0]["start"] = json!([side / 2 + 15, side - 20]);
            assert!(!benefits(&w, &road));
        }
    }

    #[test]
    fn seam_orientation_and_wilderness_detours_are_bounded() {
        let mut w = json!({"regional_graph":{"chunk_grid":[8,8]},
            "adventure":{"ow":{"bridges":{"a":[{"start":[114,64],"axis":"x","length":4}]}}}});
        let mut road = json!({"from":"a","to":"b","condition":75,"path":[[7,2],[0,2],[1,2]]});
        assert!(benefits(&w, &road));
        let spans = &mut w["adventure"]["ow"]["bridges"];
        *spans = json!({"atlas@0,2":[{"start":[62,42],"axis":"x","length":4}]});
        assert!(!benefits(&w, &road));
        w["adventure"]["ow"]["bridges"]["atlas@0,2"][0]["start"] = json!([62, 60]);
        assert!(benefits(&w, &road));
        w["adventure"]["ow"]["bridges"]["atlas@0,2"][0]["axis"] = json!("y");
        assert!(!benefits(&w, &road));
        w["adventure"]["ow"]["bridges"]["atlas@0,2"][0]["axis"] = json!("x");
        road["condition"] = json!(0);
        assert!(!benefits(&w, &road));
    }
}
