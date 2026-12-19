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

// The immutable generation owns all stocks, positions and labor claims.
// Only the displayed shift changes while a player waits in one sector.
pub struct Observation {
    zones: Value,
    // Keep daytime labels only while they are hidden by another shift.
    duties: [Vec<Value>; 2],
    shifts: Vec<Value>,
}

fn override_labels(rows: &mut [Value], key: &str, old: &mut Vec<Value>, label: Option<&str>) {
    if let Some(text) = label {
        let save = old.is_empty();
        for row in rows {
            if save {
                old.push(row[key].take());
            }
            row[key] = json!(text);
        }
    } else {
        for (row, original) in rows.iter_mut().zip(old.drain(..)) {
            row[key] = original;
        }
    }
}

fn civilian_label(hour: i64) -> Option<&'static str> {
    match hour {
        6..=16 => None,
        17..=20 => Some("socializing"),
        _ => Some("sleeping"),
    }
}

impl Observation {
    pub fn new(world: &Value, [x, y]: [i64; 2]) -> crate::Result<Self> {
        let grid = &world["regional_plan"]["chunk_grid"];
        let width = i(&grid[0]);
        if width < 2 || !(0..width).contains(&x) || !(0..i(&grid[1])).contains(&y) {
            return Err("Invalid live sector".into());
        }
        Ok(collect(world, (x, y), width, None))
    }

    pub fn matches(&self, [x, y]: [i64; 2]) -> bool {
        let center = &self.zones["center"];
        i(&center[0]) == x && i(&center[1]) == y
    }

    pub fn at(&mut self, clock: i64) -> &Value {
        let hour = clock.rem_euclid(crate::DAY) / 3600;
        let previous = i(&self.zones["hour"]);
        if hour != previous {
            let local = civilian_label(hour);
            if local != civilian_label(previous) {
                for (key, originals) in ["active", "nearby"].into_iter().zip(&mut self.duties) {
                    override_labels(
                        self.zones[key].as_array_mut().unwrap(),
                        "activity",
                        originals,
                        local,
                    );
                }
            }
            let on_shift = |h| (6..18).contains(&h);
            if on_shift(hour) != on_shift(previous) {
                override_labels(
                    self.zones["region"].as_array_mut().unwrap(),
                    "shift",
                    &mut self.shifts,
                    (!on_shift(hour)).then_some("off shift"),
                );
            }
            self.zones["hour"] = json!(hour);
        }
        &self.zones
    }
}

pub fn project(w: &Value, save: &Value, page: &mut Value) {
    let width = i(&page["atlas"]["grid"][0]);
    if width < 2 {
        return;
    }
    let center = focus(page, save, width);
    let mut report = collect(w, center, width, Some(&mut page["settlements"]));
    report.at(i(&save["clock_state"]["seconds"]));
    page["atlas"]["live_zones"] = report.zones;
}

// Build once at the start of the day shift. Pulse-only observations have
// no settlements to patch and need no resident assignment lookup table.
fn collect(w: &Value, center: (i64, i64), width: i64, towns: Option<&mut Value>) -> Observation {
    let day = i(&w["regional_graph"]["simulation_day"]);
    let society = &w["society"];
    let parties = &society["frontier"]["parties"];
    let mut locations = BTreeMap::new();
    let mut regions = Vec::new();
    let mut distant = [0_i64; 3];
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
            crate::campaign::settlers::members(w, place).len() as i64
        };
        let food = i(&place[if town { "food_reserve" } else { "food" }]);
        if d > 8 {
            distant[0] += 1;
            distant[1] += count;
            distant[2] += i64::from(food < count);
        } else if d > 2 {
            let shift = if food < count {
                "food shortage"
            } else if place["status"] == "camped" {
                "raising camp"
            } else if place["status"] == "searching" {
                "on the road"
            } else if place["overlord"].is_string() {
                "occupied"
            } else {
                "day shift"
            };
            regions.push(json!({"name":place["name"],"chunk":chunk,"population":count,"food":food,"shift":shift}));
        } else {
            locations.insert(id, (place, d, food < count));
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
        if towns.is_some() {
            jobs.insert(id.as_str(), duty);
        }
        let job = if !duty.is_empty() {
            duty
        } else if place["status"] == "searching" {
            "travelling"
        } else if day - i(&p["born_day"]) < 5840 {
            "learning"
        } else if low {
            "seeking provisions"
        } else {
            "household chores"
        };
        let people = if d == 0 { &mut local } else { &mut nearby };
        people.push(json!({"id":id,"name":p["name"],"place":place["name"],"chunk":place["chunk"],"activity":job}));
    }
    for (id, town) in towns.and_then(Value::as_object_mut).into_iter().flatten() {
        if !locations.contains_key(id.as_str()) {
            continue;
        }
        if let Some(rows) = town["adventure"]["residents"].as_array_mut() {
            rows.retain(|row| !deployed.contains(s(&row["id"])));
            for row in rows {
                row["assignment"] = json!(jobs.get(s(&row["id"])).copied().unwrap_or(""));
            }
        }
    }
    let mut zones = json!({"center":[center.0,center.1],"day":day,"hour":6,"distant":distant});
    zones["active"] = Value::Array(local);
    zones["nearby"] = Value::Array(nearby);
    zones["region"] = Value::Array(regions);
    travelers::project(w, center, width, &mut zones);
    wildlife::project(w, center, width, &mut zones);
    Observation {
        zones,
        duties: Default::default(),
        shifts: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_sector_preserves_assignments_across_shift_changes() {
        let w = json!({"regional_plan":{"chunk_grid":[24,16]},
            "regional_graph":{"simulation_day":20,"sites":[
                {"kind":"settlement","id":"a","name":"Ash","population":1,"chunk":[0,1],"food_reserve":2},
                {"kind":"settlement","id":"b","name":"Bay","population":1,"chunk":[1,1]}]},
            "society":{"frontier":{"parties":{
                "h":{"id":"h","name":"Hill","status":"camped","chunk":[4,1],"household_members":["q","dead","moved"],"food":1}}},
            "people":{"p":{"name":"Len","alive":true,"location":"a","born_day":-7000},
                "moved":{"name":"Ray","alive":true,"location":"b","born_day":-9000},
                "q":{"name":"May","alive":true,"location":"h","born_day":-7000},
                "dead":{"alive":false,"location":"h"}},
            "labor":{"day":20,"actions":{"timber":{"location":"a","kind":"settlement_timber"}},"claims":{"p":"timber"}}}});
        let mut cached = Observation::new(&w, [0, 1]).unwrap();
        assert!(cached.matches([0, 1]));
        assert!(!cached.matches([1, 1]));
        for hour in [6, 12, 17, 18, 20, 22, 0, 5, 6, 23, 17, 8] {
            let report = cached.at(hour * 3600 + 30);
            let expected = civilian_label(hour);
            assert_eq!(
                report["active"][0]["activity"],
                expected.unwrap_or("settlement_timber")
            );
            assert_eq!(
                report["nearby"][0]["activity"],
                expected.unwrap_or("seeking provisions")
            );
            assert_eq!(report["region"][0]["population"], 1);
            assert_eq!(
                report["region"][0]["shift"],
                if (6..18).contains(&hour) {
                    "raising camp"
                } else {
                    "off shift"
                }
            );
            assert_eq!(report["hour"], hour);
        }
    }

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
