//! Deterministic public projection for Observatory. Bound the working set
//! independently of history length and never duplicate the whole checkpoint.
use serde_json::{json, Value};
use std::collections::BTreeSet;
use teros_simulation::util::{array, i, s};

pub(super) fn summarize(world: &Value, home: &str) -> Value {
    let society = &world["society"];
    let region = &world["regional_graph"];
    let population = society["people"]
        .as_object()
        .into_iter()
        .flat_map(|people| people.values())
        .filter(|p| p["alive"] == true)
        .count();
    let mut sites = Vec::new();
    let mut settlements = 0;
    let mut food = 0;
    for t in array(&region["sites"]) {
        if t["kind"] != "settlement" {
            continue;
        }
        settlements += 1;
        food += i(&t["food_reserve"]);
        let id = s(&t["id"]);
        if sites.len() == 64 {
            if id != home {
                continue;
            }
            sites.pop();
        }
        sites.push(json!({
            "id": id, "name": t["name"], "status": t["status"],
            "population": t["population"], "food": t["food_reserve"],
            "housing": t["housing_capacity"], "timber": society["sites"][id]["timber"]
        }));
    }
    let events: Vec<_> = array(&world["setting_history"]["events"])
        .iter()
        .rev()
        .take(48)
        .map(|e| {
            let data = &e["data"];
            json!({
                "day": i(&e["at"]) / 86400, "kind": e["kind"],
                "subject": data.get("subject_name").unwrap_or(&e["subject"]),
                "actor": data["attribution"]["actor_name"]
            })
        })
        .collect();
    let mut recent = BTreeSet::new();
    if let Some(rows) = society["decisions"].as_object() {
        for (id, row) in rows {
            let key = (i(&row["day"]), id);
            if recent.len() == 256 && recent.first().is_some_and(|first| *first >= key) {
                continue;
            }
            if !s(&row["actor_name"]).is_empty() {
                recent.insert(key);
                if recent.len() > 256 {
                    recent.pop_first();
                }
            }
        }
    }
    let decisions: Vec<_> = recent
        .into_iter()
        .rev()
        .map(|(day, id)| {
            let row = &society["decisions"][id];
            json!({
                "day": day, "actor_id": row["actor_id"], "actor": row["actor_name"],
                "group": row["group_name"], "action": row["action"], "chosen": row["chosen"],
                "options": row["options"], "accepted": row["accepted"], "reason": row["reason"]
            })
        })
        .collect();
    json!({
        "day": region["simulation_day"], "population": population, "food": food,
        "settlements": settlements, "sites": sites, "events": events, "decisions": decisions
    })
}
