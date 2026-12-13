//! Local ground cover for a frozen settlement window. Neighbouring windows
//! sample the same atlas and world-space detail, independent of site or day.
use crate::{
    geography,
    util::{array, i, s},
};
use fastnoise_lite::FastNoiseLite;
use serde_json::Value;

const SIDE: i64 = 128;
const GRASS: u8 = 0;
const SPARSE: u8 = 1;
const LUSH: u8 = 2;
const DIRT: u8 = 3;
const WATER: u8 = 4;
const ROCK: u8 = 5;

#[derive(Clone, Copy)]
struct Sample {
    height: f64,
    wet: f64,
    water: f64,
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

impl Sample {
    fn blend(self, b: Self, t: f64) -> Self {
        Self {
            height: mix(self.height, b.height, t),
            wet: mix(self.wet, b.wet, t),
            water: mix(self.water, b.water, t),
        }
    }

    fn terrain(self, detail: f64, cover: f64) -> u8 {
        // Interpolate a continuous shore before applying small erosion and
        // vegetation patches. Lake and ocean sample centres remain submerged.
        let water = self.water + 0.18 * detail;
        let wet = self.wet + 0.21 * cover + 0.12 * detail;
        if water >= 0.5 {
            WATER
        } else if water >= 0.42 {
            DIRT
        } else if water >= 0.33 {
            LUSH
        } else if self.height + 0.14 * detail + 0.05 * cover > 0.69 {
            ROCK
        } else if wet < 0.16 {
            DIRT
        } else if wet < 0.34 {
            SPARSE
        } else if wet > 0.58 {
            LUSH
        } else {
            GRASS
        }
    }
}

/// Sample a neighboring district in the same atlas coordinate space. Regions
/// extend their outermost samples. Planet longitudes wrap through the seam.
pub(super) fn district(
    world: &Value,
    site: &Value,
    dx: usize,
    dy: usize,
) -> (Vec<Vec<u8>>, Vec<Vec<&'static str>>) {
    let atlas = &world["regional_plan"];
    let (width, height) = (i(&atlas["chunk_grid"][0]), i(&atlas["chunk_grid"][1]));
    let mut x = i(&site["chunk"][0]) + dx as i64;
    let y = i(&site["chunk"][1]) + dy as i64;
    if atlas["climate"]["scope"] == "planet" {
        x = x.rem_euclid(width);
    }
    let mut ground = vec![vec!["grass"; 2]; 2];
    for (b, row) in ground.iter_mut().enumerate() {
        for (a, v) in row.iter_mut().enumerate() {
            let col = (x * 2 + a as i64).min(width * 2 - 1);
            let line = (y * 2 + b as i64).min(height * 2 - 1);
            let cell = &atlas["cells"][(line * width * 2 + col) as usize];
            *v = match s(&cell["biome"]) {
                "ocean" => "water",
                _ if geography::watershed::active(atlas) && !s(&cell["lake"]).is_empty() => "water",
                "hills" | "mountains" | "ice" => "rock",
                "desert" | "savanna" => "sand",
                "wetland" | "rainforest" => "wetland",
                _ => "grass",
            };
        }
    }
    let local = serde_json::json!({"chunk":[x,y]});
    (generate(world, &local, &ground), ground)
}

pub(super) fn generate(world: &Value, site: &Value, ground: &[Vec<&str>]) -> Vec<Vec<u8>> {
    let atlas = &world["regional_plan"];
    let cols = 2 * i(&atlas["chunk_grid"][0]);
    let rows = 2 * i(&atlas["chunk_grid"][1]);
    let wrap = atlas["climate"]["scope"] == "planet";
    let x0 = i(&site["chunk"][0]) * SIDE;
    let y0 = i(&site["chunk"][1]) * SIDE;
    // The four interior samples and a one-cell halo suffice for all tiles.
    let samples: [[Sample; 4]; 4] = std::array::from_fn(|y| {
        std::array::from_fn(|x| {
            let col = x0 / 64 + x as i64 - 1;
            let col = if wrap {
                col.rem_euclid(cols)
            } else {
                col.clamp(0, cols - 1)
            };
            let row = (y0 / 64 + y as i64 - 1).clamp(0, rows - 1);
            let cell = &atlas["cells"][(row * cols + col) as usize];
            let biome = s(&cell["biome"]);
            let water = if (1..3).contains(&x) && (1..3).contains(&y) {
                ground[y - 1][x - 1] == "water"
            } else {
                biome == "ocean"
                    || (geography::watershed::active(atlas) && !s(&cell["lake"]).is_empty())
            };
            let mut height = cell["elevation"].as_f64().unwrap_or(0.4);
            let mut wet = cell["moisture"].as_f64().unwrap_or(0.45);
            match biome {
                "wetland" | "rainforest" => wet = wet.max(0.75),
                "woodland" | "dense_woods" => wet = wet.max(0.62),
                "desert" => wet = wet.min(0.12),
                "tundra" | "savanna" => wet = wet.min(0.26),
                "ice" | "mountains" => height = height.max(0.8),
                "hills" => height = height.max(0.63),
                _ => (),
            }
            Sample {
                height,
                wet,
                water: if water { 1.0 } else { 0.0 },
            }
        })
    });
    let mut noise = FastNoiseLite::new();
    noise.set_seed(Some(
        geography::geography_seed(i(&atlas["seed"]), "settlement/cover") as i32,
    ));
    noise.set_frequency(Some(1.0));
    let detail = |x: f64, y: f64, scale: f64| {
        let n = |u: f64| noise.get_noise_2d((u / scale) as f32, (y / scale) as f32) as f64;
        if wrap {
            let width = (cols * 64) as f64;
            mix(n(x), n(x - width), x / width)
        } else {
            n(x)
        }
    };
    let mut tiles = vec![vec![GRASS; SIDE as usize]; SIDE as usize];
    for (y, row) in tiles.iter_mut().enumerate() {
        let fy = (y as f64 + 32.5) / 64.0;
        let j = fy as usize;
        for (x, pixel) in row.iter_mut().enumerate() {
            let fx = (x as f64 + 32.5) / 64.0;
            let k = fx as usize;
            let line = |r: usize| samples[r][k].blend(samples[r][k + 1], fx.fract());
            let sample = line(j).blend(line(j + 1), fy.fract());
            let (u, v) = ((x0 + x as i64) as f64 + 0.5, (y0 + y as i64) as f64 + 0.5);
            *pixel = sample.terrain(detail(u, v, 23.0), detail(u, v, 9.0));
        }
    }
    for reach in array(&atlas["rivers"]) {
        // Atlas stroke widths represent broad drainage corridors. Use one
        // quarter of the stroke for the channel and keep a separate bank.
        let radius = (i(&reach["width"]) as f64 / 8.0).clamp(1.5, 8.0);
        let bank = i(&reach["shallow_bank"]).clamp(1, 4) as f64;
        for pair in array(&reach["points"]).windows(2) {
            let local = |p: &Value| (i(&p[0]) - x0, i(&p[1]) - y0);
            channel(&mut tiles, local(&pair[0]), local(&pair[1]), radius, bank);
        }
        // The atlas cuts a crossing at the date line to avoid a stroke across
        // the entire map. Continue to its recorded receiver on the other side.
        if wrap {
            let receiver = reach["receiver"].as_i64().unwrap_or(-1);
            let end = &reach["points"][1];
            let boundary = i(&end[0]);
            if receiver >= 0 && (boundary == 0 || boundary == cols * 64) {
                let opposite = (cols * 64 - boundary - x0, i(&end[1]) - y0);
                let centre = (
                    (receiver % cols) * 64 + 32 - x0,
                    (receiver / cols) * 64 + 32 - y0,
                );
                channel(&mut tiles, opposite, centre, radius, bank);
            }
        }
    }
    tiles
}

// Clip the capsule to this window before rasterising. End caps keep bends
// connected and overlapping bank bands never overwrite channel water.
fn channel(
    tiles: &mut [Vec<u8>],
    (ax, ay): (i64, i64),
    (bx, by): (i64, i64),
    radius: f64,
    bank: f64,
) {
    let pad = (radius + bank).ceil() as i64;
    let start = (ax.min(bx) - pad).max(0);
    let end = (ax.max(bx) + pad).min(SIDE);
    if start >= end {
        return;
    }
    let (vx, vy) = ((bx - ax) as f64, (by - ay) as f64);
    let length2 = (vx * vx + vy * vy).max(1.0);
    for y in (ay.min(by) - pad).max(0)..(ay.max(by) + pad).min(SIDE) {
        for x in start..end {
            let tile = &mut tiles[y as usize][x as usize];
            if *tile == WATER {
                continue;
            }
            let (px, py) = ((x - ax) as f64 + 0.5, (y - ay) as f64 + 0.5);
            let t = ((px * vx + py * vy) / length2).clamp(0.0, 1.0);
            let dist = (px - vx * t).hypot(py - vy * t);
            if dist < radius {
                *tile = WATER
            } else if dist < radius + 1.0 {
                *tile = DIRT
            } else if dist < radius + bank && *tile != DIRT {
                *tile = LUSH
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Value {
        let cell = json!({"biome":"grassland","elevation":0.35,"moisture":0.45,"lake":""});
        json!({"regional_plan":{"generator_version":3,"seed":42,"chunk_grid":[2,2],"cells":vec![cell;16],"rivers":[]}})
    }

    #[test]
    fn expansion_samples_the_next_chunk_and_wraps_planet_longitudes() {
        let mut world = fixture();
        world["regional_plan"]["cells"][2]["biome"] = json!("ocean");
        let west = json!({"chunk":[0,0]});
        let east = json!({"chunk":[1,0]});
        let (tiles, ground) = district(&world, &west, 1, 0);
        assert_eq!(ground[0][0], "water");
        assert_eq!(tiles[32][32], WATER);
        assert_eq!(tiles, generate(&world, &east, &ground));
        world["regional_plan"]["climate"] = json!({"scope":"planet"});
        assert_eq!(district(&world, &east, 1, 0), district(&world, &west, 0, 0));
    }

    #[test]
    fn cover_is_stable_local_and_responds_to_the_atlas() {
        let mut world = fixture();
        let site = json!({"chunk":[0,0]});
        let ground = vec![vec!["grass"; 2]; 2];
        let a = generate(&world, &site, &ground);
        assert_eq!(a.len(), 128);
        assert!(a.iter().all(|row| row.len() == 128));
        assert!(a.iter().flatten().all(|&t| t <= ROCK && t != WATER));
        assert!(a.iter().flatten().any(|&t| t != GRASS));
        world["day"] = json!(999);
        assert_eq!(a, generate(&world, &site, &ground));
        assert_ne!(a, generate(&world, &json!({"chunk":[1,0]}), &ground));
        world["regional_plan"]["seed"] = json!(43);
        assert_ne!(a, generate(&world, &site, &ground));
        for cell in world["regional_plan"]["cells"].as_array_mut().unwrap() {
            cell["biome"] = json!("mountains");
        }
        let upland = generate(&world, &site, &ground);
        assert!(upland.iter().flatten().filter(|&&t| t == ROCK).count() > 8192);
    }

    #[test]
    fn river_crosses_a_window_edge_with_water_and_banks() {
        let mut world = fixture();
        world["regional_plan"]["rivers"] =
            json!([{"width":16,"shallow_bank":3,"points":[[96,32],[160,32]]}]);
        let ground = vec![vec!["grass"; 2]; 2];
        let left = generate(&world, &json!({"chunk":[0,0]}), &ground);
        let right = generate(&world, &json!({"chunk":[1,0]}), &ground);
        for (y, expected) in [
            (27, LUSH),
            (29, DIRT),
            (30, WATER),
            (33, WATER),
            (34, DIRT),
            (36, LUSH),
        ] {
            assert_eq!(left[y][127], expected);
            assert_eq!(right[y][0], expected);
        }
        assert!(left[32][96..]
            .iter()
            .chain(&right[32][..32])
            .all(|&t| t == WATER));
    }

    #[test]
    fn planetary_reach_crosses_the_date_line_only_at_the_edges() {
        let mut world = fixture();
        world["regional_plan"]["climate"] = json!({"scope":"planet"});
        world["regional_plan"]["rivers"] =
            json!([{"width":16,"shallow_bank":3,"points":[[32,32],[0,32]],"receiver":3}]);
        let ground = vec![vec!["grass"; 2]; 2];
        let left = generate(&world, &json!({"chunk":[0,0]}), &ground);
        let right = generate(&world, &json!({"chunk":[1,0]}), &ground);
        assert!(left[32][..32]
            .iter()
            .chain(&right[32][96..])
            .all(|&t| t == WATER));
        assert!(!left[32][64..].contains(&WATER));
        assert!(!right[32][..64].contains(&WATER));
    }

    #[test]
    fn lake_and_land_centres_survive_shore_interpolation() {
        let mut world = fixture();
        world["regional_plan"]["cells"][0]["lake"] = json!("lake/0000");
        let ground = vec![vec!["water", "grass"], vec!["grass", "grass"]];
        let tiles = generate(&world, &json!({"chunk":[0,0]}), &ground);
        assert_eq!(tiles[32][32], WATER);
        assert_ne!(tiles[32][96], WATER);
        assert!(tiles[32][40..86].contains(&DIRT));
        assert!(!tiles[96].contains(&WATER));
    }
}
