//! A frozen, reproducible local interpretation of the settlement's inventory.
//! Candidate lots depend only on the landscape and site identity. The census
//! decides which ones are occupied, never where earlier buildings stand.
use crate::util::{array, i, s};
use serde_json::{json, Value};
use std::{cmp::Reverse, collections::BinaryHeap};

const SIDE: usize = 128;
const SIZE: usize = SIDE * SIDE;
const WATER: u8 = 4;
const ROCK: u8 = 5;
const LANE: u8 = 6;
const BRIDGE: u8 = 7;
type Point = (usize, usize);

#[derive(Clone, Copy)]
struct Lot {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

impl Lot {
    fn bounds(self) -> Value {
        json!([self.x, self.y, self.w, self.h])
    }

    // Pair each door with its clear outside step. Face the common.
    fn entry(self, (cx, cy): Point) -> (Point, Point) {
        let (x, y) = (self.x + self.w / 2, self.y + self.h / 2);
        if x.abs_diff(cx) > y.abs_diff(cy) {
            if cx < x {
                ((self.x, y), (self.x - 1, y))
            } else {
                let right = self.x + self.w;
                ((right - 1, y), (right, y))
            }
        } else if cy < y {
            ((x, self.y), (x, self.y - 1))
        } else {
            let bottom = self.y + self.h;
            ((x, bottom - 1), (x, bottom))
        }
    }
}

fn lots(tiles: &[Vec<u8>], seed: u32) -> crate::Result<(Point, Vec<Lot>)> {
    // Scatter candidates in a seeded order. A rocky outcrop or a river
    // makes a central site less useful than a patch of softer ground nearby.
    let mut noise = seed;
    let mut candidates = Vec::new();
    for (y, row) in tiles.iter().enumerate().take(SIDE - 1).skip(1) {
        for (x, &v) in row.iter().enumerate().take(SIDE - 1).skip(1) {
            noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
            if v != WATER {
                candidates.push((x, y, noise));
            }
        }
    }
    let &(cx, cy, _) = candidates
        .iter()
        .min_by_key(|&(x, y, r)| {
            x.abs_diff(64).pow(2)
                + y.abs_diff(64).pow(2)
                + if tiles[*y][*x] == ROCK { 400 } else { 0 }
                + (*r as usize % 220)
        })
        .ok_or("Settlement has no exposed ground")?;
    candidates.sort_unstable_by_key(|&(x, y, r)| {
        let distance = x.abs_diff(cx).pow(2) + y.abs_diff(cy).pow(2);
        (
            distance + r as usize % 180 + if tiles[y][x] == ROCK { 300 } else { 0 },
            r,
        )
    });

    // A one-tile shared setback keeps all exterior steps connected.
    let mut taken = vec![false; SIZE];
    for y in cy - 1..=cy + 1 {
        for x in cx - 1..=cx + 1 {
            taken[y * SIDE + x] = true;
        }
    }
    let mut lots = Vec::new();
    // Infill with smaller footprints where islands or channels limit space.
    for (w, h) in [(7, 6), (5, 4), (3, 3)] {
        for &(x, y, r) in &candidates {
            // Reserve room for infill on islands before the shoreline fills up.
            if w == 7 && candidates.len() < SIZE / 4 && lots.len() == 10 {
                break;
            }
            if x + w >= SIDE || y + h >= SIDE || taken[y * SIDE + x] {
                continue;
            }
            let clear = (y..y + h)
                .all(|b| (x..x + w).all(|a| !taken[b * SIDE + a] && tiles[b][a] != WATER));
            if !clear {
                continue;
            }
            let lot = Lot {
                x,
                y,
                w: w - usize::from(w > 3 && r & 8 != 0),
                h: h - usize::from(h > 3 && r & 16 != 0),
            };
            for b in y - 1..=y + lot.h {
                taken[b * SIDE + x - 1..=b * SIDE + x + lot.w].fill(true);
            }
            lots.push(lot);
        }
    }
    Ok(((cx, cy), lots))
}

// Interleave shelter and civic slots around the common. Keep the farm belt
// outside the first few homes, including when fields appear before civic works.
fn shelter(n: usize) -> usize {
    if n < 13 {
        n * 2
    } else {
        n + 13 + 9
    }
}
fn work(n: usize) -> usize {
    2 * n + 1
}
fn home_slot(works: &Value, n: usize) -> usize {
    let base = shelter(n);
    base + usize::from(
        works["inn"]["lot"]
            .as_u64()
            .is_some_and(|slot| base >= slot as usize),
    )
}
fn facility_slot(record: &Value) -> usize {
    if record["slot"] == 13 {
        i(&record["lot"]) as usize
    } else {
        work(i(&record["slot"]) as usize)
    }
}
fn field(n: usize) -> usize {
    26 + n
}

fn routes(
    tiles: &mut [Vec<u8>],
    blocked: &[bool],
    (cx, cy): Point,
    steps: &[Point],
) -> crate::Result<()> {
    let side = tiles.len();
    let size = side * side;
    let mut pending = vec![false; size];
    for &(x, y) in steps {
        pending[y * side + x] = true;
    }
    let mut remaining = pending.iter().filter(|&&v| v).count();
    tiles[cy][cx] = LANE;
    let start = cy * side + cx;
    let mut cost = vec![usize::MAX; size];
    let mut prev = vec![start; size];
    cost[start] = 0;
    let mut queue = BinaryHeap::from([Reverse((0, start))]);
    while let Some(Reverse((total, at))) = queue.pop() {
        if total != cost[at] {
            continue;
        }
        // Each new lane becomes a zero-cost source. Nearby buildings share
        // approaches and prefer an existing bridge to a second crossing.
        if pending[at] {
            pending[at] = false;
            remaining -= 1;
            let mut cursor = at;
            while cost[cursor] != 0 {
                let tile = &mut tiles[cursor / side][cursor % side];
                *tile = if *tile == WATER { BRIDGE } else { LANE };
                cost[cursor] = 0;
                queue.push(Reverse((0, cursor)));
                cursor = prev[cursor];
            }
            if total != 0 {
                continue;
            }
        }
        if remaining == 0 {
            return Ok(());
        }
        for next in [at.wrapping_sub(side), at + side, at.wrapping_sub(1), at + 1] {
            if next >= size || blocked[next] || (next % side).abs_diff(at % side) > 1 {
                continue;
            }
            let step = match tiles[next / side][next % side] {
                WATER => 24,
                ROCK => 5,
                2 => 2,
                _ => 1,
            };
            let distance = total + step;
            if distance < cost[next] {
                cost[next] = distance;
                prev[next] = at;
                queue.push(Reverse((distance, next)));
            }
        }
    }
    Err("No approach to settlement plot".into())
}

// Survey the same terrain, seed and indices that the permanent town will use.
// Paths are staked before any work is done. A planned well is never counted
// as a functioning facility until the settlement actually builds one.
// Three travelers share a tent. Keep the five original addresses first so
// older camps and the smallest households retain exactly the same plans.
fn pioneer_slots(population: usize, available: usize) -> Vec<(usize, String)> {
    let mut slots = vec![(work(0), "well".into()), (work(1), "granary".into())];
    slots.extend(
        (0..population.div_ceil(3).max(3))
            .map(|n| (shelter(n), format!("shelter_{n}")))
            .take_while(|(n, _)| *n < available),
    );
    slots.retain(|(n, _)| *n < available);
    slots.sort_by_key(|(n, _)| *n);
    slots
}

fn stake(
    tiles: &mut [Vec<u8>],
    common: Point,
    plots: &[Lot],
    slots: &[(usize, String)],
    mut blocked: Vec<bool>,
) -> crate::Result<()> {
    let side = tiles.len();
    let reserve = slots.last().map_or(35, |(n, _)| 35.max(n + 1));
    for lot in plots.iter().take(reserve) {
        for row in lot.y..lot.y + lot.h {
            blocked[row * side + lot.x..row * side + lot.x + lot.w].fill(true);
        }
    }
    let approaches: Vec<_> = slots
        .iter()
        .map(|(n, _)| plots[*n].entry(common).1)
        .collect();
    routes(tiles, &blocked, common, &approaches)
}

pub(crate) fn survey(world: &Value, x: usize, y: usize, population: usize) -> crate::Result<Value> {
    let id = format!("settlement/{x}/{y}");
    let (mut tiles, _) = super::landscape::district(world, &json!({"chunk":[x,y]}), 0, 0);
    let seed = crate::geography::geography_seed(i(&world["regional_plan"]["seed"]), &id);
    let (common, plots) = lots(&tiles, seed)?;
    let slots = pioneer_slots(population, plots.len());
    stake(&mut tiles, common, &plots, &slots, vec![false; SIZE])?;
    let parcels: Vec<_> = slots
        .into_iter()
        .map(|(n, kind)| {
            let lot = plots[n];
            json!({
                "kind":kind,"bounds":lot.bounds(),"door":lot.entry(common).0
            })
        })
        .collect();
    let mut paths = vec![];
    for (j, row) in tiles.iter().enumerate() {
        for (k, &v) in row.iter().enumerate() {
            if v == LANE || v == BRIDGE {
                paths.push(json!([k, j]));
            }
        }
    }
    Ok(json!({"site":id,"common":common,"parcels":parcels,"paths":paths}))
}

// Keep earlier addresses stable when a new municipal job would overlap an
// adventurer's deed. Find a replacement only for the conflicting slot, never
// renumber all later houses. Estate deeds already occupy the leased farm lot.
fn protect(
    world: &Value,
    id: &str,
    side: usize,
    plots: &mut [Lot],
    required: usize,
) -> crate::Result<Vec<bool>> {
    let mut mask = vec![false; side * side];
    let mut any = false;
    for (key, home) in world["adventure"]["ow"]["homes"]
        .as_object()
        .into_iter()
        .flatten()
    {
        if home["site"].as_str().unwrap_or(key) != id || home["source"] != "common" {
            continue;
        }
        let [x, y, w, h]: [usize; 4] =
            serde_json::from_value(home["bounds"].clone()).map_err(|_| "Invalid deed")?;
        if x.saturating_add(w) > side || y.saturating_add(h) > side {
            return Err("Deed outside settlement".into());
        }
        any = true;
        for row in y..y + h {
            mask[row * side + x..row * side + x + w].fill(true);
        }
    }
    let old = &world["settlement_layouts"]["sites"][id]["map"];
    if !any && old.get("relocated").is_none() {
        return Ok(mask);
    }
    let mut pinned = std::collections::BTreeSet::new();
    for row in array(&old["relocated"]) {
        let n = i(&row["slot"]) as usize;
        if n >= plots.len() {
            continue;
        }
        if let Some(idx) = plots.iter().position(|l| l.bounds() == row["bounds"]) {
            plots.swap(n, idx);
            pinned.insert(n);
        }
    }
    let clear = |l: &Lot| {
        (l.y - 1..=l.y + l.h)
            .all(|y| !mask[y * side + l.x - 1..=y * side + l.x + l.w].contains(&true))
    };
    for n in 0..required.min(plots.len()) {
        if clear(&plots[n]) {
            continue;
        }
        let free = (required.max(35)..plots.len())
            .rev()
            .find(|&k| !pinned.contains(&k) && clear(&plots[k]))
            .ok_or("No free municipal plot outside player deeds")?;
        plots.swap(n, free);
    }
    Ok(mask)
}

/// Extend east and south in complete 128-tile districts. The home sector
/// remains at (0, 0) and the central arrival is independent of expansion.
pub(super) fn expand(
    world: &Value,
    site: &Value,
    bundle: &mut Value,
    tiles: &mut Vec<Vec<u8>>,
    minimum: usize,
) -> crate::Result<()> {
    if !matches!(minimum, 128 | 256 | 384) {
        return Err("Unsupported saved district extent".into());
    }
    let census = &bundle["census"];
    let facilities = &census["development"]["facilities"];
    let buildings = array(&bundle["buildings"]);
    let homes = buildings
        .iter()
        .filter(|r| s(&r["building"]).starts_with("shelter_"))
        .count();
    let fields = array(&census["fields"]).len();
    let grazing = i(&census["livestock"]["population"]) > 0;
    let works = facilities.as_object().map_or(0, |m| m.len());
    let occupied = homes + works + fields + usize::from(grazing);
    let population = i(&census["population"]);
    let requested = minimum.max(if population >= 320 || occupied >= 96 {
        384
    } else if population >= 100 || occupied >= 32 {
        256
    } else {
        128
    });
    // Work slots may contain gaps. Check the highest required reserved ID.
    let required = homes
        .checked_sub(1)
        .map(|n| home_slot(facilities, n))
        .into_iter()
        .chain(fields.checked_sub(1).map(field))
        .chain(grazing.then_some(field(8)))
        .chain(
            facilities
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .filter(|v| i(&v["slot"]) <= 13)
                .map(facility_slot),
        )
        .max()
        .map_or(0, |last| last + 1);
    let seed =
        crate::geography::geography_seed(i(&bundle["world_seed"]), s(&bundle["window"]["site"]));
    let (common, mut plots) = lots(tiles, seed)?;
    // Preserve even large founding groups' original addresses when a
    // neighboring district opens. Only later homes move into the new ring.
    let survey = pioneer_slots(array(&site["founder_ids"]).len(), plots.len());
    let fixed = survey.last().map_or(0, |(n, _)| n + 1);
    for ring in 1..=2 {
        if tiles.len() >= requested && plots.len() >= required {
            break;
        }
        let side = (ring + 1) * SIDE;
        tiles.resize_with(side, Vec::new);
        for row in tiles.iter_mut() {
            row.resize(side, WATER);
        }
        let ground = bundle["window"]["ground"]
            .as_array_mut()
            .ok_or("Missing district ground")?;
        ground.resize_with(2 * (ring + 1), || json!([]));
        for row in ground.iter_mut() {
            row.as_array_mut()
                .ok_or("Invalid district row")?
                .resize(2 * (ring + 1), Value::Null);
        }
        let mut added = Vec::new();
        for y in 0..=ring {
            for x in 0..=ring {
                if x.max(y) != ring {
                    continue;
                }
                let (natural, cover) = super::landscape::district(world, site, x, y);
                for b in 0..2 {
                    for a in 0..2 {
                        ground[2 * y + b][2 * x + a] = json!(cover[b][a]);
                    }
                }
                for (j, row) in natural.iter().enumerate() {
                    tiles[y * SIDE + j][x * SIDE..(x + 1) * SIDE].copy_from_slice(row);
                }
                if natural.iter().flatten().all(|&v| v == WATER) {
                    continue;
                }
                let district_seed =
                    crate::geography::geography_seed(seed as i64, &format!("district/{x}/{y}"));
                if let Ok((_, local)) = lots(&natural, district_seed) {
                    added.extend(local.into_iter().map(|lot| Lot {
                        x: x * SIDE + lot.x,
                        y: y * SIDE + lot.y,
                        ..lot
                    }));
                }
            }
        }
        // The 32nd and 96th homes start each new ring, filling from the
        // nearest edge outward. Previous owners always retain their indices.
        added.sort_by_key(|l| l.x.abs_diff(common.0).pow(2) + l.y.abs_diff(common.1).pow(2));
        let start = plots
            .len()
            .min(fixed.max(shelter(if ring == 1 { 31 } else { 95 })));
        plots.splice(start..start, added);
    }
    bundle["dimensions"] = json!([tiles.len(), tiles.len()]);
    let original = plots.clone();
    let protected = protect(world, s(&site["id"]), tiles.len(), &mut plots, required)?;
    let moved: Vec<_> = plots
        .iter()
        .zip(original)
        .enumerate()
        .filter(|(_, (a, b))| a.x != b.x || a.y != b.y)
        .filter(|(_, (a, _))| !protected[a.y * tiles.len() + a.x])
        .map(|(slot, (lot, _))| json!({"slot":slot,"bounds":lot.bounds()}))
        .collect();
    if !moved.is_empty() {
        bundle["relocated"] = json!(moved);
    }
    if site["founder_ids"].is_array() && !protected.contains(&true) {
        stake(tiles, common, &plots, &survey, protected.clone())?;
    }
    occupy(bundle, tiles, common, &plots, protected)
}

fn occupy(
    bundle: &mut Value,
    tiles: &mut [Vec<u8>],
    common: Point,
    lots: &[Lot],
    mut blocked: Vec<bool>,
) -> crate::Result<()> {
    let side = tiles.len();
    bundle["window"]["arrival"] = json!(common);
    let mut steps = Vec::new();
    let mut reserve = |slot: usize| -> crate::Result<Lot> {
        let lot = *lots
            .get(slot)
            .ok_or("Not enough dry land for settlement plots")?;
        for y in lot.y..lot.y + lot.h {
            let row = &mut blocked[y * side + lot.x..y * side + lot.x + lot.w];
            if row.contains(&true) {
                return Err("Settlement plot claimed twice".into());
            }
            row.fill(true);
        }
        steps.push(lot.entry(common).1);
        Ok(lot)
    };

    let census = &bundle["census"];
    let works = &census["development"]["facilities"];
    let mut plots = Vec::new();
    let mut mark = |slot: usize, kind: &str, index: usize, status: &str| -> crate::Result<()> {
        let lot = reserve(slot)?;
        plots.push(json!({"kind":kind,"index":index,"bounds":lot.bounds()}));
        for y in 0..lot.h {
            for x in 0..lot.w {
                let inside = x > 0 && x + 1 < lot.w && y > 0 && y + 1 < lot.h;
                tiles[lot.y + y][lot.x + x] = match (kind, status) {
                    ("field", "growing") if x % 2 == 0 => 2,
                    ("field", _) => 3,
                    ("grazing", _) | ("pasture", "complete") if inside => 1,
                    ("well", "complete") if x == lot.w / 2 && y == lot.h / 2 => 4,
                    ("canal", "complete") if inside && y == lot.h / 2 => 4,
                    ("reservoir", "complete") if inside => 4,
                    (_, "ruined") if (x + y) % 3 == 0 => 1,
                    _ => 3,
                };
            }
        }
        Ok(())
    };
    for (index, plot) in array(&census["fields"]).iter().enumerate() {
        mark(field(index), "field", index, s(&plot["phase"]))?;
    }
    if i(&census["livestock"]["population"]) > 0 {
        mark(field(8), "grazing", 0, "complete")?;
    }
    for kind in ["well", "canal", "reservoir", "pasture"] {
        if let Some(record) = works.get(kind) {
            let index = i(&record["slot"]) as usize;
            mark(work(index), kind, index, s(&record["status"]))?;
        }
    }
    let slots = array(&bundle["buildings"])
        .iter()
        .map(|row| {
            let id = s(&row["building"]);
            if let Some(n) = id.strip_prefix("shelter_") {
                n.parse::<usize>()
                    .map(|n| home_slot(works, n))
                    .map_err(|_| "Invalid shelter index")
            } else {
                let kind = id.strip_prefix("works_").ok_or("Unknown building kind")?;
                Ok(facility_slot(&works[kind]))
            }
        })
        .collect::<Result<Vec<_>, &str>>()?;
    for (idx, slot) in slots.into_iter().enumerate() {
        let lot = reserve(slot)?;
        let record = &mut bundle["buildings"][idx];
        record["bounds"] = lot.bounds();
        record["owner_chunk"] = json!(format!("{},{}", lot.x / SIDE, lot.y / SIDE));
        record["entrance"] = json!(lot.entry(common).0);
        for row in &mut tiles[lot.y..lot.y + lot.h] {
            row[lot.x..lot.x + lot.w].fill(3);
        }
    }
    bundle["plots"] = Value::Array(plots);
    if let Some(gates) = bundle["gateways"].as_array_mut() {
        for gateway in gates {
            let move_edge = |k: usize| match i(&gateway["point"][k]) {
                0 => Ok(0),
                64 => Ok(side / 2),
                127 => Ok(side - 1),
                _ => Err("Invalid road gateway"),
            };
            let step = (move_edge(0)?, move_edge(1)?);
            if step == (side / 2, side / 2) {
                return Err("Road gateway outside perimeter".into());
            }
            gateway["point"] = json!(step);
            steps.push(step);
        }
    }
    routes(tiles, &blocked, common, &steps)
}

#[cfg(test)]
fn layout(bundle: &mut Value, tiles: &mut [Vec<u8>]) -> crate::Result<()> {
    let seed =
        crate::geography::geography_seed(i(&bundle["world_seed"]), s(&bundle["window"]["site"]));
    let (common, lots) = lots(tiles, seed)?;
    occupy(bundle, tiles, common, &lots, vec![false; SIZE])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn village(n: usize) -> Value {
        let homes: Vec<_> = (0..n)
            .map(|k| json!({"building":format!("shelter_{k}")}))
            .collect();
        json!({"world_seed":32,"window":{"site":"river"},"buildings":homes,"census":{}})
    }

    fn river() -> Vec<Vec<u8>> {
        let mut tiles = vec![vec![0; SIDE]; SIDE];
        for row in &mut tiles {
            row[56..72].fill(WATER);
        }
        tiles
    }

    fn growing(n: usize, population: i64, minimum: usize) -> (Value, Vec<Vec<u8>>) {
        let cell = json!({"biome":"woodland","elevation":0.35,"moisture":0.63,"lake":""});
        let world = json!({"regional_plan":{"generator_version":3,"chunk_grid":[3,3],"seed":32,"cells":vec![cell;36],"rivers":[]}});
        let site = json!({"chunk":[0,0]});
        let mut bundle = village(n);
        bundle["window"]["ground"] = json!([["grass", "grass"], ["grass", "grass"]]);
        bundle["gateways"] = json!([{"road":"south","point":[64,127]}]);
        bundle["census"]["population"] = json!(population);
        let mut tiles = river();
        expand(&world, &site, &mut bundle, &mut tiles, minimum).unwrap();
        (bundle, tiles)
    }

    #[test]
    fn expansion_uses_adjacent_districts_without_moving_earlier_plots() {
        let (core, _) = growing(31, 90, 128);
        let (middle, _) = growing(95, 310, 128);
        let (city, tiles) = growing(160, 520, 128);
        assert_eq!(core["dimensions"], json!([128, 128]));
        assert_eq!(middle["dimensions"], json!([256, 256]));
        assert_eq!(city["dimensions"], json!([384, 384]));
        for smaller in [core, middle] {
            assert_eq!(smaller["window"]["arrival"], city["window"]["arrival"]);
            let records = array(&smaller["buildings"]);
            assert_eq!(records, &array(&city["buildings"])[..records.len()]);
        }
        for (n, ring) in [(31, 1), (95, 2), (159, 2)] {
            let row = &city["buildings"][n];
            let x = i(&row["bounds"][0]) as usize / SIDE;
            let y = i(&row["bounds"][1]) as usize / SIDE;
            assert_eq!(x.max(y), ring);
            assert_eq!(row["owner_chunk"], format!("{x},{y}"));
        }
        assert_eq!(city["gateways"][0]["point"], json!([192, 383]));
        assert_eq!(tiles[383][192], LANE);
        assert!(tiles.iter().all(|row| row.len() == 384));
        assert!(array(&city["window"]["ground"])
            .iter()
            .all(|row| array(row).len() == 6));
    }

    #[test]
    fn population_and_saved_extent_set_a_floor_independent_of_shelter_count() {
        let (village, _) = growing(1, 100, 128);
        let (city, _) = growing(1, 320, 128);
        let (declined, _) = growing(1, 0, 384);
        assert_eq!(village["dimensions"], json!([256, 256]));
        assert_eq!(city["dimensions"], json!([384, 384]));
        assert_eq!(declined["dimensions"], city["dimensions"]);
        assert_eq!(declined["window"], city["window"]);
        assert_eq!(declined["buildings"], village["buildings"]);
    }

    #[test]
    fn upgrades_preserve_arrival_and_shelters() {
        let mut first = village(5);
        let mut grown = village(16);
        grown["buildings"]
            .as_array_mut()
            .unwrap()
            .push(json!({"building":"works_market"}));
        grown["census"] = json!({"fields":[{"phase":"growing"}],"livestock":{"population":2},
            "development":{"facilities":{"well":{"slot":0,"status":"complete"},"market":{"slot":9}}}});
        let mut tiles = river();
        let mut copy = grown.clone();
        layout(&mut first, &mut river()).unwrap();
        layout(&mut grown, &mut tiles).unwrap();
        let mut replay = river();
        layout(&mut copy, &mut replay).unwrap();
        assert_eq!(grown, copy);
        assert_eq!(tiles, replay);
        assert_eq!(first["window"], grown["window"]);
        assert_eq!(array(&first["buildings"]), &array(&grown["buildings"])[..5]);
        assert_eq!(array(&grown["plots"]).len(), 3);
    }

    #[test]
    fn full_settlement_footprints_and_gateways_are_disjoint_dry_and_reachable() {
        let mut town = village(126);
        town["gateways"] = json!([{"road":"west","point":[0,64]},{"road":"east","point":[127,64]}]);
        let original = river();
        let mut tiles = original.clone();
        layout(&mut town, &mut tiles).unwrap();
        let mut occupied = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let [cx, cy]: [usize; 2] =
            serde_json::from_value(town["window"]["arrival"].clone()).unwrap();
        let mut stack = vec![(cx, cy)];
        while let Some((x, y)) = stack.pop() {
            if !seen.insert((x, y)) {
                continue;
            }
            stack.extend(
                [
                    (x + 1, y),
                    (x.wrapping_sub(1), y),
                    (x, y + 1),
                    (x, y.wrapping_sub(1)),
                ]
                .into_iter()
                .filter(|&(a, b)| a < SIDE && b < SIDE && matches!(tiles[b][a], LANE | BRIDGE)),
            );
        }
        assert!(seen.contains(&(0, 64)) && seen.contains(&(127, 64)));
        for x in 56..72 {
            assert!(tiles.iter().any(|row| row[x] == BRIDGE));
        }
        for b in array(&town["buildings"]) {
            let [x, y, w, h]: [usize; 4] = serde_json::from_value(b["bounds"].clone()).unwrap();
            for row in y..y + h {
                for col in x..x + w {
                    assert!(occupied.insert((col, row)));
                    assert_ne!(original[row][col], WATER);
                    assert_eq!(tiles[row][col], 3);
                }
            }
            let (door, step) = Lot { x, y, w, h }.entry((cx, cy));
            assert_eq!(b["entrance"], json!(door));
            assert!(seen.contains(&step));
        }
    }

    #[test]
    fn compact_housing_on_an_island_with_a_channel() {
        let mut tiles = vec![vec![WATER; SIDE]; SIDE];
        for row in &mut tiles[..64] {
            row[..24].fill(2);
            row[40..64].fill(0);
        }
        layout(&mut village(36), &mut tiles).unwrap();
    }

    #[test]
    fn survey_keeps_house_well_granary_and_paths_through_founding() {
        let w = json!({"regional_plan":{"chunk_grid":[2,2],"seed":32,"cells":vec![json!({"biome":"woodland"});16]}});
        let site = json!({"id":"settlement/1/0","chunk":[1,0],"founder_ids":["p"]});
        let preview = survey(&w, 1, 0, 1).unwrap();
        let mut b = village(3);
        b["window"]["site"] = site["id"].clone();
        b["census"]["development"]["facilities"] =
            json!({"well":{"slot":0,"status":"complete"},"granary":{"slot":1,"status":"complete"}});
        b["buildings"]
            .as_array_mut()
            .unwrap()
            .push(json!({"building":"works_granary"}));
        let mut tiles = super::super::landscape::district(&w, &site, 0, 0).0;
        expand(&w, &site, &mut b, &mut tiles, 128).unwrap();
        assert_eq!(b["window"]["arrival"], preview["common"]);
        for (idx, slot) in [0, 2, 4, 3].into_iter().enumerate() {
            assert_eq!(
                b["buildings"][idx]["bounds"],
                preview["parcels"][slot]["bounds"]
            );
            assert_eq!(
                b["buildings"][idx]["entrance"],
                preview["parcels"][slot]["door"]
            );
        }
        assert_eq!(b["plots"][0]["bounds"], preview["parcels"][1]["bounds"]);
        for p in array(&preview["paths"]) {
            assert!(matches!(
                tiles[i(&p[1]) as usize][i(&p[0]) as usize],
                LANE | BRIDGE
            ));
        }
    }
    #[test]
    fn large_survey_survives_founding_and_district_expansion() {
        let w = json!({"regional_plan":{"chunk_grid":[2,2],"seed":32,"cells":vec![json!({"biome":"woodland"});16]}});
        let site =
            json!({"id":"settlement/1/0","chunk":[1,0],"founder_ids":(0..102).collect::<Vec<_>>()});
        let preview = survey(&w, 1, 0, 102).unwrap();
        let parcels = array(&preview["parcels"]);
        assert_eq!(parcels.len(), 36);
        assert_eq!(parcels[35]["kind"], "shelter_33");
        let mut b = village(34);
        b["window"]["site"] = site["id"].clone();
        b["window"]["ground"] = json!([[0, 0], [0, 0]]);
        let mut tiles = super::super::landscape::district(&w, &site, 0, 0).0;
        expand(&w, &site, &mut b, &mut tiles, 128).unwrap();
        assert_eq!(tiles.len(), 256);
        for home in array(&b["buildings"]) {
            let parcel = parcels
                .iter()
                .find(|p| p["kind"] == home["building"])
                .unwrap();
            assert_eq!(home["bounds"], parcel["bounds"]);
            assert_eq!(home["entrance"], parcel["door"]);
        }
    }

    #[test]
    fn avoid_deeds_without_shifting_other_addresses() {
        let (_, mut plots) = lots(&river(), 55).unwrap();
        let original: Vec<_> = plots.iter().take(5).map(|l| l.bounds()).collect();
        let w =
            json!({"adventure":{"ow":{"homes":{"s":{"source":"common","bounds":original[2]}}}}});
        protect(&w, "s", SIDE, &mut plots, 5).unwrap();
        for n in 0..5 {
            assert_eq!(plots[n].bounds() == original[n], n != 2);
        }
    }
    #[test]
    fn no_building_on_submerged_land() {
        let mut flood = vec![vec![WATER; SIDE]; SIDE];
        assert!(layout(&mut village(1), &mut flood).is_err());
    }
}
