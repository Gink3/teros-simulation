//! Tactical terrain and inventory remain in the save. Validate the projected
//! footprint, kit and ownership before accepting a branch-wide checkpoint.
use super::*;
pub(super) mod spans;

pub(super) fn levels<'a>(
    ow: &'a Value,
    house: &'a Value,
    [x, y, width, height]: [i64; 4],
    mounted: &mut BTreeSet<&'a str>,
) -> Result<()> {
    let levels = match house.get("upper") {
        None => &[][..],
        Some(v) => v
            .as_array()
            .ok_or("Expected an upper floor list")?
            .as_slice(),
    };
    if levels.len() > 3 || (!levels.is_empty() && i(&house["stage"]) != 4) {
        return Err("Upper floors need a finished foundation and at most four storeys".into());
    }
    if house.get("landing").is_some() {
        return Err("Ground floor cannot have a lower landing".into());
    }
    let mut below = house;
    for level in levels {
        let landing = array(&level["landing"]);
        if !whole(&level["stage"], 4, 4)
            || level["bounds"] != house["bounds"]
            || level["source"] != house["source"]
            || level["landing"] != below["up"]
            || level["landing"] == level["up"]
            || landing.len() != 2
            || !whole(&landing[0], x + 1, x + width - 2)
            || !whole(&landing[1], y + 1, y + height - 2)
            || !matches!(
                s(&level["kit"]["id"]),
                "guild:ladder"
                    | "guild:straight_stair"
                    | "guild:spiral_stair"
                    | "guild:switchback_stair"
            )
            || !level["kit"]["state"].is_object()
            || !level["furniture"].is_array()
            || !level["mounts"].is_object()
            || !level["plan"].is_object()
            || level.get("upper").is_some()
        {
            return Err("Invalid upper floor, stair kit or landing".into());
        }
        below = level;
    }
    if below.get("up").is_some() {
        return Err("Stairway ends above the last storey".into());
    }
    for floor in std::iter::once(house).chain(levels) {
        for (token, _) in floor["mounts"].as_object().into_iter().flatten() {
            if !mounted.insert(token)
                || ow["trophies"].get(token).is_some()
                || ow["collection"].get(token).is_some()
                || ow["consignments"][token].get("head").is_some()
            {
                return Err("A mounted trophy cannot also be held or displayed elsewhere".into());
            }
        }
    }
    Ok(())
}

fn atlas_sector(w: &Value, key: &str) -> bool {
    let Some((a, b)) = key.split_once(',') else {
        return false;
    };
    let (Ok(x), Ok(y)) = (a.parse::<u32>(), b.parse::<u32>()) else {
        return false;
    };
    let grid = &w["regional_plan"]["chunk_grid"];
    i64::from(x) < i(&grid[0]) && i64::from(y) < i(&grid[1]) && key == format!("{x},{y}")
}

pub(super) fn bridges(w: &Value, ow: &Value) -> Result<()> {
    let Some(groups) = ow.get("bridges") else {
        return Ok(());
    };
    let groups = groups.as_object().ok_or("Invalid bridge index")?;
    if groups.len() > 131072 {
        return Err("Too many sectors with bridges".into());
    }
    for (key, spans) in groups {
        let size = if let Some(sector) = key.strip_prefix("atlas@") {
            if !atlas_sector(w, sector) {
                return Err(format!("Bridge outside the regional atlas at {key}"));
            }
            128
        } else {
            site(w, key).ok_or("Unknown bridge settlement")?;
            384
        };
        let spans = spans.as_array().ok_or("Expected a list of bridge spans")?;
        if spans.len() > 1024 {
            return Err(format!("Too many bridges at {key}"));
        }
        let mut deck = BTreeSet::new();
        for span in spans {
            let start = array(&span["start"]);
            if start.len() != 2
                || !start.iter().all(|n| whole(n, 0, size - 1))
                || !whole(&span["length"], 1, 8)
                || !matches!(
                    s(&span["kit"]),
                    "guild:trestle_pier"
                        | "guild:pontoon_pier"
                        | "guild:stone_arch_pier"
                        | "guild:rope_bridge"
                )
            {
                return Err(format!("Invalid bridge at {key}"));
            }
            let (dx, dy) = match s(&span["axis"]) {
                "x" => (1, 0),
                "y" => (0, 1),
                _ => return Err("Invalid bridge direction".into()),
            };
            let (x, y, len) = (i(&start[0]), i(&start[1]), i(&span["length"]));
            // The first and last dry tiles must also fit on the same map.
            if x < dx
                || y < dy
                || x + len * dx >= size
                || y + len * dy >= size
                || !(0..len).all(|n| deck.insert((x + n * dx, y + n * dy)))
            {
                return Err(format!("Missing bridge bank or overlapping decks at {key}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_storey_needs_an_interior_landing_and_unique_displays() {
        let ow = json!({"consignments":{"donated":{"head":"guild:goblin_mask"}}});
        let floor = json!({"source":"estate","stage":4,"bounds":[1,2,4,5],"furniture":[],"plan":{},"mounts":{},
            "landing":[2,4],"kit":{"id":"guild:ladder","state":{}}});
        let mut home = json!({"up":[2,4],"source":"estate","stage":4,"bounds":[1,2,4,5],"upper":[floor,floor,floor],
            "mounts":{"displayed":{"cell":0}}});
        home["upper"][0]["up"] = json!([3, 4]);
        home["upper"][1]["landing"] = json!([3, 4]);
        home["upper"][1]["up"] = json!([2, 4]);
        let valid = |h: &Value| levels(&ow, h, [1, 2, 4, 5], &mut BTreeSet::new()).is_ok();
        assert!(valid(&home));
        for (field, bad) in [
            ("landing", json!([1, 4])),
            ("landing", json!([3, 5])),
            ("up", json!([3, 5])),
            ("source", json!("common")),
            ("landing", json!([2.5, 4])),
            ("kit", json!({"id":"guild:rope_bridge","state":{}})),
            ("bounds", json!([2, 2, 4, 5])),
            ("stage", json!(2)),
            ("mounts", json!({"displayed":{}})),
            ("mounts", json!({"donated":{}})),
        ] {
            let mut copy = home.clone();
            copy["upper"][2][field] = bad;
            assert!(!valid(&copy), "{field}");
        }
        home["upper"].as_array_mut().unwrap().push(floor);
        assert!(!valid(&home));
    }

    #[test]
    fn bridge_decks_are_unique_and_bounded_by_two_banks() {
        let w = json!({"regional_plan":{"chunk_grid":[8,4]},
            "regional_graph":{"sites":[{"kind":"settlement","id":"town"}]}});
        let bridge = json!({"start":[119,0],"length":8,"kit":"guild:trestle_pier","axis":"x"});
        let mut ow = json!({"bridges":{"town":[bridge],"atlas@7,3":[bridge]}});
        assert!(bridges(&w, &ow).is_ok());
        for (field, bad) in [
            ("start", json!([0, 5])),
            ("start", json!([120, 5])),
            ("axis", json!("y")),
            ("length", json!(0)),
            ("kit", json!("guild:ladder")),
        ] {
            let mut copy = ow.clone();
            copy["bridges"]["atlas@7,3"][0][field] = bad;
            assert!(bridges(&w, &copy).is_err(), "{field}");
        }
        for bad in ["missing", "atlas@8,3", "atlas@07,3", "atlas@7,-1"] {
            let mut copy = ow.clone();
            copy["bridges"][bad] = json!([bridge]);
            assert!(bridges(&w, &copy).is_err(), "{bad}");
        }
        ow["bridges"]["town"].as_array_mut().unwrap().push(bridge);
        assert!(bridges(&w, &ow).is_err());
    }
}
