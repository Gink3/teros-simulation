use super::{handover, office::*};
use crate::{
    conflict::{clashes, militia},
    util::{i, s, same},
};
use serde_json::{json, Value};
pub fn context(p: &Value) -> Value {
    let mut c = json!({"record":p["record"],"clash":p["clash"],"basis":p["basis"]});
    for key in ["backers", "resisters", "refusal", "unit", "evidence"] {
        if let Some(v) = p.get(key) {
            c[key] = v.clone();
        }
    }
    c
}
pub fn valid_refusal(state: &Value, d: &Value, b: &Value, clash: &str, day: i64) -> bool {
    let c = &d["handover_context"];
    d["options"].is_object()
        && c.is_object()
        && s(&d["id"])
            == format!(
                "{}/office/office_yield/{}/{day}",
                s(&state["world"]),
                s(&b["incumbent"])
            )
        && d["actor_id"] == b["incumbent"]
        && d["actor_name"] == state["people"][s(&b["incumbent"])]["name"]
        && i(&d["day"]) == day
        && d["action"] == "office_yield"
        && d["accepted"] == false
        && d["chosen"] == "wait"
        && d["reason"] == "weighted feasible action versus wait"
        && same(&d["member_ids"], &json!([b["incumbent"]]))
        && c["clash"] == clash
        && [
            "incumbent",
            "candidate",
            "polity",
            "site",
            "term_end",
            "revision",
        ]
        .iter()
        .all(|key| same(&c[key], &b[key]))
        && c["prior_selection"] == b["prior_selection"]["id"]
        && crate::util::whole(&d["options"]["organize"], 0, 1_000_000_000)
        && crate::util::whole(&d["options"]["wait"], 0, 1_000_000)
}
pub fn refusal(state: &Value, b: &Value, clash: &str, day: i64) -> Value {
    let id = format!(
        "{}/office/office_yield/{}/{day}",
        s(&state["world"]),
        s(&b["incumbent"])
    );
    let d = &state["decisions"][&id];
    if valid_refusal(state, d, b, clash, day) {
        d.clone()
    } else {
        json!({})
    }
}
fn commands(clash: &Value) -> (&Value, &Value) {
    if clash["attacker"]["side"] == "challenger" {
        (&clash["attacker"], &clash["defender"])
    } else {
        (&clash["defender"], &clash["attacker"])
    }
}
pub fn propose(
    state: &Value,
    graph: &Value,
    kind: &str,
    person: &str,
    target: &str,
    day: i64,
) -> Value {
    if !state["seizures"].is_object()
        || !["office_seize", "seizure_back", "seizure_resist"].contains(&kind)
    {
        return json!({});
    }
    let mut p = base(state, graph, person, day, kind);
    if p.as_object().map_or(true, |m| m.is_empty()) {
        return json!({});
    }
    p["kind"] = json!(kind);
    p["target"] = json!(target);
    p["action_id"] = json!(format!(
        "{}/seizure/{kind}/{person}/{day}",
        s(&state["world"])
    ));
    if kind == "office_seize" {
        let clash = &state["clashes"]["records"][target];
        let command = handover::winner(clash);
        if command.as_object().map_or(true, |m| m.is_empty())
            || command["leader"] != person
            || p["place"] != command["site"]
            || day <= i(&clash["day"])
            || day - i(&clash["day"]) > 7
            || ids(&state["seizures"]["records"]).len() >= 128
            || state["seizures"]["records"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .any(|r| r["clash"] == target)
            || state["handovers"]["records"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .any(|r| r["clash"] == target && ["offered", "enacted"].contains(&s(&r["status"])))
        {
            return json!({});
        }
        let polity = &state["institutions"]["polities"][s(&command["polity"])];
        if polity["leader_id"] != clash["station"]["office"]
            || polity["leader_id"] == person
            || handover::selection_depth(state, &polity["selection"]) >= 16
        {
            return json!({});
        }
        p["basis"] = json!({"site":command["site"],"polity":command["polity"],"incumbent":polity["leader_id"],"candidate":person,"prior_selection":polity["selection"],"term_end":polity["term_end"],"revision":polity["amendments"].as_array().map_or(0,|a|a.len())});
        if !handover::current(state, graph, &p["basis"], day) {
            return json!({});
        }
        p["refusal"] = refusal(state, &p["basis"], target, day);
        if p["refusal"].as_object().map_or(true, |m| m.is_empty()) {
            return json!({});
        }
        let (back, resist) = commands(clash);
        p["backers"] = clashes::ready(
            state,
            graph,
            &state["militia"]["calls"][s(&back["id"])],
            day,
            "seizure_back",
            person,
        );
        p["resisters"] = clashes::ready(
            state,
            graph,
            &state["militia"]["calls"][s(&resist["id"])],
            day,
            "seizure_resist",
            person,
        );
        if p["backers"].as_object().map_or(true, |m| m.is_empty()) {
            return json!({});
        }
        p["record"] = json!(format!(
            "office-seizure/{}",
            i(&state["seizures"]["sequence"]) + 1
        ));
        p["sequence"] = state["seizures"]["sequence"].clone();
        p["clash"] = json!(target);
    } else {
        let row = &state["seizures"]["records"][target];
        if row["status"] != "open"
            || i(&row["day"]) != day
            || row["site"] != p["place"]
            || row["responses"].get(person).is_some()
            || !handover::current(state, graph, &row["basis"], day)
        {
            return json!({});
        }
        let roster = &row[if kind == "seizure_back" {
            "backers"
        } else {
            "resisters"
        }];
        let units: Vec<_> = ids(roster)
            .into_iter()
            .filter(|id| roster[id]["lease"]["person_id"] == person)
            .collect();
        if units.len() != 1 {
            return json!({});
        }
        let unit = &units[0];
        let call = s(&roster[unit]["lease"]["call"]);
        let evidence = clashes::ready(
            state,
            graph,
            &state["militia"]["calls"][call],
            day,
            kind,
            "",
        );
        if !same(&evidence[unit], &roster[unit]) || !evidence[unit].is_object() {
            return json!({});
        }
        p["evidence"] = evidence[unit].clone();
        p["record"] = json!(target);
        p["clash"] = row["clash"].clone();
        p["basis"] = row["basis"].clone();
        p["unit"] = json!(unit);
    }
    p["expected_polity"] = state["institutions"]["polities"][s(&p["basis"]["polity"])].clone();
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
    let failure = crate::actions::claim(world, p).err();
    if let Some(reason) = failure.as_deref() {
        if reason != "decision_declined" || kind == "office_seize" {
            return Ok(json!({"committed":false,"reason":reason}));
        }
    }
    let state = &mut world["society"];
    let signature = signature(state, p, if failure.is_none() { "act" } else { "decline" });
    let id = s(&p["record"]);
    if kind == "office_seize" {
        state["seizures"]["sequence"] = json!(i(&state["seizures"]["sequence"]) + 1);
        state["seizures"]["records"][id] = json!({"id":id,"day":day,"clash":p["clash"],"site":p["place"],"basis":p["basis"],"backers":p["backers"],"resisters":p["resisters"],"refusal":p["refusal"],"opening":signature,"responses":{},"status":"open","result":{}});
    } else {
        state["seizures"]["records"][id]["responses"][s(&p["person_id"])] =
            json!({"kind":kind,"unit":p["unit"],"evidence":p["evidence"],"signature":signature});
    }
    let row = &state["seizures"]["records"][id];
    let attempt = if kind == "office_seize" {
        row.clone()
    } else {
        json!({"id":id,"response":row["responses"][s(&p["person_id"])]})
    };
    record(
        world,
        p,
        if kind == "office_seize" {
            "office_seizure_opened"
        } else {
            kind
        },
        id,
        json!({"attempt":attempt,"office_changed":false,"process":"actual claimant and separately deciding armed residents"}),
    )
}
pub fn counted(row: &Value, kind: &str) -> Vec<String> {
    ids(&row["responses"])
        .into_iter()
        .filter(|id| {
            row["responses"][id]["kind"] == kind
                && row["responses"][id]["signature"]["choice"] == "act"
        })
        .collect()
}
pub fn outcome(row: &Value) -> &'static str {
    let b = counted(row, "seizure_back").len();
    let r = counted(row, "seizure_resist").len();
    if b == 0 {
        "no_backing"
    } else if b > r {
        "enacted"
    } else {
        "contested"
    }
}
fn authorized(state: &Value, day: i64, action: &str, place: &str, person: &str) -> bool {
    i(&state["labor"]["day"]) == day
        && state["labor"]["claims"][person] == action
        && state["labor"]["actions"][action]["location"] == place
        && same(
            &state["labor"]["actions"][action]["workers"],
            &json!([person]),
        )
}
pub fn resolve(world: &mut Value, id: &str, day: i64) -> Result<bool, String> {
    let state = &world["society"];
    let row = &state["seizures"]["records"][id];
    if row["status"] != "open" || i(&row["day"]) != day {
        return Ok(false);
    }
    let mut row = row.clone();
    let complete =
        ids(&row["responses"]).len() == ids(&row["backers"]).len() + ids(&row["resisters"]).len();
    let place = s(&row["site"]);
    let mut valid = handover::current(state, &world["regional_graph"], &row["basis"], day)
        && authorized(
            state,
            day,
            s(&row["opening"]["decision_id"]),
            place,
            s(&row["basis"]["candidate"]),
        );
    for r in row["responses"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if r["signature"]["choice"] != "act" {
            continue;
        }
        let e = &r["evidence"];
        let person = s(&e["lease"]["person_id"]);
        let call = &state["militia"]["calls"][s(&e["lease"]["call"])];
        if state["people"][person]["alive"] != true
            || s(&state["people"][person]["location"]) != place
            || !militia::current(state, &world["regional_graph"], call, day)
            || militia::allegiance(state, call, person, day) != s(&call["side"])
            || !same(&state["militia"]["records"][s(&r["unit"])], &e["lease"])
            || !same(&state["people"][person]["reproductive"]["food"], &e["meal"])
            || !authorized(state, day, s(&r["signature"]["decision_id"]), place, person)
        {
            valid = false;
        }
    }
    let town = site(&world["regional_graph"], place).ok_or("seizure lost settlement")?;
    if i(&town["food_reserve"]) < i(&town["population"]) {
        valid = false;
    }
    let polity = &state["institutions"]["polities"][s(&row["basis"]["polity"])];
    let status = if valid && complete {
        outcome(&row)
    } else {
        "void"
    };
    row["status"] = json!(status);
    row["result"] = json!({"backing":counted(&row,"seizure_back"),"resisting":counted(&row,"seizure_resist"),"complete":complete,"capacity_valid":valid,"office_before":polity["leader_id"],"office_after":if status=="enacted"{&row["basis"]["candidate"]}else{&polity["leader_id"]},"controller":town.get("controller").cloned().unwrap_or(json!("")),"food":i(&town["food_reserve"]),"population":i(&town["population"])});
    let chunk = town["chunk"].clone();
    let data = json!({"attempt":row,"candidate_name":state["people"][s(&row["basis"]["candidate"])]["name"],"incumbent_name":state["people"][s(&row["basis"]["incumbent"])]["name"],"office_changed":status=="enacted","territorial_control_changed":false,"property_seized":false,"process":"authored local coercion rule: at least one freshly consenting armed backer and strictly more backing than armed resistance; original term retained"});
    if status == "enacted" {
        let p = &mut world["society"]["institutions"]["polities"][s(&row["basis"]["polity"])];
        p["leader_id"] = row["basis"]["candidate"].clone();
        p["selection"] = json!({"bill_kind":"seizure","id":id,"polity":row["basis"]["polity"],"site":row["site"],"candidate":row["basis"]["candidate"],"status":"enacted","closed_day":day,"term_end":row["basis"]["term_end"]});
    }
    world["society"]["seizures"]["records"][id] = row.clone();
    crate::history::record(
        world,
        "government",
        "office_seizure_resolved",
        s(&row["basis"]["polity"]),
        data,
        day,
        &format!("decision/{}", s(&row["opening"]["decision_id"])),
        chunk,
    );
    if status == "enacted" {
        super::reconcile_government(world, day)?;
    }
    Ok(true)
}
pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    if !world["society"]["seizures"].is_object()
        || world["society"]["institutions"]["autonomous"] != true
        || i(&world["society"]["seizures"]["last_day"]) >= day
    {
        return Ok(());
    }
    world["society"]["seizures"]["active_day"] = json!(day);
    for id in ids(&world["society"]["clashes"]["records"]) {
        let command = handover::winner(&world["society"]["clashes"]["records"][&id]);
        let p = propose(
            &world["society"],
            &world["regional_graph"],
            "office_seize",
            s(&command["leader"]),
            &id,
            day,
        );
        if p.as_object().is_some_and(|m| !m.is_empty()) {
            commit(world, &p)?;
        }
    }
    for id in ids(&world["society"]["seizures"]["records"]) {
        let row = &world["society"]["seizures"]["records"][&id];
        if row["status"] != "open" {
            continue;
        }
        let mut people = std::collections::BTreeMap::new();
        for (key, kind) in [("backers", "seizure_back"), ("resisters", "seizure_resist")] {
            for e in row[key].as_object().into_iter().flat_map(|m| m.values()) {
                people.insert(s(&e["lease"]["person_id"]).to_owned(), kind);
            }
        }
        for (person, kind) in people {
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                kind,
                &person,
                &id,
                day,
            );
            if p.as_object().is_some_and(|m| !m.is_empty()) {
                commit(world, &p)?;
            }
        }
        resolve(world, &id, day)?;
    }
    world["society"]["seizures"]["last_day"] = json!(day);
    world["society"]["seizures"]["active_day"] = json!(-1);
    Ok(())
}
fn signature_valid(
    state: &Value,
    sig: &Value,
    row: &Value,
    kind: &str,
    person: &str,
    extra: Value,
) -> bool {
    let d = &sig["decision"];
    let mut expected = json!({"record":row["id"],"clash":row["clash"],"basis":row["basis"]});
    for (k, v) in extra.as_object().into_iter().flat_map(|m| m.iter()) {
        expected[k] = v.clone();
    }
    let act = sig["choice"] == "act";
    sig["person_id"] == person
        && sig["person_name"] == state["people"][person]["name"]
        && sig["day"] == row["day"]
        && ["act", "decline"].contains(&s(&sig["choice"]))
        && s(&sig["decision_id"])
            == format!(
                "{}/seizure/{kind}/{person}/{}",
                s(&state["world"]),
                i(&row["day"])
            )
        && d["id"] == sig["decision_id"]
        && d["action"] == kind
        && d["actor_id"] == person
        && d["actor_name"] == sig["person_name"]
        && d["day"] == row["day"]
        && d["group_id"] == row["site"]
        && d["accepted"] == act
        && s(&d["chosen"]) == if act { kind } else { "wait" }
        && same(&d["member_ids"], &json!([person]))
        && same(&d["seizure_context"], &expected)
        && crate::util::whole(
            &d["options"]["raid"],
            if act { 1 } else { 0 },
            1_000_000_000,
        )
        && crate::util::whole(&d["options"]["wait"], 0, 1_000_000)
        && (!act
            || (same(&d["labor"]["workers"], &json!([person])) && d["labor"]["person_days"] == 1))
}
pub fn record_errors(state: &Value, row: &Value, day: i64, depth: usize) -> Vec<String> {
    let b = &row["basis"];
    if depth > 16
        || row.as_object().map_or(0, |m| m.len()) != 12
        || !crate::util::whole(&row["day"], 0, day)
        || b.as_object().map_or(0, |m| m.len()) != 7
        || !b["site"].is_string()
        || row["site"] != b["site"]
        || state["sites"].get(s(&row["site"])).is_none()
        || state["institutions"]["polities"]
            .get(s(&b["polity"]))
            .is_none()
        || state["people"].get(s(&b["candidate"])).is_none()
        || state["people"].get(s(&b["incumbent"])).is_none()
        || b["candidate"] == b["incumbent"]
        || !crate::util::whole(&b["term_end"], i(&row["day"]), 100_000_000)
        || !crate::util::whole(&b["revision"], 0, 128)
        || !row["backers"].is_object()
        || ids(&row["backers"]).is_empty()
        || ids(&row["backers"]).len() > clashes::CREW
        || !row["resisters"].is_object()
        || ids(&row["resisters"]).len() > clashes::CREW
        || !row["responses"].is_object()
        || !["open", "enacted", "contested", "no_backing", "void"].contains(&s(&row["status"]))
        || !row["result"].is_object()
    {
        return vec!["Invalid office seizure record".into()];
    }
    let clash = &state["clashes"]["records"][s(&row["clash"])];
    let win = handover::winner(clash);
    if win["leader"] != b["candidate"]
        || win["polity"] != b["polity"]
        || win["site"] != row["site"]
        || clash["station"]["office"] != b["incumbent"]
        || i(&row["day"]) <= i(&clash["day"])
        || i(&row["day"]) - i(&clash["day"]) > 7
    {
        return vec!["Seizure lacks actual challenger advantage".into()];
    }
    let prior = &b["prior_selection"];
    if !handover::selection_errors(state, prior, day, depth).is_empty()
        || prior["candidate"] != b["incumbent"]
        || prior["site"] != b["site"]
        || handover::selection_term(prior) != i(&b["term_end"])
        || prior["status"] != "enacted"
    {
        return vec!["Seizure lost original finite office mandate".into()];
    }
    if (prior["bill_kind"] == "charter"
        && format!("polity/{}", s(&prior["id"]).split('/').nth(1).unwrap_or("")) != s(&b["polity"]))
        || (prior["bill_kind"] != "charter" && prior["polity"] != b["polity"])
    {
        return vec!["Seizure cites another municipality".into()];
    }
    if !valid_refusal(state, &row["refusal"], b, s(&row["clash"]), i(&row["day"]))
        || !signature_valid(
            state,
            &row["opening"],
            row,
            "office_seize",
            s(&b["candidate"]),
            json!({"backers":row["backers"],"resisters":row["resisters"],"refusal":row["refusal"]}),
        )
        || row["opening"]["choice"] != "act"
    {
        return vec!["Seizure lacks actual refusal or claimant decision".into()];
    }
    let (back, resist) = commands(clash);
    let mut people = std::collections::BTreeSet::new();
    for (key, call, kind) in [
        ("backers", back, "seizure_back"),
        ("resisters", resist, "seizure_resist"),
    ] {
        for unit in ids(&row[key]) {
            let e = &row[key][&unit];
            let lease = &e["lease"];
            let person = s(&lease["person_id"]);
            let history_day = i(&row["day"]);
            if state["people"].get(person).is_none()
                || person == s(&b["candidate"])
                || !people.insert(person)
                || lease["id"] != unit
                || lease["call"] != call["id"]
                || lease["site"] != row["site"]
                || lease["status"] != "enlisted"
                || e["name"] != state["people"][person]["name"]
                || e["location"] != row["site"]
                || e["alive"] != true
                || !crate::util::whole(
                    &lease["until_day"],
                    history_day,
                    history_day + militia::LEASE_DAYS,
                )
                || lease["tool"]["axe"] != 1
                || i(&lease["tool"]["uses"]) < 1
                || !lease["duties"].as_array().is_some_and(|a| !a.is_empty())
                || i(&e["meal"]["day"]) != history_day - 1
                || e["meal"]["score"] != 100
                || !e["vigor"].as_array().is_some_and(|a| {
                    a.len() == 2 && a.iter().all(|v| crate::util::whole(v, 0, 100))
                })
                || !crate::util::whole(&e["combat"], 0, 1_000_000)
            {
                return vec!["Seizure invented armed capacity or allegiance".into()];
            }
            if let Some(response) = row["responses"].get(person) {
                if response.as_object().map_or(0, |m| m.len()) != 4
                    || response["kind"] != kind
                    || response["unit"] != unit
                    || !same(&response["evidence"], e)
                    || !signature_valid(
                        state,
                        &response["signature"],
                        row,
                        kind,
                        person,
                        json!({"unit":unit,"evidence":e}),
                    )
                {
                    return vec!["Seizure lost actual personal backing or resistance".into()];
                }
            }
        }
    }
    if ids(&row["responses"])
        .iter()
        .any(|id| !people.contains(id.as_str()))
    {
        return vec!["Seizure used unobserved fighters".into()];
    }
    let r = &row["result"];
    if row["status"] == "open" {
        if !ids(r).is_empty() {
            return vec!["Unresolved seizure invented outcome".into()];
        }
    } else {
        let complete = ids(&row["responses"]).len() == people.len();
        let valid = r["capacity_valid"] == true;
        let status = if complete && valid {
            outcome(row)
        } else {
            "void"
        };
        if ids(r).len() != 9
            || !r["complete"].is_boolean()
            || !r["capacity_valid"].is_boolean()
            || r["complete"] != complete
            || !same(&r["backing"], &json!(counted(row, "seizure_back")))
            || !same(&r["resisting"], &json!(counted(row, "seizure_resist")))
            || row["status"] != status
            || !r["office_before"].is_string()
            || !r["controller"].is_string()
            || !crate::util::whole(&r["food"], 0, 100_000_000)
            || !crate::util::whole(&r["population"], 0, 100_000)
            || !same(
                &r["office_after"],
                if status == "enacted" {
                    &b["candidate"]
                } else {
                    &r["office_before"]
                },
            )
            || (valid
                && (r["office_before"] != b["incumbent"]
                    || r["controller"] != b["polity"]
                    || i(&r["food"]) < i(&r["population"])))
        {
            return vec!["Seizure outcome contradicts individual choices or authority".into()];
        }
    }
    vec![]
}
pub fn selection_errors(state: &Value, v: &Value, day: i64, depth: usize) -> Vec<String> {
    if depth >= 16 || ids(v).len() != 8 {
        return vec!["Invalid coercive selection".into()];
    }
    let row = &state["seizures"]["records"][s(&v["id"])];
    if row["status"] != "enacted" {
        return vec!["Office seizure lost actual backing".into()];
    }
    let e = record_errors(state, row, day, depth + 1);
    if !e.is_empty() {
        return e;
    }
    if v["status"] != "enacted"
        || v["polity"] != row["basis"]["polity"]
        || v["site"] != row["site"]
        || v["candidate"] != row["basis"]["candidate"]
        || v["closed_day"] != row["day"]
        || v["term_end"] != row["basis"]["term_end"]
    {
        return vec!["Office contradicts coercive selection".into()];
    }
    vec![]
}
pub fn errors(world: &Value) -> Vec<String> {
    let state = &world["society"];
    let day = i(&world["regional_graph"]["simulation_day"]);
    let Some(root) = state.get("seizures") else {
        return vec![];
    };
    if ids(root).len() != 7
        || !crate::util::whole(&root["version"], 1, 1)
        || !crate::util::whole(&root["started_day"], 0, day)
        || !crate::util::whole(&root["last_day"], i(&root["started_day"]), day)
        || !crate::util::whole(&root["sequence"], 0, 128)
        || !root["records"].is_object()
        || ids(&root["records"]).len() > 128
    {
        return vec!["Invalid coercive succession registry".into()];
    }
    let mut used = std::collections::BTreeSet::new();
    let mut workdays = std::collections::BTreeSet::new();
    let mut paid = std::collections::BTreeMap::new();
    for id in ids(&root["records"]) {
        let row = &root["records"][&id];
        let e = record_errors(state, row, day, 0);
        if !e.is_empty() {
            return e;
        }
        if row["id"] != id
            || !id
                .strip_prefix("office-seizure/")
                .and_then(|n| n.parse::<i64>().ok())
                .is_some_and(|n| n > 0 && n <= i(&root["sequence"]))
            || i(&row["day"]) < i(&root["started_day"])
            || !used.insert(s(&row["clash"]))
        {
            return vec!["Duplicated takeover origin".into()];
        }
        let signatures = std::iter::once(&row["opening"]).chain(
            row["responses"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .map(|r| &r["signature"]),
        );
        for sig in signatures {
            if sig["choice"] != "act" {
                continue;
            }
            let person = s(&sig["person_id"]);
            let action = s(&sig["decision_id"]);
            let d = i(&row["day"]);
            if !workdays.insert((person, d)) {
                return vec!["Seizure duplicated personal workday".into()];
            }
            paid.insert(action, d);
            if i(&state["labor"]["day"]) == d
                && (!authorized(state, d, action, s(&row["site"]), person)
                    || state["labor"]["actions"][action]["kind"] != sig["decision"]["action"])
            {
                return vec!["Takeover lost an exclusive person-day".into()];
            }
        }
    }
    for id in ids(&state["labor"]["actions"]) {
        let a = &state["labor"]["actions"][&id];
        if ["office_seize", "seizure_back", "seizure_resist"].contains(&s(&a["kind"]))
            && paid.get(id.as_str()) != Some(&i(&state["labor"]["day"]))
        {
            return vec!["Paid takeover lost actual recorded choice".into()];
        }
    }
    vec![]
}
