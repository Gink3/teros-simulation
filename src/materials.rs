//! A site uses its local timber unless a caravan brings a rarer alternative.
//! Preserve the material profiles and supply ledger outside the compressed map.
use crate::util::{array, i, s, whole};
use serde_json::{json, Value};
use std::sync::OnceLock;

pub fn generate(world: &Value, site: &Value) -> Value {
    static FAMILIES: OnceLock<Value> = OnceLock::new();
    let data = FAMILIES.get_or_init(|| {
        serde_json::from_str(include_str!("../data/woodlands.json")).expect("woodland catalogue")
    });
    let family = array(&data["families"])
        .iter()
        .find(|f| {
            array(&f["biomes"])
                .iter()
                .any(|b| array(&site["biomes"]).contains(b))
                || array(&f["biomes"]).is_empty()
        })
        .expect("default wood");
    let roll = crate::geography::geography_seed(
        i(&world["regional_plan"]["seed"]),
        &format!("timber/{}/{}", s(&site["id"]), s(&family["name"])),
    );
    let prefixes = array(&data["prefixes"]);
    let name = format!(
        "{} {}",
        s(&prefixes[roll as usize % prefixes.len()]),
        s(&family["name"])
    );
    let density = i(&family["density"]) + i64::from((roll >> 8) % 21) - 10;
    let weather = i(&family["weather"]) + i64::from((roll >> 16) % 21) - 10;
    let rare = roll >> 24 < 24;
    let bonus = if rare { 25 } else { 0 };
    let factor = |n: i64| n as f64 / 100.0;
    let properties = json!({
    "durability":factor((weather+density)/2+bonus),
    "weight":factor(density),"hardness":factor(density+bonus),
    "flexibility":factor(200-density),"value":factor(density+bonus*4),
    "fire_resistance":factor(50+density/2),"environmental_resistance":factor(weather),
    "insulation":factor(150-density/2),"magic_affinity":factor(100+bonus*2)
    });
    let material = json!({"id":format!("wood_{roll:08x}"),"name":name,"color":family["color"],"texture":"grain","properties":properties,"effects":{}});
    json!({"version":1,"material":material,"style":family["style"],"rare":rare,
 "artisan":"","practice":0,"experience":{},"salvaged":0,"imports":0,"exports":0,"suppliers":{}})
}

pub fn provenance(artifacts: &mut Value, site: &Value, craft: &Value) {
    if let Some(a) = artifacts.as_array_mut().and_then(|a| a.first_mut()) {
        a["creator"] = json!(s(&site["founder_ids"][0]));
        a["material"] = craft["material"].clone();
        a["origin"] = site["id"].clone();
    }
}

pub fn local<'a>(w: &'a Value, id: &str) -> &'a Value {
    &w["settlement_layouts"]["sites"][id]["craftsmanship"]
}

pub fn material<'a>(craft: &'a Value, work: &Value) -> &'a Value {
    let supplier = s(&work["timber_supplier"]);
    if supplier.is_empty() {
        &craft["material"]
    } else {
        &craft["suppliers"][supplier]["material"]
    }
}

// Only standing public works host reusable beams. Each vacant building
// contributes at most one reclaimed unit per repair, no new resource stock.
pub fn weather_interval(mat: &Value) -> i64 {
    (30.0 * mat["properties"]["durability"].as_f64().unwrap_or(1.0))
        .round()
        .clamp(15.0, 60.0) as i64
}

pub fn lost_after(mat: &Value) -> i64 {
    90 + ((weather_interval(mat) - 30).max(0) / 5) * 30
}

pub fn recoverable(mat: &Value, age: i64) -> bool {
    age >= 0 && age < weather_interval(mat) * 100
}

pub enum Source {
    Local,
    Reclaimed,
    Imported(String),
}
pub fn choose(craft: &Value, work: &Value, day: i64) -> Source {
    if !craft.is_object() {
        return Source::Local;
    }
    if work["status"] == "ruined" && recoverable(material(craft, work), day - i(&work["ruin_day"]))
    {
        return Source::Reclaimed;
    }
    // Commit a frame to a single type of wood at the first paid step.
    if work.is_null() {
        if let Some((site, _)) = craft["suppliers"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, v)| i(&v["delivered"]) > i(&v["used"]))
            .max_by_key(|(_, v)| weather_interval(&v["material"]))
        {
            return Source::Imported(site.clone());
        }
    }
    Source::Local
}

pub fn record(w: &mut Value, id: &str, worker: &str, source: &Source) {
    if !local(w, id).is_object() {
        return;
    }
    let craft = &mut w["settlement_layouts"]["sites"][id]["craftsmanship"];
    let practice = i(&craft["experience"][worker]) + 1;
    craft["experience"][worker] = json!(practice);
    if practice > i(&craft["practice"]) {
        craft["artisan"] = json!(worker);
        craft["practice"] = json!(practice);
    }
    match source {
        Source::Local => {}
        Source::Reclaimed => craft["salvaged"] = json!(i(&craft["salvaged"]) + 1),
        Source::Imported(site) => {
            let supplied = &mut craft["suppliers"][site];
            supplied["used"] = json!(i(&supplied["used"]) + 1);
        }
    }
}

// A merchant can favor repeat buyers when comparing profitable orders.
// Use only the exporting site's own sales history.
pub fn route_bonus(w: &Value, offer: &Value) -> i64 {
    let home = s(&offer["source"]);
    let craft = local(w, home);
    if i(&craft["exports"]) >= i(&w["society"]["works"]["sites"][home]["extracted"]) / 6 {
        return 0;
    }
    let last = &craft["customers"][s(&offer["target"])];
    i(&last["paid"]) / i(&last["delivered"]).max(1)
}

// A rare-wood workshop sets aside one lot of offcuts per six locally
// sourced work units. It can travel only on an actual departing caravan.
pub fn load(w: &mut Value, home: &str, target: &str, group: &str) -> Option<Value> {
    let craft = local(w, home);
    if craft["rare"] != true
        || home == target
        || !local(w, target).is_object()
        || w["society"]["groups"][group]["commerce"]
            .get("timber")
            .is_some()
        || i(&craft["exports"]) >= i(&w["society"]["works"]["sites"][home]["extracted"]) / 6
    {
        return None;
    }
    let ticket = craft["material"]["id"].clone();
    let count = i(&craft["exports"]) + 1;
    w["settlement_layouts"]["sites"][home]["craftsmanship"]["exports"] = json!(count);
    w["society"]["groups"][group]["commerce"]["timber"] = ticket.clone();
    Some(ticket)
}

pub fn unload(w: &mut Value, group: &str) -> Option<Value> {
    let trip = &w["society"]["groups"][group]["commerce"];
    let home = s(&trip["home"]).to_owned();
    let target = s(&trip["target"]).to_owned();
    let mat = &local(w, &home)["material"];
    if !trip["timber"].is_string()
        || trip["timber"] != mat["id"]
        || !local(w, &target).is_object()
        || trip.get("timber_received").is_some()
    {
        return None;
    }
    // Consignment accompanies the food contract. The household purchases
    // beams only from its free balance after settling the food order.
    let seller = s(&trip["seller"]).to_owned();
    let buyer = s(&trip["order"]["buyer"]).to_owned();
    let wallets = &w["society"]["commerce"]["wallets"];
    let price = (2.0 * mat["properties"]["value"].as_f64()?).round() as i64;
    if price <= 0
        || buyer == seller
        || wallets[&buyer]["location"] != target
        || wallets[&seller]["location"] != home
        || i(&wallets[&buyer]["coins"]) < price
    {
        return None;
    }
    let mat = mat.clone();
    let wallets = &mut w["society"]["commerce"]["wallets"];
    for (account, balance, key) in [(&buyer, -price, "spent"), (&seller, price, "received")] {
        let wallet = &mut wallets[account];
        wallet["coins"] = json!(i(&wallet["coins"]) + balance);
        wallet[key] = json!(i(&wallet[key]) + price);
    }
    let craft = &mut w["settlement_layouts"]["sites"][&target]["craftsmanship"];
    craft["imports"] = json!(i(&craft["imports"]) + 1);
    let supplier = &mut craft["suppliers"][&home];
    if supplier.is_null() {
        *supplier = json!({"material":mat,"delivered":0,"used":0});
    }
    supplier["paid"] = json!(i(&supplier["paid"]) + price);
    supplier["delivered"] = json!(i(&supplier["delivered"]) + 1);
    let paid = supplier["paid"].clone();
    let count = supplier["delivered"].clone();
    let customer =
        &mut w["settlement_layouts"]["sites"][&home]["craftsmanship"]["customers"][&target];
    customer["delivered"] = count;
    customer["paid"] = paid;
    w["society"]["groups"][group]["commerce"]["timber_received"] = json!(true);
    Some(json!({"material":mat["id"],"paid":price,"seller":seller,"buyer":buyer}))
}

pub fn project(bundle: &mut Value, entry: &Value) {
    let mut craft = entry["craftsmanship"].clone();
    if !craft.is_object() {
        return;
    }
    let works = &bundle["census"]["development"]["facilities"];
    let mut structures = json!({});
    for b in array(&bundle["buildings"]) {
        let name = s(&b["building"]);
        let work = &works[name.trim_start_matches("works_")];
        structures[name] = material(&craft, work)["id"].clone();
    }
    craft["structures"] = structures;
    bundle["craftsmanship"] = craft;
}

pub fn valid(w: &Value, site: &Value, entry: &Value) -> bool {
    let Some(c) = entry.get("craftsmanship") else {
        // Layouts made before settlement materials migrate at the next day.
        return entry["artifacts"][0].get("material").is_none();
    };
    let expected = generate(w, site);
    let id = s(&site["id"]);
    let a = &entry["artifacts"][0];
    let works = &w["society"]["works"]["sites"][id];
    if ["version", "material", "style", "rare"]
        .iter()
        .any(|k| !crate::util::same(&c[*k], &expected[*k]))
        || a["origin"] != id
        || a["creator"] != s(&site["founder_ids"][0])
        || a["material"] != c["material"]
        || !whole(
            &c["exports"],
            0,
            if c["rare"] == true {
                i(&works["extracted"]) / 6
            } else {
                0
            },
        )
    {
        return false;
    }
    let Some(experience) = c["experience"].as_object() else {
        return false;
    };
    let day = i(&w["regional_graph"]["simulation_day"]);
    let mut practice = 0;
    let mut total = 0;
    for (worker, count) in experience {
        if !whole(count, 1, day / 3) || !w["society"]["people"][worker].is_object() {
            return false;
        }
        practice = practice.max(i(count));
        total += i(count);
    }
    if total > day / 3
        || c["practice"] != practice
        || if practice == 0 {
            c["artisan"] != ""
        } else {
            c["experience"][s(&c["artisan"])] != practice
        }
    {
        return false;
    }
    let Some(suppliers) = c["suppliers"].as_object() else {
        return false;
    };
    if c.get("customers").is_some_and(|v| !v.is_object()) {
        return false;
    }
    let mut delivered = 0;
    for (target, record) in c["customers"].as_object().into_iter().flatten() {
        let received = &local(w, target)["suppliers"][id];
        if !whole(&record["delivered"], 1, 16)
            || received["delivered"] != record["delivered"]
            || received["paid"] != record["paid"]
        {
            return false;
        }
        delivered += i(&record["delivered"]);
    }
    if delivered > i(&c["exports"]) {
        return false;
    }
    let mut imports = 0;
    for (home, v) in suppliers {
        let source = local(w, home);
        if source["rare"] != true
            || source["material"] != v["material"]
            || home == id
            || source["customers"][id]["delivered"] != v["delivered"]
            || !v["material"]["properties"]["value"]
                .as_f64()
                .is_some_and(|v| (0.0..=10.0).contains(&v))
            || !whole(&source["exports"], 1, 16)
            || !whole(&v["delivered"], 1, i(&source["exports"]))
            || !whole(&v["used"], 0, i(&v["delivered"]))
            || v["paid"]
                != i(&v["delivered"])
                    * (2.0 * v["material"]["properties"]["value"].as_f64().unwrap_or(0.0)).round()
                        as i64
        {
            return false;
        }
        imports += i(&v["delivered"]);
        let used = works["buildings"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, b)| b["timber_supplier"] == *home)
            .count();
        if v["used"] != used {
            return false;
        }
    }
    let mut recovered = 0;
    for (_, b) in works["buildings"].as_object().into_iter().flatten() {
        if b.get("timber_supplier")
            .is_some_and(|v| !suppliers.contains_key(s(v)))
        {
            return false;
        }
        if b.get("reclaimed").is_some_and(|v| !whole(v, 1, day / 3)) {
            return false;
        }
        recovered += i(&b["reclaimed"]);
    }
    c["imports"] == imports && c["salvaged"] == recovered
}

#[cfg(test)]
mod tests {
    use super::*;
    fn site(id: &str, biome: &str) -> Value {
        json!({"id":id,"biomes":[biome],"founder_ids":["a"],"kind":"settlement"})
    }
    #[test]
    fn wood_tracks_landscape_and_heirloom_identity() {
        let mut w = json!({"regional_plan":{"seed":11},"regional_graph":{"simulation_day":6}});
        let oak = site("grove", "woodland");
        let profile = generate(&w, &oak);
        assert_eq!(profile, generate(&w, &oak));
        assert_eq!(profile["style"], "Heavy timber frames");
        let pine = generate(&w, &site("grove", "hills"));
        assert_ne!(profile["material"], pine["material"]);
        assert_eq!(pine["style"], "Log courses");
        let mut entry = json!({"craftsmanship":profile,"artifacts":[{}]});
        provenance(&mut entry["artifacts"], &oak, &profile);
        assert!(valid(&w, &oak, &entry));
        assert_eq!(entry["artifacts"][0]["creator"], "a");
        entry["artifacts"][0]["material"]["name"] = json!("tampered");
        assert!(!valid(&w, &oak, &entry));
        w["regional_plan"]["seed"] = json!(44);
        assert_ne!(profile, generate(&w, &oak));
    }
    #[test]
    fn shipment_paid_once_and_used_for_a_single_frame() {
        let mut w = json!({"regional_graph":{"simulation_day":18},"society":{
           "people":{"a":{}},
           "works":{"sites":{"a":{"extracted":6}}},
           "groups":{"trip":{"commerce":{"home":"a","target":"b","seller":"s","order":{"buyer":"b"}}}},
           "commerce":{"wallets":{"s":{"location":"a","coins":0},"b":{"location":"b","coins":0}}}
        }});
        let src = site("a", "woodland");
        let dest = site("b", "hills");
        for seed in 1..1000 {
            w["regional_plan"]["seed"] = json!(seed);
            if generate(&w, &src)["rare"] == true {
                break;
            }
        }
        for site in [&src, &dest] {
            let c = generate(&w, site);
            let mut a = json!([{}]);
            provenance(&mut a, site, &c);
            w["settlement_layouts"]["sites"][s(&site["id"])] =
                json!({"artifacts":a,"craftsmanship":c});
        }
        let ticket = load(&mut w, "a", "b", "trip").unwrap();
        assert!(load(&mut w, "a", "b", "other").is_none());
        assert!(unload(&mut w, "trip").is_none());
        w["society"]["commerce"]["wallets"]["b"]["coins"] = json!(20);
        let sale = unload(&mut w, "trip").unwrap();
        assert!(unload(&mut w, "trip").is_none());
        let wallets = w["society"]["commerce"]["wallets"].clone();
        assert_eq!(wallets["s"]["coins"], sale["paid"]);
        assert!(valid(&w, &src, &w["settlement_layouts"]["sites"]["a"]));
        let offer = json!({"source":"a","target":"b"});
        assert_eq!(route_bonus(&w, &offer), 0);
        w["society"]["works"]["sites"]["a"]["extracted"] = json!(12);
        assert_eq!(route_bonus(&w, &offer), sale["paid"]);
        assert_eq!(wallets["s"]["received"], wallets["b"]["spent"]);
        assert_eq!(i(&wallets["s"]["coins"]) + i(&wallets["b"]["coins"]), 20);
        let source = choose(local(&w, "b"), &Value::Null, 18);
        assert!(matches!(&source,Source::Imported(id) if id=="a"));
        record(&mut w, "b", "a", &source);
        let barn = json!({"timber_supplier":"a"});
        w["society"]["works"]["sites"]["b"]["buildings"]["barn"] = barn.clone();
        let craft = local(&w, "b");
        assert_eq!(material(craft, &barn)["id"], ticket);
        assert_eq!(craft["artisan"], "a");
        assert!(matches!(choose(craft, &Value::Null, 18), Source::Local));
        assert!(valid(&w, &dest, &w["settlement_layouts"]["sites"]["b"]));
        w["settlement_layouts"]["sites"]["b"]["craftsmanship"]["suppliers"]["a"]["used"] = json!(2);
        assert!(!valid(&w, &dest, &w["settlement_layouts"]["sites"]["b"]));
    }
    #[test]
    fn weather_delays_loss_and_salvage_expires() {
        let mut w = json!({"regional_plan":{"climate":{"landscape":"living_v3"}},
   "society":{"works":{"day":89,"sites":{"a":{"vacant_days":89,"buildings":{"barn":{"status":"complete"}}}}}},
   "regional_graph":{"sites":[site("a","woodland")]},
   "settlement_layouts":{"sites":{"a":{"craftsmanship":{"material":{"properties":{"durability":1.5}}}}}}});
        crate::residents::works::advance(&mut w, 90).unwrap();
        assert!(crate::residents::works::has(&w["society"], "a", "barn"));
        for d in 91..=180 {
            crate::residents::works::advance(&mut w, d).unwrap();
        }
        let barn = &w["society"]["works"]["sites"]["a"]["buildings"]["barn"];
        assert_eq!(barn["ruin_day"], 180);
        assert!(matches!(
            choose(local(&w, "a"), barn, 181),
            Source::Reclaimed
        ));
        assert!(matches!(choose(local(&w, "a"), barn, 4680), Source::Local));
    }
}
