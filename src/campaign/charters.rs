//! One live escort per travelling household. The party travels under the
//! frontier scheduler and the contract follows that leg, never a generated NPC.
use super::*;
const FUND: &str = "charter/escrow";
const LIMIT: usize = 512;
const ESCORT_DISTANCE: i64 = 8;

pub(crate) fn danger(packs: &[Value], target: &Value) -> i64 {
    packs
        .iter()
        .filter(|p| p["chunk"] == *target && i(&p["population"]) > 0)
        .map(|p| i(&p["population"]).min(12) + i(&p["resident_kills"]).min(8))
        .sum::<i64>()
        .min(32)
}
fn key(q: &Value) -> String {
    format!("{},{}", i(&q[0]), i(&q[1]))
}

fn travelling(p: &Value, width: i64) -> bool {
    let a = &p["chunk"];
    let b = &p["travel"]["target"];
    if p["status"] != "searching"
        || i(&p["travel"]["remaining_days"]) < 1
        || array(a).len() != 2
        || array(b).len() != 2
    {
        return false;
    }
    let dx = (i(&a[0]) - i(&b[0])).abs();
    dx.min(width - dx) + (i(&a[1]) - i(&b[1])).abs() == 1
}
fn on_leg(p: &Value, trip: &Value, width: i64) -> bool {
    travelling(p, width)
        && key(&p["chunk"]) == trip["from"]
        && key(&p["travel"]["target"]) == trip["to"]
}
fn aboard(state: &Value, party: &str, pid: &str) -> bool {
    let person = &state["people"][pid];
    person["alive"] == true && person["location"] == party
}

// Wallet accounting treats the reserve like any other purse with no opening
// capital. Ordinary purchases can never spend coins pledged to a traveller.
fn pay(wallets: &mut Value, from: &str, to: Option<&str>, amount: i64) -> Result<()> {
    if amount <= 0
        || i(&wallets[from]["coins"]) < amount
        || to.is_some_and(|id| !wallets[id].is_object())
    {
        return Err("Missing caravan funds".into());
    }
    let w = &mut wallets[from];
    w["spent"] = json!(i(&w["spent"]) + amount);
    w["coins"] = json!(i(&w["coins"]) - amount);
    if let Some(id) = to {
        let w = &mut wallets[id];
        w["received"] = json!(i(&w["received"]) + amount);
        w["coins"] = json!(i(&w["coins"]) + amount);
    }
    Ok(())
}

pub(crate) fn daily(w: &mut Value, day: i64) -> Result<()> {
    let width = i(&w["regional_plan"]["chunk_grid"][0]);
    let state = &w["society"];
    let Some(parties) = state["frontier"]["parties"].as_object() else {
        return Ok(());
    };
    if !state["commerce"]["wallets"].is_object() || width < 2 {
        return Ok(());
    }
    let mut active = state["commerce"]["charters"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let mut refunds = vec![];
    active.retain(|id, t| {
        let same = parties.get(id).is_some_and(|p| on_leg(p, t, width))
            && aboard(state, id, s(&t["leader"]));
        if t["status"] == "open" && (!same || day > i(&t["until"])) {
            refunds.push((id.clone(), i(&t["reward"])));
            t["status"] = json!("expired");
        }
        // Keep the closed record on this leg to prevent daily repeat offers.
        same
    });
    let mut reserves = vec![];
    for (id, p) in parties {
        if active.len() >= LIMIT {
            break;
        }
        if active.contains_key(id) || !travelling(p, width) {
            continue;
        }
        let leader = array(&p["household_members"]).iter().find(|pid| {
            aboard(state, id, s(pid)) && day - i(&state["people"][s(pid)]["born_day"]) >= 16 * 365
        });
        let Some(leader) = leader else {
            continue;
        };
        let to = &p["travel"]["target"];
        let risk = danger(array(&w["infestations"]["packs"]), to);
        let reward = 4 + risk.min(8);
        if i(&state["commerce"]["wallets"][id]["coins"]) < reward {
            continue;
        }
        let from = key(&p["chunk"]);
        let target = key(to);
        let facts = &p["known"][&target];
        let leg = format!("{id}@{day}");
        let until = day + i(&p["travel"]["remaining_days"]) + 2;
        let record = json!({"id":leg,"household":id,"leader":leader,"name":state["people"][s(leader)]["name"],"from":from,"to":target,
            "departed":day,"until":until,"reward":reward,"escort_distance":ESCORT_DISTANCE,"status":"open","danger":risk,
            "water":facts["water"]==true,"yield":i(&facts["food_rate"]),"surveyed":facts.is_object()});
        active.insert(id.to_owned(), record);
        reserves.push((id.clone(), reward));
    }
    if active.is_empty() && state["commerce"].get("charters").is_none() {
        return Ok(());
    }
    let c = &mut w["society"]["commerce"];
    let wallets = &mut c["wallets"];
    if wallets.get(FUND).is_none() {
        wallets[FUND] = json!({"owner":FUND,"location":"frontier","opening":0,"received":0,"spent":0,"coins":0,"source":"reserved escort fees"});
    }
    for (id, n) in refunds {
        pay(wallets, FUND, Some(&id), n)?;
    }
    for (id, n) in reserves {
        pay(wallets, &id, Some(FUND), n)?;
    }
    c["charters"] = Value::Object(active);
    Ok(())
}

pub(crate) fn project(w: &Value, atlas: &mut Value) {
    let mut offers = json!({});
    for t in w["society"]["commerce"]["charters"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if t["status"] == "open" {
            offers[s(&t["id"])] = t.clone();
        }
    }
    if offers.as_object().is_some_and(|o| !o.is_empty()) {
        atlas["charters"] = offers;
    }
}

pub(crate) fn valid(w: &Value) -> bool {
    let state = &w["society"];
    let c = &state["commerce"];
    let mut total = 0;
    let Some(offers) = c.get("charters") else {
        return c["wallets"].get(FUND).is_none();
    };
    let Some(rows) = offers.as_object() else {
        return false;
    };
    let day = i(&w["regional_graph"]["simulation_day"]);
    let partial = w["regional_graph"].get("day_work").is_some();
    let width = i(&w["regional_plan"]["chunk_grid"][0]);
    if rows.len() > LIMIT || c["wallets"][FUND]["opening"] != 0 {
        return false;
    }
    for (id, t) in rows {
        let party = &state["frontier"]["parties"][id];
        if t["id"] != format!("{id}@{}", i(&t["departed"]))
            || t["household"] != *id
            || t.get("escort_distance")
                .is_some_and(|d| *d != ESCORT_DISTANCE)
            || !matches!(s(&t["status"]), "open" | "expired" | "paid")
            || !crate::util::whole(&t["departed"], 0, day)
            || !crate::util::whole(&t["until"], i(&t["departed"]), 2_000_000)
            || !crate::util::whole(&t["danger"], 0, 32)
            || !crate::util::whole(&t["reward"], 4, 12)
            || t["reward"] != 4 + i(&t["danger"]).min(8)
            || !c["wallets"][id].is_object()
            || !party.is_object()
            || (!partial
                && (!on_leg(party, t, width)
                    || !array(&party["household_members"]).contains(&t["leader"])))
            || t["status"] == "open"
                && (day > i(&t["until"]) || !partial && !aboard(state, id, s(&t["leader"])))
        {
            return false;
        }
        if t["status"] == "open" {
            total += i(&t["reward"]);
        }
    }
    c["wallets"][FUND]["coins"] == total
}

// The game owns terrain and pathfinding. Check the reported entry and rally
// coordinates against the leg's distance before releasing the escrow. Older
// charters had no rally requirement and may already be complete offline.
fn crossing(t: &Value, claim: &Value) -> bool {
    let Some(points) = claim.get("crossing") else {
        return t.get("escort_distance").is_none();
    };
    if array(points).len() != 2
        || array(points)
            .iter()
            .any(|p| array(p).len() != 2 || !array(p).iter().all(|v| crate::util::whole(v, 0, 383)))
    {
        return false;
    }
    let [dx, dy] = std::array::from_fn(|n| (i(&points[0][n]) - i(&points[1][n])).abs());
    dx.max(dy) == ESCORT_DISTANCE
}

pub(crate) fn settle(w: &mut Value, book: &mut Value, ow: &Value) -> Result<()> {
    let old = &book["ow"]["escorts"];
    let claims = &ow["escorts"];
    if old == claims {
        return Ok(());
    }
    let claims = claims.as_object().ok_or("Missing escort history")?;
    if claims.len() > 32768
        || old
            .as_object()
            .into_iter()
            .flatten()
            .any(|(id, v)| claims.get(id) != Some(v))
    {
        return Err("Invalid prior escort record".into());
    }
    let mut payouts = vec![];
    let day = i(&w["regional_graph"]["simulation_day"]);
    for (id, v) in claims {
        if old.get(id).is_some() {
            continue;
        }
        let family = s(&v["household"]);
        let t = &w["society"]["commerce"]["charters"][family];
        let p = &w["society"]["frontier"]["parties"][family];
        if t["id"] != *id
            || t["status"] != "open"
            || day > i(&t["until"])
            || t["from"] != v["from"]
            || t["to"] != v["to"]
            || t["leader"] != v["leader"]
            || !crossing(t, v)
            || !crate::util::whole(&v["reward"], i(&t["reward"]), i(&t["reward"]))
            || !on_leg(p, t, i(&w["regional_plan"]["chunk_grid"][0]))
            || !aboard(&w["society"], family, s(&t["leader"]))
        {
            return Err("Unknown, expired or altered escort charter".into());
        }
        payouts.push((family, i(&t["reward"])));
    }
    for (family, n) in payouts {
        let c = &mut w["society"]["commerce"];
        pay(&mut c["wallets"], FUND, None, n)?;
        c["charters"][family]["status"] = json!("paid");
        book["net"] = json!(i(&book["net"]) + n);
        c["campaign_net"] = book["net"].clone();
        let p = &mut w["society"]["frontier"]["parties"][family];
        // An escorted crossing saves fatigue while leaving travel and its
        // meals to the normal named frontier work scheduler.
        p["fatigue"] = json!((i(&p["fatigue"]) - 2).max(0));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> Value {
        json!({"regional_plan":{"chunk_grid":[8,8]},"regional_graph":{"simulation_day":9,"groups":[]},
            "society":{"people":{"p":{"name":"Ada","alive":true,"location":"h","born_day":-7600}},
            "frontier":{"parties":{"h":{"id":"h","chunk":[1,0],"status":"searching","travel":{"target":[2,0],"remaining_days":1},"fatigue":5,"household_members":["p"]}}},
            "commerce":{"version":1,"orders":{},"sequence":0,"opening_coins":10,"wallets":{"h":{"owner":"h","location":"h","coins":10,"opening":10,"spent":0,"received":0,"source":"opening"}}}}})
    }
    #[test]
    fn route_changes_release_the_original_reserve() {
        let mut w = world();
        daily(&mut w, 9).unwrap();
        let mut forged = w.clone();
        forged["society"]["commerce"]["charters"]["h"]["to"] = json!("4,3");
        assert!(!valid(&forged));
        w["society"]["frontier"]["parties"]["h"]["travel"] = json!({});
        w["regional_graph"]["simulation_day"] = json!(10);
        daily(&mut w, 10).unwrap();
        assert!(valid(&w));
        let c = &w["society"]["commerce"];
        assert_eq!(c["wallets"][FUND]["coins"], 0);
        assert_eq!(c["wallets"]["h"]["coins"], 10);
        assert_eq!(c["charters"], json!({}));
    }

    #[test]
    fn tactical_crossing_supports_old_receipts_and_rejects_short_or_forged_legs() {
        let legacy = json!({});
        assert!(crossing(&legacy, &json!({})));
        let t = json!({"escort_distance":8});
        for bad in [
            json!([[12, 12], [14, 12]]),
            json!([[1, 1], [9, -2]]),
            json!([[0, 1], [8, 1.5]]),
            json!([[8], [0]]),
        ] {
            assert!(!crossing(&t, &json!({"crossing":bad})));
        }
        assert!(crossing(&t, &json!({"crossing":[[12,14],[20,6]]})));
    }

    #[test]
    fn reserve_refund_and_pay_exactly_once() {
        let mut w = world();
        daily(&mut w, 9).unwrap();
        daily(&mut w, 9).unwrap();
        assert!(valid(&w));
        assert_eq!(w["society"]["commerce"]["wallets"]["h"]["coins"], 6);
        let mut atlas = json!({});
        project(&w, &mut atlas);
        let mut ow = json!({"escorts":{"h@9":atlas["charters"]["h@9"]}});
        let mut book = json!({"net":0});
        assert!(settle(&mut w, &mut book, &ow).is_err());
        ow["escorts"]["h@9"]["crossing"] = json!([[4, 64], [12, 64]]);
        ow["escorts"]["h@9"]["reward"] = json!(9);
        assert!(settle(&mut w, &mut book, &ow).is_err());
        ow["escorts"]["h@9"]["reward"] = json!(4);
        let mut expired = w.clone();
        daily(&mut expired, 13).unwrap();
        assert_eq!(expired["society"]["commerce"]["wallets"]["h"]["coins"], 10);
        assert!(settle(&mut expired, &mut book, &ow).is_err());
        settle(&mut w, &mut book, &ow).unwrap();
        book["ow"] = ow.clone();
        settle(&mut w, &mut book, &ow).unwrap();
        assert_eq!(book["net"], 4);
        assert_eq!(w["society"]["frontier"]["parties"]["h"]["fatigue"], 3);
        assert!(valid(&w));
        assert!(crate::economy::commerce::validate(&w["society"], &w["regional_graph"]).is_empty());
        assert!(settle(&mut w, &mut book, &json!({})).is_err());
    }
}
