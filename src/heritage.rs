//! One heirloom per settlement. These are historical appraisals, never new
//! inventory or spendable money. A milestone can raise value only once, even
//! if the site repeatedly empties, rebuilds its works, or changes hands.
use crate::util::{array, i, s};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

enum Evidence {
    Foundation,
    Population(i64),
    Work(&'static str),
    Ruin,
    Refounding,
}
use Evidence::*;

// The table bounds both the history length and the maximum premium. Population
// thresholds follow settlement development, with a further large-city milestone.
const MILESTONES: &[(&str, i64, Evidence)] = &[
    ("founded", 0, Foundation),
    ("population_6", 2, Population(6)),
    ("population_12", 4, Population(12)),
    ("population_32", 8, Population(32)),
    ("population_100", 16, Population(100)),
    ("population_320", 32, Population(320)),
    ("first_well", 3, Work("well")),
    ("first_granary", 4, Work("granary")),
    ("first_market", 8, Work("market")),
    ("first_hall", 12, Work("hall")),
    ("first_administration", 20, Work("administration")),
    ("ruined", 25, Ruin),
    ("refounded", 35, Refounding),
];

fn identity(world: &Value, site: &Value) -> Value {
    let graph = &world["regional_graph"];
    let id = format!(
        "{}/artifact/{}/founding",
        s(&graph["world"]),
        s(&site["id"])
    );
    let roll = Sha256::digest(format!("{}:{id}", i(&graph["seed"])));
    let variants = [
        ("seal", "Founders’ Seal", 16),
        ("chalice", "Oath Cup", 18),
        ("bell", "First Bell", 20),
        ("tablet", "Hearth Tablet", 12),
    ];
    let (kind, title, base) = variants[usize::from(roll[0]) % variants.len()];
    let name = format!("The {title} of {}", s(&site["name"]));
    json!({"id":id,"name":name,"kind":kind,"base_value":base,"value":base,"history":[]})
}

fn witnessed(history: &[Value], kind: &str) -> bool {
    history.iter().any(|event| event["kind"] == kind)
}

/// Record first observations. Original foundation and ruin dates survive
/// migration from old saves. Never infer past peak population from capacity.
pub fn update(world: &Value, site: &Value, previous: &Value) -> Value {
    let mut artifact = match array(previous) {
        [] => identity(world, site),
        [a] if a["history"].is_array() => a.clone(),
        _ => return previous.clone(), // leave malformed records for validation
    };
    let day = i(&world["regional_graph"]["simulation_day"]);
    let population = i(&site["population"]);
    let buildings = &world["society"]["works"]["sites"][s(&site["id"])]["buildings"];
    for &(kind, bonus, ref evidence) in MILESTONES {
        let history = array(&artifact["history"]);
        if witnessed(history, kind) {
            continue;
        }
        let observed = match evidence {
            Foundation => i(&site["founding_day"]),
            Population(min) if population >= *min => day,
            Work(key) if buildings[*key]["status"] == "complete" => {
                buildings[*key]["completed"].as_i64().unwrap_or(day)
            }
            Ruin if site["status"] == "ruined" => site["ruin_since_day"].as_i64().unwrap_or(day),
            Refounding
                if witnessed(history, "ruined")
                    && population > 0
                    && !matches!(s(&site["status"]), "abandoned" | "ruined") =>
            {
                day
            }
            _ => continue,
        };
        let mut event = json!({"day":observed,"kind":kind,"bonus":bonus});
        match evidence {
            Population(_) => event["population"] = json!(population),
            Ruin => event["event_id"] = json!(i(&site["ruin_event_id"])),
            _ => {}
        }
        let history = artifact["history"].as_array_mut().unwrap();
        // A legacy save can first reveal a dated public work or ruin after
        // observing later milestones. Preserve insertion order within a day.
        let index = history.partition_point(|e| i(&e["day"]) <= observed);
        history.insert(index, event);
        artifact["value"] = json!(i(&artifact["value"]).saturating_add(bonus));
    }
    Value::Array(vec![artifact])
}

pub fn errors(world: &Value, site: &Value, artifacts: &Value) -> Vec<String> {
    let invalid = |field: &str| vec![format!("{}: invalid artifact {field}", s(&site["id"]))];
    let [a] = array(artifacts) else {
        return invalid("count");
    };
    let expected = identity(world, site);
    for key in ["id", "name", "kind", "base_value"] {
        if a[key] != expected[key] {
            return invalid(key);
        }
    }
    let history = array(&a["history"]);
    if history.is_empty() || history.len() > MILESTONES.len() || history[0]["kind"] != "founded" {
        return invalid("history");
    }
    let mut value = i(&a["base_value"]);
    let mut earliest = i(&site["founding_day"]);
    let today = i(&world["regional_graph"]["simulation_day"]);
    for (index, e) in history.iter().enumerate() {
        let Some((kind, bonus, evidence)) = MILESTONES.iter().find(|m| e["kind"] == m.0) else {
            return invalid("milestone");
        };
        let Some(day) = e["day"].as_i64() else {
            return invalid("day");
        };
        if day < earliest
            || day > today
            || e["bonus"] != *bonus
            || witnessed(&history[..index], kind)
        {
            return invalid("provenance");
        }
        match evidence {
            Foundation if day != earliest => return invalid("foundation"),
            Population(min) if e["population"].as_i64().unwrap_or(0) < *min => {
                return invalid("population")
            }
            Ruin if e["event_id"].as_i64().unwrap_or(-1) < 0 => return invalid("ruin"),
            Refounding if !witnessed(&history[..index], "ruined") => return invalid("refounding"),
            _ => {}
        }
        earliest = day;
        value += bonus;
    }
    if a["value"] != value {
        return invalid("value");
    }
    if update(world, site, artifacts) != *artifacts {
        return invalid("missing milestones");
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Value, Value) {
        let world = json!({"regional_graph":{"world":"test","seed":77,"simulation_day":14}});
        let site = json!({"id":"settlement/4/8","name":"Lake Wood","population":3,"status":"founded","founding_day":7});
        (world, site)
    }

    #[test]
    fn milestones_survive_reload_decline_and_repeated_refounding() {
        let (mut world, mut site) = fixture();
        let start = update(&world, &site, &Value::Null);
        assert_eq!(start[0]["history"][0]["day"], 7);
        assert_eq!(start[0]["base_value"], start[0]["value"]);
        assert_eq!(start, update(&world, &site, &Value::Null));
        let mut neighbor = site.clone();
        neighbor["id"] = json!("settlement/1/2");
        assert_ne!(
            start[0]["id"],
            update(&world, &neighbor, &Value::Null)[0]["id"]
        );
        site["population"] = json!(12);
        world["society"]["works"]["sites"]["settlement/4/8"]["buildings"] =
            json!({"well":{"status":"complete","completed":12},"hall":{"status":"foundation"}});
        let town = update(&world, &site, &start);
        assert_eq!(town[0]["history"][1]["day"], 12);
        assert_eq!(town[0]["value"], i(&start[0]["value"]) + 2 + 4 + 3);
        site["population"] = json!(0);
        site["status"] = json!("abandoned");
        assert_eq!(town, update(&world, &site, &town));
        world["regional_graph"]["simulation_day"] = json!(75);
        site["status"] = json!("ruined");
        site["ruin_event_id"] = json!(312);
        site["ruin_since_day"] = json!(74);
        let ruin = update(&world, &site, &town);
        assert_eq!(ruin[0]["history"][4]["event_id"], 312);
        assert!(errors(&world, &site, &ruin).is_empty());
        let reload = serde_json::from_str(&ruin.to_string()).unwrap();
        site["status"] = json!("founded");
        site["population"] = json!(12);
        let restored = update(&world, &site, &reload);
        assert_eq!(restored[0]["value"], i(&town[0]["value"]) + 25 + 35);
        assert_eq!(restored[0]["name"], start[0]["name"]);
        assert!(errors(&world, &site, &restored).is_empty());
        site["status"] = json!("ruined");
        site["population"] = json!(0);
        assert_eq!(restored, update(&world, &site, &restored));
        site["status"] = json!("founded");
        site["population"] = json!(12);
        assert_eq!(restored, update(&world, &site, &restored));
    }

    #[test]
    fn large_city_preserves_its_peak_after_collapse() {
        let (world, mut site) = fixture();
        site["population"] = json!(320);
        let city = update(&world, &site, &Value::Null);
        assert_eq!(city[0]["value"], i(&city[0]["base_value"]) + 62);
        site["population"] = json!(0);
        site["status"] = json!("ruined");
        site["ruin_since_day"] = json!(14);
        let ruins = update(&world, &site, &city);
        assert_eq!(ruins[0]["value"], i(&city[0]["value"]) + 25);
        assert!(errors(&world, &site, &ruins).is_empty());
        let legacy = update(&world, &site, &Value::Null);
        assert_eq!(legacy[0]["value"], i(&city[0]["base_value"]) + 25);
    }

    #[test]
    fn rejects_duplicate_unearned_and_corrupt_premiums() {
        let (world, mut site) = fixture();
        let initial = update(&world, &site, &Value::Null);
        site["population"] = json!(6);
        assert!(!errors(&world, &site, &initial).is_empty());
        let grown = update(&world, &site, &initial);
        assert!(errors(&world, &site, &grown).is_empty());
        for (key, value) in [("bonus", 500), ("day", 15), ("population", 5)] {
            let mut tampered = grown.clone();
            tampered[0]["history"][1][key] = json!(value);
            assert!(!errors(&world, &site, &tampered).is_empty());
        }
        let mut duplicate = grown.clone();
        duplicate[0]["history"]
            .as_array_mut()
            .unwrap()
            .push(grown[0]["history"][1].clone());
        duplicate[0]["value"] = json!(i(&grown[0]["value"]) + 2);
        assert!(!errors(&world, &site, &duplicate).is_empty());
        let mut inflated = grown;
        inflated[0]["value"] = json!(9999);
        assert!(!errors(&world, &site, &inflated).is_empty());
    }
}
