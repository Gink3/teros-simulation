//! Most gifted people never learn to channel ambient magic. Only exceptional
//! potentials can undertake supervised study or local field experiments.
//! Each attempt, including mundane hunting and surveying, replaces one
//! ordinary paid workday. No new random stream is drawn for idle residents.
use super::*;
const EXCEPTIONAL: i64 = 71;
const SPELLS: [(&str, &str); 5] = [
    ("prospect", "stone"),
    ("cultivate", "verdance"),
    ("preserve", "tide"),
    ("reinforce", "stone"),
    ("inscribe", "aether"),
];

fn eligible(person: &Value) -> bool {
    i(&person["magic"]["potential"]) >= EXCEPTIONAL && person["magic"]["latent"] == true
}
pub(super) fn candidate<'a>(state: &Value, members: &'a [String], day: i64) -> Option<&'a String> {
    if day / 7 % 3 != 0 {
        return None;
    }
    members
        .iter()
        .filter(|k| {
            eligible(&state["people"][*k]) && day - i(&state["people"][*k]["born_day"]) >= 18 * 365
        })
        .min_by_key(|k| (state["people"][*k].get("practice").is_none(), roll(day, k)))
}
fn perishable(k: &str) -> bool {
    let g = &catalog()[k];
    g.need == "food"
        || matches!(
            k,
            "goat_milk" | "game_carcass" | "venison" | "curds" | "whey" | "wild_grapes"
        )
}
pub(super) fn weather(t: &mut Town, day: i64) {
    let spoiled: Vec<_> = t
        .stock
        .iter()
        .filter(|(k, b)| perishable(k) && day - b.day >= 28 && count(&t.lore.preservation, k) < day)
        .map(|(k, _)| k.clone())
        .collect();
    for k in spoiled {
        let qty = t.stock.remove(&k).unwrap().quantity;
        t.lore.spoiled += qty;
        record(
            t,
            json!({"operation":"spoilage","day":day,"product":k,"quantity":qty}),
        );
    }
    t.lore.preservation.retain(|k, _| t.stock.contains_key(k));
}
fn target(t: &Town, spell: &str) -> bool {
    match spell {
        "prospect" => t.lore.sites.values().any(|v| v.hidden),
        "preserve" => t
            .stock
            .keys()
            .any(|k| perishable(k) && !t.lore.preservation.contains_key(k)),
        "cultivate" => t.lore.sites.iter().any(|(k, v)| {
            matches!(v.method.as_str(), "farm" | "forage") && count(&t.deposits, k) < v.capacity
        }),
        "reinforce" => t
            .homes
            .values()
            .flat_map(|g| g.values())
            .any(|item| item.condition < 70),
        "inscribe" => n(t, "paper") > 0 && n(t, "writing_ink") > 0,
        _ => false,
    }
}
fn execute(t: &mut Town, spell: &str, day: i64) -> Option<String> {
    match spell {
        "prospect" => sources::reveal(t),
        "cultivate" => sources::grow(t),
        "preserve" => {
            let key = t
                .stock
                .keys()
                .find(|k| perishable(k) && !t.lore.preservation.contains_key(*k))?
                .clone();
            t.lore.preservation.insert(key.clone(), day + 42);
            Some(key)
        }
        "reinforce" => {
            let item = t
                .homes
                .values_mut()
                .flat_map(|g| g.values_mut())
                .find(|item| item.condition < 70)?;
            item.condition += 18;
            Some(item.product.clone())
        }
        "inscribe" if target(t, spell) => {
            for k in ["writing_ink", "paper"] {
                take(t, k);
                add(&mut t.consumed, k, 1);
            }
            t.lore.manuscripts += 1;
            Some("manuscript".into())
        }
        _ => None,
    }
}
fn train_or_cast(person: &mut Value, t: &mut Town, day: i64) -> Option<Value> {
    if !eligible(person) || day - i(&person["born_day"]) < 18 * 365 {
        return None;
    }
    let potential = i(&person["magic"]["potential"]);
    let throughput = potential / 10;
    let affinity = &person["magic"]["affinities"];
    let p = &person["practice"];
    let trained = i(&p["lessons"]);
    let capacity = 12 + potential / 5;
    let mana = (i(&p["reserve"]) + (day - i(&p["last"])).max(0) / 3).min(capacity);
    let mut spells = array(&p["known_spells"]).to_vec();
    let mut casts = i(&p["casts"]);
    let teaching = t.lore.manuscripts > 0;
    let mut next = trained;
    let mut reserve = mana;
    let event = if trained < 3 {
        next = (next + if teaching { 2 } else { 1 }).min(3);
        if next == 3 {
            // The first field lesson teaches foundational growth and survey.
            spells.extend([json!("prospect"), json!("cultivate")]);
            reserve = capacity;
        }
        json!({"kind":if trained==0{"awakening"}else{"study"},"spell":if next==3{"prospect"}else{""},"product":""})
    } else {
        let chosen = SPELLS
            .iter()
            .filter(|(spell, _)| spells.iter().any(|v| v == spell) && target(t, spell))
            .max_by_key(|(_, school)| i(&affinity[*school]));
        if let Some((spell, school)) =
            chosen.filter(|_| spells.len() == SPELLS.len() || trained > casts + 2)
        {
            let cost = if i(&affinity[*school]) >= 10000 { 5 } else { 7 };
            if mana < cost || throughput < cost {
                return None;
            }
            let product = execute(t, spell, day)?;
            reserve -= cost;
            casts += 1;
            t.lore.casts += 1;
            json!({"kind":"cast","spell":spell,"product":product,"mana":cost})
        } else if spells.len() < SPELLS.len() {
            let (spell, _) = SPELLS[spells.len()];
            next += 1;
            spells.push(json!(spell));
            json!({"kind":"study","spell":spell,"product":if teaching{"manuscript"}else{"field_study"}})
        } else {
            return None;
        }
    };
    for name in &spells {
        if !t.lore.known_spells.iter().any(|v| name == v) {
            t.lore.known_spells.push(s(name).to_owned())
        }
    }
    person["practice"] = json!({"version":1,"lessons":next,"last":day,"reserve":reserve,"throughput":throughput,"casts":casts,"known_spells":spells});
    Some(event)
}
pub(super) fn work(
    w: &mut Value,
    t: &mut Town,
    id: &str,
    day: i64,
    actor: &str,
    chunk: &Value,
) -> Option<Value> {
    if day / 7 % 3 == 0 {
        if let Some(mut event) = train_or_cast(&mut w["society"]["people"][actor], t, day) {
            event["person"] = json!(actor);
            event["day"] = json!(day);
            event["operation"] = event["kind"].clone();
            t.lore.trace(event.clone());
            return Some(event);
        }
    }
    if day / 7 % 5 == 0 && t.lore.sites.values().any(|n| n.hidden) {
        let k = sources::reveal(t)?;
        t.lore
            .trace(json!({"kind":"discovery","person":actor,"product":k,"day":day}));
        return Some(json!({"operation":"prospecting","product":k}));
    }
    if day / 7 % 4 == 0 && t.lore.sites.contains_key("game_carcass") && n(t, "game_carcass") == 0 {
        if let Some(model) = w.get_mut("regional_wildlife") {
            let meals = crate::geography::wildlife::hunt(model, chunk, day, actor, 1);
            if meals > 0 {
                put(
                    t,
                    "game_carcass",
                    Batch {
                        quantity: 1,
                        quality: 50,
                        maker: actor.into(),
                        origin: id.into(),
                        day,
                        ..Default::default()
                    },
                );
                add(&mut t.produced, "game_carcass", 1);
                return Some(json!({"operation":"hunt","product":"game_carcass","quantity":1}));
            }
        }
    }
    None
}
pub(crate) fn valid_person(person: &Value, day: i64) -> bool {
    let Some(p) = person.get("practice") else {
        return true;
    };
    let n = i(&p["lessons"]);
    eligible(person)
        && p["version"] == 1
        && crate::util::whole(&p["lessons"], 1, 6)
        && crate::util::whole(&p["last"], 1, day)
        && crate::util::whole(&p["casts"], 0, day)
        && crate::util::whole(&p["reserve"], 0, 12 + i(&person["magic"]["potential"]) / 5)
        && i(&p["throughput"]) == i(&person["magic"]["potential"]) / 10
        && p["known_spells"]
            == json!(SPELLS
                .iter()
                .take(if n < 3 { 0 } else { (n - 1) as usize })
                .map(|x| x.0)
                .collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rare_gift_needs_study_and_spends_reserve_on_actual_crop() {
        let mut t = Town::default();
        sources::survey(&mut t, &json!({}), "a", &json!(["grassland"]), 1);
        let mut p = json!({"born_day":-9000,"magic":{"latent":true,"potential":70}});
        assert!(train_or_cast(&mut p, &mut t, 21).is_none());
        p["magic"]["potential"] = json!(71);
        for day in [21, 42, 63] {
            train_or_cast(&mut p, &mut t, day).unwrap();
            assert!(valid_person(&p, day));
        }
        add(&mut t.deposits, "flax", -2);
        let event = train_or_cast(&mut p, &mut t, 84).unwrap();
        assert_eq!(event["spell"], "cultivate");
        assert_eq!(count(&t.deposits, "flax"), t.lore.sites["flax"].capacity);
        assert_eq!(t.lore.casts, 1);
        assert_eq!(p["practice"]["reserve"], 19);
        assert!(valid_person(&p, 84));
    }
    #[test]
    fn preservation_delays_perishable_losses() {
        let mut t = Town::default();
        put(
            &mut t,
            "goat_milk",
            Batch {
                day: 1,
                quantity: 3,
                ..Default::default()
            },
        );
        assert!(execute(&mut t, "preserve", 2).is_some());
        weather(&mut t, 29);
        assert_eq!(n(&t, "goat_milk"), 3);
        weather(&mut t, 45);
        assert_eq!(t.lore.spoiled, 3);
        assert_eq!(n(&t, "goat_milk"), 0);
    }
}
