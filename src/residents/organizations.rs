//! Actual acquaintance records and voluntary association registry.
use super::{integer, strv};
use serde_json::{json, Value};
const CONTACT_LIMIT: usize = 16;
pub(crate) const RECORD_LIMIT: usize = 128;
const AXES: [&str; 6] = [
    "authority",
    "participation",
    "heredity",
    "redistribution",
    "communal_ownership",
    "local_autonomy",
];
pub fn physical_place(graph: &Value, address: &str) -> String {
    graph["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|g| strv(&g["id"]) == address)
        .map(|g| strv(&g["location"]).to_owned())
        .unwrap_or_else(|| address.to_owned())
}
pub fn available_at(state: &Value, graph: &Value, place: &str, day: i64) -> Vec<String> {
    let _profile_scope = crate::profiling::scope("organizations.available_at");
    let mut out = super::available_workers_in_state(state, place, day, "");
    for group in graph["groups"].as_array().into_iter().flatten() {
        if group["status"] != "dissolved" && strv(&group["location"]) == place {
            out.extend(super::available_workers_in_state(
                state,
                strv(&group["id"]),
                day,
                "",
            ));
        }
    }
    out.sort();
    out.dedup();
    out
}
pub fn base(state: &Value, graph: &Value, person_id: &str, day: i64, purpose: &str) -> Value {
    let _profile_scope = crate::profiling::scope("organizations.base");
    if !state["organizations"].is_object()
        || !state["politics"].is_object()
        || integer(&graph["simulation_day"], -1) != day - 1
        || !state["people"][person_id].is_object()
    {
        return json!({});
    }
    let person = &state["people"][person_id];
    let place = physical_place(graph, strv(&person["location"]));
    let site = graph["sites"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|s| strv(&s["id"]) == place);
    if person["alive"] != true
        || day - integer(&person["born_day"], day) < 16 * 365
        || !super::worker_available_in_state(
            state, person_id, strv(&person["location"]), day, purpose,
        )
        || site.map_or(true, |s| {
            strv(&s["kind"]) != "settlement"
                || ["abandoned", "ruined"].contains(&strv(&s["status"]))
                    && !["militia_return", "militia_recover"].contains(&purpose)
        })
    {
        return json!({});
    }
    let mut proposal = json!({"day":day,"site":person["location"],"place":place,"person_id":person_id,"workers":1,"eligible_workers":[person_id],"expected_person":{"preferences":crate::residents::politics::preferences(state,person_id),"weights":person["weights"],"memberships":memberships(state,person_id)}});
    if super::value_salience::enabled(state) {
        proposal["expected_person"]["value_salience"] = super::value_salience::decision_inputs(state, person_id);
    }
    proposal
}
pub fn initialize(state: &mut Value, day: i64) {
    let created = state.get("organizations").is_none();
    if created {
        state["organizations"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"contacts":{},"invitations":{},"movements":{},"origin":"no opening political associations"});
    }
    initialize_leadership(state, day);
    if created {
        let people: Vec<_> = state["people"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.keys().cloned())
            .collect();
        let seed = integer(&state["seed"], 0);
        for id in people {
            let w = &mut state["people"][&id]["weights"];
            w["organize"] = json!(10 + crate::geography::roll(seed, &id, "organize", 21));
            w["associate"] = json!(60 + crate::geography::roll(seed, &id, "associate", 31));
            w["political_exit"] = json!(30);
            w["contribute"] = json!(20);
        }
    }
}
pub fn initialize_leadership(state: &mut Value, day: i64) {
    if state.get("organizations").is_none() || state.get("association_leadership").is_some() {
        return;
    }
    state["association_leadership"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"elections":{},"origin":"no earlier coordinator elections inferred"});
    if let Some(movements) = state["organizations"]["movements"].as_object_mut() {
        for m in movements.values_mut() {
            m["coordinator_terms"] = json!([]);
            if !strv(&m["coordinator_id"]).is_empty() {
                m["coordinator_terms"] = json!([{"person_id":m["founder_id"],"started_day":m["founded_day"],"ended_day":-1,"kind":"founding","selection":{}}]);
            }
        }
    }
}
pub fn met(state: &mut Value, a: &str, b: &str, day: i64, location: &str, method: &str) {
    if a == b || state.get("organizations").is_none() {
        return;
    }
    for (person, other) in [(a, b), (b, a)] {
        if !state["organizations"]["contacts"][person].is_object() {
            state["organizations"]["contacts"][person] = json!({})
        }
        state["organizations"]["contacts"][person][other] =
            json!({"day":day,"location":location,"method":method});
        while state["organizations"]["contacts"][person]
            .as_object()
            .unwrap()
            .len()
            > CONTACT_LIMIT
        {
            let victim = state["organizations"]["contacts"][person]
                .as_object()
                .unwrap()
                .iter()
                .min_by_key(|(id, row)| (integer(&row["day"], 0), id.to_string()))
                .map(|(id, _)| id.clone())
                .unwrap();
            state["organizations"]["contacts"][person]
                .as_object_mut()
                .unwrap()
                .remove(&victim);
        }
    }
}
pub fn opening_contacts(state: &mut Value, ids: &[String], day: i64, location: &str) {
    if state.get("organizations").is_none() || ids.len() < 2 {
        return;
    }
    let mut sorted = ids.to_vec();
    sorted.sort();
    for i in 0..sorted.len() {
        met(
            state,
            &sorted[i],
            &sorted[(i + 1) % sorted.len()],
            day,
            location,
            "declared opening co-residence",
        );
    }
}
pub fn memberships(state: &Value, person: &str) -> Vec<String> {
    let _profile_scope = crate::profiling::scope("organizations.memberships");
    let mut out = vec![];
    for m in state["organizations"]["movements"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if strv(&m.1["status"]) == "active"
            && m.1["members"]
                .as_array()
                .is_some_and(|a| a.iter().any(|p| strv(p) == person))
        {
            out.push(m.0.clone())
        }
    }
    out.sort();
    out
}

/// Validate an actual adult endorsement retained by a movement or invitation.
/// This is shared with government and coordinator-election proof validators.
pub fn signature_valid(state: &Value, value: &Value, id: &str, low: i64, high: i64) -> bool {
    let Some(person) = state["people"].get(id) else {
        return false;
    };
    value.as_object().is_some_and(|v| {
        ["person_id", "person_name", "day", "decision_id"]
            .iter()
            .all(|k| v.contains_key(*k))
            && strv(&value["person_id"]) == id
            && value["person_name"] == person["name"]
            && crate::util::whole(&value["day"], low, high)
            && crate::util::i(&value["day"]) - crate::util::i(&person["born_day"]) >= 16 * 365
            && value["decision_id"].as_str().is_some_and(|s| !s.is_empty())
    })
}
pub fn snapshot(state: &Value) -> Value {
    let mut out = serde_json::Map::new();
    for (id, m) in state["organizations"]["movements"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        let coordinator = strv(&m["coordinator_id"]);
        out.insert(id.clone(),json!({"name":m["name"],"members":m["members"].as_array().map_or(0,|a|a.len()),"status":m["status"],"ideology":m["ideology"],"home":m["home"],"coordinator_name":if coordinator.is_empty(){"vacant".to_owned()}else{strv(&state["people"][coordinator]["name"]).to_owned()}}));
    }
    Value::Object(out)
}
pub fn fit(state: &Value, person: &str, program: &Value) -> i64 {
    if super::value_salience::enabled(state) {
        return super::value_salience::fit(state, person, program);
    }
    if super::learned_values::enabled(state) {
        let values = super::politics::preferences(state, person);
        return 100 - AXES.iter().map(|a| (integer(&values[*a],0)-integer(&program[*a],0)).abs()).sum::<i64>() / AXES.len() as i64;
    }
    let p = &state["people"][person]["politics"];
    let base = &state["politics"]["profiles"][strv(&p["profile"])]["preferences"];
    let mut d = 0;
    for a in AXES {
        d += (integer(&p["overrides"][a], integer(&base[a], 0)) + integer(&p["experience"][a], 0)
            - integer(&program[a], 0))
        .abs()
    }
    100 - d / AXES.len() as i64
}
pub fn choice(person: &Value, proposal: &Value, base: i64) -> i64 {
    if base <= 0 {
        return 0;
    }
    if strv(&proposal["kind"]) == "association_endorse" {
        let fear = &person["politics"]["assessments"]["fear"];
        return base * integer(&proposal["program_fit"], 0) / 100
            * if fear.is_null() {
                100
            } else {
                100 - integer(fear, 0)
            }
            / 100;
    }
    base
}

fn known_here(state: &Value, graph: &Value, person: &str, site: &str, day: i64) -> Vec<String> {
    let mut ids: Vec<String> = state["organizations"]["contacts"][person]
        .as_object()
        .into_iter()
        .flat_map(|m| m.keys())
        .filter(|id| {
            state["people"][*id]["alive"] == true
                && day - integer(&state["people"][*id]["born_day"], day) >= 16 * 365
                && physical_place(graph, strv(&state["people"][*id]["location"])) == site
        })
        .cloned()
        .collect();
    ids.sort();
    ids
}
pub fn propose(
    state: &Value,
    graph: &Value,
    kind: &str,
    person: &str,
    target: &str,
    day: i64,
) -> Value {
    if ![
        "association_meet",
        "association_invite",
        "association_endorse",
        "association_ratify",
        "association_leave",
    ]
    .contains(&kind)
    {
        return json!({});
    }
    let mut p = base(state, graph, person, day, kind);
    if p.as_object().map_or(true, |m| m.is_empty()) {
        return json!({});
    }
    p["kind"] = json!(kind);
    p["target"] = json!(target);
    let code = match kind {
        "association_meet" => "m",
        "association_invite" => "i",
        "association_endorse" => "e",
        "association_ratify" => "r",
        _ => "l",
    };
    p["action_id"] = json!(format!(
        "{}/org/{}/{}/{}",
        strv(&graph["world"]),
        code,
        person,
        day
    ));
    let root = &state["organizations"];
    let membership_ids = memberships(state, person);
    match kind {
        "association_meet" => {
            let other = &state["people"][target];
            if target == person
                || other.is_null()
                || other["alive"] != true
                || physical_place(graph, strv(&other["location"])) != strv(&p["place"])
                || day - integer(&other["born_day"], day) < 16 * 365
                || !super::available_workers_in_state(state, strv(&other["location"]), day, kind)
                    .iter()
                    .any(|v| v == target)
                || root["contacts"][person].get(target).is_some()
            {
                return json!({});
            }
            p["expected_contact"] = json!({"name":other["name"],"weights":other["weights"]});
        }
        "association_invite" => {
            if root["invitations"].as_object().map_or(0, |m| m.len()) >= RECORD_LIMIT
                || root["invitations"].as_object().is_some_and(|m| {
                    m.values()
                        .any(|x| x["status"] == "open" && x["initiator_id"] == person)
                })
            {
                return json!({});
            }
            let mut known = known_here(state, graph, person, strv(&p["place"]), day);
            let mut program = crate::residents::politics::preferences(state, person);
            if target.is_empty() {
                if !super::politics::complete_program(&program) { return json!({}); }
                if root["movements"].as_object().map_or(0, |m| m.len()) >= 128
                    || root["movements"].as_object().is_some_and(|m| {
                        m.values()
                            .any(|x| x["status"] == "active" && x["founder_id"] == person)
                    })
                    || membership_ids.len() >= 4
                {
                    return json!({});
                }
                known.retain(|id| memberships(state, id).len() < 4);
                if known.len() < 2 {
                    return json!({});
                }
            } else {
                let movement = &root["movements"][target];
                if movement["status"] != "active"
                    || movement["coordinator_id"] != person
                    || movement["members"].as_array().map_or(0, |a| a.len()) >= 128
                {
                    return json!({});
                }
                known.retain(|id| {
                    !movement["members"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|x| strv(x) == id))
                        && memberships(state, id).len() < 4
                });
                if known.is_empty() {
                    return json!({});
                }
                program = movement["program"].clone();
                p["expected_movement"] = movement.clone();
            }
            p["invitees"] = json!(known.into_iter().take(4).collect::<Vec<_>>());
            p["program"] = program;
            p["sequence"] = root["sequence"].clone();
        }
        "association_endorse" => {
            let inv = &root["invitations"][target];
            if inv["status"] != "open"
                || day > integer(&inv["expires"], -1)
                || !inv["invitees"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| strv(x) == person))
                || inv["signatures"].get(person).is_some()
                || inv["declined"].get(person).is_some()
                || inv["site"] != p["place"]
                || membership_ids.len() >= 4
            {
                return json!({});
            }
            if !strv(&inv["movement"]).is_empty() {
                let m = &root["movements"][strv(&inv["movement"])];
                if m["status"] != "active"
                    || m["coordinator_id"] != inv["initiator_id"]
                    || m["members"].as_array().map_or(0, |a| a.len()) >= 128
                    || m["members"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|x| strv(x) == person))
                {
                    return json!({});
                }
                p["expected_movement"] = m.clone();
            }
            p["program_fit"] = json!(fit(state, person, &inv["program"]));
            p["expected_invitation"] = inv.clone();
        }
        "association_ratify" => {
            let inv = &root["invitations"][target];
            if inv["status"] != "open"
                || !strv(&inv["movement"]).is_empty()
                || inv["initiator_id"] != person
                || inv["site"] != p["place"]
                || day > integer(&inv["expires"], -1)
                || root["movements"].as_object().map_or(0, |m| m.len()) >= 128
            {
                return json!({});
            }
            let mut m: Vec<String> = inv["signatures"]
                .as_object()
                .into_iter()
                .flat_map(|o| o.keys())
                .filter(|id| {
                    state["people"][*id]["alive"] == true && memberships(state, id).len() < 4
                })
                .cloned()
                .collect();
            m.sort();
            if m.len() < 3 || !m.iter().any(|id| id == person) {
                return json!({});
            }
            p["members"] = json!(m);
            p["expected_invitation"] = inv.clone();
        }
        "association_leave" => {
            let m = &root["movements"][target];
            if m["status"] != "active"
                || !m["members"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| strv(x) == person))
            {
                return json!({});
            }
            p["expected_movement"] = m.clone();
            p["program_fit"] = json!(fit(state, person, &m["program"]));
        }
        _ => {}
    }
    p
}

fn signature(state: &Value, p: &Value) -> Value {
    json!({"person_id":p["person_id"],"person_name":state["people"][strv(&p["person_id"])]["name"],"day":p["day"],"decision_id":p["action_id"]})
}
fn receipt(world: &mut Value, p: &Value, kind: &str, subject: &str, mut data: Value) -> i64 {
    data["action_id"] = p["action_id"].clone();
    let r = crate::history::record(
        world,
        "politics",
        kind,
        subject,
        data,
        integer(&p["day"], 0),
        &format!("decision/{}", strv(&p["action_id"])),
        json!([]),
    );
    crate::actions::complete(world, strv(&p["action_id"]), r).ok();
    r
}
pub fn commit(world: &mut Value, p: &Value) -> Result<Value, String> {
    let kind = strv(&p["kind"]);
    let person = strv(&p["person_id"]);
    let target = strv(&p["target"]);
    let day = integer(&p["day"], -1);
    let fresh = propose(
        &world["society"],
        &world["regional_graph"],
        kind,
        person,
        target,
        day,
    );
    if fresh.as_object().map_or(true, |m| m.is_empty()) || !crate::util::same(&fresh, p) {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    if let Err(reason) = crate::actions::claim(world, p) {
        if reason == "decision_declined" && kind == "association_endorse" {
            world["society"]["organizations"]["invitations"][target]["declined"][person] =
                signature(&world["society"], p);
        }
        return Ok(json!({"committed":false,"reason":reason}));
    }
    match kind {
        "association_meet" => {
            let other = json!({"action_id":format!("{}/consent",strv(&p["action_id"])),"day":day,"kind":"association_meet_consent","site":world["society"]["people"][target]["location"],"person_id":target,"workers":1,"eligible_workers":[target]});
            if let Err(reason) = crate::actions::claim(world, &other) {
                let r = receipt(
                    world,
                    p,
                    "meeting_refused",
                    strv(&p["site"]),
                    json!({"other_id":target,"reason":reason}),
                );
                return Ok(json!({"committed":true,"receipt":r}));
            }
            met(
                &mut world["society"],
                person,
                target,
                day,
                strv(&p["place"]),
                "accepted personal introduction",
            );
            let r = receipt(
                world,
                p,
                "residents_met",
                strv(&p["site"]),
                json!({"people":[person,target],"names":[world["society"]["people"][person]["name"],world["society"]["people"][target]["name"]],"consent_decision":other["action_id"]}),
            );
            let rr = receipt(
                world,
                &other,
                "introduction_accepted",
                strv(&p["site"]),
                json!({"other_id":person,"meeting_receipt":r}),
            );
            let _ = rr;
            Ok(json!({"committed":true,"receipt":r}))
        }
        "association_invite" => {
            let seq = integer(&world["society"]["organizations"]["sequence"], 0) + 1;
            let id = format!("association-invitation/{seq}");
            let mut signatures = serde_json::Map::new();
            if target.is_empty() {
                signatures.insert(person.into(), signature(&world["society"], p));
            }
            let name = world["society"]["people"][person]["name"].clone();
            let invitation = json!({"id":id,"initiator_id":person,"initiator_name":name,"site":p["place"],"movement":target,"program":p["program"],"invitees":p["invitees"],"signatures":signatures,"declined":{},"issued_day":day,"expires":day+21,"status":"open","closed_day":-1,"action_id":p["action_id"]});
            world["society"]["organizations"]["sequence"] = json!(seq);
            world["society"]["organizations"]["invitations"][&id] = invitation.clone();
            let invitees = p["invitees"].as_array().cloned().unwrap_or_default();
            for x in invitees {
                met(
                    &mut world["society"],
                    person,
                    strv(&x),
                    day,
                    strv(&p["place"]),
                    "spoken political invitation",
                );
            }
            let r = receipt(
                world,
                p,
                "program_proposed",
                strv(&p["site"]),
                json!({"invitation":invitation}),
            );
            Ok(json!({"committed":true,"receipt":r}))
        }
        "association_endorse" => {
            let sig = signature(&world["society"], p);
            let invitation = world["society"]["organizations"]["invitations"][target].clone();
            let mid = strv(&invitation["movement"]).to_owned();
            world["society"]["organizations"]["invitations"][target]["signatures"][person] =
                sig.clone();
            if !mid.is_empty() {
                let mut members = world["society"]["organizations"]["movements"][&mid]["members"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                members.push(json!(person));
                members.sort_by_key(|x| strv(x).to_owned());
                world["society"]["organizations"]["movements"][&mid]["members"] = json!(members);
                world["society"]["organizations"]["movements"][&mid]["admissions"][person] = sig;
            }
            let fit = integer(&p["program_fit"], 0);
            let program = invitation["program"].clone();
            let r = receipt(
                world,
                p,
                if mid.is_empty() {
                    "program_endorsed"
                } else {
                    "member_joined"
                },
                if mid.is_empty() {
                    strv(&p["site"])
                } else {
                    &mid
                },
                json!({"invitation_id":target,"person_id":person,"person_name":world["society"]["people"][person]["name"],"program_fit":fit,"program":program}),
            );
            Ok(json!({"committed":true,"receipt":r}))
        }
        "association_ratify" => {
            let invitation = world["society"]["organizations"]["invitations"][target].clone();
            let members = p["members"].as_array().cloned().unwrap_or_default();
            let mut affinities: Vec<(String, i64)> = Vec::new();
            if let Some(ideologies) = world["society"]["politics"]["ideologies"].as_object() {
                for (label, vector) in ideologies {
                    let distance: i64 = AXES
                        .iter()
                        .map(|axis| {
                            (integer(&invitation["program"][axis], 0) - integer(&vector[axis], 0))
                                .abs()
                        })
                        .sum();
                    affinities.push((label.clone(), 100 - distance / AXES.len() as i64));
                }
            }
            affinities.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let ideology = affinities.first().map(|x| x.0.clone()).unwrap_or_default();
            let words = match ideology.as_str() {
                "monarchist" => "Heritage Association",
                "republican" => "Civic League",
                "socialist" => "Workers' Association",
                "communist" => "Commons Union",
                "autocratic" => "Order Association",
                _ => "Local Association",
            };
            let place = strv(&p["place"]);
            let site_name = world["regional_graph"]["sites"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|s| strv(&s["id"]) == place)
                .map(|s| strv(&s["name"]))
                .unwrap_or(place);
            let mut admissions = serde_json::Map::new();
            for member in &members {
                let id = strv(member);
                admissions.insert(id.to_owned(), invitation["signatures"][id].clone());
            }
            let mid = format!("movement/{}", target.rsplit('/').next().unwrap_or("0"));
            let association = json!({"id":mid,"name":format!("{site_name} {words} {}",mid.rsplit('/').next().unwrap_or("")),"ideology":ideology,"program":invitation["program"],"home":place,"founder_id":person,"coordinator_id":person,"members":members,"admissions":admissions,"founding_signatures":admissions,"founded_day":day,"status":"active","origin_invitation":target,"founding_decision":p["action_id"],"coordinator_terms":[]});
            world["society"]["organizations"]["movements"][&mid] = association.clone();
            if world["society"]["association_leadership"].is_object() {
                world["society"]["organizations"]["movements"][&mid]["coordinator_terms"] = json!([{"person_id":person,"started_day":day,"ended_day":-1,"kind":"founding","selection":{}}]);
            }
            world["society"]["organizations"]["invitations"][target]["status"] = json!("ratified");
            world["society"]["organizations"]["invitations"][target]["closed_day"] = json!(day);
            let r = receipt(
                world,
                p,
                "association_founded",
                &mid,
                json!({"association":world["society"]["organizations"]["movements"][&mid]}),
            );
            Ok(json!({"committed":true,"receipt":r}))
        }
        "association_leave" => {
            let mut movement = world["society"]["organizations"]["movements"][target].take();
            let mut members = movement["members"].as_array().cloned().unwrap_or_default();
            members.retain(|v| strv(v) != person);
            movement["members"] = json!(members);
            if movement["coordinator_id"] == person {
                if world["society"]["association_leadership"].is_object() {
                    super::leadership::vacate(&mut world["society"], &mut movement, day);
                }
                movement["coordinator_id"] = json!("");
            }
            if movement["members"].as_array().map_or(0, |a| a.len()) == 0 {
                movement["status"] = json!("dissolved");
            }
            let status = movement["status"].clone();
            let coord = movement["coordinator_id"].clone();
            world["society"]["organizations"]["movements"][target] = movement;
            let r = receipt(
                world,
                p,
                "member_left",
                target,
                json!({"person_id":person,"person_name":world["society"]["people"][person]["name"],"program_fit":p["program_fit"],"status":status,"coordinator_id":coord,"revoked_invitations":[]}),
            );
            Ok(json!({"committed":true,"receipt":r}))
        }
        _ => Ok(json!({"committed":false,"reason":"unimplemented_association_action"})),
    }
}

pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    let index = super::association_rosters::AssociationResidentIndex::default();
    while !process_job_with_index(world, "associations", day, Some(&index))? {}
    Ok(())
}

/// Advance one durable unit of the source association-review cursor.
pub fn process_job(world: &mut Value, step: &str, day: i64) -> Result<bool, String> {
    process_job_with_index(world, step, day, None)
}

pub(crate) fn process_job_with_index(
    world: &mut Value,
    _step: &str,
    day: i64,
    address_index: Option<&super::association_rosters::AssociationResidentIndex>,
) -> Result<bool, String> {
    if !world["society"]["organizations"].is_object()
        || integer(&world["regional_graph"]["simulation_day"], -1) != day - 1
        || integer(&world["society"]["organizations"]["last_day"], -1) >= day
    {
        return Ok(true);
    }
    if !world["regional_graph"]["day_work"].is_object() {
        world["regional_graph"]["day_work"] = json!({"version":1,"day":day,"stage":22});
    }
    if world["regional_graph"]["day_work"]["association_work"].is_null() {
        let root = &world["society"]["organizations"];
        let movements: Vec<String> = root["movements"]
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        let invitations: Vec<String> = root["invitations"]
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        world["regional_graph"]["day_work"]["association_work"] = json!({"version":1,"serial":1,"phase":0,"index":0,"movements":movements,"invitations":invitations,"review":[],"sites":[],"scope":{}});
        return Ok(false);
    }
    let mut work = world["regional_graph"]["day_work"]["association_work"].clone();
    work["serial"] = json!(integer(&work["serial"], 0) + 1);
    let phase = integer(&work["phase"], 0);
    let index = integer(&work["index"], 0) as usize;
    let advance_index = |work: &mut Value| {
        work["scope"] = json!({});
        work["index"] = json!(integer(&work["index"], 0) + 1);
    };
    let set_phase = |work: &mut Value, next: i64| {
        work["scope"] = json!({});
        work["phase"] = json!(next);
        work["index"] = json!(0);
    };
    match phase {
        0 => {
            let ids = work["movements"].as_array().cloned().unwrap_or_default();
            if index >= ids.len() {
                set_phase(&mut work, 1);
            } else {
                let mid = strv(&ids[index]).to_owned();
                if work["scope"].as_object().map_or(true, |s| s.is_empty()) {
                    let lost: Vec<String> = world["society"]["organizations"]["movements"][&mid]
                        ["members"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|v| {
                            let pid = strv(v);
                            (world["society"]["people"][pid]["alive"] != true)
                                .then(|| pid.to_owned())
                        })
                        .collect();
                    work["scope"] = json!({"lost":lost,"candidate":0});
                } else {
                    let lost = work["scope"]["lost"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    let candidate = integer(&work["scope"]["candidate"], 0) as usize;
                    if candidate < lost.len() {
                        let person = strv(&lost[candidate]).to_owned();
                        let name = world["society"]["people"][&person]["name"].clone();
                        let died = world["society"]["people"][&person]["died_day"].clone();
                        if world["society"]["organizations"]["movements"][&mid]["coordinator_id"]
                            == person
                        {
                            let mut movement =
                                world["society"]["organizations"]["movements"][&mid].clone();
                            if world["society"]["association_leadership"].is_object() {
                                super::leadership::vacate(
                                    &mut world["society"],
                                    &mut movement,
                                    day,
                                );
                            }
                            movement["coordinator_id"] = json!("");
                            world["society"]["organizations"]["movements"][&mid] = movement;
                        }
                        if let Some(a) = world["society"]["organizations"]["movements"][&mid]
                            ["members"]
                            .as_array_mut()
                        {
                            a.retain(|v| strv(v) != person);
                        }
                        crate::history::record(
                            world,
                            "politics",
                            "membership_ended_by_death",
                            &mid,
                            json!({"person_id":person,"person_name":name,"died_day":died,"process":"recorded mortality; no successor appointed"}),
                            day,
                            &format!("mortality/{person}"),
                            json!([]),
                        );
                        if world["society"]["organizations"]["movements"][&mid]["members"]
                            .as_array()
                            .map_or(0, |a| a.len())
                            == 0
                        {
                            world["society"]["organizations"]["movements"][&mid]["status"] =
                                json!("dissolved");
                        }
                        work["scope"]["candidate"] = json!(candidate + 1);
                    } else {
                        advance_index(&mut work);
                    }
                }
            }
        }
        1 => {
            let ids = work["invitations"].as_array().cloned().unwrap_or_default();
            if index >= ids.len() {
                set_phase(&mut work, 2);
            } else {
                let id = strv(&ids[index]).to_owned();
                let inv = world["society"]["organizations"]["invitations"][&id].clone();
                let movement_ok = strv(&inv["movement"]).is_empty()
                    || world["society"]["organizations"]["movements"][strv(&inv["movement"])]
                        ["status"]
                        == "active";
                if inv["status"] == "open"
                    && (day > integer(&inv["expires"], -1)
                        || world["society"]["people"][strv(&inv["initiator_id"])]["alive"] != true
                        || !movement_ok)
                {
                    world["society"]["organizations"]["invitations"][&id]["status"] =
                        json!("expired");
                    world["society"]["organizations"]["invitations"][&id]["closed_day"] =
                        json!(day);
                    crate::history::record(
                        world,
                        "politics",
                        "invitation_expired",
                        strv(&inv["site"]),
                        json!({"invitation_id":id,"initiator_id":inv["initiator_id"],"initiator_name":inv["initiator_name"],"mandate_action":inv["action_id"]}),
                        day,
                        &format!("decision/{}", strv(&inv["action_id"])),
                        json!([]),
                    );
                } else if inv["status"] == "open"
                    && !strv(&inv["movement"]).is_empty()
                    && inv["invitees"].as_array().is_some_and(|a| {
                        a.iter().all(|x| {
                            inv["signatures"].get(strv(x)).is_some()
                                || inv["declined"].get(strv(x)).is_some()
                        })
                    })
                {
                    world["society"]["organizations"]["invitations"][&id]["status"] =
                        json!("resolved");
                    world["society"]["organizations"]["invitations"][&id]["closed_day"] =
                        json!(day);
                }
                advance_index(&mut work);
            }
        }
        2 => {
            let count = world["society"]["organizations"]["invitations"]
                .as_object()
                .map_or(0, |m| m.len());
            if count >= RECORD_LIMIT {
                let mut closed: Vec<Value> = world["society"]["organizations"]["invitations"]
                    .as_object()
                    .into_iter()
                    .flat_map(|m| m.values())
                    .filter(|i| i["status"] != "open")
                    .cloned()
                    .collect();
                closed.sort_by_key(|i| (integer(&i["closed_day"], 0), strv(&i["id"]).to_owned()));
                if let Some(oldest) = closed.first() {
                    world["society"]["organizations"]["invitations"]
                        .as_object_mut()
                        .unwrap()
                        .remove(strv(&oldest["id"]));
                }
            } else {
                let mut review: Vec<String> = world["society"]["organizations"]["invitations"]
                    .as_object()
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                review.sort();
                work["review"] = json!(review);
                set_phase(&mut work, 3);
            }
        }
        3 => {
            let ids = work["review"].as_array().cloned().unwrap_or_default();
            if index >= ids.len() {
                let mut sites: Vec<String> = world["regional_graph"]["sites"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|s| {
                        s["kind"] == "settlement"
                            && !["abandoned", "ruined"].contains(&strv(&s["status"]))
                    })
                    .map(|s| strv(&s["id"]).to_owned())
                    .collect();
                sites.sort();
                work["sites"] = json!(sites);
                set_phase(&mut work, 4);
            } else {
                let id = strv(&ids[index]).to_owned();
                let inv = world["society"]["organizations"]["invitations"][&id].clone();
                if inv["status"] != "open" {
                    advance_index(&mut work)
                } else if work["scope"].as_object().map_or(true, |s| s.is_empty()) {
                    work["scope"] = json!({"candidate":0});
                } else {
                    let candidate = integer(&work["scope"]["candidate"], 0) as usize;
                    let invitees = inv["invitees"].as_array().cloned().unwrap_or_default();
                    if candidate < invitees.len() {
                        let p = propose(
                            &world["society"],
                            &world["regional_graph"],
                            "association_endorse",
                            strv(&invitees[candidate]),
                            &id,
                            day,
                        );
                        if !p.as_object().map_or(true, |m| m.is_empty()) {
                            let _ = commit(world, &p)?;
                        }
                        work["scope"]["candidate"] = json!(candidate + 1);
                    } else {
                        if strv(&inv["movement"]).is_empty() {
                            let p = propose(
                                &world["society"],
                                &world["regional_graph"],
                                "association_ratify",
                                strv(&inv["initiator_id"]),
                                &id,
                                day,
                            );
                            if !p.as_object().map_or(true, |m| m.is_empty()) {
                                let _ = commit(world, &p)?;
                            }
                        }
                        advance_index(&mut work);
                    }
                }
            }
        }
        4 => {
            let sites = work["sites"].as_array().cloned().unwrap_or_default();
            if index >= sites.len() {
                set_phase(&mut work, 5)
            } else {
                let site = strv(&sites[index]).to_owned();
                if work["scope"].as_object().map_or(true, |s| s.is_empty()) {
                    let has_movement =
                        world["regional_graph"]["groups"]
                            .as_array()
                            .is_some_and(|groups| {
                                groups.iter().any(|group| {
                                    group["status"] != "dissolved" && group["location"] == site
                                })
                            });
                    if crate::geography::roll(
                        integer(&world["society"]["seed"], 0),
                        &site,
                        "association_review",
                        7,
                    ) as i64
                        != day.rem_euclid(7)
                        && !has_movement
                    {
                        advance_index(&mut work)
                    } else {
                        let people = match address_index {
                            Some(index) => index.available_at(
                                &world["society"], &world["regional_graph"], &site, day,
                            ),
                            None => available_at(&world["society"], &world["regional_graph"], &site, day),
                        };
                        work["scope"] =
                            json!({"people":people,"person":0,"owned":[],"step":0,"candidate":0});
                    }
                } else {
                    let person_index = integer(&work["scope"]["person"], 0) as usize;
                    let people = work["scope"]["people"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    if person_index >= people.len() {
                        advance_index(&mut work)
                    } else {
                        let who = strv(&people[person_index]).to_owned();
                        let step = integer(&work["scope"]["step"], 0);
                        let candidate = integer(&work["scope"]["candidate"], 0) as usize;
                        let owned = if step == 0 {
                            memberships(&world["society"], &who)
                        } else {
                            work["scope"]["owned"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .map(|v| strv(v).to_owned())
                                .collect()
                        };
                        if step == 0 {
                            work["scope"]["owned"] = json!(owned);
                            work["scope"]["step"] = json!(1);
                        } else if step == 1 {
                            if candidate >= owned.len() {
                                work["scope"]["step"] = json!(2);
                                work["scope"]["candidate"] = json!(0)
                            } else {
                                let mid = &owned[candidate];
                                if fit(
                                    &world["society"],
                                    &who,
                                    &world["society"]["organizations"]["movements"][mid]["program"],
                                ) < 55
                                {
                                    let p = propose(
                                        &world["society"],
                                        &world["regional_graph"],
                                        "association_leave",
                                        &who,
                                        mid,
                                        day,
                                    );
                                    if !p.as_object().map_or(true, |m| m.is_empty()) {
                                        let _ = commit(world, &p)?;
                                        work["scope"]["person"] = json!(person_index + 1);
                                        work["scope"]["owned"] = json!([]);
                                        work["scope"]["step"] = json!(0);
                                        work["scope"]["candidate"] = json!(0);
                                    } else {
                                        work["scope"]["candidate"] = json!(candidate + 1);
                                    }
                                } else {
                                    work["scope"]["candidate"] = json!(candidate + 1)
                                }
                            }
                        } else if step == 2 {
                            if integer(&world["society"]["people"][&who]["weights"]["organize"], 0)
                                <= 0
                            {
                                work["scope"]["person"] = json!(person_index + 1);
                                work["scope"]["owned"] = json!([]);
                                work["scope"]["step"] = json!(0);
                                work["scope"]["candidate"] = json!(0)
                            } else {
                                let represented = owned.iter().any(|mid| {
                                    fit(
                                        &world["society"],
                                        &who,
                                        &world["society"]["organizations"]["movements"][mid]
                                            ["program"],
                                    ) >= 65
                                });
                                if !represented {
                                    let p = propose(
                                        &world["society"],
                                        &world["regional_graph"],
                                        "association_invite",
                                        &who,
                                        "",
                                        day,
                                    );
                                    if !p.as_object().map_or(true, |m| m.is_empty())
                                        && commit(world, &p)?["committed"] == true
                                    {
                                        advance_index(&mut work)
                                    } else {
                                        work["scope"]["step"] = json!(3);
                                        work["scope"]["candidate"] = json!(0)
                                    }
                                } else {
                                    work["scope"]["step"] = json!(3);
                                    work["scope"]["candidate"] = json!(0)
                                }
                            }
                        } else if step == 3 {
                            if candidate >= owned.len() {
                                work["scope"]["step"] = json!(4);
                                work["scope"]["candidate"] = json!(0)
                            } else {
                                let p = propose(
                                    &world["society"],
                                    &world["regional_graph"],
                                    "association_invite",
                                    &who,
                                    &owned[candidate],
                                    day,
                                );
                                if !p.as_object().map_or(true, |m| m.is_empty())
                                    && commit(world, &p)?["committed"] == true
                                {
                                    advance_index(&mut work)
                                } else {
                                    work["scope"]["candidate"] = json!(candidate + 1)
                                }
                            }
                        } else {
                            if candidate >= people.len() {
                                work["scope"]["person"] = json!(person_index + 1);
                                work["scope"]["owned"] = json!([]);
                                work["scope"]["step"] = json!(0);
                                work["scope"]["candidate"] = json!(0)
                            } else {
                                let other = strv(&people[candidate]).to_owned();
                                if other == who {
                                    work["scope"]["candidate"] = json!(candidate + 1)
                                } else {
                                    let p = propose(
                                        &world["society"],
                                        &world["regional_graph"],
                                        "association_meet",
                                        &who,
                                        &other,
                                        day,
                                    );
                                    if !p.as_object().map_or(true, |m| m.is_empty())
                                        && commit(world, &p)?["committed"] == true
                                    {
                                        advance_index(&mut work)
                                    } else {
                                        work["scope"]["candidate"] = json!(candidate + 1)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        _ => {
            world["society"]["organizations"]["last_day"] = json!(day);
            world["regional_graph"]["day_work"]
                .as_object_mut()
                .map(|m| m.remove("association_work"));
            return Ok(true);
        }
    }
    world["regional_graph"]["day_work"]["association_work"] = work;
    Ok(false)
}

#[allow(dead_code)]
fn advance_legacy(world: &mut Value, day: i64) -> Result<(), String> {
    if !world["society"]["organizations"].is_object()
        || integer(&world["regional_graph"]["simulation_day"], -1) != day - 1
        || integer(&world["society"]["organizations"]["last_day"], -1) >= day
    {
        return Ok(());
    }

    // Reconcile actual mortality and invitation expiry before new consent work.
    let mut mids: Vec<String> = world["society"]["organizations"]["movements"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    mids.sort();
    for mid in mids {
        let movement = world["society"]["organizations"]["movements"][&mid].clone();
        let dead: Vec<String> = movement["members"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| {
                let id = strv(v);
                (world["society"]["people"][id]["alive"] != true).then(|| id.to_owned())
            })
            .collect();
        for person in dead {
            if world["society"]["organizations"]["movements"][&mid]["coordinator_id"] == person {
                let mut m = world["society"]["organizations"]["movements"][&mid].take();
                super::leadership::vacate(&mut world["society"], &mut m, day);
                m["coordinator_id"] = json!("");
                world["society"]["organizations"]["movements"][&mid] = m;
            }
            if let Some(a) =
                world["society"]["organizations"]["movements"][&mid]["members"].as_array_mut()
            {
                a.retain(|v| strv(v) != person);
            }
            let receipt = crate::history::record(
                world,
                "politics",
                "membership_ended_by_death",
                &mid,
                json!({"person_id":person,"person_name":world["society"]["people"][&person]["name"],"died_day":world["society"]["people"][&person]["died_day"],"process":"recorded mortality; no successor appointed"}),
                day,
                &format!("mortality/{person}"),
                json!([]),
            );
            let _ = receipt;
        }
        if world["society"]["organizations"]["movements"][&mid]["members"]
            .as_array()
            .map_or(0, |a| a.len())
            == 0
        {
            world["society"]["organizations"]["movements"][&mid]["status"] = json!("dissolved");
        }
    }
    let mut invitations: Vec<String> = world["society"]["organizations"]["invitations"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    invitations.sort();
    for id in &invitations {
        let inv = world["society"]["organizations"]["invitations"][id].clone();
        if inv["status"] != "open" {
            continue;
        }
        let movement_ok = strv(&inv["movement"]).is_empty()
            || world["society"]["organizations"]["movements"][strv(&inv["movement"])]["status"]
                == "active";
        if day > integer(&inv["expires"], -1)
            || world["society"]["people"][strv(&inv["initiator_id"])]["alive"] != true
            || !movement_ok
        {
            world["society"]["organizations"]["invitations"][id]["status"] = json!("expired");
            world["society"]["organizations"]["invitations"][id]["closed_day"] = json!(day);
            crate::history::record(
                world,
                "politics",
                "invitation_expired",
                strv(&inv["site"]),
                json!({"invitation_id":id,"initiator_id":inv["initiator_id"],"initiator_name":inv["initiator_name"],"mandate_action":inv["action_id"]}),
                day,
                &format!("decision/{}", strv(&inv["action_id"])),
                json!([]),
            );
        } else if !strv(&inv["movement"]).is_empty()
            && inv["invitees"].as_array().is_some_and(|a| {
                a.iter().all(|x| {
                    inv["signatures"].get(strv(x)).is_some()
                        || inv["declined"].get(strv(x)).is_some()
                })
            })
        {
            world["society"]["organizations"]["invitations"][id]["status"] = json!("resolved");
            world["society"]["organizations"]["invitations"][id]["closed_day"] = json!(day);
        }
    }
    // Resolve the oldest open invitations and solicit endorsement in named order.
    invitations.sort();
    for id in invitations {
        let inv = world["society"]["organizations"]["invitations"][&id].clone();
        if inv["status"] != "open" {
            continue;
        }
        for invitee in inv["invitees"].as_array().into_iter().flatten() {
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                "association_endorse",
                strv(invitee),
                &id,
                day,
            );
            if !p.as_object().map_or(true, |m| m.is_empty()) {
                let _ = commit(world, &p)?;
            }
        }
        if strv(&inv["movement"]).is_empty() {
            let p = propose(
                &world["society"],
                &world["regional_graph"],
                "association_ratify",
                strv(&inv["initiator_id"]),
                &id,
                day,
            );
            if !p.as_object().map_or(true, |m| m.is_empty()) {
                let _ = commit(world, &p)?;
            }
        }
    }
    let mut sites: Vec<String> = world["regional_graph"]["sites"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| {
            s["kind"] == "settlement" && !(["abandoned", "ruined"].contains(&strv(&s["status"])))
        })
        .map(|s| strv(&s["id"]).to_owned())
        .collect();
    sites.sort();
    for site in sites {
        let has_movement = world["society"]["organizations"]["movements"]
            .as_object()
            .is_some_and(|m| {
                m.values()
                    .any(|x| x["status"] != "dissolved" && x["home"] == site)
            });
        if crate::geography::roll(
            integer(&world["society"]["seed"], 0),
            &site,
            "association_review",
            7,
        ) as i64
            != day.rem_euclid(7)
            && !has_movement
        {
            continue;
        }
        let people = available_at(&world["society"], &world["regional_graph"], &site, day);
        'site_people: for who in people.clone() {
            let owned = memberships(&world["society"], &who);
            let mut acted = false;
            for mid in &owned {
                let fit = fit(
                    &world["society"],
                    &who,
                    &world["society"]["organizations"]["movements"][mid]["program"],
                );
                if fit < 55 {
                    let p = propose(
                        &world["society"],
                        &world["regional_graph"],
                        "association_leave",
                        &who,
                        mid,
                        day,
                    );
                    if !p.as_object().map_or(true, |m| m.is_empty()) {
                        let r = commit(world, &p)?;
                        if r["committed"] == true {
                            acted = true;
                            break;
                        }
                    }
                }
            }
            if acted {
                continue;
            }
            if integer(&world["society"]["people"][&who]["weights"]["organize"], 0) <= 0 {
                continue;
            }
            let represented = owned.iter().any(|mid| {
                fit(
                    &world["society"],
                    &who,
                    &world["society"]["organizations"]["movements"][mid]["program"],
                ) >= 65
            });
            if !represented {
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    "association_invite",
                    &who,
                    "",
                    day,
                );
                if !p.as_object().map_or(true, |m| m.is_empty()) {
                    let r = commit(world, &p)?;
                    if r["committed"] == true {
                        break 'site_people;
                    }
                }
            }
            for mid in &owned {
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    "association_invite",
                    &who,
                    mid,
                    day,
                );
                if !p.as_object().map_or(true, |m| m.is_empty()) {
                    let r = commit(world, &p)?;
                    if r["committed"] == true {
                        acted = true;
                        break;
                    }
                }
            }
            if acted {
                break 'site_people;
            }
            for other in &people {
                if other == &who {
                    continue;
                }
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    "association_meet",
                    &who,
                    other,
                    day,
                );
                if !p.as_object().map_or(true, |m| m.is_empty()) {
                    let r = commit(world, &p)?;
                    if r["committed"] == true {
                        break 'site_people;
                    }
                }
            }
        }
    }
    world["society"]["organizations"]["last_day"] = json!(day);
    Ok(())
}
