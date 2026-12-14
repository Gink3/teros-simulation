//! Site-wide improvements use the existing path network and facades. They
//! never claim another housing lot or obstruct an entrance.
use super::*;

pub(super) fn decorate(world: &Value, site: &Value, bundle: &mut Value) {
    if i(&site["population"]) == 0 || matches!(s(&site["status"]), "abandoned" | "ruined") {
        return;
    }
    let id = s(&site["id"]);
    let state = &world["society"];
    let has = |kind| crate::residents::works::has(state, id, kind);
    if !["inn", "paving", "windows", "statue", "plaque"]
        .iter()
        .any(|k| has(k))
    {
        return;
    }
    let mut details = vec![];
    let mut service = Value::Null;
    for b in array(&bundle["buildings"]) {
        if b["stage"] != "complete" {
            continue;
        }
        let r = &b["bounds"];
        let (x, y, w, h) = (i(&r[0]), i(&r[1]), i(&r[2]), i(&r[3]));
        if has("windows") {
            for col in [x + 1, x + w - 2] {
                let point = json!([col, y + h - 1]);
                if point != b["entrance"] {
                    details.push(json!({"kind":"window","point":point,"building":b["building"]}));
                }
            }
        }
        if b["building"] == "works_inn" && has("inn") {
            let owner = s(&state["works"]["sites"][id]["buildings"]["inn"]["proprietor"]);
            let day = i(&bundle["day"]);
            if let Some(person) = crate::residents::members_in_state(state, id)
                .into_iter()
                .filter(|pid| day - i(&state["people"][pid]["born_day"]) >= 16 * 365)
                .max_by_key(|pid| (pid == owner, i(&state["people"][pid]["skills"]["cooking"])))
            {
                let p = &state["people"][&person];
                service = json!({"person":person,"name":p["name"],"race":p["race_id"].as_str().unwrap_or("human"),"door":b["entrance"],"building":"works_inn"});
            }
        }
    }
    let center = &bundle["window"]["arrival"];
    let mut common = vec![];
    for (y, row) in array(&bundle["physical"]["rows"]).iter().enumerate() {
        for (x, code) in s(row).bytes().enumerate() {
            if code != b'6' {
                continue;
            }
            let d = (i(&center[0]) - x as i64).abs() + (i(&center[1]) - y as i64).abs();
            if d >= 2 {
                common.push((d, x, y));
            }
        }
    }
    common.sort_unstable();
    for (kind, (_, x, y)) in ["plaque", "statue"]
        .into_iter()
        .filter(|k| has(k))
        .zip(common)
    {
        let work = &state["works"]["sites"][id]["buildings"][kind];
        let artist = &state["people"][s(&work["builder"])]["name"];
        details.push(json!({"kind":kind,"point":[x,y],"maker":artist,"day":work["completed"]}));
    }
    bundle["civic"] = json!({"paved":has("paving"),"details":details,"inn":service});
}
