use serde_json::{json, Value};

fn physical_place(graph: &Value, location: &str) -> String {
    crate::util::array(&graph["groups"])
        .iter()
        .find(|g| crate::util::s(&g["id"]) == location)
        .map(|g| crate::util::s(&g["location"]).to_owned())
        .unwrap_or_else(|| location.to_owned())
}
fn contest_current(c: &Value, graph: &Value, day: i64) -> bool {
    crate::util::s(&c["status"]) == "resisting"
        && day <= crate::util::i(&c["expires"])
        && crate::util::array(&graph["sites"]).iter().any(|s| {
            crate::util::s(&s["id"]) == crate::util::s(&c["site"])
                && !["abandoned", "ruined"].contains(&crate::util::s(&s["status"]))
        })
}
fn base(state: &Value, graph: &Value, kind: &str, person: &str, day: i64) -> Value {
    if !state["institutions"].is_object() || !state["organizations"].is_object() {
        return json!({});
    }
    let p = &state["people"][person];
    let loc = crate::util::s(&p["location"]);
    let place = physical_place(graph, loc);
    let Some(site) = crate::util::array(&graph["sites"])
        .iter()
        .find(|s| crate::util::s(&s["id"]) == place)
    else {
        return json!({});
    };
    if p.is_null()
        || p["alive"] != true
        || day - crate::util::i(&p["born_day"]) < 18 * 365
        || !crate::residents::available_workers_in_state(state, loc, day, kind)
            .iter()
            .any(|id| id == person)
        || site["kind"] != "settlement"
        || ["abandoned", "ruined"].contains(&crate::util::s(&site["status"]))
    {
        return json!({});
    }
    json!({"kind":kind,"person_id":person,"day":day,"site":loc,"place":place,"workers":1,"eligible_workers":[person],"expected_person":{"weights":p["weights"],"memberships":crate::residents::organizations::memberships(state,person)}})
}

pub fn propose(
    state: &Value,
    graph: &Value,
    kind: &str,
    person: &str,
    target: &str,
    day: i64,
) -> Value {
    if !state["militia"].is_object() || crate::util::i(&graph["simulation_day"]) != day - 1 {
        return json!({});
    }
    let mut p = base(state, graph, kind, person, day);
    if p.is_null() || p.as_object().map_or(true, |m| m.is_empty()) {
        return json!({});
    }
    p["target"] = json!(target);
    p["sequence"] = state["militia"]["sequence"].clone();
    let code = match kind {
        "militia_call" => "c",
        "militia_volunteer" => "v",
        "militia_cancel" => "x",
        "militia_authorize" => "a",
        "militia_duty" => "d",
        "militia_return" => "r",
        "militia_recover" => "g",
        _ => return json!({}),
    };
    p["action_id"] = json!(format!(
        "{}/militia/{code}/{person}/{day}",
        crate::util::s(&graph["world"])
    ));
    let root = &state["militia"];
    if kind == "militia_call" {
        let campaign = &state["campaigns"]["records"][target];
        let contest_id = if campaign.is_object() {
            crate::util::s(&campaign["contest"])
        } else {
            target
        };
        let c = &state["contested_authority"]["cases"][contest_id];
        if c.is_null()
            || crate::util::s(&c["site"]) != crate::util::s(&p["place"])
            || crate::util::object(&root["calls"]).map_or(0, |m| m.len())
                >= crate::conflict::militia::LIMIT
        {
            return json!({});
        }
        if campaign.is_object() {
            if crate::util::s(&campaign["leader"]) != person
                || !crate::conflict::campaigns::command_ready(state, graph, campaign, day)
                || crate::util::object(&root["calls"])
                    .into_iter()
                    .flat_map(|m| m.values())
                    .any(|r| r["campaign"] == target)
            {
                return json!({});
            }
            p["campaign"] = json!(target);
            p["side"] = campaign["side"].clone();
            p["expires"] = campaign["expires"].clone();
        } else {
            if c["status"] != "resisting"
                || !contest_current(c, graph, day)
                || person != crate::util::s(&c["challenger"])
                    && person != crate::util::s(&c["basis"]["incumbent"])
            {
                return json!({});
            }
            let side = if person == crate::util::s(&c["challenger"]) {
                "challenger"
            } else {
                "loyalist"
            };
            if crate::util::object(&root["calls"])
                .into_iter()
                .flat_map(|m| m.values())
                .any(|r| {
                    r.get("campaign").is_none() && r["contest"] == contest_id && r["side"] == side
                })
            {
                return json!({});
            }
            p["side"] = json!(side);
            p["expires"] = c["expires"].clone();
        }
        p["contest"] = json!(contest_id);
        p["contest_serial"] = c["serial"].clone();
        p["polity"] = c["polity"].clone();
        p["call"] = json!(format!(
            "militia-call/{}",
            crate::util::i(&root["sequence"]) + 1
        ));
    } else if kind == "militia_volunteer" {
        let call = &root["calls"][target];
        let place = crate::util::s(&p["place"]);
        let household = crate::util::s(&state["people"][person]["household_id"]);
        if call.is_null()
            || !crate::conflict::militia::current(state, graph, call, day)
            || crate::util::s(&call["site"]) != place
            || crate::util::object(&root["records"]).map_or(0, |m| m.len())
                >= crate::conflict::militia::LIMIT
            || crate::util::object(&root["records"])
                .into_iter()
                .flat_map(|m| m.values())
                .any(|r| {
                    r["person_id"] == person
                        && ["pending", "enlisted", "return_due", "fallen"]
                            .contains(&crate::util::s(&r["status"]))
                })
            || crate::conflict::militia::allegiance(state, call, person, day)
                != crate::util::s(&call["side"])
        {
            return json!({});
        }
        let owned = crate::residents::assets::account(state, place, household);
        if crate::util::i(&owned["axe"]) < 1
            || crate::util::i(&owned["tool_uses"]) < 1
            || crate::conflict::militia::representative(state, household, place, day, graph)
                .is_empty()
        {
            return json!({});
        }
        p["call"] = call["id"].clone();
        p["contest"] = call["contest"].clone();
        p["side"] = call["side"].clone();
        p["polity"] = call["polity"].clone();
        if call.get("campaign").is_some() {
            p["campaign"] = call["campaign"].clone();
        }
        p["household"] = json!(household);
        p["expected_owned"] = owned;
        p["service_terms"] = json!({"call":call["id"],"household":household,"expires":(day+crate::conflict::militia::LEASE_DAYS).min(crate::util::i(&call["expires"])),"max_service_days":crate::conflict::militia::LEASE_DAYS,"joint_equipment_receipt":true,"return_owned_equipment":true});
    } else {
        let row = &root["records"][target];
        if row.is_null() || crate::util::s(&row["site"]) != crate::util::s(&p["place"]) {
            return json!({});
        }
        let call = &root["calls"][crate::util::s(&row["call"])];
        p["expected_record"] = row.clone();
        p["household"] = row["household"].clone();
        p["call"] = call["id"].clone();
        p["contest"] = call["contest"].clone();
        p["side"] = call["side"].clone();
        p["polity"] = call["polity"].clone();
        if call.get("campaign").is_some() {
            p["campaign"] = call["campaign"].clone();
        }
        match kind {
            "militia_cancel" => {
                if row["status"] != "pending" || row["person_id"] != person {
                    return json!({});
                }
                p["current_side"] = json!(crate::conflict::militia::allegiance(
                    state, call, person, day
                ));
            }
            "militia_authorize" => {
                let subject = crate::util::s(&row["person_id"]);
                let household = crate::util::s(&row["household"]);
                let place = crate::util::s(&row["site"]);
                if row["status"] != "pending"
                    || day > crate::util::i(&row["expires"])
                    || !crate::conflict::militia::current(state, graph, call, day)
                    || crate::conflict::militia::representative(state, household, place, day, graph)
                        != person
                    || state["people"][subject]["alive"] != true
                    || crate::util::s(&state["people"][subject]["location"]) != place
                    || crate::conflict::militia::allegiance(state, call, subject, day)
                        != crate::util::s(&call["side"])
                    || crate::conflict::militia::held(state, subject).is_some()
                {
                    return json!({});
                }
                let owned = crate::residents::assets::account(state, place, household);
                let axes = crate::util::i(&owned["axe"]);
                let uses = (crate::util::i(&owned["tool_uses"]) + axes - 1) / axes.max(1);
                if axes < 1 || crate::util::i(&owned["tool_uses"]) < 1 {
                    return json!({});
                }
                let eligible = if subject == person {
                    vec![person.to_owned()]
                } else {
                    vec![person.to_owned(), subject.to_owned()]
                };
                if eligible.iter().any(|id| {
                    !crate::residents::available_workers_in_state(state, place, day, kind)
                        .iter()
                        .any(|v| v == id)
                }) {
                    return json!({});
                }
                p["eligible_workers"] = json!(eligible);
                p["workers"] = json!(p["eligible_workers"].as_array().unwrap().len());
                p["expected_owned"] = owned.clone();
                p["uses"] = json!(uses);
                p["expected_depot"] = json!({"axes":state["sites"][place]["tools"]["axe"],"uses":state["sites"][place]["tool_uses"]});
                let fit = crate::residents::organizations::fit(state, person, &call["platform"]);
                p["loan_weights"] = json!({"lend":state["people"][person]["weights"].get("militia_lend").map(crate::util::i).unwrap_or(fit).max(0),"refuse":state["people"][person]["weights"].get("militia_refuse").map(crate::util::i).unwrap_or(100-fit+20).max(0)});
            }
            "militia_duty" => {
                let site = crate::util::array(&graph["sites"])
                    .iter()
                    .find(|s| crate::util::s(&s["id"]) == crate::util::s(&p["place"]));
                let Some(site) = site else { return json!({}) };
                let food = &state["people"][person]["reproductive"]["food"];
                if row["person_id"] != person
                    || row["status"] != "enlisted"
                    || day > crate::util::i(&row["until_day"])
                    || crate::util::i(&row["tool"]["uses"]) < 1
                    || !crate::conflict::militia::current(state, graph, call, day)
                    || crate::conflict::militia::allegiance(state, call, person, day)
                        != crate::util::s(&call["side"])
                    || crate::util::i(&site["food_reserve"]) < crate::util::i(&site["population"])
                    || crate::util::i(&food["day"]) != day - 1
                    || crate::util::i(&food["score"]) < 100
                {
                    return json!({});
                }
                p["food"] = json!({"reserve":site["food_reserve"],"population":site["population"],"previous_meal":food});
            }
            "militia_return" => {
                if row["person_id"] != person
                    || !["enlisted", "return_due", "fallen"]
                        .contains(&crate::util::s(&row["status"]))
                {
                    return json!({});
                }
            }
            "militia_recover" => {
                if state["people"][crate::util::s(&row["person_id"])]["alive"] == true
                    || !["enlisted", "return_due", "fallen"]
                        .contains(&crate::util::s(&row["status"]))
                    || crate::conflict::militia::representative(
                        state,
                        crate::util::s(&row["household"]),
                        crate::util::s(&row["site"]),
                        day,
                        graph,
                    ) != person
                {
                    return json!({});
                }
            }
            _ => return json!({}),
        }
    }
    p["militia_context"] = json!({"kind":kind,"target":target,"site":p["place"],"call":p["call"],"contest":p["contest"],"side":p["side"],"campaign":p.get("campaign").cloned().unwrap_or(json!("")),"household":p["household"],"expected_record":p["expected_record"],"expected_owned":p["expected_owned"],"expected_depot":p["expected_depot"],"uses":p["uses"],"food":p["food"],"service_terms":p["service_terms"],"loan_weights":p["loan_weights"]});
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
    let signature = json!({"person_id":person,"person_name":world["society"]["people"][person]["name"],"day":day,"choice":"accepted","decision_id":action,"decision":decision});
    let mut data = json!({"action_id":action,"signature":signature,"effects":{}});
    let mut society = world["society"].clone();
    let opening_axes = crate::conflict::militia::total_axes(&society);
    let mut root = society["militia"].clone();
    match kind {
        "militia_call" => {
            if crate::util::i(&root["opening_axes"]) < 0 {
                root["opening_axes"] = json!(opening_axes);
                root["equipment_day"] = json!(day)
            }
            root["sequence"] = json!(crate::util::i(&root["sequence"]) + 1);
            let id = format!("militia-call/{}", crate::util::i(&root["sequence"]));
            let mut row = json!({"id":id,"contest":p["contest"],"polity":p["polity"],"site":p["place"],"side":p["side"],"leader":person,"issued_day":day,"expires":p["expires"],"status":"open","closed_day":-1,"approval":signature});
            if p.get("campaign").is_some() {
                row["campaign"] = p["campaign"].clone();
            }
            root["calls"][&id] = row.clone();
            data["call"] = row;
        }
        "militia_volunteer" => {
            root["sequence"] = json!(crate::util::i(&root["sequence"]) + 1);
            let id = format!("militia-lease/{}", crate::util::i(&root["sequence"]));
            let row = json!({"id":id,"call":p["call"],"site":p["place"],"household":p["household"],"person_id":person,"issued_day":day,"expires":p["service_terms"]["expires"],"until_day":-1,"status":"pending","request":signature,"authorization":{},"loaned_uses":0,"tool":{"axe":0,"uses":0},"duties":[],"returned":{},"closed_day":-1,"reason":""});
            root["records"][&id] = row.clone();
            data["unit"] = row;
        }
        "militia_cancel" => {
            let row = &mut root["records"][target];
            row["status"] = json!("cancelled");
            row["closed_day"] = json!(day);
            row["cancellation"] = signature;
            data["unit"] = row.clone();
        }
        "militia_authorize" => {
            let mut row = root["records"][target].clone();
            let weights = &p["loan_weights"];
            let total = crate::util::i(&weights["lend"]) + crate::util::i(&weights["refuse"]);
            if total <= 0 {
                return Ok(json!({"committed":false,"reason":"no_equipment_choice"}));
            }
            let draw = crate::geography::roll(
                crate::util::i(&society["seed"]),
                &action,
                "militia_loan",
                total as usize,
            ) as i64;
            let lend = draw < crate::util::i(&weights["lend"]);
            row["authorization"] = json!({"signature":signature,"weights":weights,"inputs":{"owned":p["expected_owned"],"depot":p["expected_depot"],"uses":p["uses"]},"draw":draw,"choice":if lend{"lend"}else{"refuse"}});
            if lend {
                let site = crate::util::s(&row["site"]).to_owned();
                let hh = crate::util::s(&row["household"]).to_owned();
                society["sites"][&site]["household_assets"][&hh]["axe"] = json!(
                    crate::util::i(&society["sites"][&site]["household_assets"][&hh]["axe"]) - 1
                );
                society["sites"][&site]["household_assets"][&hh]["tool_uses"] = json!(
                    crate::util::i(&society["sites"][&site]["household_assets"][&hh]["tool_uses"])
                        - crate::util::i(&p["uses"])
                );
                society["sites"][&site]["tools"]["axe"] =
                    json!(crate::util::i(&society["sites"][&site]["tools"]["axe"]) - 1);
                society["sites"][&site]["tool_uses"] = json!(
                    crate::util::i(&society["sites"][&site]["tool_uses"])
                        - crate::util::i(&p["uses"])
                );
                row["status"] = json!("enlisted");
                row["loaned_uses"] = p["uses"].clone();
                row["until_day"] = json!((day + crate::conflict::militia::LEASE_DAYS).min(
                    crate::util::i(&root["calls"][crate::util::s(&row["call"])]["expires"])
                ));
                row["tool"] = json!({"axe":1,"uses":p["uses"]});
                root["assignments"][crate::util::s(&row["person_id"])] = json!(target);
                let ledger = &mut root["ledger"][&site][&hh];
                if !ledger.is_object() {
                    *ledger = json!({"axes_lent":0,"axes_returned":0,"uses_lent":0,"uses_returned":0,"uses_spent":0});
                }
                ledger["axes_lent"] = json!(crate::util::i(&ledger["axes_lent"]) + 1);
                ledger["uses_lent"] =
                    json!(crate::util::i(&ledger["uses_lent"]) + crate::util::i(&p["uses"]));
            } else {
                row["status"] = json!("declined");
                row["closed_day"] = json!(day);
            }
            root["records"][target] = row.clone();
            data["unit"] = row.clone();
        }
        "militia_duty" => {
            let mut row = root["records"][target].clone();
            row["tool"]["uses"] = json!((crate::util::i(&row["tool"]["uses"]) - 1).max(0));
            row["duties"].as_array_mut().unwrap().push(signature);
            let ledger = &mut root["ledger"][crate::util::s(&row["site"])]
                [crate::util::s(&row["household"])];
            ledger["uses_spent"] = json!(crate::util::i(&ledger["uses_spent"]) + 1);
            root["records"][target] = row.clone();
            data["unit_id"] = json!(target);
            data["remaining_uses"] = row["tool"]["uses"].clone();
            data["food_observation"] = p["food"].clone();
        }
        "militia_return" | "militia_recover" => {
            let mut row = root["records"][target].clone();
            let site = crate::util::s(&row["site"]).to_owned();
            let hh = crate::util::s(&row["household"]).to_owned();
            let uses = crate::util::i(&row["tool"]["uses"]);
            society["sites"][&site]["household_assets"][&hh]["axe"] = json!(
                crate::util::i(&society["sites"][&site]["household_assets"][&hh]["axe"])
                    + crate::util::i(&row["tool"]["axe"])
            );
            society["sites"][&site]["household_assets"][&hh]["tool_uses"] = json!(
                crate::util::i(&society["sites"][&site]["household_assets"][&hh]["tool_uses"])
                    + uses
            );
            society["sites"][&site]["tools"]["axe"] = json!(
                crate::util::i(&society["sites"][&site]["tools"]["axe"])
                    + crate::util::i(&row["tool"]["axe"])
            );
            society["sites"][&site]["tool_uses"] =
                json!(crate::util::i(&society["sites"][&site]["tool_uses"]) + uses);
            let ledger = &mut root["ledger"][&site][&hh];
            ledger["axes_returned"] = json!(
                crate::util::i(&ledger["axes_returned"]) + crate::util::i(&row["tool"]["axe"])
            );
            ledger["uses_returned"] = json!(crate::util::i(&ledger["uses_returned"]) + uses);
            row["returned"] = json!({"signature":signature,"uses":uses});
            row["tool"] = json!({"axe":0,"uses":0});
            row["status"] = json!("released");
            row["closed_day"] = json!(day);
            root["assignments"]
                .as_object_mut()
                .map(|m| m.remove(crate::util::s(&row["person_id"])));
            root["records"][target] = row.clone();
            data["unit"] = row.clone();
        }
        _ => return Ok(json!({"committed":false,"reason":"unsupported_militia_action"})),
    }
    society["militia"] = root;
    world["society"] = society;
    let receipt = crate::history::record(
        world,
        "government",
        kind,
        crate::util::s(&p["place"]),
        data,
        day,
        &format!("decision/{action}"),
        crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .find(|s| crate::util::s(&s["id"]) == crate::util::s(&p["place"]))
            .map(|s| s["chunk"].clone())
            .unwrap_or(json!([])),
    );
    crate::actions::complete_action(&mut world["regional_graph"], &action, receipt);
    crate::residents::complete(world, &action, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt}))
}
