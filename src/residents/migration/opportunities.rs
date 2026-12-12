//! A report can justify a journey, never a right to occupy a house.
//! Reuse local admissions for unanimous host votes and real capacity on arrival.
use crate::economy::{knowledge, travel};
use crate::residents::reproduction::kinship;
use crate::util::{array, i, s};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) fn route(graph: &Value, policy: &Value, from: &Value, to: &Value) -> Option<Value> {
    if policy["model"] != "metric" {
        return None;
    }
    let path = travel::path(graph, s(&from["id"]), s(&to["id"]), policy);
    if path.len() >= 2 {
        let legs = travel::observations(graph, &path, policy);
        if legs.len() + 1 != path.len() || legs.iter().any(|r| i(&r["condition"]) <= 0) {
            return None;
        }
        let days = legs.iter().map(|r| i(&r["days"])).sum::<i64>();
        return Some(json!({"mode":"road","legs":legs,"days":days}));
    }
    // A neighboring village can also be reached on foot before the first road.
    let adjacent = (i(&from["chunk"][0]) - i(&to["chunk"][0])).abs()
        + (i(&from["chunk"][1]) - i(&to["chunk"][1])).abs()
        == 1;
    if !adjacent {
        return None;
    }
    let metres = travel::distance(
        &json!({"path":[from["chunk"],to["chunk"]]}),
        policy,
        i(&graph["chunk_grid"][1]),
    );
    Some(json!({"mode":"foot","metres":metres,"days":travel::days(metres,0,policy)}))
}

pub(super) fn required(count: i64, days: i64) -> i64 {
    // One spare day for travel fatigue and two days to survey and apply.
    count * (days + 3)
}

pub(super) fn provisions(home: &Value, count: i64) -> i64 {
    let staying = (i(&home["population"]) - count).max(0);
    (count * 14).min((i(&home["food_reserve"]) - staying * 4).max(0))
}

pub(super) fn choice(
    state: &Value,
    graph: &Value,
    party: &Value,
    home: &Value,
    day: i64,
) -> Option<Value> {
    if !crate::households::admissions::enabled(state, graph) || i(&home["population"]) <= 0 {
        return None;
    }
    let roster: Vec<_> = array(&party["household_members"])
        .iter()
        .filter(|p| state["people"][s(p)]["alive"] == true)
        .map(|p| s(p).to_string())
        .collect();
    let count = roster.len() as i64;
    if count == 0 || count > i(&home["population"]) {
        return None;
    }
    // Look only at knowledge held in this household, never at a remote
    // settlement's current stocks, jobs, political weights or household roster.
    let reports: BTreeSet<_> = roster
        .iter()
        .filter_map(|p| state["people"][p]["knowledge"].as_object())
        .flat_map(|book| book.keys())
        .collect();
    let mut best = None;
    let mut highest = 0;
    for site in reports {
        if home["id"] == *site {
            continue;
        }
        let r = knowledge::for_members(state, &roster, site, day);
        let notice = &r["work_notice"];
        if r["occupied"] != true
            || r["housing_status"] != "space"
            || !matches!(s(&r["food_status"]), "adequate" | "surplus")
            || i(&notice["beds"]) < count
            || !notice.is_object()
        {
            continue;
        }
        let host = s(&notice["host_id"]);
        if host.is_empty() || roster.iter().any(|p| p == host) {
            continue;
        }
        let Some(destination) = crate::util::find(&graph["sites"], site) else {
            continue;
        };
        if destination["kind"] != "settlement" {
            continue;
        }
        let Some(quote) = route(
            graph,
            &state["commerce"]["travel_policy"],
            home,
            destination,
        ) else {
            continue;
        };
        let days = i(&quote["days"]);
        if days > 11 || day + days - i(&r["observed_day"]) > 30 {
            continue;
        }
        let cost = required(count, days);
        if provisions(home, count) + i(&party["food"]) < cost {
            continue;
        }
        let family = roster
            .iter()
            .any(|p| kinship(state, p, host)["close_relative"] == true);
        let cohort = !s(&party["arrival_group"]).is_empty()
            && party["arrival_group"] == notice["arrival_group"];
        let skill = s(&notice["skill"]);
        let worker = roster.iter().find(|p| {
            let person = &state["people"][*p];
            day - i(&person["born_day"]) >= 16 * 365
                && i(&person["weights"]["work"]) > 0
                && i(&person["skills"][skill]) > 0
        });
        let matching = worker.is_some() && notice["work_available"] == true;
        let pressed = !super::pressure(home).is_empty();
        let housing = i(&home["housing_capacity"]) - i(&home["population"]);
        // Do not induce perpetual swaps between two comparable healthy towns.
        let improves = (r["food_status"] == "surplus"
            && i(&home["food_reserve"]) < i(&home["population"]) * 14)
            || (housing <= 0 && i(&notice["beds"]) > count)
            || i(&r["condition_band"]) >= i(&home["condition"]) + 20;
        if !pressed && !(improves && (family || cohort || matching)) {
            continue;
        }
        let score = if family {
            40
        } else if cohort {
            20
        } else {
            0
        } + if matching { 20 } else { 0 }
            + if pressed { 25 } else { 0 }
            + if r["food_status"] == "surplus" { 10 } else { 0 }
            + i(&r["condition_band"]) / 10
            - days * 2;
        if score <= highest {
            continue;
        }
        highest = score;
        best = Some(
            json!({"model":"reported_host_v1","site":site,"target":destination["chunk"],"information":r,
            "relationship":if family{"kin"}else if cohort{"co-arrival"}else{"reported host"},
            "reason":if family{"join relatives"}else if matching{"seek reported work"}else if cohort{"rejoin co-arrivals"}else{"seek food security"},
            "prospective_worker":if matching{worker}else{None},"route":quote,"required_food":cost,"score":score,
            "admission":"requires independent host consent and capacity on arrival"}),
        );
    }
    best
}
