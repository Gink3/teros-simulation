//! Paid civic relief. The calendar supplies opportunities, never consent.
//! Every debit goes through the same witnessed transaction as manual action.
use super::*;
use crate::government::food_notices;
use crate::util::i;

pub(crate) fn preferences(world: &mut Value) {
    let seed = i(&world["society"]["seed"]);
    if let Some(people) = world["society"]["people"].as_object_mut() {
        for (id, person) in people {
            for (key, base) in [
                ("public_food_give", 3),
                ("public_food_keep", 2),
                ("food_grant_approve", 5),
                ("food_grant_refuse", 1),
                ("food_grant_abstain", 1),
                ("food_grant_notice_tell", 5),
                ("food_grant_notice_withhold", 1),
                ("public_food_accept", 5),
                ("public_food_decline", 1),
            ] {
                if person["weights"].get(key).is_none() {
                    person["weights"][key] = json!(base + crate::geography::roll(seed, id, key, 3));
                }
            }
        }
    }
}

fn quote<T>(value: Result<T, Error>) -> Result<Option<T>, Error> {
    match value {
        Ok(v) => Ok(Some(v)),
        Err(e) if is_refusal(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

fn allowances(w: &Value) -> Result<Vec<Value>, Error> {
    if w["setting_history"]
        .get("municipal_food_grants_model")
        .is_none()
    {
        return Ok(vec![]);
    }
    food_grants::Book::allowances(w).map_err(Error::Grant)
}

pub(crate) fn collect(w: &mut Value) -> Result<(), Error> {
    if !has_food(w) {
        return Ok(());
    }
    let grants = allowances(w)?;
    if grants.is_empty() {
        return Ok(());
    }
    let book = load(w)?;
    for row in grants {
        let grant = s(&row["grant"]["id"]);
        if book.used.get(grant).copied().unwrap_or(0) >= i(&row["grant"]["purpose"]["quantity_cap"])
        {
            continue;
        }
        let polity = s(&row["grant"]["authority"]["polity"]);
        if i(&w["society"]["institutions"]["food_stores"][polity]["food"]) == 0 {
            continue;
        }
        if let Some(notice) = quote(food_notices::prepare(w, grant).map_err(Error::Notice))? {
            food_notices::deliver(w, &notice).map_err(Error::Notice)?;
        }
        if let Some(intent) = quote(delivery::prepare(w, grant, 1))? {
            delivery::receive(w, &intent)?;
        }
    }
    Ok(())
}
fn has_food(w: &Value) -> bool {
    w["society"]["institutions"]["food_stores"]
        .as_object()
        .is_some_and(|p| p.values().any(|v| i(&v["food"]) > 0))
}

fn fund(w: &mut Value, site: &str, authority: &Authority, d: i64) -> Result<(), Error> {
    let t = town(w, site)?;
    if i(&t["food_reserve"]) < i(&t["population"]) * 3 + 2 {
        return Ok(());
    }
    if t.get("founding_charter").is_some() || !array(&t["founder_households"]).is_empty() {
        if let Some(p) = quote(collective::draft(
            w,
            site,
            2,
            3,
            (d + 4).min(authority.term_end),
        ))? {
            for actor in p.owners.adults() {
                if let Some(vote) = quote(collective::prepare_vote(w, &p, &actor.id))? {
                    collective::cast(w, &vote)?;
                }
            }
        }
    } else {
        for actor in crate::residents::available_workers_in_state(
            &w["society"],
            site,
            d,
            "public_food_contribution",
        ) {
            if let Some(intent) = quote(prepare(w, site, &actor, 2, 3))? {
                contribute(w, &intent)?;
                break;
            }
        }
    }
    Ok(())
}

fn offer(w: &mut Value, site: &str, a: &Authority, d: i64) -> Result<(), Error> {
    if a.term_end <= d
        || allowances(w)?
            .iter()
            .any(|r| r["grant"]["authority"]["settlement"] == site)
    {
        return Ok(());
    }
    let t = town(w, site)?;
    // Prefer physically present visitors. No inspection of a family's private stock.
    let mut candidates = Vec::new();
    for (id, p) in w["society"]["people"].as_object().ok_or(Error::Frame)? {
        if p["alive"] != true || d - i(&p["born_day"]) < 16 * 365 {
            continue;
        }
        let location = s(&p["location"]);
        let local = location == site;
        if local && i(&t["food_reserve"]) >= 3 * i(&t["population"]) {
            continue;
        }
        if !local && w["society"]["frontier"]["parties"][location]["chunk"] != t["chunk"] {
            continue;
        }
        candidates.push((
            local,
            crate::geography::roll(d, site, id, 65536),
            id.clone(),
        ));
    }
    candidates.sort();
    for (_, _, id) in candidates {
        let Some(p) = quote(
            food_grants::draft_issue(w, site, &id, 2, (d + 5).min(a.term_end))
                .map_err(Error::Grant),
        )?
        else {
            continue;
        };
        for voter in &a.electorate {
            if let Some(intent) =
                quote(food_grants::prepare_vote(w, &p, &voter.id).map_err(Error::Grant))?
            {
                food_grants::cast(w, &intent).map_err(Error::Grant)?;
            }
        }
        break;
    }
    Ok(())
}

/// Run once after the last settlement has eaten. Never repeat an entered vote.
pub(crate) fn after_meals(w: &mut Value, d: i64) -> Result<(), Error> {
    if d % 7 == 1
        && w["setting_history"]["municipal_food_grants_model"][FIELD]
            .get("collective")
            .is_some()
    {
        for p in load(w)?.collective.ready(d) {
            for actor in p.owners.adults() {
                if let Some(intent) = quote(collective::deposits::prepare(w, &p.id, &actor.id))? {
                    collective::deposits::commit(w, &intent)?;
                    break;
                }
            }
        }
    }
    if d % 7 != 0 && d % 7 != 2 {
        return Ok(());
    }
    let mut sites: Vec<_> = w["society"]["institutions"]["polities"]
        .as_object()
        .into_iter()
        .flat_map(|p| p.values())
        .filter(|p| {
            p["status"] == "active" && matches!(s(&p["template"]), "personal_rule" | "assembly")
        })
        .map(|p| (s(&p["seat"]).to_owned(), s(&p["id"]).to_owned()))
        .collect();
    sites.sort();
    for (site, polity) in sites {
        let held = i(&w["society"]["institutions"]["food_stores"][&polity]["food"]);
        if (d % 7 == 0 && held >= 4) || (d % 7 == 2 && held == 0) {
            continue;
        }
        let Some(a) = quote(food_authority::observe(w, &site).map_err(Error::Authority))? else {
            continue;
        };
        if d % 7 == 0 {
            fund(w, &site, &a, d)?;
        } else {
            offer(w, &site, &a, d)?;
        }
    }
    Ok(())
}
