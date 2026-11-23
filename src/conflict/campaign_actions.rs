use serde_json::{json, Value};

fn place(graph: &Value, loc: &str) -> String {
    crate::util::array(&graph["groups"])
        .iter()
        .find(|g| crate::util::s(&g["id"]) == loc)
        .map(|g| crate::util::s(&g["location"]).to_owned())
        .unwrap_or_else(|| loc.to_owned())
}
fn base(state: &Value, graph: &Value, kind: &str, person: &str, day: i64) -> Value {
    if !state["campaigns"].is_object()
        || !state["organizations"].is_object()
        || !state["institutions"].is_object()
        || crate::util::i(&graph["simulation_day"]) != day - 1
    {
        return json!({});
    }
    let p = &state["people"][person];
    let loc = crate::util::s(&p["location"]);
    let physical = place(graph, loc);
    let site = crate::util::array(&graph["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == physical);
    if p.is_null()
        || p["alive"] != true
        || day - crate::util::i(&p["born_day"]) < 18 * 365
        || !crate::residents::available_workers_in_state(state, loc, day, kind)
            .iter()
            .any(|id| id == person)
        || site.map_or(true, |s| {
            s["kind"] != "settlement"
                || ["abandoned", "ruined"].contains(&crate::util::s(&s["status"]))
        })
    {
        return json!({});
    }
    json!({"day":day,"site":loc,"place":physical,"person_id":person,"workers":1,"eligible_workers":[person],"expected_person":{"weights":p["weights"],"memberships":crate::residents::organizations::memberships(state,person)}})
}
fn source(state: &Value, call: &Value, day: i64) -> Value {
    let mut ids = crate::util::object(&state["militia"]["records"])
        .into_iter()
        .flat_map(|m| m.keys().cloned())
        .collect::<Vec<_>>();
    ids.sort();
    for id in ids {
        let row = &state["militia"]["records"][&id];
        let person = crate::util::s(&row["person_id"]);
        let meal = &state["people"][person]["reproductive"]["food"];
        let duties = crate::util::array(&row["duties"]);
        if row["call"] != call["id"]
            || row["person_id"] == call["leader"]
            || row["status"] != "enlisted"
            || day > crate::util::i(&row["until_day"])
            || crate::conflict::militia::allegiance(state, call, person, day)
                != crate::util::s(&call["side"])
            || state["people"][person]["alive"] != true
            || state["people"][person]["location"] != call["site"]
            || crate::util::i(&row["tool"]["uses"]) < 1
            || duties.is_empty()
            || crate::util::i(&duties[duties.len() - 1]["day"]) != day - 1
            || crate::util::i(&meal["day"]) != day - 1
            || meal["score"] != 100
        {
            continue;
        }
        return json!({"lease":row,"meal":meal,"person_name":state["people"][person]["name"],"person_alive":true,"location":state["people"][person]["location"],"observed_day":day});
    }
    json!({})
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
        "campaign_start",
        "campaign_join",
        "campaign_leave",
        "campaign_close",
    ]
    .contains(&kind)
    {
        return json!({});
    }
    let mut p = base(state, graph, kind, person, day);
    if p.as_object().map_or(true, |m| m.is_empty()) {
        return json!({});
    }
    p["kind"] = json!(kind);
    p["target"] = json!(target);
    p["action_id"] = json!(format!(
        "{}/campaign/{kind}/{person}/{day}",
        crate::util::s(&graph["world"])
    ));
    let root = &state["campaigns"];
    if kind == "campaign_start" {
        let call = &state["militia"]["calls"][target];
        if call.is_null()
            || call.get("campaign").is_some()
            || crate::util::s(&call["leader"]) != person
            || crate::util::s(&call["site"]) != crate::util::s(&p["place"])
            || !crate::conflict::militia::current(state, graph, call, day)
            || crate::util::object(&root["records"]).map_or(0, |m| m.len()) >= super::LIMIT
            || crate::util::object(&root["records"])
                .into_iter()
                .flat_map(|m| m.values())
                .any(|c| c["contest"] == call["contest"] && c["side"] == call["side"])
        {
            return json!({});
        }
        let follower = source(state, call, day);
        if follower.as_object().map_or(true, |m| m.is_empty()) {
            return json!({});
        }
        let contest = crate::util::s(&call["contest"]);
        let c = &state["contested_authority"]["cases"][contest];
        let platform = if call["side"] == "challenger" {
            c["basis"]["platform"].clone()
        } else {
            let polity = &state["institutions"]["polities"][crate::util::s(&call["polity"])];
            let constitution = crate::util::array(&polity["amendments"])
                .last()
                .unwrap_or(&polity["charter"]);
            constitution
                .get("platform")
                .cloned()
                .unwrap_or(c["basis"]["platform"].clone())
        };
        let id = format!("campaign/{}", crate::util::i(&root["sequence"]) + 1);
        p["campaign"] = json!(id);
        p["contest"] = call["contest"].clone();
        p["side"] = call["side"].clone();
        p["leader"] = json!(person);
        p["polity"] = call["polity"].clone();
        p["source_call"] = call.clone();
        p["source"] = follower;
        p["platform"] = platform;
        p["call"] = call.clone();
    } else {
        let c = &root["records"][target];
        if c.is_null()
            || !super::current(state, graph, c, day)
            || crate::util::s(&c["site"]) != crate::util::s(&p["place"])
        {
            return json!({});
        }
        let past = crate::util::array(&c["members"][person]);
        if kind == "campaign_close" {
            if c["leader"] != person {
                return json!({});
            }
        } else if person == crate::util::s(&c["leader"])
            || !past.is_empty() && day - crate::util::i(&past[past.len() - 1]["day"]) < 7
            || past.len() >= 16
        {
            return json!({});
        } else if kind == "campaign_join" {
            if super::pledged(c, person, day)
                || past.is_empty()
                    && crate::util::object(&c["members"]).map_or(0, |m| m.len()) >= super::MEMBERS
            {
                return json!({});
            }
            p["fit"] = json!(crate::residents::organizations::fit(
                state,
                person,
                &c["platform"]
            ));
        } else if !super::pledged(c, person, day) {
            return json!({});
        }
        if ["campaign_start", "campaign_join"].contains(&kind) {
            for other in crate::util::object(&root["records"])
                .into_iter()
                .flat_map(|m| m.values())
            {
                if other["contest"] == c["contest"]
                    && other["id"] != c["id"]
                    && super::members(state, other, day, false)
                        .iter()
                        .any(|id| id == person)
                {
                    return json!({});
                }
            }
        }
        p["campaign"] = json!(target);
        p["contest"] = c["contest"].clone();
        p["side"] = c["side"].clone();
        p["leader"] = c["leader"].clone();
        p["polity"] = c["polity"].clone();
        p["serial"] = c["serial"].clone();
        p["platform"] = c["platform"].clone();
    }
    p["campaign_context"] = json!({"campaign":p["campaign"],"contest":p["contest"],"side":p["side"],"leader":p["leader"],"platform":p["platform"]});
    for key in ["source", "source_call"] {
        if let Some(value) = p.get(key) {
            p["campaign_context"][key] = value.clone();
        }
    }
    p
}

pub fn commit(world: &mut Value, p: &Value) -> Result<Value, String> {
    let kind = crate::util::s(&p["kind"]);
    let person = crate::util::s(&p["person_id"]);
    let target = crate::util::s(&p["target"]);
    let day = crate::util::i(&p["day"]);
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
    if let Err(error) = crate::actions::claim(world, p) {
        return Ok(json!({"committed":false,"reason":error}));
    }
    let action = crate::util::s(&p["action_id"]).to_owned();
    let decision = world["society"]["decisions"][&action].clone();
    let choice = if ["campaign_start", "campaign_join"].contains(&kind) {
        "join"
    } else if kind == "campaign_close" {
        "close"
    } else {
        "leave"
    };
    let signature = json!({"person_id":person,"person_name":world["society"]["people"][person]["name"],"day":day,"choice":choice,"decision_id":action,"decision":decision});
    if kind == "campaign_start" {
        let site_name =
            crate::util::s(&world["society"]["sites"][crate::util::s(&p["place"])]["name"])
                .to_owned();
        let root = &mut world["society"]["campaigns"];
        root["sequence"] = json!(crate::util::i(&root["sequence"]) + 1);
        let id = crate::util::s(&p["campaign"]);
        let serial = id
            .rsplit('/')
            .next()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(crate::util::i(&root["sequence"]));
        let side = crate::util::s(&p["side"]);
        let c = json!({"id":id,"serial":serial,"contest":p["contest"],"source_call":p["source_call"],"source":p["source"],"site":p["place"],"polity":p["polity"],"side":side,"leader":person,"platform":p["platform"],"issued_day":day,"expires":day+super::DAYS,"status":"open","closed_day":-1,"reason":"","opening":signature,"members":{person:[signature]},"closing":{},"name":format!("{site_name} {} Campaign {serial}",if side=="challenger"{"Reform"}else{"Continuity"}),"objective":if side=="challenger"{"replace original incumbent"}else{"defend original incumbent"}});
        root["records"][id] = c;
        // Founding cites existing civilian service; it does not transfer its
        // authority or extend its leases (resident_campaigns.gd::commit).
    } else {
        let c = &mut world["society"]["campaigns"]["records"][target];
        c["serial"] = json!(crate::util::i(&c["serial"]) + 1);
        if kind == "campaign_close" {
            c["status"] = json!("closed");
            c["closed_day"] = json!(day);
            c["reason"] = json!("actual leader ended the campaign");
            c["closing"] = signature.clone();
        } else {
            if !c["members"].is_object() {
                c["members"] = json!({});
            }
            if !c["members"][person].is_array() {
                c["members"][person] = json!([]);
            }
            c["members"][person]
                .as_array_mut()
                .unwrap()
                .push(signature.clone());
        }
    }
    let camp_id = if kind == "campaign_start" {
        crate::util::s(&p["campaign"])
    } else {
        target
    };
    let chunk = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == crate::util::s(&p["place"]))
        .map(|s| s["chunk"].clone())
        .unwrap_or(json!([]));
    let receipt = crate::history::record(
        world,
        "government",
        kind,
        camp_id,
        json!({"action_id":action,"campaign_id":camp_id,"leader_name":world["society"]["people"][crate::util::s(&p["leader"])]["name"],"site":p["place"],"signature":signature,"campaign":world["society"]["campaigns"]["records"][camp_id]}),
        day,
        &format!("decision/{action}"),
        chunk,
    );
    crate::actions::complete_action(&mut world["regional_graph"], &action, receipt);
    crate::residents::complete(world, &action, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt}))
}
