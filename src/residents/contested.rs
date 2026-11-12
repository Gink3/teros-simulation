//! Civilian authority contests founded on a refused municipal reform.
use crate::util::{i, s, same};
use serde_json::{json, Value};
const DAYS: i64 = 30;
const LIMIT: usize = 128;
const SIDES: [&str; 4] = ["challenger", "loyalist", "neutral", "undecided"];
const LIVE: [&str; 2] = ["open", "resisting"];

pub fn initialize(state: &mut Value, day: i64) {
    if state["institutions"].is_object()
        && state["organizations"].is_object()
        && state.get("contested_authority").is_none()
    {
        state["contested_authority"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"cases":{},"origin":"no earlier contests inferred"});
    }
}
pub fn prepare(state: &mut Value, day: i64) {
    initialize(state, day)
}
fn declarations(state: &Value, graph: &Value, c: &Value) -> Value {
    let mut n = json!({"challenger":0,"loyalist":0,"neutral":0,"undecided":0});
    for (id, rows) in c["declarations"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if state["people"][id]["alive"] == true
            && crate::government::home(state, graph, &state["people"][id]) == s(&c["site"])
        {
            if let Some(v) = rows.as_array().and_then(|a| a.last()) {
                let k = s(&v["choice"]);
                if !n[k].is_number() {
                    continue;
                }
                n[k] = json!(i(&n[k]) + 1);
            }
        }
    }
    n
}
fn current(state: &Value, graph: &Value, c: &Value, day: i64) -> bool {
    crate::government::municipal_reform::current(state, graph, &c["basis"], day)
        && same(
            &json!(crate::government::citizens(
                state,
                graph,
                s(&c["site"]),
                day
            )),
            &c["electorate"],
        )
}
fn weights(state: &Value, c: &Value, person: &str) -> Value {
    let p = &state["people"][person];
    let fit = crate::residents::organizations::fit(state, person, &c["basis"]["platform"]);
    let constitution = crate::government::municipal_reform::constitution(
        &state["institutions"]["polities"][s(&c["polity"])],
    );
    let incumbent_fit =
        crate::residents::organizations::fit(state, person, &constitution["platform"]);
    let satisfaction = &p["politics"]["satisfaction"];
    let grievance = if satisfaction.is_null() {
        0
    } else {
        (100 - i(satisfaction)) / 2
    };
    let fear = i(&p["politics"]["assessments"]["fear"]);
    let known = state["organizations"]["contacts"][person]
        .get(s(&c["challenger"]))
        .is_some();
    let vals = [
        fit + grievance + if known { 15 } else { 0 },
        incumbent_fit,
        40 + fear / 2,
        15 + if known { 0 } else { 20 },
    ];
    let mut out = serde_json::Map::new();
    for (j, k) in SIDES.iter().enumerate() {
        out.insert(
            (*k).into(),
            json!(p["weights"]
                .get(format!("authority_{k}"))
                .map(i)
                .unwrap_or(vals[j])
                .max(0)),
        );
    }
    Value::Object(out)
}
pub fn choice(person: &Value, proposal: &Value, base: i64) -> i64 {
    match s(&proposal["kind"]) {
        "authority_challenge" => i(&person["weights"]["authority_challenge"])
            .max(if person["weights"]["authority_challenge"].is_null() {
                base + if person["politics"]["satisfaction"].is_null() {
                    0
                } else {
                    (100 - i(&person["politics"]["satisfaction"])) / 5
                }
            } else {
                0
            })
            .max(0),
        "authority_withdraw" => i(&person["weights"]["authority_withdraw"])
            .max(if person["weights"]["authority_withdraw"].is_null() {
                let hunger = &person["politics"]["components"]["food"];
                (if hunger.is_null() || i(hunger) >= 50 {
                    0
                } else {
                    50 - i(hunger)
                }) + if i(&proposal["pressure"]["loyalist"])
                    > i(&proposal["pressure"]["challenger"])
                {
                    30
                } else {
                    0
                }
            } else {
                0
            })
            .max(0),
        _ => base,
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
    if ![
        "authority_challenge",
        "authority_declare",
        "authority_response",
        "authority_withdraw",
    ]
    .contains(&kind)
        || !state["contested_authority"].is_object()
    {
        return json!({});
    }
    let mut p = crate::government::base(state, graph, person, day, kind);
    if p.as_object().map_or(true, |m| m.is_empty()) {
        return json!({});
    }
    p["kind"] = json!(kind);
    p["target"] = json!(target);
    let code = match kind {
        "authority_challenge" => "o",
        "authority_declare" => "d",
        "authority_response" => "r",
        _ => "w",
    };
    p["action_id"] = json!(format!(
        "{}/authority/{}/{}/{}",
        s(&graph["world"]),
        code,
        person,
        day
    ));
    let root = &state["contested_authority"];
    let c;
    if kind == "authority_challenge" {
        let bill = &state["institutions"]["proposals"][target];
        if bill["bill_kind"] != "reform"
            || bill["status"] != "refused"
            || bill["initiator_id"] != person
            || bill["site"] != p["place"]
            || day - i(&bill["closed_day"]) > DAYS
            || root["cases"].as_object().map_or(0, |m| m.len()) >= 128
            || root["cases"].as_object().is_some_and(|m| {
                m.values().any(|x| {
                    x["basis"]["id"] == target
                        || LIVE.contains(&s(&x["status"])) && x["site"] == p["place"]
                })
            })
        {
            return json!({});
        }
        c = json!({"basis":bill,"site":bill["site"],"polity":bill["polity"],"challenger":person,"electorate":bill["electorate"],"declarations":{}});
        if !current(state, graph, &c, day) {
            return json!({});
        }
        p["sequence"] = root["sequence"].clone();
        p["basis"] = bill.clone();
        p["case_id"] = json!(format!("authority-contest/{}", i(&root["sequence"]) + 1));
    } else {
        c = root["cases"][target].clone();
        if !LIVE.contains(&s(&c["status"]))
            || day > i(&c["expires"])
            || c["site"] != p["place"]
            || !current(state, graph, &c, day)
        {
            return json!({});
        }
        p["case_id"] = json!(target);
        p["expected_case_serial"] = c["serial"].clone();
        match kind {
            "authority_declare" => {
                if !c["electorate"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| s(x) == person))
                    || c["declarations"][person].as_array().map_or(0, |a| a.len()) >= 6
                {
                    return json!({});
                }
                if c["declarations"][person]
                    .as_array()
                    .and_then(|a| a.last())
                    .is_some_and(|x| day - i(&x["day"]) < 7)
                {
                    return json!({});
                }
                p["weights"] = weights(state, &c, person);
            }
            "authority_response" => {
                if c["basis"]["incumbent"] != person
                    || c["responses"].as_array().map_or(0, |a| a.len()) >= 5
                    || c["responses"]
                        .as_array()
                        .and_then(|a| a.last())
                        .is_some_and(|x| day - i(&x["day"]) < 7)
                {
                    return json!({});
                }
                let pref = crate::residents::politics::preferences(state, person);
                let pressure = declarations(state, graph, &c);
                let overrides = &state["people"][person]["weights"];
                p["weights"] = json!({
                    "concede":overrides.get("authority_concede").map(i)
                        .unwrap_or(i(&pref["participation"])/2+20*i(&pressure["challenger"])).max(0),
                    "resist":overrides.get("authority_resist").map(i)
                        .unwrap_or(i(&pref["authority"])+20*i(&pressure["loyalist"])).max(0)
                });
            }
            _ if c["challenger"] != person => return json!({}),
            _ => {}
        }
    }
    let polity = s(&c["polity"]).to_owned();
    p["polity"] = json!(polity);
    p["place"] = c["site"].clone();
    p["challenger"] = c["challenger"].clone();
    p["incumbent"] = c["basis"]["incumbent"].clone();
    p["movement"] = c["basis"]["sponsor"]["id"].clone();
    p["basis_id"] = c["basis"]["id"].clone();
    p["pressure"] = if c["declarations"].is_object() {
        declarations(state, graph, &c)
    } else {
        json!({"challenger":0,"loyalist":0,"neutral":0,"undecided":0})
    };
    p["expected_polity"] = state["institutions"]["polities"][&polity].clone();
    if p["weights"]
        .as_object()
        .is_some_and(|m| m.values().all(|v| i(v) == 0))
    {
        return json!({});
    }
    p
}

pub fn commit(world: &mut Value, p: &Value) -> Result<Value, String> {
    let kind = s(&p["kind"]);
    let person = s(&p["person_id"]);
    let target = s(&p["target"]);
    let day = i(&p["day"]);
    let fresh = propose(
        &world["society"],
        &world["regional_graph"],
        kind,
        person,
        target,
        day,
    );
    if fresh.as_object().map_or(true, |m| m.is_empty()) || !same(&fresh, p) {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    if let Err(reason) = crate::actions::claim(world, p) {
        return Ok(json!({"committed":false,"reason":reason}));
    }
    let choice = if kind == "authority_challenge" {
        "challenger".to_owned()
    } else if kind == "authority_withdraw" {
        "withdraw".to_owned()
    } else {
        let total: i64 = p["weights"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .map(i)
            .sum();
        let draw = crate::geography::roll(
            i(&world["society"]["seed"]),
            s(&p["action_id"]),
            "authority_choice",
            total.max(1) as usize,
        ) as i64;
        let mut cursor = draw;
        let mut selected = String::new();
        for (k, v) in p["weights"].as_object().into_iter().flat_map(|m| m.iter()) {
            cursor -= i(v);
            if cursor < 0 {
                selected = k.clone();
                break;
            }
        }
        selected
    };
    let c_id = s(&p["case_id"]).to_owned();
    if kind == "authority_challenge" {
        let seq = i(&world["society"]["contested_authority"]["sequence"]) + 1;
        world["society"]["contested_authority"]["sequence"] = json!(seq);
        let sig = json!({"person_id":person,"person_name":world["society"]["people"][person]["name"],"day":day,"choice":choice,"decision_id":p["action_id"],"decision":world["society"]["decisions"][s(&p["action_id"])]});
        world["society"]["contested_authority"]["cases"][&c_id] = json!({"id":c_id,"serial":1,"kind":"civilian_office_dispute","objective":"incumbent_resignation","site":p["place"],"polity":p["polity"],"challenger":person,"movement":p["movement"],"basis":p["basis"],"electorate":p["basis"]["electorate"],"issued_day":day,"expires":day+DAYS,"status":"open","closed_day":-1,"opening":sig,"declarations":{person:[sig]},"responses":[],"withdrawal":{},"reason":""});
    } else {
        let person_name = world["society"]["people"][person]["name"].clone();
        let decision = world["society"]["decisions"][s(&p["action_id"])].clone();
        let mut sig = json!({"person_id":person,"person_name":person_name,"day":day,"choice":choice,"decision_id":p["action_id"],"decision":decision});
        if let Some(weights) = p.get("weights") {
            let total: i64 = weights.as_object().unwrap().values().map(i).sum();
            sig["weights"] = weights.clone();
            sig["draw"] = json!(crate::geography::roll(
                i(&world["society"]["seed"]),
                s(&p["action_id"]),
                "authority_choice",
                total as usize,
            ));
        }
        let polity_id =
            s(&world["society"]["contested_authority"]["cases"][target]["polity"]).to_owned();
        let c = &mut world["society"]["contested_authority"]["cases"][target];
        c["serial"] = json!(i(&c["serial"]) + 1);
        match kind {
            "authority_declare" => {
                if !c["declarations"][person].is_array() {
                    c["declarations"][person] = json!([]);
                }
                c["declarations"][person].as_array_mut().unwrap().push(sig);
            }
            "authority_response" => {
                c["responses"].as_array_mut().unwrap().push(sig);
                if choice == "concede" {
                    c["status"] = json!("conceded");
                    c["closed_day"] = json!(day);
                } else {
                    c["status"] = json!("resisting");
                }
            }
            _ => {
                c["status"] = json!("withdrawn");
                c["closed_day"] = json!(day);
                c["withdrawal"] = sig;
            }
        }
        if kind == "authority_response" && choice == "concede" {
            let case = world["society"]["contested_authority"]["cases"][target].clone();
            let polity = &mut world["society"]["institutions"]["polities"][&polity_id];
            polity["leader_id"] = json!("");
            polity["term_end"] = json!(-1);
            if polity.get("resignations").is_none() {
                polity["resignations"] = json!([]);
            }
            polity["resignations"].as_array_mut().unwrap().push(case);
        }
    }
    let cname = world["society"]["people"][s(&p["challenger"])]["name"].clone();
    let iname = world["society"]["people"][s(&p["incumbent"])]["name"].clone();
    let data = if kind == "authority_declare" {
        json!({"challenger_name":cname,"incumbent_name":iname,"process":"personal political choices; declarations are not armed units","contest_id":c_id,"declaration":world["society"]["contested_authority"]["cases"][target]["declarations"][person].as_array().and_then(|a|a.last()).cloned().unwrap_or(Value::Null)})
    } else {
        json!({"challenger_name":cname,"incumbent_name":iname,"process":"personal political choices; declarations are not armed units","contest":world["society"]["contested_authority"]["cases"][&c_id]})
    };
    let receipt = crate::government::record(
        world,
        p,
        match kind {
            "authority_challenge" => "authority_challenged",
            "authority_declare" => "authority_side_declared",
            "authority_response" => {
                if choice == "concede" {
                    "office_conceded"
                } else {
                    "authority_resisted"
                }
            }
            _ => "authority_withdrawn",
        },
        s(&p["polity"]),
        data,
    );
    crate::actions::complete(world, s(&p["action_id"]), receipt)?;
    Ok(json!({"committed":true,"receipt":receipt}))
}

pub fn reconcile(world: &mut Value, day: i64) -> Result<(), String> {
    reconcile_selected(world, day, None)
}

fn reconcile_selected(world: &mut Value, day: i64, only: Option<&str>) -> Result<(), String> {
    let mut ids = world["society"]["contested_authority"]["cases"]
        .as_object()
        .map(|m| m.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    ids.sort();
    for id in ids {
        if only.map_or(false, |selected| selected != id) {
            continue;
        }
        let c = world["society"]["contested_authority"]["cases"][&id].clone();
        if !LIVE.contains(&s(&c["status"]))
            || day <= i(&c["expires"])
                && current(&world["society"], &world["regional_graph"], &c, day)
        {
            continue;
        }
        let status = if day > i(&c["expires"]) {
            "expired"
        } else {
            "void"
        };
        world["society"]["contested_authority"]["cases"][&id]["status"] = json!(status);
        world["society"]["contested_authority"]["cases"][&id]["closed_day"] = json!(day);
        world["society"]["contested_authority"]["cases"][&id]["serial"] =
            json!(i(&c["serial"]) + 1);
        let site = s(&c["site"]).to_owned();
        let polity = world["society"]["institutions"]["polities"][s(&c["polity"])].clone();
        let movement = world["society"]["organizations"]["movements"][s(&c["movement"])].clone();
        let roster =
            crate::government::citizens(&world["society"], &world["regional_graph"], &site, day);
        let controller = world["regional_graph"]["sites"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|row| s(&row["id"]) == site)
            .map(|row| s(&row["controller"]).to_owned())
            .unwrap_or_default();
        let sponsor = crate::government::municipal_reform::sponsor(
            &world["society"],
            &world["regional_graph"],
            s(&c["challenger"]),
            s(&c["movement"]),
            &site,
            day,
        );
        let reason = if status == "expired" {
            "unresolved political deadline"
        } else if sponsor.as_object().map_or(true, |m| m.is_empty()) {
            "association sponsorship ended"
        } else if !same(&json!(&roster), &c["electorate"]) {
            "citizen roster changed"
        } else if controller != s(&c["polity"]) {
            "municipal control changed"
        } else if s(&polity["leader_id"]) != s(&c["basis"]["incumbent"])
            || day > i(&polity["term_end"])
        {
            "incumbent office changed"
        } else {
            "constitutional or office mandate changed"
        };
        world["society"]["contested_authority"]["cases"][&id]["reason"] = json!(reason);
        let mut unavailable = Vec::new();
        for member in crate::util::array(&c["basis"]["sponsor"]["members"]) {
            let pid = s(member);
            let local = roster.iter().any(|x| x == pid)
                && s(&world["society"]["people"][pid]["location"]) == site
                && movement["members"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| s(x) == pid));
            if !local {
                unavailable.push(json!({"person_id":pid,"person_name":world["society"]["people"][pid]["name"],"alive":world["society"]["people"][pid]["alive"],"location":world["society"]["people"][pid]["location"],"still_member":movement["members"].as_array().is_some_and(|a|a.iter().any(|x|s(x)==pid))}));
            }
        }
        let leader = s(&polity["leader_id"]);
        let coordinator = s(&movement["coordinator_id"]);
        world["society"]["contested_authority"]["cases"][&id]["closure"] = json!({
            "day":day,"controller":controller,"leader_id":polity["leader_id"],
            "leader_name":if leader.is_empty(){"vacant".to_owned()}else{s(&world["society"]["people"][leader]["name"]).to_owned()},
            "term_end":polity["term_end"],"revision":crate::government::municipal_reform::revision(&polity),
            "coordinator_id":movement["coordinator_id"],
            "coordinator_name":if coordinator.is_empty(){"vacant".to_owned()}else{s(&world["society"]["people"][coordinator]["name"]).to_owned()},
            "citizens":roster,"unavailable_sponsors":unavailable
        });
        crate::history::record(
            world,
            "government",
            "authority_contest_closed",
            s(&c["polity"]),
            json!({"contest":world["society"]["contested_authority"]["cases"][&id],"challenger_name":world["society"]["people"][s(&c["challenger"])]["name"],"incumbent_name":world["society"]["people"][s(&c["basis"]["incumbent"])]["name"]}),
            day,
            &format!("decision/{}", s(&c["opening"]["decision_id"])),
            json!([]),
        );
    }
    Ok(())
}

pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    while !process_job(world, "reform_contestation", day)? {}
    Ok(())
}

/// Process one durable contest-review unit, preserving the source stage cursor.
pub fn process_job(world: &mut Value, _step: &str, day: i64) -> Result<bool, String> {
    if !world["society"]["contested_authority"].is_object()
        || world["society"]["institutions"]["autonomous"] != true
        || i(&world["society"]["contested_authority"]["last_day"]) >= day
    {
        return Ok(true);
    }
    if !world["regional_graph"]["day_work"].is_object() {
        world["regional_graph"]["day_work"] = json!({"version":1,"day":day,"stage":2});
    }
    if world["regional_graph"]["day_work"]["contest_work"].is_null() {
        let mut roster: Vec<String> = world["society"]["contested_authority"]["cases"]
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        roster.sort();
        world["regional_graph"]["day_work"]["contest_work"] =
            json!({"version":1,"serial":1,"phase":0,"index":0,"roster":roster,"member":0,"step":0});
        return Ok(false);
    }
    let mut w = world["regional_graph"]["day_work"]["contest_work"].clone();
    w["serial"] = json!(i(&w["serial"]) + 1);
    let phase = i(&w["phase"]);
    let index = i(&w["index"]) as usize;
    let roster = crate::util::array(&w["roster"]).to_vec();
    let next = |w: &mut Value, phase: Option<i64>, roster: Option<Value>| {
        w["member"] = json!(0);
        w["step"] = json!(0);
        if let Some(p) = phase {
            w["phase"] = json!(p);
            w["index"] = json!(0);
            w["roster"] = roster.unwrap_or(json!([]));
        } else {
            w["index"] = json!(i(&w["index"]) + 1);
        }
    };
    match phase {
        0 => {
            if index >= roster.len() {
                next(&mut w, Some(1), Some(json!(roster)));
            } else {
                reconcile_selected(world, day, Some(s(&roster[index])))?;
                next(&mut w, None, None);
            }
        }
        1 => {
            if index >= roster.len() {
                let mut ids: Vec<String> = world["society"]["institutions"]["proposals"]
                    .as_object()
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                ids.sort();
                next(&mut w, Some(2), Some(json!(ids)));
            } else {
                let id = s(&roster[index]).to_owned();
                let c = world["society"]["contested_authority"]["cases"][&id].clone();
                if !LIVE.contains(&s(&c["status"])) {
                    next(&mut w, None, None);
                } else {
                    let step = i(&w["step"]);
                    let member = i(&w["member"]) as usize;
                    let electorate = crate::util::array(&c["electorate"]);
                    if step == 0 && member < electorate.len() {
                        let p = propose(
                            &world["society"],
                            &world["regional_graph"],
                            "authority_declare",
                            s(&electorate[member]),
                            &id,
                            day,
                        );
                        if !p.as_object().map_or(true, |m| m.is_empty()) {
                            let _ = commit(world, &p)?;
                        }
                        w["member"] = json!(member + 1);
                    } else if step == 0 {
                        w["step"] = json!(1);
                    } else if step == 1 {
                        let p = propose(
                            &world["society"],
                            &world["regional_graph"],
                            "authority_response",
                            s(&c["basis"]["incumbent"]),
                            &id,
                            day,
                        );
                        if !p.as_object().map_or(true, |m| m.is_empty()) {
                            let _ = commit(world, &p)?;
                        }
                        w["step"] = json!(2);
                    } else {
                        let p = propose(
                            &world["society"],
                            &world["regional_graph"],
                            "authority_withdraw",
                            s(&c["challenger"]),
                            &id,
                            day,
                        );
                        if !p.as_object().map_or(true, |m| m.is_empty()) {
                            let _ = commit(world, &p)?;
                        }
                        next(&mut w, None, None);
                    }
                }
            }
        }
        2 => {
            if index >= roster.len() {
                next(&mut w, Some(3), Some(json!([])));
            } else {
                let id = s(&roster[index]).to_owned();
                let bill = world["society"]["institutions"]["proposals"][&id].clone();
                if bill["bill_kind"] == "reform"
                    && bill["status"] == "refused"
                    && crate::geography::roll(
                        i(&world["society"]["seed"]),
                        &id,
                        "authority_review",
                        7,
                    ) as i64
                        == day.rem_euclid(7)
                {
                    let p = propose(
                        &world["society"],
                        &world["regional_graph"],
                        "authority_challenge",
                        s(&bill["initiator_id"]),
                        &id,
                        day,
                    );
                    if !p.as_object().map_or(true, |m| m.is_empty()) {
                        let _ = commit(world, &p)?;
                    }
                }
                next(&mut w, None, None);
            }
        }
        _ => {
            world["society"]["contested_authority"]["last_day"] = json!(day);
            world["regional_graph"]["day_work"]
                .as_object_mut()
                .map(|m| m.remove("contest_work"));
            return Ok(true);
        }
    }
    world["regional_graph"]["day_work"]["contest_work"] = w;
    Ok(false)
}

pub fn work_errors(world: &Value) -> Vec<String> {
    let day = &world["regional_graph"]["day_work"];
    let Some(w) = day.get("contest_work") else {
        return vec![];
    };
    if !crate::util::whole(&day["version"], 3, 17)
        || i(&day["stage"]) != 2
        || day.get("leadership_work").is_some()
        || !w.is_object()
        || w.as_object().map_or(0, |m| m.len()) != 7
        || ![
            "version", "serial", "phase", "index", "roster", "member", "step",
        ]
        .iter()
        .all(|k| w.get(k).is_some())
        || !crate::util::whole(&w["version"], 1, 1)
        || !crate::util::whole(&w["serial"], 1, (2 * 100_000 + LIMIT * 16 + 32) as i64)
        || !crate::util::whole(&w["phase"], 0, 3)
        || !w["roster"]
            .as_array()
            .is_some_and(|a| a.len() <= LIMIT && a.iter().all(Value::is_string))
        || !crate::util::whole(
            &w["index"],
            0,
            crate::util::array(&w["roster"]).len() as i64,
        )
        || !crate::util::whole(&w["member"], 0, 100_000)
        || !crate::util::whole(&w["step"], 0, 2)
    {
        return vec!["Invalid contested authority work cursor".into()];
    }
    let phase = i(&w["phase"]);
    let index = i(&w["index"]) as usize;
    if (phase != 1 || index == crate::util::array(&w["roster"]).len())
        && (i(&w["member"]) != 0 || i(&w["step"]) != 0)
        || phase == 3 && !crate::util::array(&w["roster"]).is_empty()
    {
        return vec!["Invalid contested authority work position".into()];
    }
    let roster: Vec<String> = crate::util::array(&w["roster"])
        .iter()
        .map(|v| s(v).to_owned())
        .collect();
    let mut expected: Vec<String> = if phase <= 1 {
        world["society"]["contested_authority"]["cases"]
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    } else if phase == 2 {
        world["society"]["institutions"]["proposals"]
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    } else {
        vec![]
    };
    expected.sort();
    if roster != expected {
        return vec!["Contested authority work omitted registered entities".into()];
    }
    if phase == 1
        && index < roster.len()
        && i(&w["member"])
            > crate::util::array(
                &world["society"]["contested_authority"]["cases"][&roster[index]]["electorate"],
            )
            .len() as i64
    {
        return vec!["Contested authority cursor exceeds its actual residents".into()];
    }
    vec![]
}
