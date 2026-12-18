//! Anchor sites to absolute sectors and stable town coordinates. Changing
//! census, visit order or the active campaign page must not reroll a lair.
use super::*;

pub(super) fn generate(atlas: &Value) -> Value {
    let width = i(&atlas["grid"][0]);
    let height = i(&atlas["grid"][1]);
    let mut result = json!({});
    let sites = &atlas["sites"];
    let directions = [
        (0, -1),
        (1, 0),
        (0, 1),
        (-1, 0),
        (1, -1),
        (1, 1),
        (-1, 1),
        (-1, -1),
    ];
    for (key, town) in sites.as_object().into_iter().flatten() {
        let Some((x, y)) = key.split_once(',') else {
            continue;
        };
        let (Ok(x), Ok(y)) = (x.parse::<i64>(), y.parse::<i64>()) else {
            continue;
        };
        let seed = i(&atlas["cells"][(y * width + x) as usize][0]).unsigned_abs() as usize;
        for n in 0..8 {
            let (dx, dy) = directions[(seed + n) % 8];
            let (cx, cy) = ((x + dx).rem_euclid(width), y + dy);
            let id = format!("{cx},{cy}");
            if cy < 0 || cy >= height || sites.get(&id).is_some() || result.get(&id).is_some() {
                continue;
            }
            let cell = &atlas["cells"][(cy * width + cx) as usize];
            let biome = s(&atlas["profiles"][i(&cell[1]) as usize][0]);
            if matches!(biome, "ocean" | "lake" | "sea") {
                continue;
            }
            let roll = i(&cell[0]).unsigned_abs() as usize;
            let (kind, title, occupant, clue) = match roll % 3 {
                0 => (
                    "crypt",
                    "Crypt",
                    "skeleton",
                    "The burial bell rang last night. Read the name on the disturbed grave.",
                ),
                1 => (
                    "dungeon",
                    "Dungeon",
                    "giant_spider",
                    "Our lamplighter vanished. Look for her lantern among the webs.",
                ),
                _ if i(&cell[2]) != 0 => (
                    "mill",
                    "Abandoned Mill",
                    "bandit",
                    "Someone is selling stolen grain. Check the sacks for our miller's mark.",
                ),
                _ => (
                    "tower",
                    "Abandoned Watchtower",
                    "bandit",
                    "False beacon fires led a caravan astray. Find the raiders' signal book.",
                ),
            };
            let prefix = [
                "Ash", "Hollow", "Thorn", "Grey", "Rook", "Black", "Storm", "Red",
            ][(roll / 3) % 8];
            let suffix = [
                "fall", "mere", "wick", "stone", "wood", "brook", "scar", "hollow",
            ][(seed / 8) % 8];
            result[&id] = json!({"town":town[0],"kind":kind,"name":format!("{prefix}{suffix} {title}"),"occupant":occupant,"clue":clue});
            break;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn landmarks_are_unique_and_stable() {
        let cells: Vec<_> = (0..64).map(|n| json!([n, 0, n % 2])).collect();
        let atlas = json!({"grid":[8,8],"cells":cells,"profiles":[["grassland",[]]],
            "sites":{"0,0":["a","A"],"1,0":["b","B"],"2,2":["c","C"],"5,1":["d","D"],"7,7":["e","E"]}});
        let generated = generate(&atlas);
        assert_eq!(generated, generate(&atlas));
        let rows = generated.as_object().unwrap();
        assert_eq!(rows.len(), 5);
        assert!(rows.keys().all(|k| atlas["sites"].get(k).is_none()));
        assert!(rows.values().any(|r| r["occupant"] == "bandit"));
        assert!(rows.values().any(|r| r["kind"] == "crypt"));
        assert!(rows.values().any(|r| r["kind"] == "dungeon"));
    }
}
