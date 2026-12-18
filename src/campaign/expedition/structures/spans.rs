//! Validate construction against the same checkpoint used for the expedition.
//! Later water and road changes must not revoke an accepted crossing.
use super::*;

#[derive(PartialEq, Debug)]
enum Tile {
    Water,
    Bank,
    Blocked,
}

// Mirror wild.gd::_generate. The sine is truncated towards zero, and a
// north/south arm has priority at the confluence, including its public decks.
fn wilderness(mask: i64, x: i64, y: i64) -> Tile {
    let bend = |n: i64| 64 + (4.0 * (n as f64 * std::f64::consts::TAU * 3.0 / 127.0).sin()) as i64;
    let seam = if mask & (if y < 64 { 1 } else { 4 }) != 0 && (x - bend(y)).abs() <= 1 {
        y
    } else if mask & (if x < 64 { 8 } else { 2 }) != 0 && (y - bend(x)).abs() <= 1 {
        x
    } else {
        return Tile::Bank;
    };
    if matches!(seam % 32, 8 | 9) {
        Tile::Blocked
    } else {
        Tile::Water
    }
}

fn town(bundle: &Value, x: i64, y: i64) -> Tile {
    match s(&bundle["physical"]["rows"][y as usize])
        .as_bytes()
        .get(x as usize)
    {
        Some(b'4') => Tile::Water,
        Some(b'0'..=b'3' | b'5' | b'6' | b'8') => Tile::Bank,
        _ => Tile::Blocked,
    }
}

fn valid_span(span: &Value, tile: impl Fn(i64, i64) -> Tile) -> bool {
    let (x, y, len) = (
        i(&span["start"][0]),
        i(&span["start"][1]),
        i(&span["length"]),
    );
    let (dx, dy) = if span["axis"] == "x" { (1, 0) } else { (0, 1) };
    (-1..=len).all(|n| {
        tile(x + n * dx, y + n * dy)
            == if n < 0 || n == len {
                Tile::Bank
            } else {
                Tile::Water
            }
    })
}

// JSON saves may round-trip integral coordinates as floats.
fn unchanged(a: &Value, b: &Value) -> bool {
    a["kit"] == b["kit"]
        && a["axis"] == b["axis"]
        && i(&a["length"]) == i(&b["length"])
        && array(&a["start"])
            .iter()
            .map(i)
            .eq(array(&b["start"]).iter().map(i))
}

// Called after structural bounds and collision checks. Validate additions only,
// and only ever from the world's geometry, never from the uploaded save's map.
pub(in crate::campaign::expedition) fn verify(w: &Value, old: &Value, ow: &Value) -> Result<()> {
    let prior = &old["bridges"];
    let current = &ow["bridges"];
    for (key, accepted) in prior.as_object().into_iter().flatten() {
        let now = array(&current[key]);
        if array(accepted)
            .iter()
            .enumerate()
            .any(|(index, span)| !now.get(index).is_some_and(|s| unchanged(span, s)))
        {
            return Err(format!(
                "Can't remove or rewrite a completed bridge at {key}"
            ));
        }
    }
    let mut towns = BTreeSet::new();
    for (key, group) in current.as_object().into_iter().flatten() {
        let spans = &array(group)[array(&prior[key]).len()..];
        if spans.is_empty() {
            continue;
        }
        let accurate = if let Some(id) = key.strip_prefix("atlas@") {
            let plan = &w["regional_plan"];
            let (ax, ay) = id.split_once(',').ok_or("Missing atlas coordinates")?;
            let x = ax.parse::<i64>().map_err(|_| "Invalid longitude")?;
            let y = ay.parse::<i64>().map_err(|_| "Invalid latitude")?;
            let index = y * i(&plan["chunk_grid"][0]) + x;
            let chunk = &plan["chunks"][index as usize];
            if chunk["id"] != id {
                return Err(format!("Missing atlas chunk {id}"));
            }
            if towns.is_empty() {
                for row in array(&w["regional_graph"]["sites"])
                    .iter()
                    .filter(|row| row["kind"] == "settlement")
                {
                    towns.insert((i(&row["chunk"][0]), i(&row["chunk"][1])));
                }
            }
            if towns.contains(&(x, y)) {
                return Err("Use settlement terrain at this crossing".into());
            }
            let mask = crate::campaign::atlas::water_edges(plan, chunk);
            spans
                .iter()
                .all(|span| valid_span(span, |x, y| wilderness(mask, x, y)))
        } else {
            let bundle = crate::projection::export_layout(w, key, false, true)?;
            spans
                .iter()
                .all(|span| valid_span(span, |x, y| town(&bundle, x, y)))
        };
        if !accurate {
            return Err(format!(
                "Bridge at {key} must cross open water between two dry banks"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck(x: i64, y: i64) -> Value {
        json!({"start":[x,y],"axis":"x","length":3,"kit":"guild:trestle_pier"})
    }

    #[test]
    fn settlement_requires_a_complete_water_span_and_two_dry_banks() {
        let span = deck(1, 0);
        for (terrain, valid) in [
            ("04440", true),
            ("74440", false),
            ("00440", false),
            ("04444", false),
            ("0444", false),
            ("04740", false),
        ] {
            let bundle = json!({"physical":{"rows":[terrain]}});
            assert_eq!(
                valid_span(&span, |x, y| town(&bundle, x, y)),
                valid,
                "{terrain}"
            );
        }
    }

    #[test]
    fn settlement_sync_uses_checkpoint_terrain() {
        let cell = json!({"biome":"woodland","elevation":0.35,"moisture":0.63,"lake":""});
        let w = json!({
            "regional_plan":{"climate":{"landscape":"living_v3"},"chunk_grid":[3,3],"seed":32,"cells":vec![cell;36],"rivers":[]},
            "regional_graph":{"world":"test","sites":[{"id":"s","kind":"settlement","chunk":[0,0],"status":"stable","population":4,"founding_day":1,"name":"Elm","structures":[{"kind":"lean_to"}]}]}
        });
        let ow = json!({"bridges":{"s":[deck(1,0)]},"s":{"physical":{"rows":["04440"]}}});
        assert!(verify(&w, &Value::Null, &ow)
            .unwrap_err()
            .contains("open water"));
    }

    #[test]
    fn wilderness_respects_public_crossings_bank_masks_and_river_bends() {
        let mut w = json!({"regional_plan":{"chunk_grid":[2,2],"chunks":[{"id":"0,0","edges":{"north":"a"}}],"seams":{"a":{"rivers":["r"]}}}});
        let check = |span| verify(&w, &Value::Null, &json!({"bridges":{"atlas@0,0":[span]}}));
        assert!(check(deck(63, 0)).is_ok());
        assert!(check(deck(65, 4)).is_ok());
        for bad in [
            deck(1, 0),
            deck(64, 0),
            deck(63, 4),
            deck(66, 8),
            deck(63, 127),
        ] {
            assert!(check(bad).is_err());
        }
        let span = json!({"start":[0,63],"axis":"y","length":3,"kit":"guild:rope_bridge"});
        assert!(valid_span(&span, |x, y| wilderness(8, x, y)));
        assert!(!valid_span(&span, |x, y| wilderness(2, x, y)));
        w["regional_graph"] = json!({"sites":[{"kind":"settlement","id":"town","chunk":[0,0]}]});
        assert!(verify(
            &w,
            &Value::Null,
            &json!({"bridges":{"atlas@0,0":[deck(63,0)]}})
        )
        .is_err());
    }

    #[test]
    fn settlement_rejects_rewriting_or_erasing_accepted_decks() {
        let mut w = json!({"regional_plan":{"chunk_grid":[2,2],"chunks":[{"id":"0,0","edges":{"north":"a"}}],"seams":{"a":{"rivers":["r"]}}}});
        let mut ow = json!({"branch":"a".repeat(32),"mode":"explorer","generation":1,"bridges":{"atlas@0,0":[deck(63,0)]}});
        let mut book = json!({});
        let submit = |w: &mut Value, b: &mut Value, ow: &Value| {
            crate::campaign::expedition::settle(w, b, &json!({"ow":ow}))
        };
        submit(&mut w, &mut book, &ow).unwrap();
        let accepted = book.clone();
        for bad in [
            json!({}),
            json!({"atlas@0,0":[deck(65,4)]}),
            json!({"atlas@0,0":[deck(63,0),deck(1,7)]}),
        ] {
            let mut modified = ow.clone();
            modified["bridges"] = bad;
            assert!(submit(&mut w, &mut book, &modified).is_err());
            assert_eq!(book, accepted);
        }
        ow["bridges"]["atlas@0,0"][0]["length"] = json!(3.0);
        ow["bridges"]["atlas@0,0"]
            .as_array_mut()
            .unwrap()
            .push(deck(65, 4));
        submit(&mut w, &mut book, &ow).unwrap();
    }
}
