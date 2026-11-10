use super::office::*;
use crate::util::{i, s, same};
use serde_json::{json, Value};
pub fn winner(clash: &Value) -> Value {
    if clash["status"] != "resolved" || !clash["result"].is_object() {
        return json!({});
    }
    let side = match s(&clash["result"]["outcome"]) {
        "attacker_advantage" => "attacker",
        "defender_advantage" => "defender",
        _ => return json!({}),
    };
    let command = &clash[side];
    if command["side"] != "challenger"
        || ["leader", "polity", "site"]
            .iter()
            .any(|k| command.get(k).is_none())
    {
        return json!({});
    }
    command.clone()
}
pub fn current(state: &Value, graph: &Value, row: &Value, day: i64) -> bool {
    let polity = &state["institutions"]["polities"][s(&row["polity"])];
    if polity["status"] != "active"
        || polity["leader_id"] != row["incumbent"]
        || day > polity.get("term_end").map(i).unwrap_or(-1)
        || !same(&polity["selection"], &row["prior_selection"])
        || i(&polity["term_end"]) != i(&row["term_end"])
        || polity["amendments"].as_array().map_or(0, |a| a.len()) as i64 != i(&row["revision"])
    {
        return false;
    }
    let Some(town) = site(graph, s(&row["site"])) else {
        return false;
    };
    if town["controller"] != row["polity"]
        || ["abandoned", "ruined"].contains(&s(&town["status"]))
        || i(&town["population"]) < 1
    {
        return false;
    }
    for id in [s(&row["incumbent"]), s(&row["candidate"])] {
        let p = &state["people"][id];
        if p["alive"] != true
            || p["location"] != row["site"]
            || home(state, graph, p) != s(&row["site"])
            || day - i(&p["born_day"]) < 18 * 365
        {
            return false;
        }
    }
    true
}
pub fn selection_depth(state: &Value, selection: &Value) -> usize {
    let mut selection = selection;
    let mut seen = std::collections::BTreeSet::new();
    let mut depth = 0;
    while ["handover", "seizure"].contains(&s(&selection["bill_kind"])) {
        let id = s(&selection["id"]);
        let handover = selection["bill_kind"] == "handover";
        let row = &state[if handover { "handovers" } else { "seizures" }]["records"][id];
        if !seen.insert(id) || !row.is_object() {
            return 1000;
        }
        depth += 1;
        selection = if handover {
            &row["prior_selection"]
        } else {
            &row["basis"]["prior_selection"]
        };
    }
    depth
}
pub fn propose(
    state: &Value,
    graph: &Value,
    kind: &str,
    person: &str,
    target: &str,
    day: i64,
) -> Value {
    if !state["handovers"].is_object() || !["office_yield", "office_accept"].contains(&kind) {
        return json!({});
    }
    let mut p = base(state, graph, person, day, kind);
    if p.as_object().map_or(true, |m| m.is_empty()) {
        return json!({});
    }
    p["kind"] = json!(kind);
    p["target"] = json!(target);
    p["action_id"] = json!(format!(
        "{}/office/{kind}/{person}/{day}",
        s(&state["world"])
    ));
    let root = &state["handovers"];
    let row;
    if kind == "office_yield" {
        let clash = &state["clashes"]["records"][target];
        let command = winner(clash);
        if command.as_object().map_or(true, |m| m.is_empty())
            || day <= i(&clash["day"])
            || day - i(&clash["day"]) > 7
            || ids(&root["records"]).len() >= 128
            || root["records"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .any(|r| {
                    r["clash"] == target
                        || (r["status"] == "offered" && r["polity"] == command["polity"])
                })
        {
            return json!({});
        }
        let polity = &state["institutions"]["polities"][s(&command["polity"])];
        if polity["leader_id"] != person
            || clash["station"]["office"] != person
            || command["leader"] == person
            || p["place"] != command["site"]
            || selection_depth(state, &polity["selection"]) >= 16
        {
            return json!({});
        }
        row = json!({"site":command["site"],"polity":command["polity"],"incumbent":person,"candidate":command["leader"],"prior_selection":polity["selection"],"term_end":i(&polity["term_end"]),"revision":polity["amendments"].as_array().map_or(0,|a|a.len())});
        if !current(state, graph, &row, day) {
            return json!({});
        }
        p["record"] = json!(format!("office-handover/{}", i(&root["sequence"]) + 1));
        p["sequence"] = root["sequence"].clone();
        p["clash"] = json!(target);
    } else {
        row = root["records"][target].clone();
        if row["status"] != "offered"
            || day > i(&row["expires"])
            || row["candidate"] != person
            || !current(state, graph, &row, day)
        {
            return json!({});
        }
        p["record"] = json!(target);
        p["clash"] = row["clash"].clone();
    }
    for k in ["polity", "incumbent", "candidate"] {
        p[k] = row[k].clone();
    }
    p["expected_polity"] = state["institutions"]["polities"][s(&row["polity"])].clone();
    p["basis"] = row;
    p
}
pub fn commit(world: &mut Value, p: &Value) -> Result<Value, String> {
    let kind = s(&p["kind"]);
    let day = i(&p["day"]);
    let fresh = propose(
        &world["society"],
        &world["regional_graph"],
        kind,
        s(&p["person_id"]),
        s(&p["target"]),
        day,
    );
    if fresh.as_object().map_or(true, |m| m.is_empty()) || !same(&fresh, p) {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    if let Err(reason) = crate::actions::claim(world, p) {
        return Ok(json!({"committed":false,"reason":reason}));
    }
    let state = &mut world["society"];
    let signature = signature(
        state,
        p,
        if kind == "office_yield" {
            "yield"
        } else {
            "accept"
        },
    );
    let id = s(&p["record"]);
    let mut row;
    if kind == "office_yield" {
        state["handovers"]["sequence"] = json!(i(&state["handovers"]["sequence"]) + 1);
        row = p["basis"].clone();
        for(k,v)in json!({"id":id,"clash":p["clash"],"issued_day":day,"expires":(day+7).min(i(&row["term_end"])),"closed_day":-1,"status":"offered","offer":signature,"acceptance":{},"ending":{}}).as_object().unwrap(){row[k]=v.clone();}
    } else {
        row = state["handovers"]["records"][id].clone();
        row["acceptance"] = signature;
        row["status"] = json!("enacted");
        row["closed_day"] = json!(day);
        let polity = &mut state["institutions"]["polities"][s(&row["polity"])];
        polity["leader_id"] = row["candidate"].clone();
        polity["selection"] = json!({"bill_kind":"handover","id":id,"polity":row["polity"],"site":row["site"],"candidate":row["candidate"],"status":"enacted","closed_day":day,"term_end":row["term_end"]});
    }
    state["handovers"]["records"][id] = row.clone();
    let data = json!({"handover":row,"previous_name":state["people"][s(&row["incumbent"])]["name"],"candidate_name":state["people"][s(&row["candidate"])]["name"],"office_changed":kind=="office_accept","territorial_control_changed":false,"process":"named incumbent yield and separate claimant acceptance after an actual clash; not a ballot or automatic victory"});
    let result = record(
        world,
        p,
        if kind == "office_yield" {
            "office_handover_offered"
        } else {
            "office_handover_enacted"
        },
        s(&row["polity"]),
        data,
    )?;
    if kind == "office_accept" {
        super::reconcile_government(world, day)?;
    }
    Ok(result)
}
pub fn reconcile(world: &mut Value, id: &str, day: i64) {
    let row = &world["society"]["handovers"]["records"][id];
    if row["status"] != "offered"
        || (day <= i(&row["expires"])
            && current(&world["society"], &world["regional_graph"], row, day))
    {
        return;
    }
    let expired = day > i(&row["expires"]);
    let mut row = row.clone();
    row["status"] = json!(if expired { "expired" } else { "void" });
    row["closed_day"] = json!(day);
    let state = &world["society"];
    row["ending"] = json!({"reason":if expired{"agreement deadline passed"}else{"observed office, constitution, control or resident availability changed"},"leader_id":state["institutions"]["polities"][s(&row["polity"])]["leader_id"],"incumbent_alive":state["people"][s(&row["incumbent"])]["alive"],"candidate_alive":state["people"][s(&row["candidate"])]["alive"],"incumbent_location":state["people"][s(&row["incumbent"])]["location"],"candidate_location":state["people"][s(&row["candidate"])]["location"]});
    let data = json!({"handover":row,"incumbent_name":state["people"][s(&row["incumbent"])]["name"],"candidate_name":state["people"][s(&row["candidate"])]["name"]});
    let chunk = site(&world["regional_graph"], s(&row["site"]))
        .map(|v| v["chunk"].clone())
        .unwrap_or(json!([]));
    world["society"]["handovers"]["records"][id] = row.clone();
    crate::history::record(
        world,
        "government",
        "office_handover_closed",
        s(&row["polity"]),
        data,
        day,
        &format!("decision/{}", s(&row["offer"]["decision_id"])),
        chunk,
    );
}
pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if !world["society"]["handovers"].is_object()
        || world["society"]["institutions"]["autonomous"] != true
        || i(&world["society"]["handovers"]["last_day"]) >= day
    {
        return Ok(());
    }
    for target in ids(&world["society"]["clashes"]["records"]) {
        let command = winner(&world["society"]["clashes"]["records"][&target]);
        let person =
            s(&world["society"]["institutions"]["polities"][s(&command["polity"])]["leader_id"])
                .to_owned();
        let p = propose(
            &world["society"],
            &world["regional_graph"],
            "office_yield",
            &person,
            &target,
            day,
        );
        if p.as_object().is_some_and(|m| !m.is_empty()) {
            commit(world, &p)?;
        }
    }
    for target in ids(&world["society"]["handovers"]["records"]) {
        reconcile(world, &target, day);
        let person = s(&world["society"]["handovers"]["records"][&target]["candidate"]).to_owned();
        let p = propose(
            &world["society"],
            &world["regional_graph"],
            "office_accept",
            &person,
            &target,
            day,
        );
        if p.as_object().is_some_and(|m| !m.is_empty()) {
            commit(world, &p)?;
        }
    }
    world["society"]["handovers"]["last_day"] = json!(day);
    Ok(())
}
pub fn selection_term(v: &Value) -> i64 {
    if ["handover", "seizure"].contains(&s(&v["bill_kind"])) {
        i(&v["term_end"])
    } else {
        i(&v["closed_day"]) + 90
    }
}
pub fn selection_errors(state: &Value, v: &Value, day: i64, depth: usize) -> Vec<String> {
    if !v.is_object() {
        return vec!["Missing office selection".into()];
    }
    if v["bill_kind"] == "seizure" {
        return super::seizure::selection_errors(state, v, day, depth);
    }
    if v["bill_kind"] != "handover" {
        return crate::government::bill_errors(state, v, day);
    }
    if depth >= 16 || v.as_object().map_or(0, |m| m.len()) != 8 {
        return vec!["Invalid non-ballot selection".into()];
    }
    let row = &state["handovers"]["records"][s(&v["id"])];
    if row["status"] != "enacted" {
        return vec!["Office handover lost its actual agreement".into()];
    }
    let errors = record_errors(state, row, day, depth + 1);
    if !errors.is_empty() {
        return errors;
    }
    if v["status"] != "enacted"
        || ["polity", "site", "candidate", "closed_day", "term_end"]
            .iter()
            .any(|k| !same(&v[k], &row[k]))
    {
        return vec!["Office contradicts negotiated selection".into()];
    }
    vec![]
}
fn signature_valid(
    state: &Value,
    v: &Value,
    row: &Value,
    kind: &str,
    person: &str,
    day: i64,
) -> bool {
    let d = &v["decision"];
    let expected = json!({"record":row["id"],"clash":row["clash"],"polity":row["polity"],"site":row["site"],"incumbent":row["incumbent"],"candidate":row["candidate"],"term_end":row["term_end"],"revision":row["revision"],"prior_selection":row["prior_selection"]["id"]});
    v.is_object()
        && v["person_id"] == person
        && v["person_name"] == state["people"][person]["name"]
        && crate::util::whole(
            &v["day"],
            i(&row["issued_day"]),
            day.min(i(&row["expires"])),
        )
        && v["choice"]
            == if kind == "office_yield" {
                "yield"
            } else {
                "accept"
            }
        && d["id"] == v["decision_id"]
        && s(&v["decision_id"])
            == format!(
                "{}/office/{kind}/{person}/{}",
                s(&state["world"]),
                i(&v["day"])
            )
        && d["actor_id"] == person
        && d["actor_name"] == v["person_name"]
        && d["day"] == v["day"]
        && d["action"] == kind
        && d["chosen"] == kind
        && d["accepted"] == true
        && same(&d["member_ids"], &json!([person]))
        && same(&d["labor"]["workers"], &json!([person]))
        && d["labor"]["person_days"] == 1
        && crate::util::whole(&d["options"]["organize"], 1, 1_000_000_000)
        && crate::util::whole(&d["options"]["wait"], 0, 1_000_000)
        && same(&d["handover_context"], &expected)
}
pub fn record_errors(state: &Value, v: &Value, day: i64, depth: usize) -> Vec<String> {
    if !v.is_object()
        || [
            "id",
            "clash",
            "site",
            "polity",
            "incumbent",
            "candidate",
            "prior_selection",
            "term_end",
            "revision",
            "issued_day",
            "expires",
            "closed_day",
            "status",
            "offer",
            "acceptance",
            "ending",
        ]
        .iter()
        .any(|k| v.get(k).is_none())
        || state["people"].get(s(&v["incumbent"])).is_none()
        || state["people"].get(s(&v["candidate"])).is_none()
        || v["incumbent"] == v["candidate"]
        || state["institutions"]["polities"]
            .get(s(&v["polity"]))
            .is_none()
        || v["site"] != state["institutions"]["polities"][s(&v["polity"])]["seat"]
        || !crate::util::whole(&v["issued_day"], 0, day)
        || !crate::util::whole(&v["term_end"], i(&v["issued_day"]), 100_000_000)
        || i(&v["expires"]) != (i(&v["issued_day"]) + 7).min(i(&v["term_end"]))
        || !crate::util::whole(&v["revision"], 0, 128)
        || !crate::util::whole(&v["closed_day"], -1, day)
        || !["offered", "enacted", "void", "expired"].contains(&s(&v["status"]))
        || ((v["status"] == "offered") != (i(&v["closed_day"]) == -1))
    {
        return vec!["Invalid office handover".into()];
    }
    let clash = &state["clashes"]["records"][s(&v["clash"])];
    let command = winner(clash);
    if command["leader"] != v["candidate"]
        || command["polity"] != v["polity"]
        || command["site"] != v["site"]
        || clash["station"]["office"] != v["incumbent"]
        || i(&v["issued_day"]) <= i(&clash["day"])
        || i(&v["issued_day"]) - i(&clash["day"]) > 7
    {
        return vec!["Office transfer lacks its actual prior clash".into()];
    }
    let prior = &v["prior_selection"];
    if !selection_errors(state, prior, day, depth).is_empty()
        || prior["status"] != "enacted"
        || prior["site"] != v["site"]
        || prior["candidate"] != v["incumbent"]
        || selection_term(prior) != i(&v["term_end"])
    {
        return vec!["Handover lost its original office mandate".into()];
    }
    let matching = if prior["bill_kind"] == "charter" {
        format!("polity/{}", s(&prior["id"]).split('/').nth(1).unwrap_or("")) == s(&v["polity"])
    } else {
        prior["polity"] == v["polity"]
    };
    if !matching {
        return vec!["Handover cites another municipality".into()];
    }
    if !signature_valid(
        state,
        &v["offer"],
        v,
        "office_yield",
        s(&v["incumbent"]),
        day,
    ) || v["offer"]["day"] != v["issued_day"]
        || !v["acceptance"].is_object()
        || !v["ending"].is_object()
    {
        return vec!["Handover lacks actual named yield".into()];
    }
    if v["status"] == "enacted" {
        if !signature_valid(
            state,
            &v["acceptance"],
            v,
            "office_accept",
            s(&v["candidate"]),
            day,
        ) || v["acceptance"]["day"] != v["closed_day"]
            || v["ending"].as_object().is_some_and(|m| !m.is_empty())
        {
            return vec!["Office transfer lacks separate actual acceptance".into()];
        }
    } else if v["acceptance"].as_object().is_some_and(|m| !m.is_empty()) {
        return vec!["Unaccepted agreement invented a successor".into()];
    }
    if ["void", "expired"].contains(&s(&v["status"])) {
        if i(&v["closed_day"]) < i(&v["issued_day"])
            || [
                "reason",
                "leader_id",
                "incumbent_alive",
                "candidate_alive",
                "incumbent_location",
                "candidate_location",
            ]
            .iter()
            .any(|k| v["ending"].get(k).is_none())
            || (v["status"] == "expired" && i(&v["closed_day"]) <= i(&v["expires"]))
        {
            return vec!["Invalid observed handover ending".into()];
        }
    } else if v["ending"].as_object().is_some_and(|m| !m.is_empty()) {
        return vec!["Live handover invented an ending".into()];
    }
    vec![]
}
pub fn errors(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let day = i(&world["regional_graph"]["simulation_day"]);
    let Some(root) = state.get("handovers") else {
        return vec![];
    };
    if root.as_object().map_or(0, |m| m.len()) != 6
        || !crate::util::whole(&root["version"], 1, 1)
        || !crate::util::whole(&root["started_day"], 0, day)
        || !crate::util::whole(&root["last_day"], i(&root["started_day"]), day)
        || !crate::util::whole(&root["sequence"], 0, 100_000_000)
        || !root["records"].is_object()
        || ids(&root["records"]).len() > 128
    {
        return vec!["Invalid office handover registry".into()];
    }
    let mut clashes = std::collections::BTreeSet::new();
    let mut active = std::collections::BTreeSet::new();
    for (id, row) in root["records"].as_object().unwrap() {
        let e = record_errors(state, row, day, 0);
        if !e.is_empty() {
            return e;
        }
        if s(&row["id"]) != id
            || !id
                .strip_prefix("office-handover/")
                .and_then(|n| n.parse::<i64>().ok())
                .is_some_and(|n| n > 0 && n <= i(&root["sequence"]))
            || i(&row["issued_day"]) < i(&root["started_day"])
            || !clashes.insert(s(&row["clash"]))
            || (row["status"] == "offered" && !active.insert(s(&row["polity"])))
        {
            return vec!["Duplicate office handover origin or overlapping promises".into()];
        }
    }
    vec![]
}
