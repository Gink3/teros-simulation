//! District summaries are views of the regional industry ledger. Only the
//! simulator's funded exchange can move a batch between settlement stocks.
use super::*;

// Allow at least one worker per four remaining mouths, and a reserve builder.
// Deployed, sick or previously assigned workers cannot count towards either.
pub(crate) fn can_spare(state: &Value, site: &Value, party: &Value, day: i64) -> bool {
    let available =
        crate::residents::available_workers_in_state(state, s(&site["id"]), day, "artisan_work");
    let leaving = array(&party["household_members"]);
    let remain = available
        .iter()
        .filter(|id| !leaving.iter().any(|p| p == id.as_str()))
        .count();
    let mouths = i(&site["population"]) - leaving.len() as i64;
    remain as i64 >= (mouths + 3) / 4 + 1 && remain * 2 >= available.len()
}

fn active(t: &Value, index: usize) -> bool {
    matches!(s(&t["status"]), "stable" | "growing")
        && i(&t["food_reserve"]) >= 7 * i(&t["population"])
        && i(&t["population"]) >= 8 * (1 + index as i64)
}

fn rows(town: &Value) -> impl Iterator<Item = &Value> {
    town.get("district")
        .into_iter()
        .chain(array(&town["extensions"]))
}

pub(crate) fn trade(w: &mut Value, book: &mut Value, event: &Value) -> Result<()> {
    let id = s(&event["site"]);
    let t = site(w, id).ok_or("Unknown market")?;
    let product = s(&event["product"]);
    let amount = i(&event["payment"]);
    let day = i(&w["regional_graph"]["simulation_day"]);
    let h = owner(w, id);
    if h.is_empty()
        || i(&w["society"]["commerce"]["wallets"][&h]["coins"]) < amount
        || !crate::util::whole(&event["payment"], -10000, 10000)
        || !rows(&w["industry"][id])
            .enumerate()
            .any(|(index, d)| d["product"] == product && d["works"] == 2 && active(t, index))
    {
        return Err("District closed or out of funds".into());
    }
    crate::industry::districts::trade(w, id, product, day, s(&event["item"]), amount)?;
    transfer(w, book, id, amount)
}

pub(crate) fn project(w: &Value, atlas: &mut Value) {
    let mut districts = json!({});
    let markets: BTreeSet<_> = array(&w["regional_graph"]["roads"])
        .iter()
        .filter(|r| i(&r["condition"]) > 0)
        .flat_map(|r| [s(&r["from"]), s(&r["to"])])
        .collect();
    for (id, town) in w["industry"].as_object().into_iter().flatten() {
        if town.get("district").is_none() {
            continue;
        }
        let Some(t) = site(w, id) else { continue };
        let h = owner(w, id);
        let map = &w["settlement_layouts"]["sites"][id]["map"];
        let mut works = array(&map["buildings"])
            .iter()
            .filter(|b| s(&b["building"]).starts_with("works_") && b["stage"] == "complete");
        let common = array(&map["plots"])
            .iter()
            .find(|p| p["kind"] == "well")
            .map(|p| json!([p["bounds"][0], p["bounds"][1]]))
            .unwrap_or(json!([64, 64]));
        let mut projected = Vec::new();
        for (index, d) in rows(town).enumerate() {
            let product = s(&d["product"]);
            let worker = &w["society"]["people"][s(&d["worker"])];
            let mut row = d.clone();
            row["active"] = json!(active(t, index));
            row["anchor"] = works
                .next()
                .map(|b| b["entrance"].clone())
                .unwrap_or_else(|| common.clone());
            row["name"] = json!(s(&worker["name"]));
            let lot = &town["stock"][product];
            row["stock"] = json!(i(&lot["quantity"]));
            row["exports"] = json!(i(&town["exports"][product]));
            row["price"] = json!(i(&town["prices"][product]));
            row["market"] =
                json!(row["works"] == 2 && row["active"] == true && markets.contains(id.as_str()));
            if !h.is_empty() && row["works"] == 2 && row["active"] == true {
                if let Some((item, price)) = crate::industry::districts::supply(product) {
                    row["trade"] = json!({"input":item,"bid":price,"demand":(4-i(&town["stock"][item]["quantity"])).max(0),"quality":i(&lot["quality"]),"materials":lot["materials"],"effects":lot["effects"]});
                }
            }
            projected.push(row);
        }
        let mut primary = projected.remove(0);
        if !projected.is_empty() {
            primary["extensions"] = json!(projected);
        }
        districts[id] = primary;
    }
    if districts.as_object().is_some_and(|rows| !rows.is_empty()) {
        atlas["districts"] = districts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workers_are_reserved_for_subsistence_before_expansion() {
        let mut state = json!({"people":{}});
        for n in 0..6 {
            state["people"][format!("p{n}")] =
                json!({"alive":true,"location":"home","born_day":-9000});
        }
        let t = json!({"id":"home","population":12});
        assert!(can_spare(
            &state,
            &t,
            &json!({"household_members":["p0","p1"]}),
            5
        ));
        assert!(!can_spare(
            &state,
            &t,
            &json!({"household_members":["p0","p1","p2"]}),
            5
        ));
    }
}
