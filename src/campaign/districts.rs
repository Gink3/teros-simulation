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

pub(crate) fn project(w: &Value, atlas: &mut Value) {
    let mut districts = json!({});
    for (id, town) in w["industry"].as_object().into_iter().flatten() {
        let Some(d) = town.get("district") else {
            continue;
        };
        let Some(t) = site(w, id) else { continue };
        let product = s(&d["product"]);
        let map = &w["settlement_layouts"]["sites"][id]["map"];
        let anchor = array(&map["buildings"])
            .iter()
            .find(|b| s(&b["building"]).starts_with("works_") && b["stage"] == "complete")
            .map(|b| b["entrance"].clone())
            .or_else(|| {
                array(&map["plots"])
                    .iter()
                    .find(|p| p["kind"] == "well")
                    .map(|p| json!([p["bounds"][0], p["bounds"][1]]))
            })
            .unwrap_or(json!([64, 64]));
        let worker = &w["society"]["people"][s(&d["worker"])];
        let active = matches!(s(&t["status"]), "stable" | "growing")
            && i(&t["food_reserve"]) >= 7 * i(&t["population"])
            && i(&t["population"]) >= 8;
        let mut row = d.clone();
        row["active"] = json!(active);
        row["anchor"] = anchor;
        row["name"] = json!(s(&worker["name"]));
        row["stock"] = json!(i(&town["stock"][product]["quantity"]));
        row["exports"] = json!(i(&town["exports"][product]));
        row["price"] = json!(i(&town["prices"][product]));
        row["market"] = json!(false);
        districts[id] = row;
    }
    for road in array(&w["regional_graph"]["roads"])
        .iter()
        .filter(|r| i(&r["condition"]) > 0)
    {
        for end in ["from", "to"] {
            if let Some(row) = districts.get_mut(s(&road[end])) {
                if row["works"] == 2 && row["active"] == true {
                    row["market"] = json!(true);
                }
            }
        }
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
