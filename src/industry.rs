//! One named workday per operating site per week. Inventory is bounded by
//! the catalog and the number of households, independent of elapsed days.
use crate::{
    util::{array, i, s},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap as Map, sync::OnceLock};
pub(crate) mod field;
pub(crate) mod districts;
mod martial;
pub(crate) mod practice;
pub(crate) mod sources;
type Counts = Map<String, i64>;
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Good {
    #[serde(rename = "restore")]
    _restore: i64, // Player potency travels with the shared formula.
    origin: String,
    wild_source: bool,
    method: String,
    industry: String,
    price: i64,
    inputs: Vec<String>,
    by: Vec<String>,
    byproduct: String,
    tag: String,
    need: String,
    effect: String,
    biomes: Vec<String>,
    properties: Map<String, f64>,
    effects: Map<String, f64>,
}
fn catalog() -> &'static Map<String, Good> {
    static DATA: OnceLock<Map<String, Good>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut goods: Map<String, Good> =
            serde_json::from_str(include_str!("../data/industries.json"))
                .expect("industry definitions");
        let supplies: Map<String, Good> =
            serde_json::from_str(include_str!("../data/expedition_crafts.json"))
                .expect("expedition supplies");
        for (id, good) in supplies {
            assert!(goods.insert(id, good).is_none(), "duplicate trade good");
        }
        field::install(&mut goods);
        goods
    })
}
/// Standalone gathering opportunities outside the settled inventory. The game
/// tracks depletion by chunk. Domestic livestock and farms require a holding.
pub(crate) fn wild_sources(seed: i64, biome: &str) -> Vec<String> {
    // Atlas exports can contain 131,072 chunks. Index gathering methods
    // once per biome, keeping each candidate list in stable catalog order.
    static WILD: OnceLock<Map<&str, Vec<(&str, bool)>>> = OnceLock::new();
    let sources = WILD.get_or_init(|| {
        let mut by_biome = Map::<&str, Vec<(&str, bool)>>::new();
        for (id, g) in catalog() {
            if matches!(g.method.as_str(), "hunt" | "milk" | "shear" | "farm") {
                continue;
            }
            for name in &g.biomes {
                by_biome.entry(name).or_default().push((id, g.price >= 7));
            }
        }
        by_biome
    });
    sources.get(biome).into_iter().flatten()
        .filter(|(id, rare)| !*rare || roll(seed, id) % 9 == 0)
        .map(|(id, _)| format!("guild:{id}"))
        .collect()
}
#[derive(Default, Serialize, Deserialize, Clone)]
struct Batch {
    quantity: i64,
    quality: i64,
    maker: String,
    origin: String,
    day: i64,
    materials: Map<String, f64>,
    #[serde(default,skip_serializing_if = "Map::is_empty")]
    effects: Map<String, f64>,
}
#[derive(Default, Serialize, Deserialize)]
struct Shop {
    owner: String,
    household: String,
    level: i64,
    reputation: i64,
    orders: i64,
    opened: i64,
    last: i64,
    closed: bool,
    successions: i64,
}
#[derive(Serialize, Deserialize)]
struct Possession {
    id: String,
    product: String,
    condition: i64,
    lot: Batch,
    enchantment: String,
}
#[derive(Serialize, Deserialize)]
struct Order {
    product: String,
    buyer: String,
    day: i64,
    price: i64,
}
#[derive(Default, Serialize, Deserialize)]
struct Town {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    district: Option<districts::District>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    extensions: Vec<districts::District>,
    #[serde(default)]
    lore: sources::Lore,
    deposits: Counts,
    stock: Map<String, Batch>,
    shops: Map<String, Shop>,
    homes: Map<String, Map<String, Possession>>,
    prices: Counts,
    produced: Counts,
    consumed: Counts,
    imports: Counts,
    exports: Counts,
    skills: Counts,
    #[serde(default)]
    provisions: Counts,
    order: Option<Order>,
    fulfilled: i64,
    failed: i64,
    repairs: i64,
    salvaged: i64,
    spent: i64,
    revenue: i64,
    recent: Vec<Value>,
}
fn count(m: &Counts, k: &str) -> i64 {
    *m.get(k).unwrap_or(&0)
}
fn add(m: &mut Counts, k: &str, n: i64) {
    *m.entry(k.to_string()).or_default() += n
}
fn n(t: &Town, k: &str) -> i64 {
    t.stock.get(k).map_or(0, |v| v.quantity)
}
fn stat(b: &Batch, k: &str) -> f64 {
    *b.materials.get(k).unwrap_or(&1.0)
}
fn roll(day: i64, id: &str) -> usize {
    crate::geography::geography_seed(day, id) as usize
}
fn take(t: &mut Town, k: &str) -> Batch {
    let mut b = t.stock[k].clone();
    b.quantity = 1;
    if t.stock[k].quantity == 1 {
        t.stock.remove(k);
    } else {
        t.stock.get_mut(k).unwrap().quantity -= 1;
    }
    b
}
fn put(t: &mut Town, k: &str, mut b: Batch) {
    if let Some(old) = t.stock.get(k) {
        let total = old.quantity + b.quantity;
        b.quality = (old.quality * old.quantity + b.quality * b.quantity) / total;
        for key in old
            .materials
            .keys()
            .chain(b.materials.keys())
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
        {
            let value = (stat(old, &key) * old.quantity as f64
                + stat(&b, &key) * b.quantity as f64)
                / total as f64;
            b.materials.insert(key, value);
        }
        // Unmodified material contributes zero to an enchantment, whereas
        // ordinary property multipliers use a neutral baseline of one.
        for amount in b.effects.values_mut() {
            *amount *= b.quantity as f64 / total as f64;
        }
        for (key, amount) in &old.effects {
            *b.effects.entry(key.clone()).or_default() += amount * old.quantity as f64 / total as f64;
        }
        if b.origin != old.origin {
            b.origin = "mixed".into()
        }
        if b.maker != old.maker {
            b.maker = "multiple".into()
        }
        // Blending fresh stock cannot indefinitely renew an old batch.
        b.day = b.day.min(old.day);
        b.quantity = total;
    }
    t.stock.insert(k.into(), b);
}
fn price(t: &Town, k: &str, day: i64) -> i64 {
    let g = &catalog()[k];
    let demand = if t.order.as_ref().is_some_and(|o| o.product == k) {
        40
    } else {
        0
    };
    let seasonal = if (day / 90) % 4 == 3 && matches!(g.need.as_str(), "food" | "clothing") {
        30
    } else {
        0
    };
    let value = t.stock.get(k).map_or(100, |b| {
        let magic = b.effects.values().sum::<f64>().clamp(-5., 5.);
        50 + b.quality + (10. * (stat(b, "beauty") + stat(b, "rarity") + stat(b, "value") - 3.)
            + 4. * magic) as i64
    });
    (g.price * (145 + demand + seasonal - n(t, k).min(9) * 10) * value / 10000).max(1)
}
fn pay(w: &mut Value, buyer: &str, seller: &str, amount: i64) -> bool {
    if buyer == seller {
        return true;
    }
    let wallets = &mut w["society"]["commerce"]["wallets"];
    if !wallets[seller].is_object() || i(&wallets[buyer]["coins"]) < amount {
        return false;
    }
    for (owner, delta, key) in [(buyer, -amount, "spent"), (seller, amount, "received")] {
        let wallet = &mut wallets[owner];
        wallet["coins"] = json!(i(&wallet["coins"]) + delta);
        wallet[key] = json!(i(&wallet[key]) + amount);
    }
    true
}
// Resolve alternatives once while planning. Shared ingredients cannot be
// spent twice because each visit reserves from a private inventory.
#[derive(Debug)]
struct Step {
    product: String,
    inputs: Vec<String>,
}
fn plan(k: &str, stock: &mut Counts, steps: &mut Vec<Step>, depth: usize) -> bool {
    if depth > 12 {
        return false;
    }
    if let Some(tag) = k.strip_prefix('#') {
        // A site can try hundreds of designs per workday. Resolve each tag
        // against the immutable catalog once, preserving lexical tie breaks.
        static MEMBERS: OnceLock<Map<&str, Vec<&String>>> = OnceLock::new();
        let tags = MEMBERS.get_or_init(|| {
            let mut tags = Map::<&str, Vec<&String>>::new();
            for (id, g) in catalog() {
                if !g.tag.is_empty() {
                    tags.entry(&g.tag).or_default().push(id);
                }
            }
            tags
        });
        let Some(candidates) = tags.get(tag) else { return false };
        let mut opts = candidates.clone();
        opts.sort_by_key(|id| std::cmp::Reverse(count(stock, id)));
        for id in opts {
            let mut draft = stock.clone();
            let len = steps.len();
            if plan(id, &mut draft, steps, depth + 1) {
                *stock = draft;
                return true;
            }
            steps.truncate(len);
        }
        return false;
    }
    if count(stock, k) > 0 {
        add(stock, k, -1);
        return true;
    }
    let g = &catalog()[k];
    // Co-products can drive a batch even when the primary output is in stock.
    if !g.byproduct.is_empty() {
        let held = stock.remove(&g.byproduct).unwrap_or_default();
        if !plan(&g.byproduct, stock, steps, depth + 1) {
            return false;
        }
        add(stock, &g.byproduct, held + 1);
        add(stock, k, -1);
        return true;
    }
    if g.inputs.is_empty() {
        return false;
    }
    let mut inputs = vec![];
    for key in &g.inputs {
        let before = stock.clone();
        if !plan(key, stock, steps, depth + 1) {
            return false;
        }
        let id = if let Some(tag) = key.strip_prefix('#') {
            catalog()
                .iter()
                .find(|(id, g)| g.tag == tag && count(&before, id) > count(stock, id))
                .map(|(id, _)| id.clone())
                .unwrap_or_else(|| steps.last().unwrap().product.clone())
        } else {
            key.clone()
        };
        inputs.push(id);
    }
    for by in &g.by {
        add(stock, by, 1)
    }
    steps.push(Step {
        product: k.into(),
        inputs,
    });
    true
}
fn upkeep(t: &mut Town, day: i64) {
    let mut salvage = vec![];
    t.provisions.clear();
    for (house, goods) in &mut t.homes {
        goods.retain(|_, item| {
            let g = &catalog()[&item.product];
            let loss = if matches!(g.need.as_str(), "food" | "medicine" | "supply") {
                100
            } else {
                (12. / (stat(&item.lot, "durability")
                    * stat(&item.lot, "toughness")
                    * stat(&item.lot, "corrosion_resistance"))
                .max(0.4))
                .ceil() as i64
            };
            item.condition -= loss;
            if item.condition > 0 {
                return true;
            }
            add(&mut t.consumed, &item.product, 1);
            if loss == 100 {
                // The benefit lasts one production week. These luxuries
                // never mint a second meal in the subsistence ledger.
                add(&mut t.provisions, house, 1 + item.lot.quality / 25);
            }
            if loss < 100 {
                if let Some(input) = g
                    .inputs
                    .first()
                    .filter(|k| !k.starts_with('#') && catalog()[*k].need.is_empty())
                {
                    let mut lot = item.lot.clone();
                    lot.quality /= 2;
                    salvage.push((input.clone(), lot));
                    t.salvaged += 1;
                }
            }
            false
        });
    }
    for (key, lot) in salvage {
        put(t, &key, lot)
    }
    for shop in t.shops.values_mut() {
        if day - shop.last > 180 {
            shop.closed = true;
        }
    }
}
fn update_prices(t: &mut Town, day: i64) {
    t.prices = catalog()
        .keys()
        .filter(|k| n(t, k) > 0 || t.order.as_ref().is_some_and(|v| v.product == **k))
        .map(|k| (k.clone(), price(t, k, day)))
        .collect();
}
fn commission(t: &Town, site: &str, buyer: &str, day: i64) -> Option<(String, Vec<Step>)> {
    let mut choices = vec![];
    let mut stock: Counts = t
        .stock
        .iter()
        .map(|(k, v)| (k.clone(), v.quantity))
        .collect();
    for (k, v) in &t.deposits {
        if *v > 0 {
            add(&mut stock, k, *v)
        }
    }
    let mut priorities = Map::new();
    for (key, g) in catalog() {
        if g.need.is_empty() || t.homes.get(buyer).is_some_and(|m| m.contains_key(&g.need)) {
            continue;
        }
        // Draw household priorities by need separately from product taste.
        // Ten equivalent recipes must not give a need ten votes.
        let priority = priorities.entry(&g.need)
            .or_insert_with(|| roll(day / 28, &format!("{site}/{buyer}/{}", g.need)) % 100);
        let score = *priority
            + roll(day / 28, &format!("{site}/{buyer}/{key}")) % 10
            + match g.need.as_str() {
                "food" => 30,
                "tool" => 45,
                "clothing" => 35,
                _ => 0,
            }
            + t.shops
                .get(&g.industry)
                .map_or(0, |v| v.reputation.min(15) as usize);
        choices.push((score, key));
    }
    choices.sort_unstable();
    for (_, id) in choices.into_iter().rev() {
        let mut steps = vec![];
        if plan(id, &mut stock.clone(), &mut steps, 0) {
            return Some((id.clone(), steps));
        }
    }
    None
}
fn gather_batch(t: &mut Town, key: String, base: Batch) -> Value {
    let g = &catalog()[&key];
    let qty = count(&t.deposits, &key).min(4);
    let mut materials = g.properties.clone();
    if let Some(node) = t.lore.sites.get(&key) {
        if node.affinity > 1.0 {
            *materials.entry("magic_affinity".into()).or_insert(1.) *= node.affinity;
        }
    }
    add(&mut t.deposits, &key, -qty);
    put(
        t,
        &key,
        Batch {
            quantity: qty,
            materials,
            effects: g.effects.clone(),
            ..base
        },
    );
    add(&mut t.produced, &key, qty);
    json!({"operation":"gather","product":key,"quantity":qty})
}
fn make_batch(t: &mut Town, step: &Step, base: Batch, house: &str) -> Value {
    let product = &step.product;
    let g = &catalog()[product];
    let shop = &t.shops[&g.industry];
    let actor = base.maker.as_str();
    let day = base.day;
    let rating = shop.reputation;
    let level = shop.level;
    let skill_key = format!("{actor}/{}", g.industry);
    let skill = count(&t.skills, &skill_key);
    let mut lot = base.clone();
    let mut q = 0;
    for (index, key) in step.inputs.iter().enumerate() {
        let part = take(t, key);
        let weight = if step.inputs.len() == 1 {
            100
        } else if index == 0 {
            70
        } else {
            30
        };
        q += part.quality * weight;
        for (effect, amount) in part.effects {
            *lot.effects.entry(effect).or_default() += amount * weight as f64 / 100.;
        }
        for (prop, value) in part.materials {
            *lot.materials.entry(prop).or_insert(1.) += (value - 1.) * weight as f64 / 100.;
        }
    }
    let tool = t
        .homes
        .get(house)
        .and_then(|m| m.get("tool"))
        .map_or(0, |v| {
            v.lot.quality / 8 + if v.enchantment.is_empty() { 0 } else { 5 }
        });
    lot.quality = (q / 200
        + 10
        + level * 5
        + skill.min(35)
        + ((stat(&lot, "magic_affinity") - 1.) * 25.).round() as i64
        + (roll(day, &format!("{actor}/{product}")) % 7) as i64
        - 3
        + count(&t.provisions, house).clamp(0, 10)
        + tool
        + (stat(&lot, "workability") * 5.) as i64)
        .clamp(1, 100);
    let quality = lot.quality;
    put(t, product, lot);
    add(&mut t.produced, product, 1);
    for by in &g.by {
        put(t, by, base.clone());
        add(&mut t.produced, by, 1);
    }
    add(&mut t.skills, actor, 1);
    add(&mut t.skills, &skill_key, 1);
    let shop = t.shops.get_mut(&g.industry).unwrap();
    shop.orders += 1;
    shop.reputation = (rating + if quality >= 60 { 2 } else { 1 }).min(100);
    shop.level = (1 + shop.orders / 5).min(5);
    json!({"operation":"make","product":product,"inputs":step.inputs,"byproducts":g.by,"quality":quality})
}

fn cycle(
    w: &mut Value,
    t: &mut Town,
    id: &str,
    day: i64,
    actor: &str,
    house: &str,
    households: &[String],
) -> Value {
    let data = catalog();
    let base = Batch {
        quantity: 1,
        quality: 50,
        maker: actor.into(),
        origin: id.into(),
        day,
        ..Default::default()
    };
    // Repairs spend a matching component, including tagged alternatives.
    if let Some(goods) = t.homes.get_mut(house) {
        for item in goods.values_mut().filter(|v| v.condition < 35) {
            let part = t
                .stock
                .keys()
                .find(|k| {
                    data[&item.product].inputs.iter().any(|input| {
                        input == *k || input.strip_prefix('#') == Some(data[*k].tag.as_str())
                    })
                })
                .cloned();
            if let Some(key) = part {
                let name = item.product.clone();
                item.condition = 85;
                t.repairs += 1;
                take(t, &key);
                return json!({"operation":"repair","product":name,"input":key});
            }
        }
    }
    if t.order
        .as_ref()
        .is_some_and(|o| day - o.day > 112 || !households.contains(&o.buyer))
    {
        let order = t.order.take().unwrap();
        record(
            t,
            json!({"operation":"cancel","reason":if day-order.day>112{"expired"}else{"buyer_left"},"buyer":order.buyer,"product":order.product,"day":day}),
        );
        t.failed += 1;
    }
    if t.order.is_none() {
        let buyer = &households[roll(day, id) % households.len()];
        if let Some((product, _)) = commission(t, id, buyer, day) {
            t.order = Some(Order {
                price: price(t, &product, day),
                product,
                buyer: buyer.clone(),
                day,
            });
        }
    }
    let mut steps = vec![];
    let mut available: Counts = t
        .stock
        .iter()
        .map(|(k, v)| (k.clone(), v.quantity))
        .collect();
    let inventory = available.clone();
    let target = t.order.as_ref().map(|o| o.product.clone());
    let mut gather = None;
    if let Some(ref goal) = target {
        if !plan(goal, &mut available, &mut steps, 0) {
            steps.clear();
            available = inventory.clone();
            for (k, v) in &t.deposits {
                if *v > 0 {
                    add(&mut available, k, *v)
                }
            }
            if plan(goal, &mut available, &mut steps, 0) {
                gather = t
                    .deposits
                    .keys()
                    .find(|k| count(&available, k) < t.deposits[*k])
                    .cloned();
            } else {
                t.order = None;
                record(
                    t,
                    json!({"operation":"cancel","reason":"inputs_unavailable","product":goal,"day":day}),
                );
                t.failed += 1;
            }
        }
    }
    if t.order.is_none() {
        gather = t
            .deposits
            .iter()
            .filter(|(k, v)| **v > 0 && n(t, k) < 6)
            .min_by_key(|(k, _)| (n(t, k), roll(day, k)))
            .map(|(k, _)| k.clone());
    }
    let building = |k: &str| {
        matches!(
            data[k].tag.as_str(),
            "Log" | "Stone" | "Clay" | "Reed" | "Fibre" | "Wool"
        )
    };
    if let Some(goal) = t.order.as_ref() {
        let next = steps.first().map_or(&goal.product, |v| &v.product);
        if t.shops
            .get(&data[next].industry)
            .is_none_or(|shop| shop.level == 0)
            && !t.stock.keys().any(|k| building(k))
        {
            if let Some(k) = t
                .deposits
                .keys()
                .find(|k| building(k) && t.deposits[*k] > 0)
            {
                gather = Some(k.clone())
            }
        }
    }
    if let Some(key) = gather {
        return gather_batch(t, key, base);
    }
    let Some(goal) = t.order.as_ref().map(|o| o.product.clone()) else {
        return json!({"operation":"survey"});
    };
    let step = steps.first();
    let product = step.map_or(goal.as_str(), |v| &v.product);
    let g = &data[product];
    let shop = t.shops.entry(g.industry.clone()).or_insert_with(|| Shop {
        owner: actor.into(),
        household: house.into(),
        opened: day,
        last: day,
        ..Default::default()
    });
    shop.last = day;
    shop.closed = false;
    if shop.level == 0 {
        let Some(key) = t.stock.keys().find(|k| building(k)).cloned() else {
            return json!({"operation":"survey"});
        };
        shop.level = 1;
        take(t, &key);
        return json!({"operation":"build_shop","product":g.industry,"input":key});
    }
    let seller = shop.household.clone();
    if let Some(step) = step {
        return make_batch(t, step, base, house);
    }
    let order = t.order.take().unwrap();
    if n(t, &goal) == 0 || !pay(w, &order.buyer, &seller, order.price) {
        t.failed += 1;
        return json!({"operation":"unpaid","product":goal});
    }
    let lot = take(t, &goal);
    let mut item = Possession {
        id: format!("{id}/{day}/{}", t.fulfilled),
        product: goal.clone(),
        condition: 100,
        lot,
        enchantment: String::new(),
    };
    let mut goods = t.homes.remove(&order.buyer).unwrap_or_default();
    if g.need == "magic" {
        if let Some(target) = goods.get_mut("tool") {
            target.enchantment = g.effect.clone();
            target.condition = 100;
            add(&mut t.consumed, &goal, 1);
        } else {
            goods.insert(g.need.clone(), item);
        }
    } else {
        if g.need == "tool" {
            if let Some(seal) = goods.remove("magic") {
                item.enchantment = data[&seal.product].effect.clone();
                add(&mut t.consumed, &seal.product, 1);
            }
        }
        goods.insert(g.need.clone(), item);
    }
    t.homes.insert(order.buyer.clone(), goods);
    t.fulfilled += 1;
    json!({"operation":"deliver","product":goal,"buyer":order.buyer,"seller":seller,"price":if seller==order.buyer{0}else{order.price}})
}

fn exchange(w: &mut Value, towns: &mut Map<String, Town>, day: i64) {
    let mut roads: Vec<_> = array(&w["regional_graph"]["roads"])
        .iter()
        .filter(|r| i(&r["condition"]) > 0)
        .map(|r| {
            (
                s(&r["from"]).to_string(),
                s(&r["to"]).to_string(),
                i(&r["condition"]),
                array(&r["path"]).len() as i64,
                crate::campaign::crossings::benefits(w, r),
            )
        })
        .collect();
    // Serve bridge corridors first when multiple sellers compete for the
    // same order. Preserve the original road order within each group.
    roads.sort_by_key(|r| !r.4);
    for (a, b, condition, distance, bridged) in roads {
        for (from, to) in [(&a, &b), (&b, &a)] {
            let (Some(src), Some(dst)) = (towns.get(from), towns.get(to)) else {
                continue;
            };
            let seller = crate::economy::commerce::home_owner(&w["society"], from);
            let buyer = crate::economy::commerce::home_owner(&w["society"], to);
            if seller.is_empty() || buyer.is_empty() || seller == buyer {
                continue;
            }
            let Some(k) = src
                .stock
                .iter()
                .filter(|(k, v)| v.quantity >= 2 && n(dst, k) == 0 && count(&dst.deposits, k) == 0)
                .min_by_key(|(k, _)| (!districts::wanted(dst, k), !districts::surplus(src, k), count(&dst.imports, k)))
                .map(|(k, _)| k.clone())
            else {
                continue;
            };
            let freight = distance / 3 + (100 - condition).max(0) / 20;
            let saving = i64::from(bridged && freight > 0);
            let cost = price(src, &k, day) + freight - saving;
            if !pay(w, &buyer, &seller, cost) {
                continue;
            }
            let src = towns.get_mut(from).unwrap();
            let b = take(src, &k);
            add(&mut src.exports, &k, 1);
            src.revenue += cost;
            let dst = towns.get_mut(to).unwrap();
            put(dst, &k, b);
            add(&mut dst.imports, &k, 1);
            dst.spent += cost;
            let mut receipt = json!({"operation":"import","product":k,"from":from,"day":day,"price":cost});
            if bridged {
                receipt["bridge"] = json!({"base_freight":freight, "saved_coins":saving});
            }
            record(dst, receipt);
        }
    }
}
fn record(t: &mut Town, event: Value) {
    if t.recent.len() >= 24 {
        t.recent.remove(0);
    }
    t.recent.push(event);
}
fn read(w: &Value) -> Result<Map<String, Town>> {
    match w.get("industry") {
        None => Ok(Map::new()),
        Some(v) => {
            serde_json::from_value(v.clone()).map_err(|e| format!("Invalid industry ledger: {e}"))
        }
    }
}
pub fn advance(w: &mut Value, day: i64) -> Result<()> {
    if !crate::geography::developed(&w["regional_plan"]) || day % 7 != 2 {
        return Ok(());
    }
    let mut towns = read(w)?;
    let sites: Vec<_> = array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|v| v["kind"] == "settlement")
        .map(|v| {
            (
                s(&v["id"]).to_string(),
                v["chunk"].clone(),
                v["biomes"].clone(),
                i(&v["population"]),
                i(&v["food_reserve"]),
            )
        })
        .collect();
    for (id, chunk, biomes, pop, food) in sites {
        if pop <= 0 {
            if let Some(t) = towns.get_mut(&id) {
                t.lore.known_spells.clear();
                for shop in t.shops.values_mut() {
                    shop.closed = true;
                }
            }
            continue;
        }
        let t = towns.entry(id.clone()).or_default();
        sources::survey(t, w, &id, &biomes, day);
        practice::weather(t, day);
        upkeep(t, day);
        let members = crate::residents::members_in_state(&w["society"], &id);
        if t.lore.manuscripts == 0 {
            t.lore.known_spells = members
                .iter()
                .flat_map(|person| {
                    array(&w["society"]["people"][person]["practice"]["known_spells"])
                })
                .map(|v| s(v).to_owned())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
        }
        let household = |actor: &str| {
            w["society"]["people"][actor]["household_id"]
                .as_str()
                .unwrap_or(actor)
                .to_owned()
        };
        let homes: Vec<_> = members
            .iter()
            .map(|v| household(v))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        for shop in t.shops.values_mut() {
            if !members.contains(&shop.owner) {
                let heir = members
                    .iter()
                    .filter(|v| day - i(&w["society"]["people"][*v]["born_day"]) >= 16 * 365)
                    .max_by_key(|v| (household(v) == shop.household, count(&t.skills, v)));
                if let Some(pid) = heir {
                    shop.owner = pid.clone();
                    shop.household = household(pid);
                    shop.successions += 1;
                } else {
                    shop.closed = true;
                }
            }
        }
        if food < pop * 2 || homes.is_empty() {
            continue;
        }
        let specialist = practice::candidate(&w["society"], &members, day);
        if t.order.is_none()
            && specialist.is_none()
            && !t.lore.sites.values().any(|n| n.hidden)
            && !t.deposits.iter().any(|(k, v)| *v > 0 && n(t, k) < 6)
            && !homes.iter().any(|h| commission(t, &id, h, day).is_some())
        {
            continue;
        }
        let action = format!("{}/industry/{id}/{day}", s(&w["regional_graph"]["world"]));
        let owner = t
            .order
            .as_ref()
            .and_then(|o| t.shops.get(&catalog()[&o.product].industry))
            .filter(|shop| !shop.closed)
            .map(|shop| &shop.owner);
        let owner = specialist.or(owner);
        let proposal = json!({"kind":"artisan_work","action_id":action,"day":day,"site":id,"workers":1,"proprietor":owner});
        match crate::actions::claim(w, &proposal) {
            Ok(()) => (),
            Err(e) if crate::actions::is_refusal(&e) => continue,
            Err(e) => return Err(e),
        }
        let actor = s(&w["society"]["decisions"][&action]["labor"]["workers"][0]).to_string();
        if actor.is_empty() {
            return Err("Missing named artisan".into());
        }
        let house = w["society"]["people"][&actor]["household_id"]
            .as_str()
            .unwrap_or(&actor)
            .to_owned();
        let mut event = practice::work(w, t, &id, day, &actor, &chunk)
            .unwrap_or_else(|| cycle(w, t, &id, day, &actor, &house, &homes));
        // Brief after-work lessons must not consume another resident's workday.
        let mut participants = vec![json!(actor)];
        if day % 28 == 2 {
            let people = &w["society"]["people"];
            if let Some(peer) = members.iter()
                .filter(|p| **p != actor && day - i(&people[*p]["born_day"]) >= 16 * 365)
                .max_by_key(|p| array(&people[*p]["techniques"]).len())
            {
                participants.push(json!(peer));
            }
        }
        if let Some(drill) = martial::drill(&mut w["society"]["people"], &participants, day, &id) {
            event["martial"] = drill;
        }
        event["actor"] = json!(actor);
        event["day"] = json!(day);
        event["action_id"] = json!(action);
        record(t, event.clone());
        let seq = crate::history::record(
            w,
            "industry",
            "artisan_work",
            &id,
            event,
            day,
            "household_demand",
            chunk,
        );
        if seq == 0 {
            return Err("Missing industry receipt".into());
        }
        crate::actions::complete(w, &action, seq)?;
    }
    districts::advance(w, &mut towns, day)?;
    exchange(w, &mut towns, day);
    for (id, t) in &mut towns {
        sources::refresh(t, id, day);
        if let Some(site) = crate::util::find(&w["regional_graph"]["sites"], id) {
            if i(&site["population"]) == 0 {
                t.lore.opportunities.clear();
            }
        }
        update_prices(t, day)
    }
    w["industry"] = serde_json::to_value(towns).map_err(|e| e.to_string())?;
    Ok(())
}
pub fn errors(w: &Value) -> Vec<String> {
    let towns = match read(w) {
        Ok(t) => t,
        Err(e) => return vec![e],
    };
    if w["society"]["people"]
        .as_object()
        .is_some_and(|people| people.values().any(|p| !martial::valid(p)))
    {
        return vec!["Invalid resident martial techniques".into()];
    }
    let mut balance = 0i128;
    let valid = |lot: &Batch| {
        (1..=1000000).contains(&lot.quantity)
            && (0..=100).contains(&lot.quality)
            && lot.materials.values().all(|v| (0.0..=10.).contains(v))
            && lot.effects.len() <= 32
            && lot.effects.iter().all(|(k,v)| !k.trim().is_empty() && k.len() <= 100 && (-10.0..=10.).contains(v))
    };
    for (site, t) in towns {
        if crate::util::find(&w["regional_graph"]["sites"], &site).is_none()
            || !districts::valid(&t)
            || !sources::valid(&t)
            || t.recent.len() > 24
            || [
                t.revenue,
                t.spent,
                t.repairs,
                t.salvaged,
                t.fulfilled,
                t.failed,
            ]
            .iter()
            .any(|v| !(0..=1_000_000_000_000i64).contains(v))
            || t.skills.values().any(|v| !(0..=10000000).contains(v))
            || t.stock
                .iter()
                .any(|(k, b)| !catalog().contains_key(k) || !valid(b))
            || t.homes.values().flatten().any(|(k, p)| {
                catalog().get(&p.product).is_none_or(|g| g.need != *k)
                    || !valid(&p.lot)
                    || !(1..=100).contains(&p.condition)
            })
            || t.order.is_some_and(|o| {
                catalog().get(&o.product).is_none_or(|g| g.need.is_empty())
                    || !(1..=10000).contains(&o.price)
            })
            || t.shops
                .values()
                .any(|v| !(0..=5).contains(&v.level) || !(0..=100).contains(&v.reputation))
            || [
                &t.prices,
                &t.produced,
                &t.consumed,
                &t.deposits,
                &t.imports,
                &t.exports,
            ]
            .iter()
            .any(|m| {
                m.iter()
                    .any(|(k, v)| !catalog().contains_key(k) || !(0..=10000000).contains(v))
            })
        {
            return vec![format!("Invalid industry ledger at {site}")];
        }
        balance += t.revenue as i128 - t.spent as i128;
    }
    if balance != 0 {
        return vec!["Unbalanced regional trade".into()];
    }
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recipe_resolves_from_raw_resources() {
        let raw: Counts = catalog()
            .iter()
            .filter(|(_, g)| !g.biomes.is_empty() || !g.origin.is_empty())
            .map(|(k, _)| (k.clone(), 100))
            .collect();
        for (id, g) in catalog() {
            let mut steps = vec![];
            assert!(plan(id, &mut raw.clone(), &mut steps, 0), "{id}");
            let mut stock = raw.clone();
            for step in steps {
                for part in step.inputs {
                    assert!(count(&stock, &part) > 0, "{id} missing {part}");
                    add(&mut stock, &part, -1);
                }
                for by in &catalog()[&step.product].by {
                    add(&mut stock, by, 1)
                }
                add(&mut stock, &step.product, 1);
            }
            assert!(count(&stock, id) > 0, "{id}");
            assert!(g.inputs.len() <= 2);
        }
    }

    #[test]
    fn artisan_commission_repair_and_salvage() {
        let mut t = Town::default();
        t.deposits.insert("oak_log".into(), 32);
        t.order = Some(Order {
            product: "bench".into(),
            buyer: "home".into(),
            price: 10,
            day: 1,
        });
        let mut w = json!({});
        let work = |t: &mut Town, w: &mut Value, day| {
            cycle(w, t, "town", day, "person", "home", &["home".into()])
        };
        for day in 1..=16 {
            work(&mut t, &mut w, day);
            if t.fulfilled == 1 {
                break;
            }
        }
        assert_eq!(t.fulfilled, 1);
        assert!(n(&t, "bark") > 0);
        let item = &t.homes["home"]["comfort"];
        assert!(stat(&item.lot, "durability") > 1.);
        assert_eq!(item.lot.maker, "person");
        let part = item.lot.clone();
        put(&mut t, "board", part);
        t.homes
            .get_mut("home")
            .unwrap()
            .get_mut("comfort")
            .unwrap()
            .condition = 15;
        assert_eq!(work(&mut t, &mut w, 18)["operation"], "repair");
        for d in 19..50 {
            upkeep(&mut t, d)
        }
        assert_eq!(t.salvaged, 1);
        assert_eq!(n(&t, "frame"), 1);
    }

    #[test]
    fn advanced_enchantment_from_local_inputs() {
        let mut t = Town::default();
        let mut w = json!({});
        for key in ["oak_log", "silver_ore", "star_shard"] {
            add(&mut t.deposits, key, 20)
        }
        for product in ["mallet", "flame_seal"] {
            t.order = Some(Order {
                product: product.into(),
                buyer: "home".into(),
                price: 6,
                day: 1,
            });
            for day in 1..=16 {
                cycle(&mut w, &mut t, "town", day, "p", "home", &["home".into()]);
                if t.order.is_none() {
                    break;
                }
            }
        }
        assert_eq!(t.fulfilled, 2);
        assert_eq!(t.homes["home"]["tool"].enchantment, "fire_resistance");
        assert_eq!(count(&t.consumed, "flame_seal"), 1);
    }

    #[test]
    fn bridge_freight_prioritizes_existing_surplus_and_charges_only_one_discount() {
        let mut w = json!({"regional_graph":{"roads":[
            {"from":"a","to":"c","condition":100,"path":[[1,1],[2,1],[3,1]]},
            {"from":"b","to":"c","condition":100,"path":[[3,3],[3,2],[3,1]]}
        ]},"adventure":{"ow":{"bridges":{
            "b":[{"start":[64,10],"length":3,"axis":"y"}],
            "atlas@3,2":[{"start":[60,62],"length":3,"axis":"y"}]
        }}}});
        let mut towns = Map::new();
        for id in ["a","b","c"] {
            w["society"]["frontier"]["parties"][id] = json!({"status":"established","settlement_id":id});
            w["society"]["commerce"]["wallets"][id] = json!({"location":id,"coins":20});
            let mut town = Town::default();
            if id!="c" {
                put(&mut town,"oak_log", Batch { quantity:2, quality:50, maker:id.into(), ..Default::default() });
            }
            towns.insert(id.to_string(),town);
        }
        let base = price(&towns["b"],"oak_log",2);
        exchange(&mut w,&mut towns,2);
        assert_eq!(towns["c"].stock["oak_log"].maker,"b");
        assert_eq!(towns["c"].recent[0]["bridge"]["saved_coins"],1);
        assert_eq!(towns["c"].spent,base);
        assert_eq!(towns["b"].revenue,base);
        assert_eq!(n(&towns["a"],"oak_log"),2);
        assert_eq!(n(&towns["b"],"oak_log"),1);
        let wallets=&w["society"]["commerce"]["wallets"];
        assert_eq!(i(&wallets["b"]["coins"])+i(&wallets["c"]["coins"]),40);
    }

    #[test]
    fn transfer_and_ledger_validation() {
        let mut w = json!({"society":{"commerce":{"wallets":{"a":{"coins":8},"b":{"coins":1}}}},"regional_graph":{"sites":[{"id":"x"}]}});
        let before = w.clone();
        assert!(!pay(&mut w, "a", "b", 9));
        assert_eq!(w, before);
        assert!(pay(&mut w, "a", "b", 6));
        assert_eq!(w["society"]["commerce"]["wallets"]["a"]["coins"], 2);
        assert_eq!(w["society"]["commerce"]["wallets"]["b"]["coins"], 7);
        w["industry"] = json!({"x":Town::default()});
        assert!(errors(&w).is_empty());
        w["industry"]["x"]["spent"] = json!(7);
        assert!(!errors(&w).is_empty());
    }
}

/// Move the actual batch, retaining its maker, provenance and material effects.
pub(crate) fn deliver(w: &mut Value, from: &str, to: &str, item: &str, day: i64) -> Result<()> {
    let mut towns = read(w)?;
    let src = towns.get_mut(from).ok_or("Missing shipment origin")?;
    if n(src,item)<2 { return Err("No surplus".into()); }
    let batch = take(src,item);
    add(&mut src.exports,item,1);
    let dst = towns.get_mut(to).ok_or("Missing consignee")?;
    put(dst,item,batch);
    add(&mut dst.imports,item,1);
    record(dst,json!({"operation":"player_delivery","product":item,"from":from,"day":day}));
    w["industry"]=serde_json::to_value(towns).map_err(|e| e.to_string())?;
    Ok(())
}
