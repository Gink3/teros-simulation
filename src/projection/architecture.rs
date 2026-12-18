//! Add the walkable interiors and deck orientations to the exported view.
//! Restored layouts and fresh generation use the same pass. The persisted
//! settlement and the construction ledger remain unchanged.
use super::*;

pub(super) fn decorate(bundle: &mut Value) {
    let bridges = crossings(array(&bundle["physical"]["rows"]));
    if !bridges.is_empty() {
        bundle["bridges"] = Value::Array(bridges);
    }
    // The construction adapter represents a damaged civic building as a
    // completed shell. Only commission an upper floor for operational works.
    let completed: BTreeSet<String> = bundle["census"]["development"]["facilities"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, state)| state["status"] == "complete")
        .map(|(kind, _)| format!("works_{kind}"))
        .collect();
    if let Some(buildings) = bundle["buildings"].as_array_mut() {
        for building in buildings {
            if completed.contains(s(&building["building"])) {
                upper_floor(building);
            }
        }
    }
}

// The route graph is cardinal. Follow its approaches, including shoreline
// gateways where one end of the deck continues into the adjacent sector.
// Axis describes the planks only. Turns and junctions remain walkable.
fn crossings(rows: &[Value]) -> Vec<Value> {
    let mut decks = Vec::new();
    let road = |x: usize, y: usize| {
        matches!(
            rows.get(y).and_then(|r| s(r).as_bytes().get(x)),
            Some(b'6' | b'7')
        ) as u8
    };
    for (y, row) in rows.iter().enumerate() {
        let row = s(row).as_bytes();
        for (x, &cell) in row.iter().enumerate() {
            if cell != b'7' {
                continue;
            }
            let horizontal = road(x.wrapping_sub(1), y) + road(x + 1, y);
            let vertical = road(x, y.wrapping_sub(1)) + road(x, y + 1);
            let along_y = vertical > horizontal
                || (vertical == horizontal && (y == 0 || y + 1 == rows.len()));
            decks.push(json!({"point":[x,y], "axis":if along_y {"y"} else {"x"}}));
        }
    }
    decks
}

fn upper_floor(building: &mut Value) {
    if building["stage"] != "complete"
        || building["interior"].is_null()
        || building["interior"].get("upper_storeys").is_some()
        || building["interior"].get("stairs").is_some()
    {
        return;
    }
    let id = s(&building["building"]);
    let (name, purpose, fixture, label, glyph) = match id {
        "works_inn" => ("Guest quarters", "guest_room", "bed", "Guest bed", "B"),
        "works_granary" => ("Grain loft", "storage", "barrel", "Grain barrel", "O"),
        "works_barn" => ("Hayloft", "storage", "bench", "Loft bench", "="),
        "works_warehouse" => ("Upper storeroom", "storage", "chest", "Goods chest", "C"),
        "works_hall" => ("Council chamber", "meeting", "table", "Council table", "T"),
        "works_administration" => ("Records office", "office", "table", "Writing desk", "T"),
        _ => return,
    };
    let fixture_id = format!("{id}/upper/{fixture}");
    let upper = json!({
        "name":name,"dimensions":[9,8],"exit":[2,5],"start":[2,4],
        "rendering":{"cell_pitch_px":26,"outdoor":false},
        "stairs":[{"position":[2,2],"storey":"ground","arrival":[2,2]}],
        "walls":[[4,1],[4,2],[4,3],[4,5],[4,6]],
        "doors":[{"position":[4,4],"state":"closed"}],
        "rooms":[{"id":"loft","purpose":purpose,"bounds":[5,1,3,6],"access":[5,4]}],
        "features":[{"position":[6,2],"feature":{
            "kind":"furniture","name":label,"glyph":glyph,"color":"c59a75","blocking":true,
            "furnishing":{"id":fixture_id,"owner":building["site"],"room":"loft",
                "type":fixture,"size":[1,1],"approach":[0,1]}}}]
    });
    building["interior"]["stairs"] = json!([{"position":[2,2],"storey":"upper","arrival":[2,2]}]);
    building["interior"]["upper_storeys"] = json!({"upper": upper});
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deck_axes_follow_lane_to_lane_and_gate_to_lane_crossings() {
        let mut bundle = json!({"physical":{"rows":[
            "44744",
            "44644",
            "67776",
            "44744",
            "44644"
        ]}});
        let terrain = bundle["physical"].clone();
        decorate(&mut bundle);
        assert_eq!(bundle["physical"], terrain);
        assert_eq!(
            bundle["bridges"],
            json!([
                {"point":[2,0],"axis":"y"},
                {"point":[1,2],"axis":"x"},
                {"point":[2,2],"axis":"x"},
                {"point":[3,2],"axis":"x"},
                {"point":[2,3],"axis":"y"}
            ])
        );
    }

    #[test]
    fn paired_furnished_lofts_only_for_operating_buildings() {
        let mut bundle = json!({"census":{"development":{"facilities":{}}},
            "buildings":[{"building":"shelter_0","stage":"complete","interior":{"name":"lean to"}}]});
        for kind in [
            "inn",
            "granary",
            "barn",
            "warehouse",
            "hall",
            "administration",
            "cellar",
            "smokehouse",
        ] {
            bundle["census"]["development"]["facilities"][kind] = json!({"status":"complete"});
            bundle["buildings"]
                .as_array_mut()
                .unwrap()
                .push(json!({"site":"settlement/1/2",
                "building":format!("works_{kind}"),"stage":"complete","interior":{"name":kind}}));
        }
        let mut damaged = bundle.clone();
        damaged["census"]["development"]["facilities"]["inn"]["status"] = json!("ruined");
        damaged["buildings"][2]["stage"] = json!("foundation");
        decorate(&mut damaged);
        assert!(damaged["buildings"][1]["interior"].get("stairs").is_none());
        assert!(damaged["buildings"][2]["interior"].get("stairs").is_none());
        let original = bundle.clone();
        decorate(&mut bundle);
        for (index, record) in array(&bundle["buildings"]).iter().enumerate() {
            if !(1..=6).contains(&index) {
                assert_eq!(record, &original["buildings"][index]);
                continue;
            }
            let ground = &record["interior"];
            let upper = &ground["upper_storeys"]["upper"];
            let up = &ground["stairs"][0];
            let down = &upper["stairs"][0];
            assert_eq!(up["storey"], "upper");
            assert_eq!(down["storey"], "ground");
            assert_eq!(up["position"], down["arrival"]);
            assert_eq!(up["arrival"], down["position"]);
            assert_eq!(
                upper["features"][0]["feature"]["furnishing"]["owner"],
                record["site"]
            );
        }
        let snapshot = bundle.clone();
        decorate(&mut bundle);
        assert_eq!(bundle, snapshot);
    }
}
