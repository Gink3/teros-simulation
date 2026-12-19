//! Live notice boards. Only accepted contracts enter the simulation ledger.
//! One slot per town and need prevents a growing history on long campaigns.
use super::*;

const KINDS: [&str; 3] = ["relief", "timber", "bounty"];
fn goods(kind: &str) -> &'static [&'static str] {
    match kind {
        "relief" => &[
            "guild:bread",
            "guild:flatbread",
            "guild:biscuit",
            "guild:trail_stew",
            "guild:pemmican",
            "teros:cooked_meat",
        ],
        "timber" => &["guild:board", "teros:plank", "teros:timber", "guild:beam"],
        _ => &[],
    }
}

fn needed(w: &Value, v: &Value, kind: &str) -> bool {
    let pop = i(&v["population"]);
    pop > 0
        && match kind {
            "timber" => i(&w["society"]["sites"][s(&v["id"])]["timber"]) < 1,
            "relief" => i(&v["food_reserve"]) < pop * 3,
            "bounty" => true,
            _ => false,
        }
}

fn offer(
    w: &Value,
    book: &Value,
    id: &str,
    kind: &str,
    giver: &str,
    landmarks: &Value,
) -> Option<Value> {
    let day = i(&w["regional_graph"]["simulation_day"]);
    let old = &book["requests"][format!("{kind}@{id}")];
    let v = site(w, id)?;
    let reward = if kind == "bounty" { 6 } else { 3 };
    if giver.is_empty()
        || !needed(w, v, kind)
        || old.is_object() && (old.get("closed").is_none() || day < i(&old["closed"]) + 3)
        || i(&w["society"]["commerce"]["wallets"][owner(w, id)]["coins"]) < reward
    {
        return None;
    }
    let mut row = json!({"site":id,"town":v["name"],"giver":giver,"kind":kind,"due":day+7,"state":"offered","reward":reward,"goods":goods(kind)});
    row["title"] = match kind {
        "timber" => json!("Deliver one board, plank, timber or beam"),
        "relief" => json!("Deliver one prepared ration"),
        _ => {
            let (sector, poi) = landmarks
                .as_object()?
                .iter()
                .find(|(_, p)| p["town"] == id && !array(&p["host"]["members"]).is_empty())?;
            row["sector"] = json!(sector);
            row["targets"] = poi["host"]["members"].clone();
            json!(format!(
                "Break the occupation at {} ({sector})",
                s(&poi["name"])
            ))
        }
    };
    Some(row)
}

pub fn project(w: &Value, page: &mut Value) {
    // Borrow disjoint parts of the page. An offer can contain an entire
    // occupation roster, so avoid copying the generated rows a second time.
    let mut book = page["campaign"].take();
    for (id, p) in page["settlements"].as_object().into_iter().flatten() {
        let giver = s(&p["adventure"]["residents"][0]["name"]);
        for kind in KINDS {
            if let Some(row) = offer(
                w,
                &w["adventure"],
                id,
                kind,
                giver,
                &page["atlas"]["landmarks"],
            ) {
                book["requests"][format!("{kind}@{id}")] = row;
            }
        }
    }
    page["campaign"] = book;
}

// Only members of the original occupation count. Replacements do not reset
// progress, and a militia victory without player participation pays nothing.
fn progress(w: &Value, row: &Value, ow: &Value) -> &'static str {
    let id = s(&row["site"]);
    let kind = s(&row["kind"]);
    if !site(w, id).is_some_and(|v| needed(w, v, kind)) {
        return "resolved";
    }
    if kind != "bounty" {
        return "active";
    }
    let host = &w["landmark_hosts"][s(&row["sector"])];
    let mut credited = false;
    for target in array(&row["targets"]) {
        if ow["poi_defeats"][s(target)] == row["sector"] {
            credited = true;
        } else if host.is_null() || array(&host["members"]).contains(target) {
            return "active";
        }
    }
    if credited {
        "ready"
    } else {
        "resolved"
    }
}

pub(super) fn refresh(w: &mut Value, day: i64) {
    if !w["adventure"]["requests"].is_object() {
        return;
    }
    let mut rows = w["adventure"]["requests"].take();
    for row in rows.as_object_mut().unwrap().values_mut() {
        if row.get("closed").is_some() {
            continue;
        }
        let state = if day > i(&row["due"]) {
            "expired"
        } else {
            progress(w, row, &w["adventure"]["ow"])
        };
        if matches!(state, "expired" | "resolved") {
            row["closed"] = json!(day);
        }
        row["state"] = json!(state);
    }
    w["adventure"]["requests"] = rows;
}

pub(super) fn act(
    w: &mut Value,
    book: &mut Value,
    event: &Value,
    ow: &Value,
    landmarks: &mut Option<Value>,
) -> Result<()> {
    let day = i(&w["regional_graph"]["simulation_day"]);
    let id = s(&event["site"]);
    let kind = s(&event["kind"]);
    let key = format!("{kind}@{id}");
    if !KINDS.contains(&kind) || site(w, id).is_none() {
        return Err("Unknown request".into());
    }
    if event["op"] == "accept" {
        // Occupations only change when the whole expedition settles.
        // A batch accepting several contracts needs one terrain projection.
        if kind == "bounty" && landmarks.is_none() {
            *landmarks = Some(atlas::index(w)?["landmarks"].take());
        }
        let giver = crate::residents::members_in_state(&w["society"], id)
            .into_iter()
            .find_map(|pid| {
                let p = &w["society"]["people"][pid];
                (p["alive"] == true && day - i(&p["born_day"]) >= 16 * 365).then(|| s(&p["name"]))
            })
            .unwrap_or_default();
        let mut row = offer(
            w,
            book,
            id,
            kind,
            giver,
            landmarks.as_ref().unwrap_or(&Value::Null),
        )
        .ok_or("Request no longer available")?;
        if row["sector"] != event["sector"] {
            return Err("Occupation changed".into());
        }
        row["state"] = json!("active");
        book["requests"][key] = row;
        return Ok(());
    }
    let row = &book["requests"][&key];
    if event["op"] != "claim"
        || row.get("closed").is_some()
        || day > i(&row["due"])
        || row["site"] != id
        || row["kind"] != kind
        || row["sector"] != event["sector"]
        || (if kind == "bounty" {
            progress(w, row, ow) != "ready"
        } else {
            progress(w, row, ow) != "active" || !goods(kind).contains(&s(&event["item"]))
        })
    {
        return Err("Request is not payable".into());
    }
    transfer(w, book, id, i(&row["reward"]))?;
    book["requests"][&key]["state"] = json!("paid");
    book["requests"][&key]["closed"] = json!(day);
    // Apply the handoff in sequence. Later events (e.g. building a
    // storehouse) may consume the delivered material in this same batch.
    // The caller publishes only after the entire draft passes validation.
    match s(&event["kind"]) {
        "timber" => {
            let stock = &mut w["society"]["sites"][id]["timber"];
            *stock = json!(i(stock) + 1);
        }
        "relief" => {
            let v = crate::util::find_mut(&mut w["regional_graph"]["sites"], id).unwrap();
            for key in ["food_reserve", "ledger_received"] {
                v[key] = json!(i(&v[key]) + 1)
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> Value {
        json!({"regional_graph":{"world":"demo","simulation_day":32,"sites":[
            {"id":"s","name":"Town","kind":"settlement","population":1,"food_reserve":1}]},
            "society":{"sites":{"s":{"timber":0}},"frontier":{"parties":{"p":{"status":"established","settlement_id":"s"}}},
            "people":{"j":{"name":"Jory","location":"s","alive":true,"born_day":-7000}},
            "commerce":{"wallets":{"p":{"location":"s","coins":9}}}}})
    }

    #[test]
    fn projection_delivery_and_replay() {
        let mut w = world();
        let mut p = json!({"settlements":{"s":{"adventure":{"residents":[{"name":"Jory"}]}}},"campaign":{}});
        project(&w, &mut p);
        assert_eq!(p["campaign"]["requests"]["timber@s"]["due"], 39);
        assert_eq!(p["campaign"]["requests"]["relief@s"]["state"], "offered");
        let rev = checkpoint(&w);
        let save = json!({"playable_region":{"campaign":{"world":"demo","version":1,"schema":"teros_adventure_v1","ack":0,"revision":rev,
            "events":[{"seq":1,"action":"request","op":"accept","site":"s","kind":"relief"},
                      {"seq":2,"action":"request","op":"claim","site":"s","kind":"relief","item":"guild:bread","reward":99}],
            "trail":{},"batch":"a".repeat(64)}}});
        assert!(apply(&mut w, &save, &rev).unwrap());
        assert!(apply(&mut w, &save, &rev).unwrap());
        assert_eq!(w["adventure"]["requests"]["relief@s"]["state"], "paid");
        assert_eq!(w["society"]["commerce"]["wallets"]["p"]["coins"], 6);
        assert_eq!(w["regional_graph"]["sites"][0]["food_reserve"], 2);
        assert_eq!(w["regional_graph"]["sites"][0]["ledger_received"], 1);
        assert_eq!(w["adventure"]["net"], 3);
    }

    #[test]
    fn handoff_respects_order_and_shortage() {
        let mut w = world();
        let mut b = ledger(&w);
        b["estates"]["s"] = json!({"until":39,"built":false});
        let accept = json!({"op":"accept","site":"s","kind":"timber"});
        let claim = json!({"op":"claim","site":"s","kind":"timber","item":"guild:board"});
        act(&mut w, &mut b, &accept, &Value::Null, &mut None).unwrap();
        w["society"]["sites"]["s"]["timber"] = json!(1);
        assert!(act(&mut w, &mut b, &claim, &Value::Null, &mut None).is_err());
        assert_eq!(b["net"], 0);
        w["society"]["sites"]["s"]["timber"] = json!(0);
        act(&mut w, &mut b, &claim, &Value::Null, &mut None).unwrap();
        action(&mut w, &mut b, &json!({"site":"s","action":"build"})).unwrap();
        assert_eq!(w["society"]["sites"]["s"]["timber"], 0);
        assert_eq!(b["estates"]["s"]["built"], true);
        assert_eq!(b["net"], 1);
    }

    #[test]
    fn reject_invalid_item_and_close_lapsed_or_filled_needs() {
        let mut w = world();
        let mut b = ledger(&w);
        for kind in ["timber", "relief"] {
            act(
                &mut w,
                &mut b,
                &json!({"op":"accept","kind":kind,"site":"s"}),
                &Value::Null,
                &mut None,
            )
            .unwrap();
        }
        assert!(act(
            &mut w,
            &mut b,
            &json!({"op":"claim","kind":"timber","item":"guild:bread","site":"s"}),
            &Value::Null,
            &mut None
        )
        .is_err());
        w["adventure"] = b;
        w["society"]["sites"]["s"]["timber"] = json!(2);
        refresh(&mut w, 39);
        assert_eq!(w["adventure"]["requests"]["timber@s"]["state"], "resolved");
        assert_eq!(w["adventure"]["requests"]["relief@s"]["state"], "active");
        refresh(&mut w, 40);
        assert_eq!(w["adventure"]["requests"]["relief@s"]["state"], "expired");
    }

    #[test]
    fn bounty_needs_player_credit_and_survives_reinforcements() {
        let mut w = world();
        let row = json!({"kind":"bounty","site":"s","targets":["a","b"],"sector":"1,2","reward":6,"due":39});
        let ow = json!({"poi_defeats":{"a":"1,2"}});
        w["landmark_hosts"]["1,2"]["members"] = json!(["b", "c"]);
        assert_eq!(progress(&w, &row, &ow), "active");
        w["landmark_hosts"]["1,2"]["members"] = json!(["c"]);
        assert_eq!(progress(&w, &row, &Value::Null), "resolved");
        assert_eq!(progress(&w, &row, &ow), "ready");
        let mut book = json!({"requests":{"bounty@s":row}});
        let mut claim = json!({"op":"claim","site":"s","kind":"bounty","sector":"4,4"});
        assert!(act(&mut w, &mut book, &claim, &ow, &mut None).is_err());
        claim["sector"] = json!("1,2");
        act(&mut w, &mut book, &claim, &ow, &mut None).unwrap();
        assert!(act(&mut w, &mut book, &claim, &ow, &mut None).is_err());
        assert_eq!(book["net"], 6);
    }
}
