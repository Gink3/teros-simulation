//! Subday activity for a live expedition. Daily decisions, hunger, goods and
//! labor still have exactly one owner. Interpolate shifts from this day's
//! claims instead of running extra economy turns when a sector is promoted.
//! These derived activities can be reconstructed after a daemon restart.
mod travelers;
pub(crate) mod wildlife;
use crate::util::{array, i, s};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

fn focus(page: &Value, save: &Value, width: i64) -> (i64, i64) {
    let origin = &page["settlements"][s(&page["start"])]["window"]["origin"];
    let active = s(&save["playable_region"]["campaign"]["ow"]["wild"]["active"]);
    let (dx, dy) = active
        .split_once(',')
        .and_then(|(x, y)| Some((x.parse::<i32>().ok()?, y.parse::<i32>().ok()?)))
        .unwrap_or_default();
    (
        (i(&origin[0]) / 128 + dx as i64).rem_euclid(width),
        i(&origin[1]) / 128 + dy as i64,
    )
}

fn distance(center: (i64, i64), chunk: &Value, width: i64) -> i64 {
    let dx = (i(&chunk[0]) - center.0).rem_euclid(width);
    dx.min(width - dx).max((i(&chunk[1]) - center.1).abs())
}

// Local movement is handled by the game. Nearby activity is sampled on
// whole hours, regional household needs every six hours, distant towns daily.
fn activity<'a>(hour: i64, child: bool, duty: &'a str, stock_low: bool, moving: bool) -> &'a str {
    match hour {
        6..=16 if moving => "travelling",
        6..=16 if !duty.is_empty() => duty,
        6..=16 if child => "learning",
        6..=16 if stock_low => "seeking provisions",
        6..=16 => "household chores",
        17..=20 => "socializing",
        _ => "sleeping",
    }
}

pub fn project(w: &Value, save: &Value, page: &mut Value) {
    let width = i(&page["atlas"]["grid"][0]);
    if width < 2 {
        return;
    }
    let center = focus(page, save, width);
    let day = i(&w["regional_graph"]["simulation_day"]);
    let seconds = i(&save["clock_state"]["seconds"]).rem_euclid(crate::DAY);
    let hour = seconds / 3600;
    let society = &w["society"];
    let parties = &society["frontier"]["parties"];
    let mut locations = BTreeMap::new();
    let mut regions = Vec::new();
    let mut distant = [0_i64; 3];
    let mut near_towns = BTreeSet::new();
    for place in array(&w["regional_graph"]["sites"])
        .iter()
        .filter(|t| t["kind"] == "settlement")
        .chain(
            parties
                .as_object()
                .into_iter()
                .flat_map(|p| p.values())
                .filter(|p| matches!(s(&p["status"]), "camped" | "searching")),
        )
    {
        let town = place["kind"] == "settlement";
        let id = s(&place["id"]);
        let chunk = &place["chunk"];
        let d = distance(center, chunk, width);
        let count = if town {
            i(&place["population"])
        } else {
            array(&place["household_members"]).len() as i64
        };
        let food = i(&place[if town { "food_reserve" } else { "food" }]);
        if d > 8 {
            distant[0] += 1;
            distant[1] += count;
            distant[2] += i64::from(food < count);
        } else if d > 2 {
            let shift = match hour / 6 {
                1 | 2 if food < count => "food shortage",
                1 | 2 if place["status"] == "camped" => "raising camp",
                1 | 2 if place["status"] == "searching" => "on the road",
                1 | 2 if place["overlord"].is_string() => "occupied",
                1 | 2 => "day shift",
                _ => "off shift",
            };
            regions.push(json!({"name":place["name"],"chunk":chunk,"population":count,"food":food,"shift":shift}));
        } else {
            locations.insert(id, (place, d, food < count));
            if town {
                near_towns.insert(id);
            }
        }
    }
    // A deployed person has one location, even when their civil address is
    // still a nearby town. Hired companions are simulated by the player.
    let mut deployed = BTreeSet::new();
    for army in w["regional_armies"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        deployed.extend(array(&army["workers"]).iter().map(s));
    }
    deployed.insert(s(&society["adventuring"]));
    deployed.extend(array(&society["adventuring"]).iter().map(s));
    let labor = &society["labor"];
    let mut local = Vec::new();
    let mut nearby = Vec::new();
    let mut jobs = BTreeMap::new();
    for (id, p) in society["people"].as_object().into_iter().flatten() {
        let Some(&(place, d, low)) = locations.get(s(&p["location"])) else {
            continue;
        };
        if p["alive"] != true || deployed.contains(id.as_str()) {
            continue;
        }
        let work = &labor["actions"][s(&labor["claims"][id])];
        let duty = if labor["day"] == day && work["location"] == p["location"] {
            s(&work["kind"])
        } else {
            ""
        };
        jobs.insert(id.as_str(), duty);
        let job = activity(
            hour,
            day - i(&p["born_day"]) < 5840,
            duty,
            low,
            place["status"] == "searching",
        );
        let people = if d == 0 { &mut local } else { &mut nearby };
        people.push(json!({"id":id,"name":p["name"],"place":place["name"],"chunk":place["chunk"],"activity":job}));
    }
    for (id, town) in page["settlements"].as_object_mut().into_iter().flatten() {
        if !near_towns.contains(id.as_str()) {
            continue;
        }
        if let Some(rows) = town["adventure"]["residents"].as_array_mut() {
            rows.retain(|row| !deployed.contains(s(&row["id"])));
            for row in rows {
                row["assignment"] = json!(jobs.get(s(&row["id"])).copied().unwrap_or(""));
            }
        }
    }
    page["atlas"]["live_zones"] = json!({"center":[center.0,center.1],"day":day,"hour":hour,
        "active":local,"nearby":nearby,"region":regions,"distant":distant});
    travelers::project(w, center, width, &mut page["atlas"]["live_zones"]);
    wildlife::project(w, center, width, &mut page["atlas"]["live_zones"]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sectors_promote_once_and_only_active_labor_is_assigned() {
        let w = json!({"regional_graph":{"simulation_day":20,"sites":[
            {"kind":"settlement","id":"a","name":"Ash","population":3,"chunk":[0,1],"food_reserve":12},
            {"kind":"settlement","id":"b","name":"Bay","population":1,"chunk":[23,1]},
            {"kind":"settlement","id":"c","name":"Elm","population":9,"chunk":[8,1]},
            {"kind":"settlement","id":"d","name":"Hill","population":3,"chunk":[9,1]}]},
            "regional_armies":{"a":{"workers":["deployed"]}},
            "society":{"adventuring":"friend",
            "people":{"p":{"name":"Len","alive":true,"location":"a","born_day":-7000},
            "deployed":{"name":"Art","alive":true,"location":"a"},
            "friend":{"name":"May","alive":true,"location":"a"},
            "q":{"name":"Ray","alive":true,"location":"b","born_day":-9000}},
            "labor":{"day":20,"actions":{"timber":{"location":"a","kind":"settlement_timber"}},"claims":{"p":"timber"}}}});
        let mut page = json!({"atlas":{"grid":[24,16]},"start":"a","settlements":{"a":{"window":{"origin":[0,128]},"adventure":{"residents":[{"id":"p"},{"id":"friend"},{"id":"deployed"}]}}}});
        let mut save = json!({"clock_state":{"seconds":28800}});
        project(&w, &save, &mut page);
        let live = &page["atlas"]["live_zones"];
        assert_eq!(array(&live["active"]).len(), 1);
        assert_eq!(live["active"][0]["activity"], "settlement_timber");
        assert_eq!(live["nearby"][0]["activity"], "seeking provisions");
        assert_eq!(live["region"][0]["name"], "Elm");
        assert_eq!(live["distant"], json!([1, 3, 1]));
        assert_eq!(
            page["settlements"]["a"]["adventure"]["residents"],
            json!([{"id":"p","assignment":"settlement_timber"}])
        );
        save["playable_region"]["campaign"]["ow"]["wild"]["active"] = json!("-1,0");
        save["clock_state"]["seconds"] = json!(82000);
        project(&w, &save, &mut page);
        let live = &page["atlas"]["live_zones"];
        assert_eq!(live["center"], json!([23, 1]));
        assert_eq!(live["active"][0]["id"], "q");
        assert_eq!(live["nearby"][0]["activity"], "sleeping");
        assert_eq!(live["distant"], json!([2, 12, 2]));
    }
}
