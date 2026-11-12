//! Association-sponsored constitutional amendments with incumbent consent.
use serde_json::{json, Value};

pub const REVIEW_DAYS: i64 = 90;
pub const LIMIT: usize = 128;

pub fn revision(polity: &Value) -> usize {
    crate::util::array(&polity["amendments"]).len()
}

pub fn constitution(polity: &Value) -> Value {
    crate::util::array(&polity["amendments"])
        .last()
        .cloned()
        .unwrap_or_else(|| polity["charter"].clone())
}

pub fn sponsor(
    state: &Value,
    graph: &Value,
    person: &str,
    movement_id: &str,
    site: &str,
    day: i64,
) -> Value {
    sponsor_with_index(state, graph, person, movement_id, site, day, None)
}

pub(super) fn sponsor_with_index(
    state: &Value,
    graph: &Value,
    person: &str,
    movement_id: &str,
    site: &str,
    day: i64,
    index: Option<&super::CitizenIndex>,
) -> Value {
    let movement = &state["organizations"]["movements"][movement_id];
    if movement["status"] != "active" || crate::util::s(&movement["coordinator_id"]) != person {
        return json!({});
    }
    let eligible = super::citizens_for_query(state, graph, site, day, index);
    let mut members = crate::util::array(&movement["members"])
        .iter()
        .filter(|id| {
            eligible.iter().any(|v| v == crate::util::s(id))
                && crate::util::s(&state["people"][crate::util::s(id)]["location"]) == site
        })
        .map(|v| crate::util::s(v).to_owned())
        .collect::<Vec<_>>();
    members.sort();
    if members.len() < 3 || !members.iter().any(|v| v == person) {
        return json!({});
    }
    let mut admissions = json!({});
    for member in &members {
        admissions[member] = movement["admissions"][member].clone();
    }
    let mut result = json!({"id":movement_id,"name":movement["name"],"coordinator_id":person,"members":members,"admissions":admissions,"program":movement["program"],"founded_day":movement["founded_day"],"founding_decision":movement["founding_decision"]});
    // The source includes an actual leadership term only when one exists.
    if let Some(term) = crate::residents::leadership::role_proof(movement) {
        if !term.is_null() && term.as_object().map_or(false, |m| !m.is_empty()) {
            result["coordinator_term"] = term;
        }
    }
    result
}

pub fn proposal(state: &Value, graph: &Value, p: &mut Value, polity: &Value) -> Value {
    proposal_with_index(state, graph, p, polity, None)
}

pub(super) fn proposal_with_index(
    state: &Value,
    graph: &Value,
    p: &mut Value,
    polity: &Value,
    index: Option<&super::CitizenIndex>,
) -> Value {
    let person = crate::util::s(&p["person_id"]);
    let site = crate::util::s(&p["place"]).to_owned();
    let day = crate::util::i(&p["day"]);
    if polity.is_null()
        || !polity.is_object()
        || crate::util::s(&polity["leader_id"]).is_empty()
        || day > crate::util::i(&polity["term_end"])
        || revision(polity) >= LIMIT
        || crate::util::array(&graph["sites"])
            .iter()
            .find(|s| crate::util::s(&s["id"]) == site)
            .map(|s| crate::util::s(&s["controller"]))
            .unwrap_or("")
            != crate::util::s(&polity["id"])
        || day
            - polity
                .get("last_reform_day")
                .map(crate::util::i)
                .unwrap_or(-1_000_000)
                .max(-1_000_000)
            < REVIEW_DAYS
    {
        return json!({});
    }
    let organized = sponsor_with_index(
        state,
        graph,
        person,
        crate::util::s(&p["target"]),
        &site,
        day,
        index,
    );
    if organized.as_object().map_or(0, |m| m.len()) == 0 {
        return json!({});
    }
    p["platform"] = organized["program"].clone();
    let template = if crate::util::i(&p["platform"]["authority"])
        > crate::util::i(&p["platform"]["participation"])
    {
        "personal_rule"
    } else {
        "assembly"
    };
    let economy = json!({"contribution_cap":if crate::util::i(&p["platform"]["redistribution"])>=60 {2}else{1},"ownership":"private_household","budget_rule":"cash_only"});
    if template == crate::util::s(&polity["template"])
        && crate::util::same(&economy, &polity["economy"])
    {
        return json!({});
    }
    p["bill_kind"] = json!("reform");
    p["polity"] = polity["id"].clone();
    p["candidate"] = json!("");
    p["template"] = json!(template);
    p["economy"] = economy;
    p["electorate"] = json!(super::citizens_for_query(state, graph, &site, day, index));
    let size = crate::util::array(&p["electorate"]).len() as i64;
    p["required"] = json!((size * 2 + 2) / 3);
    p["sponsor"] = organized;
    p["prior_revision"] = json!(revision(polity));
    p["prior_template"] = polity["template"].clone();
    p["prior_economy"] = polity["economy"].clone();
    p["incumbent"] = polity["leader_id"].clone();
    p["incumbent_term_end"] = polity["term_end"].clone();
    p["incumbent_selection"] = polity["selection"].clone();
    p["expected_polity"] = polity.clone();
    p.clone()
}

pub fn current(state: &Value, graph: &Value, bill: &Value, day: i64) -> bool {
    current_with_index(state, graph, bill, day, None)
}

pub(super) fn current_with_index(
    state: &Value,
    graph: &Value,
    bill: &Value,
    day: i64,
    index: Option<&super::CitizenIndex>,
) -> bool {
    let polity = crate::government::polity_at(state, crate::util::s(&bill["site"]));
    let controller = crate::util::array(&graph["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == crate::util::s(&bill["site"]))
        .map(|s| crate::util::s(&s["controller"]))
        .unwrap_or("");
    if crate::util::s(&polity["id"]) != crate::util::s(&bill["polity"])
        || controller != crate::util::s(&bill["polity"])
        || crate::util::i(&polity["term_end"]) != crate::util::i(&bill["incumbent_term_end"])
        || day > crate::util::i(&polity["term_end"])
        || polity["leader_id"] != bill["incumbent"]
        || revision(&polity) != crate::util::i(&bill["prior_revision"]) as usize
        || polity["template"] != bill["prior_template"]
        || !crate::util::same(&polity["economy"], &bill["prior_economy"])
    {
        return false;
    }
    let sponsor = sponsor_with_index(
        state,
        graph,
        crate::util::s(&bill["initiator_id"]),
        crate::util::s(&bill["sponsor"]["id"]),
        crate::util::s(&bill["site"]),
        day,
        index,
    );
    sponsor.as_object().map_or(false, |m| !m.is_empty())
        && crate::util::same(&sponsor["program"], &bill["platform"])
}

pub fn response_weights(state: &Value, person: &str, bill: &Value) -> Value {
    let actor = &state["people"][person];
    let preferences = crate::residents::politics::preferences(state, person);
    let fit = crate::residents::organizations::fit(state, person, &bill["platform"]);
    let loss = if bill["prior_template"] == "personal_rule" && bill["template"] == "assembly" {
        40
    } else {
        0
    };
    json!({"accept":actor["weights"].get("reform_accept").map(crate::util::i).unwrap_or(fit+crate::util::i(&preferences["participation"])/2).max(0),"resist":actor["weights"].get("reform_resist").map(crate::util::i).unwrap_or(100-fit+crate::util::i(&preferences["authority"])/2+loss).max(0)})
}

pub fn apply(state: &mut Value, graph: &mut Value, polity_id: &str, bill: &Value) {
    if !state["institutions"]["polities"][polity_id]["amendments"].is_array() {
        state["institutions"]["polities"][polity_id]["amendments"] = json!([]);
    }
    state["institutions"]["polities"][polity_id]["amendments"]
        .as_array_mut()
        .unwrap()
        .push(bill.clone());
    let name = format!(
        "{}{}",
        if bill["template"] == "assembly" {
            "Council of "
        } else {
            "Stewardship of "
        },
        crate::util::s(&state["sites"][crate::util::s(&bill["site"])]["name"])
    );
    state["institutions"]["polities"][polity_id]["template"] = bill["template"].clone();
    state["institutions"]["polities"][polity_id]["economy"] = bill["economy"].clone();
    state["institutions"]["polities"][polity_id]["name"] = json!(name);
    if let Some(f) = graph["factions"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|v| crate::util::s(&v["id"]) == polity_id))
    {
        f["name"] = json!(name);
    }
    state["factions"][polity_id]["name"] = json!(name);
    state["factions"][polity_id]["template"] = bill["template"].clone();
}

pub fn apply_state(state: &mut Value, polity_id: &str, bill: &Value) -> String {
    if !state["institutions"]["polities"][polity_id]["amendments"].is_array() {
        state["institutions"]["polities"][polity_id]["amendments"] = json!([]);
    }
    state["institutions"]["polities"][polity_id]["amendments"]
        .as_array_mut()
        .unwrap()
        .push(bill.clone());
    let name = format!(
        "{}{}",
        if bill["template"] == "assembly" {
            "Council of "
        } else {
            "Stewardship of "
        },
        crate::util::s(&state["sites"][crate::util::s(&bill["site"])]["name"])
    );
    state["institutions"]["polities"][polity_id]["template"] = bill["template"].clone();
    state["institutions"]["polities"][polity_id]["economy"] = bill["economy"].clone();
    state["institutions"]["polities"][polity_id]["name"] = json!(name);
    state["factions"][polity_id]["name"] = json!(name);
    state["factions"][polity_id]["template"] = bill["template"].clone();
    name
}
pub fn apply_graph(graph: &mut Value, polity_id: &str, name: &str) {
    if let Some(f) = graph["factions"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|v| crate::util::s(&v["id"]) == polity_id))
    {
        f["name"] = json!(name);
    }
}

pub fn bill_errors(state: &Value, bill: &Value, day: i64) -> Vec<String> {
    if !bill["sponsor"].is_object()
        || !crate::util::whole(&bill["prior_revision"], 0, LIMIT as i64 - 1)
        || !["assembly", "personal_rule"].contains(&crate::util::s(&bill["prior_template"]))
        || state["people"]
            .get(crate::util::s(&bill["incumbent"]))
            .is_none()
        || !bill["prior_economy"].is_object()
    {
        return vec!["Invalid reform basis".into()];
    }
    let expected_template = if crate::util::i(&bill["platform"]["authority"])
        > crate::util::i(&bill["platform"]["participation"])
    {
        "personal_rule"
    } else {
        "assembly"
    };
    let expected_cap = if crate::util::i(&bill["platform"]["redistribution"]) >= 60 {
        2
    } else {
        1
    };
    if crate::util::s(&bill["template"]) != expected_template
        || crate::util::i(&bill["economy"]["contribution_cap"]) != expected_cap
        || bill["economy"]["ownership"] != "private_household"
        || bill["economy"]["budget_rule"] != "cash_only"
    {
        return vec!["Reform policy contradicts the endorsed program".into()];
    }
    let sponsor = &bill["sponsor"];
    if !sponsor["members"].is_array()
        || crate::util::array(&sponsor["members"]).len() < 3
        || !sponsor["admissions"].is_object()
        || crate::util::s(&sponsor["coordinator_id"]) != crate::util::s(&bill["initiator_id"])
        || !crate::util::same(&sponsor["program"], &bill["platform"])
    {
        return vec!["Invalid organized reform sponsorship".into()];
    }
    let movement = &state["organizations"]["movements"][crate::util::s(&sponsor["id"])];
    if !movement.is_object()
        || movement["status"] != "active"
        || movement["coordinator_id"] != sponsor["coordinator_id"]
        || !crate::util::same(&movement["program"], &sponsor["program"])
        || movement["name"] != sponsor["name"]
        || movement["founded_day"] != sponsor["founded_day"]
        || movement["founding_decision"] != sponsor["founding_decision"]
    {
        return vec!["Reform sponsor has no actual association origin".into()];
    }
    let selection = &bill["incumbent_selection"];
    if !selection.is_object()
        || !crate::households::handover::selection_errors(state, selection, day, 0).is_empty()
        || selection["status"] != "enacted"
        || selection["candidate"] != bill["incumbent"]
        || selection["site"] != bill["site"]
        || !crate::util::whole(
            &bill["incumbent_term_end"],
            crate::util::i(&bill["issued_day"]),
            100_000_000,
        )
        || crate::util::i(&bill["incumbent_term_end"])
            != crate::households::handover::selection_term(selection)
    {
        return vec!["Reform has no valid incumbent office mandate".into()];
    }
    if ["election", "handover", "seizure"].contains(&crate::util::s(&selection["bill_kind"]))
        && selection["polity"] != bill["polity"]
        || selection["bill_kind"] == "charter"
            && crate::util::s(&bill["polity"])
                != format!(
                    "polity/{}",
                    crate::util::s(&selection["id"])
                        .split('/')
                        .last()
                        .unwrap_or("")
                )
    {
        return vec!["Reform incumbent represents another polity".into()];
    }
    if !sponsor["coordinator_term"].is_null() {
        if !crate::residents::leadership::role_at(
            state,
            movement,
            crate::util::s(&sponsor["coordinator_id"]),
            &sponsor["coordinator_term"],
            crate::util::i(&bill["issued_day"]),
        ) {
            return vec!["Reform sponsor lacks its actual coordinator mandate".into()];
        }
    } else if movement["founder_id"] != sponsor["coordinator_id"] {
        return vec!["Reform sponsor lacks its historical office proof".into()];
    }
    let mut seen = std::collections::BTreeSet::new();
    for member in crate::util::array(&sponsor["members"]) {
        let id = crate::util::s(member);
        if !seen.insert(id.to_owned())
            || !crate::util::array(&bill["electorate"])
                .iter()
                .any(|p| crate::util::s(p) == id)
            || !crate::residents::organizations::signature_valid(
                state,
                &sponsor["admissions"][id],
                id,
                0,
                crate::util::i(&bill["issued_day"]),
            )
        {
            return vec!["Reform sponsor lacks real distinct endorsers".into()];
        }
    }
    if !seen.contains(crate::util::s(&bill["initiator_id"])) {
        return vec!["Reform coordinator is not a sponsoring member".into()];
    }
    if bill.get("response").is_some() {
        let response = &bill["response"];
        if crate::util::s(&response["person_id"]) != crate::util::s(&bill["incumbent"])
            || !response["decision"].is_object()
            || response["decision"]["action"] != "institution_respond"
            || response["decision"]["accepted"] != true
            || response["decision"]["id"] != response["decision_id"]
            || response["decision"]["civic_context"]["proposal_id"] != bill["id"]
            || !crate::util::whole(&response["day"], crate::util::i(&bill["issued_day"]), day)
        {
            return vec!["Reform response has no actual incumbent decision".into()];
        }
    } else if ["enacted", "refused"].contains(&crate::util::s(&bill["status"])) {
        return vec!["Reform bypassed the incumbent response".into()];
    }
    Vec::new()
}
