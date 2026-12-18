//! An extra weekly work party for settlements that can spare the people.
//! Each district follows one catalog recipe and trades through the ordinary
//! road exchange, preserving input properties, prices and provenance.
use super::*;

const LINES: &[&str] = &[
    "board",
    "stone_block",
    "flour",
    "brick",
    "copper",
    "wrought_iron",
    "thread",
    "herb_extract",
];
#[derive(Serialize, Deserialize)]
pub(super) struct District {
    product: String,
    works: i64,
    opened: i64,
    batches: i64,
    worker: String,
    last: i64,
}

fn lines(t: &Town) -> impl Iterator<Item = &District> {
    t.district.iter().chain(t.extensions.iter())
}
pub(super) fn valid(t: &Town) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    (t.extensions.is_empty() || t.district.is_some())
        && lines(t).all(|d| {
            seen.insert(&d.product)
                && LINES.contains(&d.product.as_str())
                && (0..=2).contains(&d.works)
                && (d.opened > 0) == (d.works == 2)
                && (0..=d.last).contains(&d.opened)
                && !d.worker.is_empty()
                && (0..=count(&t.produced, &d.product)).contains(&d.batches)
        })
}
fn matches_input(input: &str, key: &str) -> bool {
    input == key || input.strip_prefix('#') == Some(catalog()[key].tag.as_str())
}
pub(super) fn wanted(t: &Town, key: &str) -> bool {
    lines(t).any(|d| {
        d.works == 2
            && catalog()[&d.product]
                .inputs
                .iter()
                .any(|input| matches_input(input, key))
    })
}
pub(super) fn surplus(t: &Town, key: &str) -> bool {
    lines(t).any(|d| d.works == 2 && d.product == key)
}

fn resource(t: &Town, input: &str) -> Option<(String, i64)> {
    t.deposits
        .keys()
        .chain(t.stock.keys())
        .filter(|k| matches_input(input, k))
        .map(|k| (k, n(t, k) + count(&t.deposits, k)))
        .filter(|(_, qty)| *qty > 0)
        .max_by_key(|(k, qty)| (n(t, k) > 0, *qty))
        .map(|(k, qty)| (k.clone(), qty))
}
fn specialize(t: &Town, id: &str) -> Option<String> {
    // Require a reserve of each input. Score the limiting one to avoid
    // opening a smelter above ore with no fuel.
    LINES
        .iter()
        .filter(|product| !lines(t).any(|d| d.product == **product))
        .filter_map(|product| {
            let g = &catalog()[*product];
            let reserve = g
                .inputs
                .iter()
                .map(|k| resource(t, k).map_or(0, |v| v.1))
                .min()?;
            if reserve < 4 {
                return None;
            }
            let workshop = t
                .shops
                .get(&g.industry)
                .filter(|shop| !shop.closed)
                .map_or(0, |shop| shop.level * 4);
            Some((
                reserve.min(32) + workshop,
                roll(0, &format!("{id}/{product}")),
                product,
            ))
        })
        .max()
        .map(|(_, _, k)| k.to_string())
}

enum Job {
    Gather(String),
    Construct(String),
    Produce(Step),
}

fn plan_job(t: &Town, product: &str, works: i64) -> Option<Job> {
    if works < 2 {
        let (k, _) = ["#Log", "#Stone", "#Clay"]
            .iter()
            .filter_map(|input| resource(t, input))
            .max_by_key(|(k, q)| (n(t, k) > 0, *q))?;
        return Some(if n(t, &k) > 0 {
            Job::Construct(k)
        } else {
            Job::Gather(k)
        });
    }
    if n(t, product) >= 6 {
        return None;
    }
    let mut inputs = Vec::new();
    for input in &catalog()[product].inputs {
        let (k, _) = resource(t, input)?;
        if n(t, &k) == 0 {
            return Some(Job::Gather(k));
        }
        inputs.push(k);
    }
    Some(Job::Produce(Step {
        product: product.to_string(),
        inputs,
    }))
}

pub(super) fn advance(w: &mut Value, towns: &mut Map<String, Town>, day: i64) -> Result<()> {
    let sites: Vec<_> = array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|v| {
            v["kind"] == "settlement"
                && i(&v["population"]) >= 8
                && matches!(s(&v["status"]), "stable" | "growing")
                && i(&v["food_reserve"]) >= 7 * i(&v["population"])
        })
        .map(|v| {
            (
                s(&v["id"]).to_owned(),
                v["chunk"].clone(),
                i(&v["population"]),
            )
        })
        .collect();
    for (id, chunk, pop) in sites {
        let Some(t) = towns.get_mut(&id) else {
            continue;
        };
        // Another eight mouths support another specialization. Keep prior
        // workshops through a contraction, suspending the youngest first.
        let existing = lines(t).count();
        for index in 0..(pop as usize / 8).min(LINES.len()).min(existing + 1) {
            let (product, works) = match lines(t).nth(index) {
                Some(d) if d.last >= day => continue,
                Some(d) => (d.product.clone(), d.works),
                None => {
                    if lines(t).any(|d| d.works < 2 || d.opened == day) {
                        continue;
                    }
                    let Some(k) = specialize(t, &id) else {
                        continue;
                    };
                    (k, 0)
                }
            };
            let Some(job) = plan_job(t, &product, works) else {
                continue;
            };
            let needed = if matches!(job, Job::Construct(_)) {
                2
            } else {
                1
            };
            if (crate::residents::available_workers_for_kind(w, &id, day, "artisan_work").len()
                as i64)
                < (pop + 3) / 4 + needed
            {
                continue;
            }
            let line = &catalog()[&product].industry;
            let owner = t.shops.get(line).map(|shop| &shop.owner);
            let mut action = format!("{}/district/{id}/{day}", s(&w["regional_graph"]["world"]));
            if index > 0 {
                action.push_str(&format!("/{product}"));
            }
            let proposal = json!({"action_id":action,"kind":"artisan_work","day":day,"workers":needed,"site":id,"proprietor":owner,"district":line});
            match crate::actions::claim(w, &proposal) {
                Ok(()) => (),
                Err(e) if crate::actions::is_refusal(&e) => continue,
                Err(e) => return Err(e),
            }
            let crew = w["society"]["decisions"][&action]["labor"]["workers"].clone();
            let actor = s(&crew[0]);
            if actor.is_empty() || array(&crew).len() as i64 != needed {
                return Err("District crew missing".into());
            }
            let house = w["society"]["people"][actor]["household_id"]
                .as_str()
                .unwrap_or(actor);
            let base = Batch {
                quantity: 1,
                quality: 50,
                maker: actor.into(),
                origin: id.clone(),
                day,
                ..Default::default()
            };
            let prior = if index == 0 {
                t.district.take()
            } else if index < existing {
                Some(t.extensions.remove(index - 1))
            } else {
                None
            };
            let mut d = prior.unwrap_or_else(|| District {
                product: product.clone(),
                works: 0,
                opened: 0,
                batches: 0,
                last: day,
                worker: actor.into(),
            });
            d.last = day;
            d.worker = actor.into();
            let mut event = match job {
                Job::Gather(key) => gather_batch(t, key, base),
                Job::Construct(key) => {
                    take(t, &key);
                    add(&mut t.consumed, &key, 1);
                    d.works += 1;
                    if d.works == 2 {
                        d.opened = day;
                    }
                    json!({"operation":"build_district","stage":d.works,"input":key})
                }
                Job::Produce(step) => {
                    let shop = t.shops.entry(line.clone()).or_insert_with(|| Shop {
                        owner: actor.into(),
                        household: house.into(),
                        opened: day,
                        ..Default::default()
                    });
                    if shop.closed {
                        shop.owner = actor.into();
                        shop.household = house.into();
                    }
                    shop.closed = false;
                    shop.last = day;
                    shop.level = shop.level.max(1);
                    d.batches += 1;
                    make_batch(t, &step, base, house)
                }
            };
            event["district"] = json!(line);
            event["workers"] = crew;
            event["day"] = json!(day);
            event["action_id"] = json!(action);
            record(t, event.clone());
            if index == 0 {
                t.district = Some(d);
            } else {
                t.extensions.insert(index - 1, d);
            }
            let receipt = crate::history::record(
                w,
                "industry",
                "district_work",
                &id,
                event,
                day,
                "local_surplus",
                chunk.clone(),
            );
            if receipt == 0 {
                return Err("District receipt missing".into());
            }
            crate::actions::complete(w, &action, receipt)?;
        }
    }
    Ok(())
}

// Each specialty buys one basic feedstock up to a week's working reserve.
// The quote is fixed until the next regional price update.
pub(crate) fn supply(product: &str) -> Option<(&'static str, i64)> {
    let input = match product {
        "board" => "oak_log",
        "stone_block" => "limestone",
        "flour" => "barley",
        "brick" => "clay",
        "copper" => "copper_ore",
        "wrought_iron" => "bog_iron",
        "thread" => "flax",
        "herb_extract" => "sage",
        _ => return None,
    };
    Some((input, catalog()[input].price.max(1)))
}

pub(crate) fn trade(
    w: &mut Value,
    id: &str,
    product: &str,
    day: i64,
    item: &str,
    amount: i64,
) -> Result<()> {
    let mut town = sources::town(w, id)?;
    if item == product && n(&town, item) > 0 && amount < 0 && count(&town.prices, item) == -amount {
        take(&mut town, item);
        add(&mut town.exports, item, 1);
    } else if supply(product) == Some((item, amount)) && n(&town, item) < 4 {
        let g = &catalog()[item];
        put(
            &mut town,
            item,
            Batch {
                quantity: 1,
                quality: 50,
                day,
                maker: "player".into(),
                origin: id.into(),
                materials: g.properties.clone(),
                effects: g.effects.clone(),
            },
        );
        add(&mut town.imports, item, 1);
    } else {
        return Err("District price or inventory changed".into());
    }
    record(
        &mut town,
        json!({"operation":"district_trade","product":product,"item":item,"day":day,"payment":amount}),
    );
    w["industry"][id] = serde_json::to_value(town).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builders_use_finite_logs_and_mill_exports_real_boards() {
        let mut w = json!({"regional_graph":{"world":"w","simulation_day":1,"sites":[{"id":"home","kind":"settlement","chunk":[1,1],"population":8,"food_reserve":40,"status":"stable"}]},"society":{"world":"w","seed":1,"people":{}}});
        for n in 0..8 {
            w["society"]["people"][format!("p{n}")] = json!({"name":"Millwright","alive":true,"location":"home","born_day":-8000,"weights":{"work":100,"wait":0}});
        }
        let mut towns = Map::new();
        let mut t = Town::default();
        t.deposits.insert("oak_log".into(), 10);
        towns.insert("home".into(), t);
        advance(&mut w, &mut towns, 2).unwrap();
        assert!(towns["home"].district.is_none());
        w["regional_graph"]["sites"][0]["food_reserve"] = json!(100);
        for day in [9, 16, 23, 30, 37] {
            w["regional_graph"]["simulation_day"] = json!(day - 1);
            advance(&mut w, &mut towns, day).unwrap();
        }
        let home = &towns["home"];
        assert!(valid(home));
        assert_eq!(home.consumed["oak_log"], 2);
        assert_eq!(home.recent[1]["workers"].as_array().unwrap().len(), 2);
        assert_eq!(home.deposits["oak_log"], 6);
        assert_eq!(n(home, "board"), 2);
        assert_eq!(n(home, "bark"), 2);
        assert!(surplus(home, "board") && wanted(home, "oak_log"));
        assert!(stat(&home.stock["board"], "durability") > 1.);
        // Bark is also available and sorts first. Trade the district's
        // specialty to the neighbor before its by-products.
        w["regional_graph"]["roads"] =
            json!([{"from":"home","to":"neighbor","condition":100,"path":[[1,1],[1,2]]}]);
        for id in ["home", "neighbor"] {
            w["society"]["frontier"]["parties"][id] =
                json!({"status":"established","settlement_id":id});
            w["society"]["commerce"]["wallets"][id] = json!({"location":id,"coins":20});
        }
        towns.insert("neighbor".into(), Town::default());
        exchange(&mut w, &mut towns, 37);
        assert_eq!(towns["home"].exports["board"], 1);
        assert_eq!(towns["neighbor"].stock["board"].origin, "home");
        assert!(towns["neighbor"].spent > 0);
        assert_eq!(towns["home"].revenue, towns["neighbor"].spent);
        let saved = serde_json::to_value(&towns).unwrap();
        let restored = read(&json!({"industry":saved})).unwrap();
        assert_eq!(restored["home"].district.as_ref().unwrap().batches, 2);
    }

    #[test]
    fn growth_opens_distinct_lines_and_ledger_sync_is_atomic() {
        let mut w = json!({"regional_graph":{"world":"w","simulation_day":1,"sites":[{"id":"home","kind":"settlement","chunk":[1,1],"population":16,"food_reserve":500,"status":"stable"}]},"society":{"world":"w","seed":1,"people":{},"frontier":{"parties":{"h":{"status":"established","settlement_id":"home"}}},"commerce":{"wallets":{"h":{"coins":30,"location":"home"}}}}});
        for n in 0..16 {
            w["society"]["people"][format!("p{n}")] = json!({"name":"Millwright","alive":true,"location":"home","born_day":-8000,"weights":{"work":100,"wait":0}});
        }
        let mut t = Town::default();
        t.deposits.insert("oak_log".into(), 30);
        t.deposits.insert("limestone".into(), 20);
        let mut towns = Map::from([("home".into(), t)]);
        for day in (2..=93).step_by(7) {
            w["regional_graph"]["simulation_day"] = json!(day - 1);
            advance(&mut w, &mut towns, day).unwrap();
        }
        let home = towns.get_mut("home").unwrap();
        assert!(valid(home) && surplus(home, "board") && surplus(home, "stone_block"));
        assert_eq!(home.extensions[0].product, "stone_block");
        assert!(wanted(home, "oak_log") && wanted(home, "limestone"));
        update_prices(home, 93);
        let cost = home.prices["stone_block"];
        let stock = n(home, "stone_block");
        let input = n(home, "limestone");
        let bid = supply("stone_block").unwrap().1;
        w["industry"] = serde_json::to_value(towns).unwrap();
        w["regional_graph"]["simulation_day"] = json!(93);
        let mut atlas = json!({});
        crate::campaign::districts::project(&w, &mut atlas);
        let ext = &atlas["districts"]["home"]["extensions"][0];
        assert_eq!(ext["trade"]["bid"], bid);
        assert_eq!(ext["stock"], stock);
        let save = json!({"kind":"teros_save","format_version":1,"playable_region":{"campaign":{
            "schema":"teros_adventure_v1","version":1,"world":"w","revision":crate::campaign::checkpoint(&w),
            "trail":{},"ack":0,"batch":"0".repeat(64),"events":[
              {"seq":1,"action":"district_trade","site":"home","product":"stone_block","item":"stone_block","payment":-cost},
              {"seq":2,"action":"district_trade","site":"home","product":"stone_block","item":"limestone","payment":bid}]}}});
        let mut forged = save.clone();
        forged["playable_region"]["campaign"]["events"][1]["payment"] = json!(bid + 1);
        let before = w.clone();
        assert!(crate::infestations::player::apply(&mut w, &forged).is_err());
        assert_eq!(w, before);
        crate::infestations::player::apply(&mut w, &save).unwrap();
        crate::infestations::player::apply(&mut w, &save).unwrap();
        let after = read(&w).unwrap();
        assert_eq!(n(&after["home"], "limestone"), input + 1);
        assert_eq!(n(&after["home"], "stone_block"), stock - 1);
        assert_eq!(
            w["society"]["commerce"]["wallets"]["h"]["coins"],
            30 + cost - bid
        );
        assert_eq!(w["adventure"]["net"], bid - cost);
        w["regional_graph"]["sites"][0]["population"] = json!(9);
        crate::campaign::districts::project(&w, &mut atlas);
        assert_eq!(atlas["districts"]["home"]["extensions"][0]["active"], false);
    }
}
