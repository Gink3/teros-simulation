//! Dated resident observations of settlement conditions.
use serde_json::{json, Value};

const LIMIT: usize = 64;
const FRESH_DAYS: i64 = 30;
fn i(v: &Value) -> i64 {
    crate::util::i(v)
}
fn s(v: &Value) -> &str {
    crate::util::s(v)
}

pub fn facts(site: &Value, observer: &Value, day: i64, method: &str) -> Value {
    let population = i(&site["population"]);
    let food = i(&site["food_reserve"]);
    let perishable =
        site.get("food_ecology").is_some() || site.get("food_decay_remainder").is_some();
    let (surplus, adequate) = if perishable { (30, 7) } else { (120, 30) };
    json!({"site_id":s(&site["id"]),"site_name":s(&site["name"]),"observed_day":day,"observer_id":s(&observer["id"]),"observer_name":s(&observer["name"]),"method":method,"status":s(&site["status"]),"occupied":population>0||!s(&site["occupant_group"]).is_empty(),"food_status":if population>0&&food>=population*surplus{"surplus"}else if population>0&&food>=population*adequate{"adequate"}else{"scarce"},"housing_status":if population<i(&site["housing_capacity"]){"space"}else{"full"},"condition_band":(i(&site["condition"])/10)*10,"controller":site.get("controller").cloned().unwrap_or(json!(""))})
}

/// Occupational evidence comes from observed activity and recent production,
/// not a promise of wages. Retain the named contact and the observation date
/// so the household can later distinguish a lead from an approved admission.
pub(crate) fn attach_work(state: &Value, site: &Value, day: i64, report: &mut Value) {
    if site["food_ecology"]["living"] != true || report["occupied"] != true {
        return;
    }
    let id = s(&site["id"]);
    let hosts = crate::households::admissions::hosts(state, id, day);
    let Some((household, host)) = hosts.as_object().and_then(|h| h.iter().next()) else {
        return;
    };
    let local = &state["sites"][id];
    let unfinished = crate::util::array(&local["connections"]["projects"])
        .iter()
        .find(|r| r["status"] == "active");
    let (activity, skill, available) = if let Some(project) = unfinished {
        if i(&project["escrow"]) < i(&project["cost"]) {
            ("road timber", "woodcutting", true)
        } else {
            ("road construction", "building", true)
        }
    } else if crate::util::array(&local["farming"]["plots"])
        .iter()
        .any(|p| matches!(s(&p["phase"]), "growing" | "ripe"))
    {
        ("field work", "foraging", true)
    } else if site["food_ecology"]["fisheries"] == true
        && i(&site["forage_stock"]) > i(&site["population"]) * 4
    {
        ("fishing", "foraging", true)
    } else {
        ("general labor", "building", false)
    };
    report["work_notice"] = json!({
        "activity":activity,"skill":skill,"work_available":available,
        "host_id":host,"host_name":state["people"][s(host)]["name"],"household":household,
        "arrival_group":state["frontier"]["parties"][household]["arrival_group"],
        "beds":(i(&site["housing_capacity"])-i(&site["population"])).max(0)
    });
}

pub fn learn(person: &mut Value, report: &Value, day: i64, sender: &str) {
    if !person["knowledge"].is_object() {
        person["knowledge"] = json!({});
    }
    let key = s(&report["site_id"]).to_owned();
    if i(&person["knowledge"][&key]["observed_day"]) > i(&report["observed_day"]) {
        return;
    }
    let mut copy = report.clone();
    copy["learned_day"] = json!(day);
    copy["sender_id"] = json!(sender);
    person["knowledge"][&key] = copy;
    while person["knowledge"].as_object().map_or(0, |m| m.len()) > LIMIT {
        let oldest = person["knowledge"]
            .as_object()
            .unwrap()
            .iter()
            .min_by(|(ka, a), (kb, b)| {
                i(&a["observed_day"])
                    .cmp(&i(&b["observed_day"]))
                    .then_with(|| ka.cmp(kb))
            })
            .map(|(k, _)| k.clone());
        if let Some(id) = oldest {
            person["knowledge"].as_object_mut().unwrap().remove(&id);
        } else {
            break;
        }
    }
}

pub fn report_for(state: &Value, location: &str, site: &str, day: i64) -> Value {
    let Some(people) = state["people"].as_object() else {
        return json!({});
    };
    let mut members = people
        .iter()
        .filter(|(_, p)| p["alive"] == true && s(&p["location"]) == location)
        .map(|(id, _)| id.clone())
        .collect::<Vec<_>>();
    members.sort();
    for_members(state, &members, site, day)
}

/// Return the newest still-fresh report held by one of the supplied named
/// people, recording which person supplied the chosen report.
pub fn for_members(state: &Value, members: &[String], site: &str, day: i64) -> Value {
    let Some(people) = state["people"].as_object() else {
        return json!({});
    };
    let mut best: Option<(i64, String, Value)> = None;
    for id in members {
        let Some(p) = people.get(id) else { continue };
        if p["alive"] != true {
            continue;
        }
        let r = &p["knowledge"][site];
        let observed = i(&r["observed_day"]);
        if r.is_null() || observed > day || day - observed > FRESH_DAYS {
            continue;
        }
        if best.as_ref().map_or(true, |(d, _, _)| observed > *d) {
            best = Some((observed, id.clone(), r.clone()));
        }
    }
    if let Some((_, id, mut report)) = best {
        report["holder_id"] = json!(id);
        report
    } else {
        json!({})
    }
}

pub fn validate(state: &Value, graph: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let day = i(&graph["simulation_day"]);
    if let Some(people) = state["people"].as_object() {
        for p in people.values() {
            let knowledge = &p["knowledge"];
            if knowledge.is_null() {
                continue;
            }
            if !knowledge.is_object() || knowledge.as_object().unwrap().len() > LIMIT {
                return vec!["Invalid resident knowledge".into()];
            }
            for (key, r) in knowledge.as_object().unwrap() {
                if let Some(notice) = r.get("work_notice") {
                    let host = &state["people"][s(&notice["host_id"])];
                    if !host.is_object()
                        || host["name"] != notice["host_name"]
                        || !crate::util::whole(&notice["beds"], 0, 1_000_000)
                        || !notice["work_available"].is_boolean()
                        || !matches!(s(&notice["skill"]), "woodcutting" | "building" | "foraging")
                        || !notice["activity"].is_string()
                        || !notice["household"].is_string()
                    {
                        errors.push("Invalid local work notice".into());
                        break;
                    }
                }
                if !r.is_object()
                    || s(&r["site_id"]) != key
                    || [
                        "site_name",
                        "observer_id",
                        "observer_name",
                        "method",
                        "status",
                        "occupied",
                        "food_status",
                        "condition_band",
                        "controller",
                        "observed_day",
                        "learned_day",
                        "sender_id",
                    ]
                    .iter()
                    .any(|k| r.get(k).is_none())
                    || state["people"].get(s(&r["observer_id"])).is_none()
                    || i(&r["observed_day"]) < 0
                    || i(&r["observed_day"]) > day
                    || i(&r["learned_day"]) < i(&r["observed_day"])
                    || i(&r["learned_day"]) > day
                {
                    errors.push("Invalid resident observation identity".into());
                    break;
                }
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn facts_capture_food_and_housing_bands() {
        let site = json!({"id":"s","name":"North","population":4,"food_reserve":120,"housing_capacity":6,"status":"stable","condition":67,"controller":"c"});
        let p = facts(&site, &json!({"id":"p","name":"Ada"}), 10, "local_scout");
        assert_eq!(p["food_status"], "adequate");
        assert_eq!(p["housing_status"], "space");
        assert_eq!(p["condition_band"], 60);
    }
    #[test]
    fn learning_is_newest_wins_and_bounded() {
        let mut person = json!({});
        let report = json!({"site_id":"s","observed_day":5});
        learn(&mut person, &report, 6, "");
        let older = json!({"site_id":"s","observed_day":4});
        learn(&mut person, &older, 7, "");
        assert_eq!(person["knowledge"]["s"]["observed_day"], 5);
    }

    #[test]
    fn for_members_selects_newest_fresh_report_from_named_roster() {
        let state = json!({"people":{
            "a":{"alive":true,"location":"elsewhere","knowledge":{"target":{"site_id":"target","observed_day":4}}},
            "b":{"alive":true,"location":"elsewhere","knowledge":{"target":{"site_id":"target","observed_day":9}}},
            "c":{"alive":false,"knowledge":{"target":{"site_id":"target","observed_day":10}}}
        }});
        assert_eq!(
            for_members(&state, &["a".into(), "b".into(), "c".into()], "target", 10),
            json!({"site_id":"target","observed_day":9,"holder_id":"b"})
        );
        assert_eq!(for_members(&state, &["a".into()], "target", 35), json!({}));
    }
}
