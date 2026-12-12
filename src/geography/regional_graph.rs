//! Deterministic settlement/resource placement and terrain-routed macro roads.
use serde_json::{json, Value};
use sha2::Digest;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

const ROOTS: &[&str] = &[
    "Alder", "Barrow", "Cairn", "Dun", "Elder", "Fallow", "Grey", "Harrow", "Iron", "Juniper",
    "Kings", "Long", "Morrow", "North", "Oak", "Pine", "Quiet", "Red", "Stone", "Thorn",
];
const TAILS: &[&str] = &[
    "ford", "mere", "watch", "holt", "cross", "field", "bridge", "fell", "brook", "stead", "gate",
    "ridge",
];
const FACTIONS: &[&str] = &[
    "Vale League",
    "Northwood Compact",
    "Highland Wardens",
    "River Crown",
    "Free Marches",
];

#[derive(Clone, Copy)]
struct Node {
    priority: f32,
    index: usize,
}
impl PartialEq for Node {
    fn eq(&self, o: &Self) -> bool {
        self.priority == o.priority && self.index == o.index
    }
}
impl Eq for Node {}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Node {
    fn cmp(&self, o: &Self) -> Ordering {
        o.priority
            .total_cmp(&self.priority)
            .then_with(|| o.index.cmp(&self.index))
    }
}

pub fn build(plan: &Value) -> Value {
    let Some(chunks) = plan["chunks"].as_array() else {
        return json!({});
    };
    if chunks.is_empty() {
        return json!({});
    }
    let gx = crate::util::i(&plan["chunk_grid"][0]).max(0) as usize;
    let gy = crate::util::i(&plan["chunk_grid"][1]).max(0) as usize;
    if gx == 0 || gy == 0 {
        return json!({});
    }
    let seed = crate::util::i(&plan["seed"]);
    let world = format!("{}/seed/{seed}", plan["profile_id"].as_str().unwrap_or(""));
    let target = ((chunks.len() as f64).sqrt() * 0.55)
        .floor()
        .clamp(4.0, 28.0) as usize;
    let mut ranked: Vec<(usize, i64, u32)> = Vec::new();
    for (i, c) in chunks.iter().enumerate() {
        if super::watershed::blocked(c) {
            continue;
        }
        let mut score = settlement_score(c);
        if super::watershed::active(plan) {
            let habitat=super::watershed::habitat(plan,i%gx,i/gx);
            if habitat["viable"]!=true {continue;}
            score += crate::util::i(&habitat["daily_milli"])/500;
        }
        ranked.push((
            i,
            score,
            seed_roll(
                seed,
                &format!("regional_site/{}", c["id"].as_str().unwrap_or("")),
                100000,
            ) as u32,
        ));
    }
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)).then(a.0.cmp(&b.0)));
    let gap = if chunks.len() < 16 {
        1.0
    } else if chunks.len() < 100 {
        3.0
    } else if chunks.len() > 4096 {
        5.max(gx.min(gy) / 7) as f64
    } else {
        5.0
    };
    let mut picks: Vec<usize> = Vec::new();
    for (idx, _, _) in ranked {
        if picks.len() >= target {
            break;
        }
        let (x, y) = (idx % gx, idx / gx);
        if picks.iter().all(|&j| {
            let (u, v) = (j % gx, j / gx);
            ((x as f64 - u as f64).powi(2) + (y as f64 - v as f64).powi(2)).sqrt() >= gap
        }) {
            picks.push(idx)
        }
    }
    let mut sites: Vec<Value> = Vec::new();
    let mut site_chunks = HashSet::new();
    for (rank, &idx) in picks.iter().enumerate() {
        let c = &chunks[idx];
        let (x, y) = (idx % gx, idx / gx);
        let kind = if rank == 0 {
            "town"
        } else if rank < 3.max(target / 2) {
            "village"
        } else {
            "hamlet"
        };
        let id = format!(
            "settlement/{}",
            c["id"].as_str().unwrap_or("").replace(',', "/")
        );
        let mut services: Vec<Value> = match kind {
            "town" => vec![json!("market"), json!("inn")],
            "village" => vec![json!("trader")],
            _ => vec![json!("common_house")],
        };
        if has_biome(c, "mountains") {
            services.push(json!("ore_work"))
        }
        if has_biome(c, "woodland") || has_biome(c, "dense_woods") {
            services.push(json!("timber_work"))
        }
        if has_biome(c, "grassland") || has_biome(c, "wetland") {
            services.push(json!("farms"))
        }
        let pop = if kind == "town" {
            20
        } else if kind == "village" {
            9
        } else {
            4
        };
        let forage = forage_profile(&c["biomes"], seed, &id);
        let pos = [
            x as i64 * plan["chunk_size"].as_i64().unwrap_or(128)
                + plan["chunk_size"].as_i64().unwrap_or(128) / 2,
            y as i64 * plan["chunk_size"].as_i64().unwrap_or(128)
                + plan["chunk_size"].as_i64().unwrap_or(128) / 2,
        ];
        let name = format!(
            "{} {}",
            ROOTS[seed_roll(
                seed,
                &format!("regional_name/{}", c["id"].as_str().unwrap_or("")),
                ROOTS.len()
            )],
            TAILS[seed_roll(
                seed,
                &format!("regional_tail/{}", c["id"].as_str().unwrap_or("")),
                TAILS.len()
            )]
        );
        let site = json!({"id":id,"kind":"settlement","name":name,"settlement_type":kind,"chunk":[x,y],"position":pos,"biomes":c["biomes"],"elevation":c["elevation"],"controller":"","status":"founded","population":pop,"condition":75,"services":services,"resource_sites":[],"food_reserve":pop*180,"housing_capacity":pop+(2f64.max((pop as f64*0.25).ceil()) as i64),"stress_days":0,"surplus_days":0,"abandoned_days":0,"growth_days":0,"ledger_period":-1,"ledger_opening_reserve":0,"ledger_harvested":0,"ledger_consumed":0,"ledger_spoiled":0,"ledger_transferred":0,"forage_stock":forage.0,"forage_capacity":forage.1,"forage_rate":forage.2,"forage_last_day":0,"forage_ledger_period":-1,"forage_ledger_opening":0,"forage_ledger_regrown":0,"forage_ledger_gathered":0,"food_action_window":[],"ruin_since_day":-1,"last_ruin_decay_day":-1,"ruin_event_id":0,"occupant_group":""});
        sites.push(site);
        site_chunks.insert(idx);
    }
    if sites.is_empty() {
        return json!({"version":18,"world":world,"seed":seed,"chunk_grid":[gx,gy],"simulation_day":0,"action_day":0,"committed_actions":{},"sites":[],"factions":[],"roads":[],"groups":[]});
    }
    let n = (sites.len() as f64 / 4.0).ceil().clamp(2.0, 5.0) as usize;
    let mut factions:Vec<Value>=(0..n.min(sites.len())).map(|i|json!({"id":format!("faction/{i:02}"),"name":FACTIONS[i],"capital":sites[i]["id"],"member_sites":[]})).collect();
    for i in 0..sites.len() {
        let mut best = 0;
        let mut dist = f64::INFINITY;
        for j in 0..factions.len() {
            let ax = sites[i]["chunk"][0].as_f64().unwrap();
            let ay = sites[i]["chunk"][1].as_f64().unwrap();
            let bx = sites[j]["chunk"][0].as_f64().unwrap();
            let by = sites[j]["chunk"][1].as_f64().unwrap();
            let d = (ax - bx).powi(2) + (ay - by).powi(2);
            if d < dist {
                best = j;
                dist = d
            }
        }
        sites[i]["controller"] = factions[best]["id"].clone();
        factions[best]["member_sites"]
            .as_array_mut()
            .unwrap()
            .push(sites[i]["id"].clone());
    }
    let mut roads = connect_sites(&sites, plan, gx, gy);
    let resources = resource_sites(plan, gx, gy, seed, &site_chunks);
    let settlement_count = sites.len();
    // One terrain-cost search from all settlements. A resource outside
    // their connected components stays known and unclaimed.
    let access=super::watershed::active(plan).then(||search(&picks,None,plan,gx,gy));
    for mut r in resources {
        let rc = (
            r["chunk"][0].as_i64().unwrap() as usize,
            r["chunk"][1].as_i64().unwrap() as usize,
        );
        let (nearest,route) = if let Some(prev)=&access {
            let target=rc.1*gx+rc.0;
            let mut root=target;
            while prev[root]!=usize::MAX {root=prev[root];}
            let Some(owner)=picks.iter().position(|&index|index==root) else {
                sites.push(r);
                continue;
            };
            (owner,trace(prev,root,target,gx))
        } else {
            let owner=(0..settlement_count)
                .min_by(|&a, &b| dist_chunks(&sites[a], rc).total_cmp(&dist_chunks(&sites[b], rc)))
                .unwrap();
            (owner,route(chunk(&sites[owner]),rc,plan,gx,gy))
        };
        r["controller"] = sites[nearest]["controller"].clone();
        let id = r["id"].clone();
        sites[nearest]["resource_sites"]
            .as_array_mut()
            .unwrap()
            .push(id.clone());
        if !route.is_empty() {
            roads.push(road(
                sites[nearest]["id"].as_str().unwrap(),
                id.as_str().unwrap(),
                &route,
                plan,
                gx,
                gy,
                "resource_access",
            ));
        }
        sites.push(r);
    }
    json!({"version":18,"world":world,"seed":seed,"chunk_grid":[gx,gy],"simulation_day":0,"action_day":0,"committed_actions":{},"sites":sites,"factions":factions,"roads":roads,"groups":[]})
}

pub fn settlement_record(plan: &Value, x: usize, y: usize, pop: i64, name: &str) -> Value {
    let gx = crate::util::i(&plan["chunk_grid"][0]).max(0) as usize;
    let Some(c) = plan["chunks"]
        .as_array()
        .and_then(|chunks| chunks.get(y * gx + x))
    else {
        return json!({});
    };
    let id = format!("settlement/{x}/{y}");
    let f = forage_profile(&c["biomes"], plan["seed"].as_i64().unwrap_or(0), &id);
    let cs = crate::util::i(&plan["chunk_size"]).max(1);
    json!({"id":id,"kind":"settlement","name":name,"settlement_type":"hamlet","chunk":[x,y],"position":[x as i64*cs+cs/2,y as i64*cs+cs/2],"biomes":c["biomes"],"elevation":c["elevation"],"controller":"","status":"founded","population":pop,"condition":75,"services":[],"resource_sites":[],"food_reserve":0,"housing_capacity":pop,"stress_days":0,"surplus_days":0,"abandoned_days":0,"growth_days":0,"ledger_period":-1,"ledger_opening_reserve":0,"ledger_harvested":0,"ledger_consumed":0,"ledger_spoiled":0,"ledger_transferred":0,"forage_stock":f.0,"forage_capacity":f.1,"forage_rate":f.2,"forage_last_day":0,"forage_ledger_period":-1,"forage_ledger_opening":0,"forage_ledger_regrown":0,"forage_ledger_gathered":0,"food_action_window":[],"ruin_since_day":-1,"last_ruin_decay_day":-1,"ruin_event_id":0,"occupant_group":""})
}

fn has_biome(c: &Value, b: &str) -> bool {
    c["biomes"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(b)))
}
fn seed_roll(seed: i64, key: &str, n: usize) -> usize {
    crate::geography::geography_seed(seed, key) as usize % n
}
fn settlement_score(c: &Value) -> i64 {
    let mut s = 0;
    for b in c["biomes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        s += match b {
            "grassland" => 5,
            "woodland" => 4,
            "wetland" => 2,
            "hills" => 1,
            "mountains" => -8,
            _ => 0,
        }
    }
    let e = c["elevation"].as_f64().unwrap_or(0.5);
    if e < 0.2 || e > 0.78 {
        s -= 12
    }
    if c["edges"].as_object().map_or(true, |m| m.is_empty()) {
        s -= 2
    }
    s
}
pub fn forage_profile(biomes: &Value, seed: i64, id: &str) -> (i64, i64, i64) {
    let mut rate = 0;
    for (b, n) in [
        ("grassland", 2),
        ("wetland", 2),
        ("woodland", 1),
        ("dense_woods", 1),
        ("hills", 1),
    ] {
        if biomes
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(b)))
        {
            rate += n
        }
    }
    rate = rate.clamp(0, 5);
    let cap = rate * 90;
    let stock = if cap > 0 {
        (cap as f64 * (0.35 + seed_roll(seed, &format!("regional_forage/{id}"), 31) as f64 / 100.0))
            .floor() as i64
    } else {
        0
    };
    (stock, cap, rate)
}
fn dist_chunks(site: &Value, p: (usize, usize)) -> f64 {
    let x = site["chunk"][0].as_f64().unwrap();
    let y = site["chunk"][1].as_f64().unwrap();
    (x - p.0 as f64).powi(2) + (y - p.1 as f64).powi(2)
}
fn resource_sites(
    plan: &Value,
    gx: usize,
    gy: usize,
    seed: i64,
    taken: &HashSet<usize>,
) -> Vec<Value> {
    let chunks = plan["chunks"].as_array().unwrap();
    let mut cand: Vec<(usize, &str, f64, u32)> = Vec::new();
    for (i, c) in chunks.iter().enumerate() {
        if super::watershed::blocked(c) {
            continue;
        }
        let kind = if has_biome(c, "mountains") {
            "iron_ore"
        } else if has_biome(c, "dense_woods") || has_biome(c, "woodland") {
            "timber"
        } else if has_biome(c, "hills") {
            "stone"
        } else {
            continue;
        };
        cand.push((
            i,
            kind,
            c["elevation"].as_f64().unwrap_or(0.0),
            seed_roll(
                seed,
                &format!("regional_resource/{}", c["id"].as_str().unwrap_or("")),
                100000,
            ) as u32,
        ));
    }
    cand.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.3.cmp(&b.3)).then(a.0.cmp(&b.0)));
    let mut chosen: HashSet<usize> = HashSet::new();
    let mut out = Vec::new();
    let target = ((chunks.len() as f64 / 10.0).sqrt().floor() as usize).clamp(2, 8);
    for wanted in ["timber", "iron_ore", "stone"] {
        if let Some(v) = cand
            .iter()
            .find(|(i, k, _, _)| *k == wanted && resource_allowed(*i, gx, taken, &chosen))
        {
            add_resource(&mut out, &mut chosen, *v, plan, gx)
        }
    }
    for c in cand {
        if out.len() >= target {
            break;
        }
        if resource_allowed(c.0, gx, taken, &chosen) {
            add_resource(&mut out, &mut chosen, c, plan, gx)
        }
    }
    let _ = gy;
    out
}
fn resource_allowed(i: usize, gx: usize, taken: &HashSet<usize>, chosen: &HashSet<usize>) -> bool {
    if taken.contains(&i) || chosen.contains(&i) {
        return false;
    }
    let (x, y) = (i % gx, i / gx);
    chosen.iter().all(|j| {
        let (u, v) = (j % gx, j / gx);
        ((x as f64 - u as f64).powi(2) + (y as f64 - v as f64).powi(2)).sqrt() >= 3.0
    })
}
fn add_resource(
    out: &mut Vec<Value>,
    chosen: &mut HashSet<usize>,
    candidate: (usize, &str, f64, u32),
    plan: &Value,
    gx: usize,
) {
    let (i, kind, _, _) = candidate;
    let c = &plan["chunks"][i];
    let (x, y) = (i % gx, i / gx);
    let forests = c["biomes"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|b| b == &&json!("woodland") || b == &&json!("dense_woods"))
                .count()
        })
        .unwrap_or(0);
    let renewable = kind == "timber";
    let renew = if renewable { (forests * 2).min(5) } else { 0 };
    out.push(json!({"id":format!("resource/{kind}/{}",c["id"].as_str().unwrap_or("").replace(',',"/")),"kind":"resource","resource":kind,"name":format!("{} works",kind.replace('_'," ").split_whitespace().map(|w|{let mut cs=w.chars();cs.next().map(|c|c.to_uppercase().to_string()+cs.as_str()).unwrap_or_default()}).collect::<Vec<_>>().join(" ")),"chunk":[x,y],"position":[x as i64*128+64,y as i64*128+64],"biomes":c["biomes"],"controller":"","status":"known","remaining":100,"renewable":renewable,"capacity":100,"renewal_rate":renew,"renewal_last_day":0}));
    chosen.insert(i);
}

fn connect_sites(sites: &[Value], plan: &Value, gx: usize, gy: usize) -> Vec<Value> {
    if sites.len() < 2 {
        return vec![];
    }
    if gx * gy > 4096 {
        return connect_large_sites(sites, plan, gx, gy);
    }
    let mut roads = Vec::new();
    // One lazy cost per directed edge for this immutable atlas.
    let mut costs = vec![[f64::NAN; 4]; gx * gy];
    let mut connected = vec![0usize];
    let mut seen = HashSet::new();
    let mut cache: HashMap<(usize, usize), Option<(Vec<(usize, usize)>, f64)>> = HashMap::new();
    // The small-grid search has goal-independent priorities. One completed
    // tree gives exactly the same predecessor paths as each early stop.
    for a in 0..sites.len()-1 {
        let start = chunk(&sites[a]);
        let source = start.1 * gx + start.0;
        let prev = search_cached(&[source], None, plan, gx, gy, &mut costs);
        for b in a + 1..sites.len() {
            let end = chunk(&sites[b]);
            let ra = trace(&prev, source, end.1 * gx + end.0, gx);
            let r = if ra.is_empty() {
                None
            } else {
                let c = route_cost(&ra, plan, gx, gy);
                Some((ra, c))
            };
            cache.insert((a, b), r);
        }
    }
    while connected.len() < sites.len() {
        let mut choice: Option<(usize, usize, Vec<(usize, usize)>, f64)> = None;
        for target in 0..sites.len() {
            if connected.contains(&target) {
                continue;
            }
            for &source in &connected {
                let k = (source.min(target), source.max(target));
                if let Some(Some((r, c))) = cache.get(&k) {
                    if choice.as_ref().map_or(true, |v| *c < v.3) {
                        let mut path = r.clone();
                        if source > target {
                            path.reverse()
                        }
                        choice = Some((source, target, path, *c));
                    }
                }
            }
        }
        if let Some((a, b, r, _)) = choice {
            connected.push(b);
            let road = road(
                sites[a]["id"].as_str().unwrap(),
                sites[b]["id"].as_str().unwrap(),
                &r,
                plan,
                gx,
                gy,
                "settlement_link",
            );
            let key = road["id"].as_str().unwrap().to_owned();
            if seen.insert(key) {
                roads.push(road)
            }
        } else {
            if let Some(next) = (0..sites.len()).find(|i| !connected.contains(i)) {
                connected.push(next)
            } else {
                break;
            }
        }
    }
    let _ = gy;
    roads
}

fn connect_large_sites(sites: &[Value], plan: &Value, gx: usize, gy: usize) -> Vec<Value> {
    let wrap = super::wraps(plan);
    let mut component = vec![usize::MAX; gx * gy];
    let mut next_component = 0usize;
    for start in 0..component.len() {
        if component[start] != usize::MAX || super::watershed::blocked(&plan["chunks"][start]) {
            continue;
        }
        component[start] = next_component;
        let mut queue = VecDeque::from([start]);
        while let Some(i) = queue.pop_front() {
            let (x, y) = (i % gx, i / gx);
            for (dx, dy) in [(0isize, -1isize), (1, 0), (0, 1), (-1, 0)] {
                let (nx, ny) = (x as isize + dx, y as isize + dy);
                let nx = if wrap {nx.rem_euclid(gx as isize)} else {nx};
                if nx < 0 || ny < 0 || nx >= gx as isize || ny >= gy as isize {
                    continue;
                }
                let n = ny as usize * gx + nx as usize;
                if component[n] == usize::MAX && !super::watershed::blocked(&plan["chunks"][n]) {
                    component[n] = next_component;
                    queue.push_back(n);
                }
            }
        }
        next_component += 1;
    }
    let mut pairs = Vec::new();
    for a in 0..sites.len() {
        for b in a + 1..sites.len() {
            let pa = chunk(&sites[a]);
            let pb = chunk(&sites[b]);
            if component[pa.1 * gx + pa.0] != component[pb.1 * gx + pb.0] {
                continue;
            }
            let dx = pa.0.abs_diff(pb.0);
            let dx = if wrap {dx.min(gx-dx)} else {dx};
            let d = (dx as f64).powi(2) + (pa.1 as f64 - pb.1 as f64).powi(2);
            pairs.push((d, a, b));
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut parent: Vec<usize> = (0..sites.len()).collect();
    let mut out = Vec::new();
    for (_, a, b) in pairs {
        let mut pa = a;
        while parent[pa] != pa {
            pa = parent[pa]
        }
        let mut pb = b;
        while parent[pb] != pb {
            pb = parent[pb]
        }
        if pa == pb {
            continue;
        }
        let path = route(chunk(&sites[a]), chunk(&sites[b]), plan, gx, gy);
        if path.is_empty() {
            continue;
        }
        parent[pb] = pa;
        out.push(road(
            sites[a]["id"].as_str().unwrap(),
            sites[b]["id"].as_str().unwrap(),
            &path,
            plan,
            gx,
            gy,
            "settlement_link",
        ));
    }
    out
}
fn chunk(s: &Value) -> (usize, usize) {
    (
        s["chunk"][0].as_u64().unwrap_or(0) as usize,
        s["chunk"][1].as_u64().unwrap_or(0) as usize,
    )
}
pub fn route(
    start: (usize, usize),
    goal: (usize, usize),
    plan: &Value,
    gx: usize,
    gy: usize,
) -> Vec<(usize, usize)> {
    let count = gx * gy;
    let source = start.1 * gx + start.0;
    let target = goal.1 * gx + goal.0;
    if source >= count || target >= count {
        return vec![];
    }
    let prev = predecessors(source, Some(target), plan, gx, gy);
    trace(&prev, source, target, gx)
}

fn predecessors(source: usize, target: Option<usize>, plan: &Value, gx: usize, gy: usize) -> Vec<usize> {
    search(&[source],target,plan,gx,gy)
}

fn search(sources:&[usize],target:Option<usize>,plan:&Value,gx:usize,gy:usize)->Vec<usize>{
    search_cached(sources,target,plan,gx,gy,&mut [])
}

fn search_cached(sources:&[usize],target:Option<usize>,plan:&Value,gx:usize,gy:usize,costs:&mut [[f64;4]])->Vec<usize>{
    let wrap=super::wraps(plan);
    let count = gx * gy;
    let goal = target.map(|t| (t % gx, t / gx)).unwrap_or_default();
    let astar = count > 4096 && target.is_some();
    let mut d = vec![f64::INFINITY; count];
    let mut prev = vec![usize::MAX; count];
    let mut closed = vec![false; count];
    let mut heap = BinaryHeap::new();
    for &source in sources {
    d[source] = 0.0;
    heap.push(Node {
        priority: 0.0,
        index: source,
    });
    }
    while let Some(n) = heap.pop() {
        let cur = n.index;
        if closed[cur] {
            continue;
        }
        if Some(cur) == target {
            break;
        }
        closed[cur] = true;
        let p = (cur % gx, cur / gx);
        let best = if astar { d[cur] } else { n.priority as f64 };
        for (dir,(dx, dy)) in [(0isize, -1isize), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
            let nx = p.0 as isize + dx;
            let nx = if wrap {nx.rem_euclid(gx as isize)} else {nx};
            let ny = p.1 as isize + dy;
            if nx < 0 || ny < 0 || nx >= gx as isize || ny >= gy as isize {
                continue;
            }
            let q = (nx as usize, ny as usize);
            let j = q.1 * gx + q.0;
            if closed[j] {
                continue;
            }
            let cost = if let Some(edges) = costs.get_mut(cur) {
                if edges[dir].is_nan() {edges[dir] = step_cost(p,q,plan,gx);}
                edges[dir]
            } else {step_cost(p,q,plan,gx)};
            let nd = best + cost;
            if nd < d[j] {
                d[j] = nd;
                prev[j] = cur;
                let h = if astar {
                    let dx = goal.0.abs_diff(q.0);
                    let dx = if wrap {dx.min(gx-dx)} else {dx};
                    (dx + goal.1.abs_diff(q.1)) as f64
                } else {
                    0.0
                };
                heap.push(Node {
                    priority: (nd + h) as f32,
                    index: j,
                });
            }
        }
    }
    prev
}

fn trace(prev: &[usize], source: usize, target: usize, gx: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut cur = target;
    loop {
        out.push((cur % gx, cur / gx));
        if cur == source {
            break;
        }
        if prev[cur] == usize::MAX {
            return vec![];
        }
        cur = prev[cur]
    }
    out.reverse();
    out
}

/// Public integer-coordinate wrapper for the deterministic terrain router.
pub fn terrain_path(plan: &Value, start: (i64, i64), end: (i64, i64)) -> Vec<[i64; 2]> {
    let gx = crate::util::i(&plan["chunk_grid"][0]).max(0) as usize;
    let gy = crate::util::i(&plan["chunk_grid"][1]).max(0) as usize;
    route(
        (start.0.max(0) as usize, start.1.max(0) as usize),
        (end.0.max(0) as usize, end.1.max(0) as usize),
        plan,
        gx,
        gy,
    )
    .into_iter()
    .map(|(x, y)| [x as i64, y as i64])
    .collect()
}
fn crossing_side(a:(usize,usize),b:(usize,usize)) -> &'static str {
    if a.0.abs_diff(b.0) > 1 {
        // A valid non-unit horizontal step crosses the longitude seam.
        if a.0==0 {"west"} else {"east"}
    } else if b.0>a.0 {"east"}
    else if b.0<a.0 {"west"}
    else if b.1>a.1 {"south"}
    else {"north"}
}

fn step_cost(a: (usize, usize), b: (usize, usize), plan: &Value, gx: usize) -> f64 {
    let ca = &plan["chunks"][a.1 * gx + a.0];
    let cb = &plan["chunks"][b.1 * gx + b.0];
    if super::watershed::blocked(ca) || super::watershed::blocked(cb) {
        return f64::INFINITY;
    }
    let mut cost = 1.0
        + (ca["elevation"].as_f64().unwrap_or(0.0) - cb["elevation"].as_f64().unwrap_or(0.0)).abs()
            * 12.0;
    let terr = |c: &Value| {
        c["biomes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|b| match b.as_str().unwrap_or("") {
                "mountains" => 3.0,
                "dense_woods" => 1.0,
                "hills" => 0.35,
                _ => 0.0,
            })
            .sum::<f64>()
    };
    cost += (terr(ca) + terr(cb)) * 0.5;
    let side = crossing_side(a,b);
    let seam = &plan["seams"][ca["edges"][side].as_str().unwrap_or("")];
    if seam["rivers"].as_array().is_some_and(|a| !a.is_empty()) {
        cost += 5.0
    }
    if seam["lakes"].as_array().is_some_and(|a| !a.is_empty()) {
        cost += 8.0
    }
    cost
}
fn route_cost(r: &[(usize, usize)], plan: &Value, gx: usize, gy: usize) -> f64 {
    r.windows(2)
        .map(|w| step_cost(w[0], w[1], plan, gx))
        .sum::<f64>()
        + 0.0 * gy as f64
}
pub fn road(
    from: &str,
    to: &str,
    path: &[(usize, usize)],
    plan: &Value,
    gx: usize,
    gy: usize,
    purpose: &str,
) -> Value {
    let mut points = Vec::new();
    let mut crossings = Vec::new();
    for &(x, y) in path {
        points.push(json!([x, y]))
    }
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let ca = &plan["chunks"][a.1 * gx + a.0];
        let side = crossing_side(a,b);
        let id = ca["edges"][side].as_str().unwrap_or("");
        for k in ["rivers", "lakes"] {
            for water in plan["seams"][id][k].as_array().into_iter().flatten() {
                if !crossings.contains(water) {
                    crossings.push(water.clone())
                }
            }
        }
    }
    let (a, b) = if from <= to { (from, to) } else { (to, from) };
    let digest = sha2::Sha256::digest(format!("{a}|{b}").as_bytes());
    let id = format!(
        "road/{}",
        digest[..8]
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect::<String>()
    );
    let cost = route_cost(path, plan, gx, gy);
    json!({"id":id,"from":from,"to":to,"path":points,"terrain_cost":(cost*100.0).round()/100.0,"crossings":crossings,"surface":"dirt","purpose":purpose,"capacity":20,"condition":100,"traffic":0,"maintenance_cost":(cost*0.1).ceil().max(1.0) as i64,"last_maintained_day":0,"activity_window":0,"group_traffic_window":0,"group_traffic":0,"group_travel_receipts_window":[]})
}

pub fn validate(value: &Value, plan: &Value, established: bool) -> Vec<String> {
    let budget_errors = crate::actions::budget_errors(value);
    if !budget_errors.is_empty() {
        return budget_errors;
    }
    if !value.is_object()
        || value.as_object().map_or(0, |m| m.len()) < 11
        || !crate::util::whole(&value["version"], 1, 19)
        || !crate::util::whole(
            &value["seed"],
            crate::util::i(&plan["seed"]),
            crate::util::i(&plan["seed"]),
        )
        || value["chunk_grid"] != plan["chunk_grid"]
        || value["sites"].as_array().is_none()
        || value["roads"].as_array().is_none()
        || value["factions"].as_array().is_none()
        || value["groups"].as_array().is_none()
        || !crate::util::whole(&value["simulation_day"], 0, i64::MAX / 86_400)
        || !crate::util::whole(
            &value["action_day"],
            crate::util::i(&value["simulation_day"]),
            crate::util::i(&value["simulation_day"]) + 1,
        )
        || value["committed_actions"]
            .as_object()
            .map_or(true, |m| m.len() > crate::actions::receipt_limit(value))
    {
        return vec!["Invalid regional graph identity/schema".into()];
    }
    let version = crate::util::i(&value["version"]);
    let expected_world = format!(
        "{}/seed/{}",
        plan["profile_id"].as_str().unwrap_or(""),
        crate::util::i(&plan["seed"])
    );
    if value["world"].as_str() != Some(expected_world.as_str())
        || value["chunk_grid"] != plan["chunk_grid"]
        || version < 2 && value.get("simulation_day").is_some()
    {
        return vec!["Regional graph identity mismatch".into()];
    }
    if version >= 12 {
        for (id, day) in value["committed_actions"].as_object().unwrap() {
            if id.is_empty() || id.len() > 256 || !crate::util::whole(day, 0, i64::MAX) {
                return vec!["Invalid regional action receipt".into()];
            }
        }
    }
    let capacity=match crate::capacity::limits(value) {Ok(limits)=>limits,Err(error)=>return vec![error]};
    if value["sites"].as_array().map_or(usize::MAX, |a| a.len()) > capacity.sites
        || value["factions"].as_array().map_or(usize::MAX, |a| a.len()) > 16
        || value["roads"].as_array().map_or(usize::MAX, |a| a.len()) > capacity.roads
        || value["groups"].as_array().map_or(usize::MAX, |a| a.len()) > 512
    {
        return vec!["Regional graph exceeds bounds".into()];
    }
    let catchments = match crate::economy::established_catchments::policy(value, established) {
        Ok(value) => value,
        Err(error) => return vec![error],
    };
    let saved_sites = value["sites"].as_array().unwrap();
    if established && (!saved_sites.is_empty() || catchments.is_some()) {
        // Settler initialization intentionally starts from the canonical empty
        // graph. Regenerate the opening atlas only when validating an established
        // graph whose saved sites can actually be compared to that baseline.
        let expected = build(plan);
        let expected_sites = expected["sites"].as_array().unwrap();
        if let Some(policy) = &catchments {
            if let Err(error) = crate::economy::established_catchments::validate_roster(policy, &expected) { return vec![error]; }
        }
        for base in expected_sites {
            let id = base["id"].as_str().unwrap_or("");
            let Some(site) = saved_sites.iter().find(|s| s["id"].as_str() == Some(id)) else {
                return vec![format!("Missing opening regional site {id}")];
            };
            for key in ["kind", "name", "chunk", "position", "biomes", "elevation"] {
                if site[key] != base[key] {
                    return vec![format!("Regional site {id} changed its generated {key}")];
                }
            }
            if super::watershed::active(plan) && site["resource_sites"]!=base["resource_sites"] {
                return vec![format!("Changed terrain-based resource access at {id}")];
            }
            if base["kind"] == "resource" && site["resource"] != base["resource"] {
                return vec![format!("Regional resource identity changed at {id}")];
            }
            if base["kind"] == "settlement" {
                if let Some(policy) = &catchments {
                    if let Err(error) = crate::economy::established_catchments::validate_baseline(policy, base, site, plan) { return vec![error]; }
                } else if site["forage_capacity"] != base["forage_capacity"] || site["forage_rate"] != base["forage_rate"] {
                    return vec![format!("Regional forage baseline changed at {id}")];
                }
            }
        }
    }
    let mut site_ids: HashSet<String> = HashSet::new();
    let mut faction_ids = HashSet::new();
    let mut faction_rows = HashMap::new();
    for faction in value["factions"].as_array().unwrap() {
        let id = faction["id"].as_str().unwrap_or("");
        if !faction.is_object()
            || faction.as_object().map_or(0, |m| m.len()) != 4
            || id.is_empty()
            || !faction_ids.insert(id.to_owned())
            || faction["name"].as_str().is_none()
            || faction["member_sites"].as_array().is_none()
        {
            return vec!["Invalid regional faction".into()];
        }
        faction_rows.insert(id.to_owned(), faction);
    }
    let grid_x = crate::util::i(&value["chunk_grid"][0]);
    let grid_y = crate::util::i(&value["chunk_grid"][1]);
    let chunk_size = crate::util::i(&plan["chunk_size"]);
    for site in saved_sites {
        let id = site["id"].as_str().unwrap_or("");
        let kind = site["kind"].as_str().unwrap_or("");
        let x = crate::util::i(&site["chunk"][0]);
        let y = crate::util::i(&site["chunk"][1]);
        let controller = site["controller"].as_str().unwrap_or("");
        let posx = x * chunk_size + chunk_size / 2;
        let posy = y * chunk_size + chunk_size / 2;
        if !site.is_object()
            || id.is_empty()
            || !site_ids.insert(id.to_owned())
            || !site["name"].as_str().is_some_and(|n| n.len() <= 80)
            || !site["chunk"].as_array().is_some_and(|a| a.len() == 2)
            || !site["position"].as_array().is_some_and(|a| a.len() == 2)
            || !crate::util::whole(&site["chunk"][0], 0, grid_x - 1)
            || !crate::util::whole(&site["chunk"][1], 0, grid_y - 1)
            || !crate::util::whole(&site["position"][0], posx, posx)
            || !crate::util::whole(&site["position"][1], posy, posy)
            || !site["biomes"].is_array()
            || !controller.is_empty() && !faction_ids.contains(controller)
        {
            return vec!["Invalid regional site identity/location".into()];
        }
        if kind == "settlement" {
            if !["town", "village", "hamlet"]
                .contains(&site["settlement_type"].as_str().unwrap_or(""))
                || !crate::util::whole(&site["population"], 0, 1_000_000)
                || !site["services"].is_array()
                || !site["resource_sites"].is_array()
                || ![
                    "founded",
                    "growing",
                    "stable",
                    "stressed",
                    "abandoned",
                    "ruined",
                ]
                .contains(&site["status"].as_str().unwrap_or(""))
            {
                return vec!["Invalid settlement record".into()];
            }
            for (k, lo, hi) in [
                ("food_reserve", 0, 100_000_000),
                ("housing_capacity", 0, 1_000_000),
                ("stress_days", 0, 1_000_000),
                ("surplus_days", 0, 1_000_000),
                ("abandoned_days", 0, 1_000_000),
                ("growth_days", 0, 1_000_000),
                ("ledger_period", -1, 1_000_000),
                ("ledger_opening_reserve", 0, 100_000_000),
                ("ledger_harvested", 0, 100_000_000),
                ("ledger_consumed", 0, 100_000_000),
                ("ledger_spoiled", 0, 100_000_000),
                ("ledger_transferred", 0, 100_000_000),
                ("forage_stock", 0, 100_000_000),
                ("forage_capacity", 0, 100_000_000),
                (
                    "forage_rate",
                    0,
                    if site.get("food_ecology").is_some() {
                        40
                    } else {
                        5
                    },
                ),
                (
                    "forage_last_day",
                    0,
                    crate::util::i(&value["simulation_day"]),
                ),
                ("forage_ledger_period", -1, 1_000_000),
                ("forage_ledger_opening", 0, 100_000_000),
                ("forage_ledger_regrown", 0, 100_000_000),
                ("forage_ledger_gathered", 0, 100_000_000),
                (
                    "ruin_since_day",
                    -1,
                    crate::util::i(&value["simulation_day"]),
                ),
                (
                    "last_ruin_decay_day",
                    -1,
                    crate::util::i(&value["simulation_day"]),
                ),
                ("ruin_event_id", 0, i64::MAX),
            ] {
                if !crate::util::whole(&site[k], lo, hi) {
                    return vec![format!("Invalid settlement lifecycle field {k}")];
                }
            }
            if crate::util::i(&site["forage_stock"]) > crate::util::i(&site["forage_capacity"])
                || site["forage_ledger_period"].as_i64().unwrap_or(-1) >= 0
                    && crate::util::i(&site["forage_ledger_opening"])
                        + crate::util::i(&site["forage_ledger_regrown"])
                        - crate::util::i(&site["forage_ledger_gathered"])
                        != crate::util::i(&site["forage_stock"])
            {
                return vec!["Regional forage ledger does not balance".into()];
            }
            if site["status"] == "ruined" && crate::util::i(&site["ruin_since_day"]) < 0
                || site["status"] != "ruined" && crate::util::i(&site["ruin_since_day"]) != -1
            {
                return vec!["Invalid regional ruin state".into()];
            }
        } else if kind == "resource" {
            if site["resource"].as_str().is_none()
                || !crate::util::whole(&site["remaining"], 0, 100_000_000)
                || !site["renewable"].is_boolean()
                || !crate::util::whole(&site["capacity"], 0, 100_000_000)
                || crate::util::i(&site["remaining"]) > crate::util::i(&site["capacity"])
                || !crate::util::whole(&site["renewal_rate"], 0, 10)
                || !crate::util::whole(
                    &site["renewal_last_day"],
                    0,
                    crate::util::i(&value["simulation_day"]),
                )
            {
                return vec!["Invalid resource renewal state".into()];
            }
        } else {
            return vec!["Invalid regional site kind".into()];
        }
    }
    for (fid, faction) in faction_rows {
        if !site_ids.contains(faction["capital"].as_str().unwrap_or("")) {
            return vec!["Faction capital/control mismatch".into()];
        }
        for member in faction["member_sites"].as_array().unwrap() {
            let sid = member.as_str().unwrap_or("");
            if !site_ids.contains(sid) {
                return vec!["Faction membership/control mismatch".into()];
            }
        }
        let _ = fid;
    }
    let mut road_ids = HashSet::new();
    for road in value["roads"].as_array().unwrap() {
        let id = road["id"].as_str().unwrap_or("");
        if id.is_empty()
            || !road_ids.insert(id.to_owned())
            || !site_ids.contains(road["from"].as_str().unwrap_or(""))
            || !site_ids.contains(road["to"].as_str().unwrap_or(""))
            || road["from"] == road["to"]
            || road["path"].as_array().map_or(true, |a| a.is_empty())
            || road["crossings"].as_array().is_none()
        {
            return vec!["Invalid regional road endpoints/path".into()];
        }
    }
    let mut site_ids_seen = HashSet::new();
    for site in saved_sites {
        let id = site["id"].as_str().unwrap_or("");
        if id.is_empty()
            || !site_ids_seen.insert(id.to_owned())
            || !site["chunk"].as_array().is_some_and(|a| a.len() == 2)
            || !site["position"].as_array().is_some_and(|a| a.len() == 2)
            || site["kind"].as_str().map_or(true, str::is_empty)
        {
            return vec!["Invalid regional site identity or position".into()];
        }
    }
    Vec::new()
}
