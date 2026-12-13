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
            // 126 shelters, 13 civic works, 8 crop fields and one grazing lot.
            if lots.len() == 148 {
                return Ok(((cx, cy), lots));
            }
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
fn field(n: usize) -> usize {
    26 + n
}

fn routes(
    tiles: &mut [Vec<u8>],
    blocked: &[bool],
    (cx, cy): Point,
    steps: &[Point],
) -> crate::Result<()> {
    let mut pending = vec![false; SIZE];
    for &(x, y) in steps {
        pending[y * SIDE + x] = true;
    }
    let mut remaining = pending.iter().filter(|&&v| v).count();
    tiles[cy][cx] = LANE;
    let start = cy * SIDE + cx;
    let mut cost = vec![usize::MAX; SIZE];
    let mut prev = vec![start; SIZE];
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
                let tile = &mut tiles[cursor / SIDE][cursor % SIDE];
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
        for next in [at.wrapping_sub(SIDE), at + SIDE, at.wrapping_sub(1), at + 1] {
            if next >= SIZE || blocked[next] || (next % SIDE).abs_diff(at % SIDE) > 1 {
                continue;
            }
            let step = match tiles[next / SIDE][next % SIDE] {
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

pub(super) fn layout(bundle: &mut Value, tiles: &mut [Vec<u8>]) -> crate::Result<()> {
    let seed =
        crate::geography::geography_seed(i(&bundle["world_seed"]), s(&bundle["window"]["site"]));
    let (common, lots) = lots(tiles, seed)?;
    bundle["window"]["arrival"] = json!(common);
    let mut blocked = vec![false; SIZE];
    let mut steps = Vec::new();
    let mut reserve = |slot: usize| -> crate::Result<Lot> {
        let lot = *lots
            .get(slot)
            .ok_or("Not enough dry land for settlement plots")?;
        for y in lot.y..lot.y + lot.h {
            let row = &mut blocked[y * SIDE + lot.x..y * SIDE + lot.x + lot.w];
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
                    .map(shelter)
                    .map_err(|_| "Invalid shelter index")
            } else {
                let kind = id.strip_prefix("works_").ok_or("Unknown building kind")?;
                Ok(work(i(&works[kind]["slot"]) as usize))
            }
        })
        .collect::<Result<Vec<_>, &str>>()?;
    for (idx, slot) in slots.into_iter().enumerate() {
        let lot = reserve(slot)?;
        let record = &mut bundle["buildings"][idx];
        record["bounds"] = lot.bounds();
        record["entrance"] = json!(lot.entry(common).0);
        for row in &mut tiles[lot.y..lot.y + lot.h] {
            row[lot.x..lot.x + lot.w].fill(3);
        }
    }
    bundle["plots"] = Value::Array(plots);
    for gateway in array(&bundle["gateways"]) {
        let (x, y) = (
            i(&gateway["point"][0]) as usize,
            i(&gateway["point"][1]) as usize,
        );
        if x >= SIDE || y >= SIDE || (x != 0 && x != SIDE - 1 && y != 0 && y != SIDE - 1) {
            return Err("Road gateway is outside the settlement perimeter".into());
        }
        steps.push((x, y));
    }
    routes(tiles, &blocked, common, &steps)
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
    fn no_building_on_submerged_land() {
        let mut flood = vec![vec![WATER; SIDE]; SIDE];
        assert!(layout(&mut village(1), &mut flood).is_err());
    }
}
