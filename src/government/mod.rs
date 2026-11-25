//! Resident-ratified municipal authority, finite public cash, and contracted work.
use serde_json::{json, Value};

pub mod municipal_reform;
pub mod food_authority;
pub mod food_grants;
pub mod food_stores;
pub mod food_notices;
mod locations;
pub(crate) const LIMIT: usize = 128;
const BILL_DAYS: i64 = 30;
const TERM_DAYS: i64 = 90;
const REPAIR_PRICE: i64 = 2;
const MANDATE_DAYS: i64 = 90;

pub fn initialize(state: &mut Value, day: i64) {
    if state.get("institutions").is_none() {
        state["institutions"] = json!({"version":1,"started_day":day,"last_day":day,"sequence":0,"autonomous":true,"proposals":{},"polities":{},"treasuries":{},"mandates":{}});
    }
}

pub fn home<'a>(state: &'a Value, graph: &'a Value, person: &'a Value) -> &'a str {
    resolve_home(
        state,
        person,
        |location| {
            crate::util::array(&graph["sites"])
                .iter()
                .find(|v| crate::util::s(&v["id"]) == location)
        },
        |location| {
            crate::util::array(&graph["groups"])
                .iter()
                .find(|v| crate::util::s(&v["id"]) == location)
        },
    )
}

fn resolve_home<'a>(
    state: &'a Value,
    person: &'a Value,
    site_at: impl FnOnce(&str) -> Option<&'a Value>,
    group_at: impl FnOnce(&str) -> Option<&'a Value>,
) -> &'a str {
    let location = crate::util::s(&person["location"]);
    if let Some(site) = site_at(location) {
        if site["kind"] == "settlement" {
            return location;
        }
    }
    let party = &state["frontier"]["parties"][crate::util::s(&person["household_id"])];
    if party["status"] == "established" {
        return crate::util::s(&party["settlement_id"]);
    }
    group_at(location)
        .map(|v| crate::util::s(&v["source"]))
        .unwrap_or("")
}

fn first_rows_by_id(rows: &Value) -> std::collections::BTreeMap<&str, &Value> {
    let mut indexed = std::collections::BTreeMap::new();
    for row in crate::util::array(rows) {
        // Preserve the public resolver's first-match semantics, even for a
        // legacy caller that has not yet validated duplicate identities.
        indexed.entry(crate::util::s(&row["id"])).or_insert(row);
    }
    indexed
}

pub fn citizens(state: &Value, graph: &Value, site: &str, day: i64) -> Vec<String> {
    let _profile_scope = crate::profiling::scope("government.citizens");
    let mut adults = state["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
        .filter(|(_, p)| p["alive"] == true && day - crate::util::i(&p["born_day"]) >= 16 * 365)
        .peekable();
    if adults.peek().is_none() {
        return Vec::new();
    }
    // These borrowed indices last only for this immutable query. Every later
    // query sees current sites, groups, household addresses and person facts.
    let sites = first_rows_by_id(&graph["sites"]);
    let groups = first_rows_by_id(&graph["groups"]);
    let mut result = adults
        .filter(|(_, p)| {
            resolve_home(
                state,
                p,
                |id| sites.get(id).copied(),
                |id| groups.get(id).copied(),
            ) == site
        })
        .map(|(id, _)| id.clone())
        .collect::<Vec<_>>();
    result.sort();
    result
}

// Lazy and local to one municipal pass. No index is serialized or retained
// across the scheduler boundary; civic actions do not change resident addresses.
type CitizenIndex = std::cell::OnceCell<locations::CitizensByHome>;

fn citizens_for_query(
    state: &Value,
    graph: &Value,
    site: &str,
    day: i64,
    index: Option<&CitizenIndex>,
) -> Vec<String> {
    match index {
        Some(index) => index
            .get_or_init(|| locations::CitizensByHome::new(state, graph))
            .citizens(state, graph, site, day),
        None => citizens(state, graph, site, day),
    }
}

pub fn polity_at(state: &Value, site: &str) -> Value {
    state["institutions"]["polities"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .find(|p| p["status"] == "active" && crate::util::s(&p["seat"]) == site)
        .cloned()
        .unwrap_or_else(|| json!({}))
}

pub fn base(state: &Value, graph: &Value, person: &str, day: i64, purpose: &str) -> Value {
    let _profile_scope = crate::profiling::scope("government.base");
    if !state["institutions"].is_object() {
        return json!({});
    }
    let p = crate::residents::organizations::base(state, graph, person, day, purpose);
    if p.is_object()
        && !p.as_object().map_or(true, |m| m.is_empty())
        && home(state, graph, &state["people"][person]) == crate::util::s(&p["place"])
    {
        p
    } else {
        json!({})
    }
}

fn site<'a>(graph: &'a Value, id: &str) -> Option<&'a Value> {
    crate::util::array(&graph["sites"])
        .iter()
        .find(|v| crate::util::s(&v["id"]) == id)
}
fn yes(bill: &Value) -> usize {
    bill["votes"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .filter(|v| v["choice"] == "yes")
        .count()
}
fn electorate_current(state: &Value, graph: &Value, bill: &Value, day: i64) -> bool {
    electorate_current_with_index(state, graph, bill, day, None)
}

fn electorate_current_with_index(
    state: &Value,
    graph: &Value,
    bill: &Value,
    day: i64,
    index: Option<&CitizenIndex>,
) -> bool {
    let mut eligible = citizens_for_query(state, graph, crate::util::s(&bill["site"]), day, index);
    if bill["bill_kind"] == "reform"
        && !municipal_reform::current_with_index(state, graph, bill, day, index)
    {
        return false;
    }
    if bill["bill_kind"] == "road_repair" {
        let polity = polity_at(state, crate::util::s(&bill["site"]));
        if polity["id"] != bill["polity"] {
            return false;
        }
        if polity["template"] == "personal_rule" {
            eligible = vec![crate::util::s(&polity["leader_id"]).to_owned()];
        }
    }
    crate::util::same(&json!(eligible), &bill["electorate"])
}

fn road_offer(state: &Value, graph: &Value, site_id: &str, target: &str) -> Value {
    let mut parties = state["frontier"]["parties"]
        .as_object()
        .map(|m| m.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    parties.sort();
    let mut offers = Vec::new();
    for household in parties {
        let party = &state["frontier"]["parties"][&household];
        if party["status"] != "established" || crate::util::s(&party["settlement_id"]) != site_id {
            continue;
        }
        for project in crate::util::array(&state["sites"][site_id]["connections"]["projects"]) {
            let rid = crate::util::s(&project["road"]["id"]);
            if !target.is_empty() && target != rid {
                continue;
            }
            if crate::util::s(&project["household_id"]) != household
                || project["status"] != "complete"
            {
                continue;
            }
            if let Some(road) = crate::util::array(&graph["roads"])
                .iter()
                .find(|r| crate::util::s(&r["id"]) == rid)
            {
                if crate::util::i(&road["traffic"]) > 0 {
                    let mut workers = crate::util::array(&party["household_members"])
                        .iter()
                        .filter(|id| {
                            let p = &state["people"][crate::util::s(id)];
                            p["alive"] == true
                                && crate::util::i(&graph["simulation_day"]) + 1
                                    - crate::util::i(&p["born_day"])
                                    >= 16 * 365
                                && home(state, graph, p) == site_id
                        })
                        .cloned()
                        .collect::<Vec<_>>();
                    workers.sort_by_key(|v| crate::util::s(v).to_owned());
                    offers.push(json!({"road":rid,"household":household,"workers":workers,"condition":road["condition"],"traffic":road["traffic"]}));
                }
            }
        }
    }
    offers.sort_by(|a, b| {
        crate::util::i(&a["condition"])
            .cmp(&crate::util::i(&b["condition"]))
            .then_with(|| crate::util::i(&b["traffic"]).cmp(&crate::util::i(&a["traffic"])))
            .then_with(|| crate::util::s(&a["road"]).cmp(crate::util::s(&b["road"])))
    });
    offers
        .into_iter()
        .next()
        .map(|mut v| {
            v.as_object_mut().unwrap().remove("condition");
            v.as_object_mut().unwrap().remove("traffic");
            v
        })
        .unwrap_or_else(|| json!({}))
}

/// Build a source-shaped institutional action proposal.
pub fn propose(
    state: &Value,
    graph: &Value,
    kind: &str,
    person: &str,
    target: &str,
    day: i64,
) -> Value {
    propose_with_index(state, graph, kind, person, target, day, None)
}

fn propose_with_index(
    state: &Value,
    graph: &Value,
    kind: &str,
    person: &str,
    target: &str,
    day: i64,
    index: Option<&CitizenIndex>,
) -> Value {
    let _profile_scope = crate::profiling::scope("government.propose");
    let mut p = base(state, graph, person, day, kind);
    if p.as_object().map_or(true, |m| m.is_empty()) {
        return json!({});
    }
    let code = match kind {
        "institution_propose" => "p",
        "institution_vote" => "v",
        "institution_enact" => "e",
        "institution_contribute" => "c",
        "institution_reform" => "r",
        "institution_respond" => "a",
        _ => return json!({}),
    };
    p["kind"] = json!(kind);
    p["target"] = json!(target);
    p["action_id"] = json!(format!(
        "{}/{}/{}/{}",
        crate::util::s(&graph["world"]),
        format!("civic/{code}"),
        person,
        day
    ));
    let place = crate::util::s(&p["place"]).to_owned();
    let polity = polity_at(state, &place);
    let root = &state["institutions"];
    match kind {
        "institution_reform" => {
            if root["proposals"].as_object().map_or(0, |m| m.len()) >= LIMIT
                || root["proposals"]
                    .as_object()
                    .into_iter()
                    .flat_map(|m| m.values())
                    .any(|b| b["status"] == "open" && crate::util::s(&b["site"]) == place)
            {
                return json!({});
            }
            p = municipal_reform::proposal_with_index(state, graph, &mut p, &polity, index);
            if p.as_object().map_or(true, |m| m.is_empty()) {
                return json!({});
            }
            return p;
        }
        "institution_respond" => {
            let bill = &root["proposals"][target];
            if bill["bill_kind"] != "reform"
                || bill["status"] != "open"
                || day > crate::util::i(&bill["expires"])
                || crate::util::s(&bill["site"]) != place
                || !electorate_current_with_index(state, graph, bill, day, index)
                || yes(bill) < crate::util::i(&bill["required"]) as usize
                || crate::util::s(&polity["leader_id"]) != person
            {
                return json!({});
            }
            p["response_weights"] = municipal_reform::response_weights(state, person, bill);
            if crate::util::i(&p["response_weights"]["accept"])
                + crate::util::i(&p["response_weights"]["resist"])
                <= 0
            {
                return json!({});
            }
            p["expected_bill"] = bill.clone();
            p["expected_polity"] = polity;
        }
        "institution_propose" => {
            if root["proposals"].as_object().map_or(0, |m| m.len()) >= LIMIT
                || root["proposals"]
                    .as_object()
                    .into_iter()
                    .flat_map(|m| m.values())
                    .any(|b| b["status"] == "open" && crate::util::s(&b["site"]) == place)
            {
                return json!({});
            }
            let electorate = citizens_for_query(state, graph, &place, day, index);
            p["sequence"] = root["sequence"].clone();
            p["electorate"] = json!(electorate);
            p["platform"] = crate::residents::politics::preferences(state, person);
            if !crate::residents::politics::complete_program(&p["platform"]) { return json!({}); }
            if polity.as_object().map_or(true, |m| m.is_empty()) {
                if !crate::util::s(
                    &site(graph, &place)
                        .map(|x| &x["controller"])
                        .unwrap_or(&Value::Null),
                )
                .is_empty()
                    || electorate.len() < 3
                    || crate::util::array(&graph["factions"]).len() >= 16
                    || root["polities"].as_object().map_or(0, |m| m.len()) >= LIMIT
                {
                    return json!({});
                }
                let template = if crate::util::i(&p["platform"]["authority"])
                    > crate::util::i(&p["platform"]["participation"])
                {
                    "personal_rule"
                } else {
                    "assembly"
                };
                p["bill_kind"] = json!("charter");
                p["polity"] = json!("");
                p["candidate"] = json!(person);
                p["template"] = json!(template);
                p["economy"] = json!({"contribution_cap":if crate::util::i(&p["platform"]["redistribution"])>=60{2}else{1},"ownership":"private_household","budget_rule":"cash_only"});
                p["required"] = json!((electorate.len() * 2 + 2) / 3);
            } else if crate::util::s(&polity["leader_id"]).is_empty() {
                p["bill_kind"] = json!("election");
                p["polity"] = polity["id"].clone();
                p["candidate"] = json!(person);
                p["required"] = json!(electorate.len() / 2 + 1);
                p["expected_polity"] = polity;
            } else {
                let wallet = &root["treasuries"][crate::util::s(&polity["id"])];
                if crate::util::i(&wallet["coins"]) < REPAIR_PRICE
                    || root["mandates"]
                        .as_object()
                        .into_iter()
                        .flat_map(|m| m.values())
                        .any(|m| m["status"] == "active" && m["polity"] == polity["id"])
                {
                    return json!({});
                }
                let offer = road_offer(state, graph, &place, "");
                if offer.as_object().map_or(true, |m| m.is_empty()) {
                    return json!({});
                }
                if polity["template"] == "personal_rule"
                    && crate::util::s(&polity["leader_id"]) != person
                {
                    return json!({});
                }
                if polity["template"] == "personal_rule" {
                    p["electorate"] = json!([person]);
                }
                p["bill_kind"] = json!("road_repair");
                p["polity"] = polity["id"].clone();
                p["offer"] = offer.clone();
                p["price"] = json!(REPAIR_PRICE);
                p["required"] = json!(if polity["template"] == "personal_rule" {
                    1
                } else {
                    citizens_for_query(state, graph, &place, day, index).len() / 2 + 1
                });
                let road = crate::util::array(&graph["roads"])
                    .iter()
                    .find(|r| r["id"] == offer["road"])
                    .unwrap();
                p["road_observation"] = json!({"day":day,"condition":road["condition"],"traffic":road["traffic"],"observer_id":person,"observer_name":state["people"][person]["name"]});
                p["expected_polity"] = polity;
                p["expected_wallet"] = wallet.clone();
            }
        }
        "institution_vote" => {
            let bill = &root["proposals"][target];
            if bill["status"] != "open"
                || day > crate::util::i(&bill["expires"])
                || !crate::util::array(&bill["electorate"])
                    .iter()
                    .any(|x| crate::util::s(x) == person)
                || bill["votes"].get(person).is_some()
                || crate::util::s(&bill["site"]) != place
                || !electorate_current_with_index(state, graph, bill, day, index)
            {
                return json!({});
            }
            p["expected_bill"] = bill.clone();
            p["program_fit"] = json!(crate::residents::organizations::fit(
                state,
                person,
                &bill["platform"]
            ));
        }
        "institution_enact" => {
            let bill = &root["proposals"][target];
            if bill["bill_kind"] == "reform"
                || bill["status"] != "open"
                || day > crate::util::i(&bill["expires"])
                || crate::util::s(&bill["site"]) != place
                || !electorate_current_with_index(state, graph, bill, day, index)
                || yes(bill) < crate::util::i(&bill["required"]) as usize
            {
                return json!({});
            }
            if ["charter", "election"].contains(&crate::util::s(&bill["bill_kind"]))
                && crate::util::s(&bill["candidate"]) != person
            {
                return json!({});
            }
            if bill["bill_kind"] == "charter" {
                if !polity.as_object().map_or(true, |m| m.is_empty())
                    || !crate::util::s(
                        &site(graph, &place)
                            .map(|x| &x["controller"])
                            .unwrap_or(&Value::Null),
                    )
                    .is_empty()
                    || crate::util::array(&graph["factions"]).len() >= 16
                {
                    return json!({});
                }
            } else if polity["id"] != bill["polity"] {
                return json!({});
            } else if bill["bill_kind"] == "election"
                && !crate::util::s(&polity["leader_id"]).is_empty()
            {
                return json!({});
            } else if bill["bill_kind"] == "road_repair" {
                if polity["leader_id"] != person
                    || crate::util::i(&root["treasuries"][crate::util::s(&polity["id"])]["coins"])
                        < crate::util::i(&bill["price"])
                    || root["mandates"].as_object().map_or(0, |m| m.len()) >= LIMIT
                    || !crate::util::same(
                        &road_offer(state, graph, &place, crate::util::s(&bill["offer"]["road"])),
                        &bill["offer"],
                    )
                {
                    return json!({});
                }
            }
            p["expected_bill"] = bill.clone();
            if polity.is_object() && !polity.as_object().unwrap().is_empty() {
                p["expected_polity"] = polity.clone();
                p["expected_wallet"] = root["treasuries"][crate::util::s(&polity["id"])].clone();
            }
        }
        "institution_contribute" => {
            let purse = &state["people"][person]["merchant_purse"];
            if polity.as_object().map_or(true, |m| m.is_empty())
                || !purse.is_object()
                || crate::util::i(&purse["coins"]) < 1
                || day - crate::util::i(&polity["contributions"][person]).max(-1_000_000) < 30
            {
                return json!({});
            }
            p["polity"] = polity["id"].clone();
            p["quantity"] = json!(crate::util::i(&purse["coins"])
                .min(crate::util::i(&polity["economy"]["contribution_cap"])));
            p["expected_purse"] = purse.clone();
            p["expected_polity"] = polity;
        }
        _ => return json!({}),
    }
    p
}

/// Execute a civic proposal through the common resident decision and history ledgers.
pub fn commit(world: &mut Value, proposal: &Value) -> Result<Value, String> {
    commit_with_index(world, proposal, None)
}

fn commit_with_index(
    world: &mut Value,
    proposal: &Value,
    index: Option<&CitizenIndex>,
) -> Result<Value, String> {
    let kind = crate::util::s(&proposal["kind"]).to_owned();
    let person = crate::util::s(&proposal["person_id"]).to_owned();
    let target = crate::util::s(&proposal["target"]).to_owned();
    let day = crate::util::i(&proposal["day"]);
    let current = propose_with_index(
        &world["society"],
        &world["regional_graph"],
        &kind,
        &person,
        &target,
        day,
        index,
    );
    if current.is_null()
        || !current.is_object()
        || current.as_object().unwrap().is_empty()
        || !crate::util::same(&current, proposal)
    {
        return Ok(json!({"committed":false,"reason":"stale_inputs"}));
    }
    if let Err(error) = crate::actions::claim(world, proposal) {
        // The source civic action returns its claim failure as an ordinary
        // uncommitted result. In particular, a resident may decline after the
        // action lease and decision-history row have been written. Preserve
        // those effects while allowing the institutional stage to continue.
        if crate::actions::is_refusal(&error) {
            return Ok(json!({"committed":false,"reason":error}));
        }
        return Err(error);
    }
    let decision = crate::residents::prepare_decision(world, proposal)?;
    let id = crate::util::s(&proposal["action_id"]).to_owned();
    if decision["accepted"] != true {
        crate::residents::complete(world, &id, 0)?;
        return Ok(json!({"committed":false,"reason":"resident_choice"}));
    }
    let receipt = match kind.as_str() {
        "institution_propose" | "institution_reform" => {
            world["society"]["institutions"]["sequence"] =
                json!(crate::util::i(&world["society"]["institutions"]["sequence"]) + 1);
            let seq = crate::util::i(&world["society"]["institutions"]["sequence"]);
            let bill_id = format!("civic-bill/{seq}");
            let mut bill = json!({"id":bill_id,"bill_kind":proposal["bill_kind"],"site":proposal["place"],"polity":proposal["polity"],"initiator_id":person,"candidate":proposal["candidate"],"electorate":proposal["electorate"],"required":proposal["required"],"platform":proposal["platform"],"votes":{},"issued_day":day,"expires":day+BILL_DAYS,"closed_day":-1,"status":"open","action_id":id});
            for k in [
                "template",
                "economy",
                "sponsor",
                "prior_revision",
                "prior_template",
                "prior_economy",
                "incumbent",
                "incumbent_term_end",
                "incumbent_selection",
                "offer",
                "price",
                "road_observation",
            ] {
                if proposal.get(k).is_some() {
                    bill[k] = proposal[k].clone();
                }
            }
            bill["votes"][&person] = signature(&world["society"], proposal, &decision, "yes");
            if proposal["bill_kind"] == "reform" {
                world["society"]["institutions"]["polities"][crate::util::s(&proposal["polity"])]
                    ["last_reform_day"] = json!(day);
            }
            world["society"]["institutions"]["proposals"][&bill_id] = bill.clone();
            record(
                world,
                proposal,
                "proposal_posted",
                &crate::util::s(&proposal["place"]),
                json!({"proposal":bill}),
            )
        }
        "institution_vote" => {
            let draw = crate::geography::roll(
                crate::util::i(&world["society"]["seed"]),
                &person,
                &format!(
                    "ballot/{id}/{}",
                    crate::util::i(&world["society"]["people"][&person]["decision_counter"])
                ),
                100,
            );
            let mut vote = signature(
                &world["society"],
                proposal,
                &decision,
                if (draw as i64) < crate::util::i(&proposal["program_fit"]) {
                    "yes"
                } else {
                    "no"
                },
            );
            vote["draw"] = json!(draw);
            vote["fit"] = proposal["program_fit"].clone();
            let bid = target.clone();
            world["society"]["institutions"]["proposals"][&bid]["votes"][&person] = vote.clone();
            record(
                world,
                proposal,
                "ballot_cast",
                &crate::util::s(&proposal["place"]),
                json!({"proposal_id":bid,"ballot":vote}),
            )
        }
        "institution_respond" => {
            let weights = &proposal["response_weights"];
            let total = crate::util::i(&weights["accept"]) + crate::util::i(&weights["resist"]);
            let draw = crate::geography::roll(
                crate::util::i(&world["society"]["seed"]),
                &person,
                &format!(
                    "reform_response/{id}/{}",
                    crate::util::i(&world["society"]["people"][&person]["decision_counter"])
                ),
                total.max(1) as usize,
            ) as i64;
            let choice = if draw < crate::util::i(&weights["accept"]) {
                "accept"
            } else {
                "resist"
            };
            let bid = target.clone();
            let mut bill = world["society"]["institutions"]["proposals"][&bid].clone();
            let mut response = signature(&world["society"], proposal, &decision, choice);
            response["weights"] = weights.clone();
            response["draw"] = json!(draw);
            bill["response"] = response;
            bill["closed_day"] = json!(day);
            bill["status"] = json!(if choice == "accept" {
                "enacted"
            } else {
                "refused"
            });
            if choice == "accept" {
                let polity_id = crate::util::s(&bill["polity"]).to_owned();
                let name = municipal_reform::apply_state(&mut world["society"], &polity_id, &bill);
                municipal_reform::apply_graph(&mut world["regional_graph"], &polity_id, &name);
            }
            world["society"]["institutions"]["proposals"][&bid] = bill.clone();
            record(
                world,
                proposal,
                if choice == "accept" {
                    "constitution_reformed"
                } else {
                    "reform_refused"
                },
                &crate::util::s(&bill["polity"]),
                json!({"proposal":bill,"incumbent_name":world["society"]["people"][&person]["name"],"sponsor_name":world["society"]["institutions"]["proposals"][&bid]["sponsor"]["name"],"revision":municipal_reform::revision(&world["society"]["institutions"]["polities"][crate::util::s(&bill["polity"])])}),
            )
        }
        "institution_contribute" => {
            let pol = crate::util::s(&proposal["polity"]).to_owned();
            let q = crate::util::i(&proposal["quantity"]);
            world["society"]["people"][&person]["merchant_purse"]["coins"] = json!(
                crate::util::i(&world["society"]["people"][&person]["merchant_purse"]["coins"]) - q
            );
            world["society"]["people"][&person]["merchant_purse"]["spent"] = json!(
                crate::util::i(&world["society"]["people"][&person]["merchant_purse"]["spent"]) + q
            );
            let w = &mut world["society"]["institutions"]["treasuries"][&pol];
            w["coins"] = json!(crate::util::i(&w["coins"]) + q);
            w["received"] = json!(crate::util::i(&w["received"]) + q);
            world["society"]["institutions"]["polities"][&pol]["contributions"][&person] =
                json!(day);
            record(
                world,
                proposal,
                "public_contribution",
                &pol,
                json!({"person_id":person,"quantity":q,"source":"personally owned coins","treasury":world["society"]["institutions"]["treasuries"][&pol]}),
            )
        }
        "institution_enact" => {
            let mut bill = world["society"]["institutions"]["proposals"][&target].clone();
            bill["status"] = json!("enacted");
            bill["closed_day"] = json!(day);
            let receipt;
            if bill["bill_kind"] == "charter" {
                let pid = format!(
                    "polity/{}",
                    crate::util::s(&bill["id"]).split('/').last().unwrap_or("0")
                );
                let sid = crate::util::s(&bill["site"]).to_owned();
                let name = format!(
                    "{}{}",
                    if bill["template"] == "assembly" {
                        "Council of "
                    } else {
                        "Stewardship of "
                    },
                    crate::util::s(
                        &site(&world["regional_graph"], &sid)
                            .map(|s| &s["name"])
                            .unwrap_or(&Value::Null)
                    )
                );
                let polity = json!({"id":pid,"name":name,"seat":sid,"template":bill["template"],"economy":bill["economy"],"leader_id":person,"term_end":day+TERM_DAYS,"status":"active","charter":bill,"selection":bill,"contributions":{}});
                world["society"]["institutions"]["polities"][&pid] = polity.clone();
                world["society"]["institutions"]["treasuries"][&pid] = json!({"owner":pid,"location":sid,"opening":0,"coins":0,"escrow":0,"received":0,"spent":0});
                world["regional_graph"]["factions"]
                    .as_array_mut()
                    .ok_or("regional factions missing")?
                    .push(json!({"id":pid,"name":name,"capital":sid,"member_sites":[sid]}));
                if let Some(s) = world["regional_graph"]["sites"]
                    .as_array_mut()
                    .and_then(|a| a.iter_mut().find(|v| crate::util::s(&v["id"]) == sid))
                {
                    s["controller"] = json!(pid);
                }
                world["society"]["factions"][&pid] = json!({"name":name,"ideology":"resident-ratified municipal charter","origin":"actual recorded resident ballots","template":bill["template"]});
                world["society"]["institutions"]["proposals"][&target] = bill;
                receipt = record(
                    world,
                    proposal,
                    "charter_enacted",
                    &pid,
                    json!({"polity":polity,"control_site":sid,"previous_controller":""}),
                );
            } else if bill["bill_kind"] == "election" {
                let pol = crate::util::s(&bill["polity"]).to_owned();
                world["society"]["institutions"]["polities"][&pol]["leader_id"] = json!(person);
                world["society"]["institutions"]["polities"][&pol]["term_end"] =
                    json!(day + TERM_DAYS);
                world["society"]["institutions"]["polities"][&pol]["selection"] = bill.clone();
                world["society"]["institutions"]["proposals"][&target] = bill;
                receipt = record(
                    world,
                    proposal,
                    "office_accepted",
                    &pol,
                    json!({"leader_id":person,"selection":world["society"]["institutions"]["polities"][&pol]["selection"],"term_end":day+TERM_DAYS}),
                );
            } else {
                let pol = crate::util::s(&bill["polity"]).to_owned();
                let mid = format!(
                    "public-mandate/{}",
                    crate::util::s(&bill["id"]).split('/').last().unwrap_or("0")
                );
                let price = crate::util::i(&bill["price"]);
                let w = &mut world["society"]["institutions"]["treasuries"][&pol];
                w["coins"] = json!(crate::util::i(&w["coins"]) - price);
                w["escrow"] = json!(crate::util::i(&w["escrow"]) + price);
                world["society"]["institutions"]["mandates"][&mid] = json!({"id":mid,"polity":pol,"site":bill["site"],"road":bill["offer"]["road"],"household":bill["offer"]["household"],"allowed_workers":bill["offer"]["workers"],"price":price,"paid":0,"issued_day":day,"expires":day+MANDATE_DAYS,"closed_day":-1,"status":"active","approval":bill,"issuer_id":person,"work_action":"","work_receipt":0,"work_proof":{}});
                world["society"]["institutions"]["proposals"][&target] = bill;
                receipt = record(
                    world,
                    proposal,
                    "road_mandate_issued",
                    &pol,
                    json!({"mandate":world["society"]["institutions"]["mandates"][&mid]}),
                );
            }
            receipt
        }
        _ => {
            crate::residents::complete(world, &id, 0)?;
            return Ok(json!({"committed":false,"reason":"unsupported_civic_action"}));
        }
    };
    crate::actions::complete(world, &id, receipt)?;
    Ok(json!({"committed":true,"receipt":receipt}))
}

fn signature(state: &Value, p: &Value, d: &Value, choice: &str) -> Value {
    json!({"person_id":p["person_id"],"person_name":state["people"][crate::util::s(&p["person_id"])]["name"],"day":p["day"],"choice":choice,"decision_id":p["action_id"],"decision":d})
}
pub(crate) fn record(world: &mut Value, p: &Value, kind: &str, subject: &str, mut data: Value) -> i64 {
    data["action_id"] = p["action_id"].clone();
    let chunk = site(&world["regional_graph"], crate::util::s(&p["place"]))
        .map(|s| s["chunk"].clone())
        .unwrap_or(json!([]));
    crate::history::record(
        world,
        "government",
        kind,
        subject,
        data,
        crate::util::i(&p["day"]),
        &format!("decision/{}", crate::util::s(&p["action_id"])),
        chunk,
    )
}

pub fn contract_for(state: &Value, graph: &Value, proposal: &Value) -> Value {
    if proposal["kind"] != "connection_maintain" {
        return json!({});
    }
    for mandate in state["institutions"]["mandates"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if mandate["status"] != "active"
            || crate::util::i(&proposal["day"]) > crate::util::i(&mandate["expires"])
            || mandate["household"] != proposal["household_id"]
            || mandate["road"] != proposal["project"]["road"]["id"]
            || mandate["site"] != proposal["site"]
        {
            continue;
        }
        let polity = &state["institutions"]["polities"][crate::util::s(&mandate["polity"])];
        if polity["status"] != "active"
            || site(graph, crate::util::s(&mandate["site"])).map(|v| &v["controller"])
                != Some(&mandate["polity"])
        {
            continue;
        }
        if crate::util::array(&proposal["eligible_workers"])
            .iter()
            .all(|id| {
                crate::util::array(&mandate["allowed_workers"])
                    .iter()
                    .any(|a| crate::util::s(a) == crate::util::s(id))
            })
        {
            return json!({"id":mandate["id"],"price":mandate["price"],"approval":mandate["approval"]["id"]});
        }
    }
    json!({})
}

pub fn pay_contract(world: &mut Value, proposal: &Value, receipt: i64) -> Result<(), String> {
    if !proposal.get("public_contract").is_some() {
        return Ok(());
    }
    let contract = contract_for(&world["society"], &world["regional_graph"], proposal);
    if contract.as_object().map_or(true, |m| m.is_empty())
        || !crate::util::same(&contract, &proposal["public_contract"])
        || crate::util::i(
            &world["regional_graph"]["committed_actions"][crate::util::s(&proposal["action_id"])],
        ) != receipt
    {
        return Ok(());
    }
    let mid = crate::util::s(&contract["id"]).to_owned();
    let m = world["society"]["institutions"]["mandates"][&mid].clone();
    let work = crate::util::array(&world["setting_history"]["events"])
        .iter()
        .find(|e| crate::util::i(&e["id"]) == receipt)
        .cloned()
        .unwrap_or_else(|| json!({}));
    if work["domain"] != "connection"
        || work["kind"] != "connection_maintain"
        || work["data"]["action_id"] != proposal["action_id"]
    {
        return Ok(());
    }
    let pol = crate::util::s(&m["polity"]).to_owned();
    let household = crate::util::s(&m["household"]).to_owned();
    let price = crate::util::i(&m["price"]);
    {
        let w = &mut world["society"]["institutions"]["treasuries"][&pol];
        w["escrow"] = json!(crate::util::i(&w["escrow"]) - price);
        w["spent"] = json!(crate::util::i(&w["spent"]) + price);
    }
    {
        let w = &mut world["society"]["commerce"]["wallets"][&household];
        w["coins"] = json!(crate::util::i(&w["coins"]) + price);
        w["received"] = json!(crate::util::i(&w["received"]) + price);
    }
    world["society"]["institutions"]["mandates"][&mid]["paid"] = json!(price);
    world["society"]["institutions"]["mandates"][&mid]["status"] = json!("completed");
    world["society"]["institutions"]["mandates"][&mid]["closed_day"] = proposal["day"].clone();
    world["society"]["institutions"]["mandates"][&mid]["work_action"] =
        proposal["action_id"].clone();
    world["society"]["institutions"]["mandates"][&mid]["work_receipt"] = json!(receipt);
    world["society"]["institutions"]["mandates"][&mid]["work_proof"] = json!({"receipt":work,"decision":world["society"]["decisions"][crate::util::s(&proposal["action_id"])]});
    let _ = crate::history::record(
        world,
        "government",
        "road_contract_paid",
        &pol,
        json!({"mandate_id":mid,"household":household,"quantity":price,"workers":world["society"]["decisions"][crate::util::s(&proposal["action_id"])]["member_ids"],"work_action":proposal["action_id"]}),
        crate::util::i(&proposal["day"]),
        &format!("history/{receipt}"),
        site(&world["regional_graph"], crate::util::s(&m["site"]))
            .map(|s| s["chunk"].clone())
            .unwrap_or(json!([])),
    );
    Ok(())
}

/// Structural and provenance checks for retained bills and office selections.
pub fn bill_errors(state: &Value, bill: &Value, day: i64) -> Vec<String> {
    if !bill.is_object()
        || !bill["id"].is_string()
        || !bill["site"].is_string()
        || !bill["polity"].is_string()
        || !state["people"]
            .get(crate::util::s(&bill["initiator_id"]))
            .is_some()
        || !bill["electorate"].is_array()
        || crate::util::array(&bill["electorate"]).is_empty()
        || !bill["votes"].is_object()
        || !bill["platform"].is_object()
        || !["charter", "election", "road_repair", "reform"]
            .contains(&crate::util::s(&bill["bill_kind"]))
        || !["open", "enacted", "void", "refused"].contains(&crate::util::s(&bill["status"]))
        || !crate::util::whole(&bill["issued_day"], 0, day)
        || crate::util::i(&bill["expires"]) != crate::util::i(&bill["issued_day"]) + BILL_DAYS
        || !crate::util::whole(&bill["closed_day"], -1, day)
        || (bill["status"] == "open") != (crate::util::i(&bill["closed_day"]) == -1)
    {
        return vec!["Invalid civic proposal".into()];
    }
    let mut electorate = crate::util::array(&bill["electorate"])
        .iter()
        .map(|v| crate::util::s(v).to_owned())
        .collect::<Vec<_>>();
    let n = electorate.len();
    electorate.sort();
    electorate.dedup();
    if electorate.len() != n
        || electorate.iter().any(|id| {
            state["people"].get(id).is_none()
                || crate::util::i(&bill["issued_day"])
                    - crate::util::i(&state["people"][id]["born_day"])
                    < 16 * 365
        })
    {
        return vec!["Invalid civic electorate".into()];
    }
    let required = if ["charter", "reform"].contains(&crate::util::s(&bill["bill_kind"])) {
        (n * 2 + 2) / 3
    } else {
        n / 2 + 1
    };
    if crate::util::i(&bill["required"]) != required as i64 || required < 1 {
        return vec!["Invalid civic quorum".into()];
    }
    if ["charter", "election"].contains(&crate::util::s(&bill["bill_kind"]))
        && (bill["candidate"] != bill["initiator_id"]
            || !electorate
                .iter()
                .any(|v| v == crate::util::s(&bill["candidate"])))
    {
        return vec!["Invalid office candidate consent".into()];
    }
    for (id, v) in bill["votes"].as_object().into_iter().flat_map(|m| m.iter()) {
        let salience_errors = crate::residents::value_salience::decision_errors(&v["decision"]);
        if !salience_errors.is_empty() {
            return salience_errors;
        }
        if !electorate.iter().any(|p| p == id)
            || crate::util::s(&v["person_id"]) != id
            || !v["decision"].is_object()
            || v["decision"]["accepted"] != true
            || v["decision"]["id"] != v["decision_id"]
            || crate::util::s(&v["decision"]["actor_id"]) != id
            || !v["decision"]["civic_context"].is_object()
        {
            return vec!["Invalid individual ballot proof".into()];
        }
        let initial = id == crate::util::s(&bill["initiator_id"]);
        let action = if initial {
            if bill["bill_kind"] == "reform" {
                "institution_reform"
            } else {
                "institution_propose"
            }
        } else {
            "institution_vote"
        };
        let code = if action == "institution_reform" {
            "r"
        } else if action == "institution_propose" {
            "p"
        } else {
            "v"
        };
        let expected_action = format!(
            "{}/civic/{}/{}/{}",
            crate::util::s(&state["world"]),
            code,
            id,
            crate::util::i(&v["day"])
        );
        let context = &v["decision"]["civic_context"];
        if v["decision"]["action"] != action
            || crate::util::s(&v["decision"]["id"]) != expected_action
            || v["decision"]["day"] != v["day"]
            || context["place"] != bill["site"]
            || context["bill_kind"] != bill["bill_kind"]
            || !crate::util::same(&context["platform"], &bill["platform"])
            || !initial && context["proposal_id"] != bill["id"]
            || bill["status"] != "open"
                && crate::util::i(&v["day"]) > crate::util::i(&bill["closed_day"])
        {
            return vec!["Ballot references an unrelated decision".into()];
        }
        if v.get("draw").is_some()
            && ((v["choice"] == "yes") != (crate::util::i(&v["draw"]) < crate::util::i(&v["fit"])))
        {
            return vec!["Ballot does not match its saved draw".into()];
        }
    }
    if bill["bill_kind"] == "reform" {
        return municipal_reform::bill_errors(state, bill, day);
    }
    if ["charter", "reform"].contains(&crate::util::s(&bill["bill_kind"])) {
        if !["assembly", "personal_rule"].contains(&crate::util::s(&bill["template"]))
            || bill["economy"]["ownership"] != "private_household"
            || bill["economy"]["budget_rule"] != "cash_only"
            || ![1, 2].contains(&crate::util::i(&bill["economy"]["contribution_cap"]))
        {
            return vec!["Invalid charter policy".into()];
        }
    }
    if bill["status"] == "enacted"
        && !bill["votes"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .any(|v| v["choice"] == "yes")
    {
        return vec!["Unapproved civic action".into()];
    }
    if bill["status"] == "refused" && bill["bill_kind"] != "reform" {
        return vec!["Invalid refusal without a reform response".into()];
    }
    if bill["bill_kind"] == "road_repair"
        && (!bill["offer"].is_object()
            || !bill["offer"]["workers"].is_array()
            || crate::util::array(&bill["offer"]["workers"]).is_empty()
            || crate::util::i(&bill["price"]) != REPAIR_PRICE)
    {
        return vec!["Invalid public work offer".into()];
    }
    Vec::new()
}

pub fn snapshot(state: &Value, graph: &Value) -> Value {
    if !state["institutions"].is_object() {
        return json!({});
    }
    let day = crate::util::i(&graph["simulation_day"]);
    let mut out = json!({});
    for (id, p) in state["institutions"]["polities"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        let leader = crate::util::s(&p["leader_id"]);
        let leader_name = if leader.is_empty() {
            "vacant".to_owned()
        } else {
            crate::util::s(&state["people"][leader]["name"]).to_owned()
        };
        let revision = municipal_reform::revision(p);
        let row = json!({"name":p["name"],"seat":p["seat"],"template":p["template"],"status":p["status"],"leader_name":leader_name,"coins":state["institutions"]["treasuries"][id]["coins"],"reserved":state["institutions"]["treasuries"][id]["escrow"],"term_end":p["term_end"],"citizens":if p["status"]=="active"{citizens(state,graph,crate::util::s(&p["seat"]),day).len()}else{0},"selection_kind":p["selection"]["bill_kind"],"revision":revision,"contribution_cap":p["economy"]["contribution_cap"]});
        out[id] = row;
        if state["contested_authority"].is_object() {
            let mut counts =
                json!({"active":0,"challenger":0,"loyalist":0,"neutral":0,"undecided":0});
            for case in state["contested_authority"]["cases"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
            {
                if crate::util::s(&case["polity"]) != id
                    || !["open", "resisting"].contains(&crate::util::s(&case["status"]))
                {
                    continue;
                }
                counts["active"] = json!(crate::util::i(&counts["active"]) + 1);
                for (pid, rows) in case["declarations"]
                    .as_object()
                    .into_iter()
                    .flat_map(|m| m.iter())
                {
                    if state["people"][pid]["alive"] == true
                        && home(state, graph, &state["people"][pid])
                            == crate::util::s(&case["site"])
                    {
                        if let Some(last) = crate::util::array(rows).last() {
                            let side = crate::util::s(&last["choice"]);
                            if counts[side].is_number() {
                                counts[side] = json!(crate::util::i(&counts[side]) + 1);
                            }
                        }
                    }
                }
            }
            out[id]["contestation"] = counts;
        }
        if state["militia"].is_object() {
            let mut counts = json!({"assigned":0,"ready_challenger":0,"ready_loyalist":0,"axes_out":0,"uses_out":0,"fallen":0});
            for unit in state["militia"]["records"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
            {
                let call = &state["militia"]["calls"][crate::util::s(&unit["call"])];
                if crate::util::s(&call["polity"]) != id
                    || !["enlisted", "return_due", "fallen"]
                        .contains(&crate::util::s(&unit["status"]))
                {
                    continue;
                }
                counts["axes_out"] = json!(
                    crate::util::i(&counts["axes_out"]) + crate::util::i(&unit["tool"]["axe"])
                );
                counts["uses_out"] = json!(
                    crate::util::i(&counts["uses_out"]) + crate::util::i(&unit["tool"]["uses"])
                );
                let person = crate::util::s(&unit["person_id"]);
                if state["people"][person]["alive"] != true {
                    counts["fallen"] = json!(crate::util::i(&counts["fallen"]) + 1);
                    continue;
                }
                counts["assigned"] = json!(crate::util::i(&counts["assigned"]) + 1);
                let meal = &state["people"][person]["reproductive"]["food"];
                if unit["status"] == "enlisted"
                    && crate::util::s(&state["people"][person]["location"])
                        == crate::util::s(&unit["site"])
                    && crate::util::i(&unit["tool"]["uses"]) > 0
                    && crate::util::array(&unit["duties"])
                        .last()
                        .map(|v| crate::util::i(&v["day"]) == day)
                        .unwrap_or(false)
                    && crate::util::i(&meal["day"]) == day
                    && crate::util::i(&meal["score"]) == 100
                    && crate::conflict::militia::current(state, graph, call, day)
                    && crate::conflict::militia::allegiance(state, call, person, day)
                        == crate::util::s(&call["side"])
                {
                    let k = format!("ready_{}", crate::util::s(&call["side"]));
                    counts[&k] = json!(crate::util::i(&counts[&k]) + 1);
                }
            }
            out[id]["militia"] = counts;
        }
        if state["campaigns"].is_object() {
            let mut counts = json!({"active":0,"memberships":0});
            for c in state["campaigns"]["records"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
            {
                if crate::util::s(&c["polity"]) == id
                    && crate::conflict::campaigns::current(state, graph, c, day)
                {
                    counts["active"] = json!(crate::util::i(&counts["active"]) + 1);
                    counts["memberships"] = json!(
                        crate::util::i(&counts["memberships"])
                            + crate::conflict::campaigns::members(state, c, day, false).len()
                                as i64
                    );
                }
            }
            out[id]["campaigns"] = counts;
        }
    }
    out
}

pub fn snapshot_errors(value: &Value) -> Vec<String> {
    if !value.is_object() || value.as_object().map_or(0, |m| m.len()) > LIMIT {
        return vec!["Invalid historical institutions".into()];
    }
    for p in value.as_object().into_iter().flat_map(|m| m.values()) {
        if !p.is_object()
            || ![8, 9, 11, 12, 13, 14, 15].contains(&p.as_object().map_or(0, |m| m.len()))
            || !p["name"].is_string()
            || !p["seat"].is_string()
            || !p["leader_name"].is_string()
            || !["assembly", "personal_rule"].contains(&crate::util::s(&p["template"]))
            || !["active", "inactive"].contains(&crate::util::s(&p["status"]))
            || !crate::util::whole(&p["coins"], 0, 100_000_000)
            || !crate::util::whole(&p["reserved"], 0, 100_000_000)
            || !crate::util::whole(&p["term_end"], -1, 100_000_000)
        {
            return vec!["Invalid historical municipal state".into()];
        }
        if p.get("revision").is_some() != p.get("contribution_cap").is_some()
            || p.get("revision").is_some()
                && (!crate::util::whole(&p["revision"], 0, LIMIT as i64)
                    || !crate::util::whole(&p["contribution_cap"], 1, 2))
        {
            return vec!["Invalid historical constitutional policy".into()];
        }
        if p.get("contestation").is_some() {
            let c = &p["contestation"];
            for k in ["active", "challenger", "loyalist", "neutral", "undecided"] {
                if !crate::util::whole(&c[k], 0, 100_000) {
                    return vec!["Invalid historical contested authority".into()];
                }
            }
        }
        if p.get("militia").is_some() {
            let c = &p["militia"];
            for k in [
                "assigned",
                "ready_challenger",
                "ready_loyalist",
                "axes_out",
                "uses_out",
                "fallen",
            ] {
                if !crate::util::whole(&c[k], 0, 1_000_000_000_000) {
                    return vec!["Invalid historical military capacity".into()];
                }
            }
        }
        if p.get("campaigns").is_some() {
            let c = &p["campaigns"];
            for k in ["active", "memberships"] {
                if !crate::util::whole(&c[k], 0, 100_000) {
                    return vec!["Invalid historical continuing campaigns".into()];
                }
            }
        }
    }
    Vec::new()
}

pub fn reconcile(world: &mut Value, day: i64) -> Result<(), String> {
    let _profile_scope = crate::profiling::scope("government.reconcile");
    if !world["society"]["institutions"].is_object() {
        return Ok(());
    }
    let polities = world["society"]["institutions"]["polities"]
        .as_object()
        .map(|m| m.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    for id in polities {
        let row = world["society"]["institutions"]["polities"][&id].clone();
        if row["status"] != "active" {
            continue;
        }
        let owned = site(&world["regional_graph"], crate::util::s(&row["seat"]))
            .map(|s| crate::util::s(&s["controller"]) == id)
            .unwrap_or(false);
        if !owned {
            world["society"]["institutions"]["polities"][&id]["status"] = json!("inactive");
        }
        let leader = crate::util::s(&row["leader_id"]).to_owned();
        if !leader.is_empty()
            && (!owned
                || world["society"]["people"][&leader]["alive"] != true
                || home(
                    &world["society"],
                    &world["regional_graph"],
                    &world["society"]["people"][&leader],
                ) != crate::util::s(&row["seat"])
                || day > crate::util::i(&row["term_end"]))
        {
            world["society"]["institutions"]["polities"][&id]["leader_id"] = json!("");
            world["society"]["institutions"]["polities"][&id]["term_end"] = json!(-1);
            let receipt = crate::history::record(
                world,
                "government",
                "office_vacant",
                &id,
                json!({"previous_leader":leader,"previous_name":world["society"]["people"][&leader]["name"],"process":"charter term, actual mortality, residence or authority loss"}),
                day,
                &format!("municipal_charter/{id}"),
                json!([]),
            );
            let _ = receipt;
        }
    }
    crate::residents::contested::reconcile(world, day)?;
    crate::conflict::campaigns::reconcile_all(world, day);
    crate::conflict::militia::reconcile(world, day, true)?;
    let mut bill_ids = world["society"]["institutions"]["proposals"]
        .as_object()
        .map(|m| m.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    bill_ids.sort();
    for id in bill_ids {
        let bill = world["society"]["institutions"]["proposals"][&id].clone();
        if bill["status"] != "open" {
            continue;
        }
        let expired = day > crate::util::i(&bill["expires"]);
        let alive =
            world["society"]["people"][crate::util::s(&bill["initiator_id"])]["alive"] == true;
        if !expired
            && electorate_current(&world["society"], &world["regional_graph"], &bill, day)
            && alive
        {
            continue;
        }
        world["society"]["institutions"]["proposals"][&id]["status"] = json!("void");
        world["society"]["institutions"]["proposals"][&id]["closed_day"] = json!(day);
        let reason = if expired {
            "deadline passed without enactment"
        } else if !alive {
            "initiator died"
        } else {
            "eligible electorate changed"
        };
        let reason = if !expired
            && bill["bill_kind"] == "reform"
            && !municipal_reform::current(&world["society"], &world["regional_graph"], &bill, day)
        {
            "constitutional authority or association sponsorship changed"
        } else {
            reason
        };
        world["society"]["institutions"]["proposals"][&id]["reason"] = json!(reason);
        crate::history::record(
            world,
            "government",
            "proposal_void",
            crate::util::s(&bill["site"]),
            json!({"proposal_id":id,"initiator_id":bill["initiator_id"],"initiator_name":world["society"]["people"][crate::util::s(&bill["initiator_id"])]["name"],"reason":reason,"approvals":yes(&bill),"required":bill["required"]}),
            day,
            &format!("decision/{}", crate::util::s(&bill["action_id"])),
            site(&world["regional_graph"], crate::util::s(&bill["site"]))
                .map(|v| v["chunk"].clone())
                .unwrap_or(json!([])),
        );
    }
    let mut mandate_ids = world["society"]["institutions"]["mandates"]
        .as_object()
        .map(|m| m.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    mandate_ids.sort();
    for id in mandate_ids {
        let m = world["society"]["institutions"]["mandates"][&id].clone();
        if m["status"] != "active" {
            continue;
        }
        let party = &world["society"]["frontier"]["parties"][crate::util::s(&m["household"])];
        let polity = &world["society"]["institutions"]["polities"][crate::util::s(&m["polity"])];
        if day <= crate::util::i(&m["expires"])
            && polity["status"] == "active"
            && party["status"] == "established"
            && party["settlement_id"] == m["site"]
        {
            continue;
        }
        let pol = crate::util::s(&m["polity"]).to_owned();
        let price = crate::util::i(&m["price"]);
        {
            let wallet = &mut world["society"]["institutions"]["treasuries"][&pol];
            wallet["escrow"] = json!(crate::util::i(&wallet["escrow"]) - price);
            wallet["coins"] = json!(crate::util::i(&wallet["coins"]) + price);
        }
        world["society"]["institutions"]["mandates"][&id]["status"] = json!("expired");
        world["society"]["institutions"]["mandates"][&id]["closed_day"] = json!(day);
        crate::history::record(
            world,
            "government",
            "mandate_expired",
            &pol,
            json!({"mandate_id":id,"refunded":price,"issuer_id":m["issuer_id"]}),
            day,
            &format!("decision/{}", crate::util::s(&m["approval"]["action_id"])),
            json!([]),
        );
    }
    for field in ["proposals", "mandates"] {
        while world["society"]["institutions"][field]
            .as_object()
            .map_or(0, |m| m.len())
            >= LIMIT
        {
            let mut closed = world["society"]["institutions"][field]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .filter(|r| !["open", "active"].contains(&crate::util::s(&r["status"])))
                .cloned()
                .collect::<Vec<_>>();
            closed.sort_by(|a, b| {
                crate::util::i(&a["closed_day"])
                    .cmp(&crate::util::i(&b["closed_day"]))
                    .then_with(|| crate::util::s(&a["id"]).cmp(crate::util::s(&b["id"])))
            });
            if closed.is_empty() {
                break;
            }
            let id = crate::util::s(&closed[0]["id"]).to_owned();
            world["society"]["institutions"][field]
                .as_object_mut()
                .unwrap()
                .remove(&id);
        }
    }
    Ok(())
}

pub fn run_stage(world: &mut Value, stage: &str, day: i64) -> Result<(), String> {
    if !world["society"]["institutions"].is_object() {
        return Ok(());
    }
    if crate::util::i(&world["regional_graph"]["simulation_day"]) != day - 1 {
        return Ok(());
    }
    match stage {
        "reform_institution_reforms" => prepare_reforms(world, day),
        "institutions" => advance(world, day),
        _ => Ok(()),
    }
}

fn prepare_reforms(world: &mut Value, day: i64) -> Result<(), String> {
    let state = &world["society"];
    if state["institutions"]["autonomous"] != true {
        return Ok(());
    }
    let mut ids = state["institutions"]["proposals"]
        .as_object()
        .map(|m| m.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    ids.sort();
    for id in ids {
        let bill = world["society"]["institutions"]["proposals"][&id].clone();
        if bill["bill_kind"] != "reform" || bill["status"] != "open" {
            continue;
        }
        for p in crate::util::array(&bill["electorate"]).to_vec() {
            let person = crate::util::s(&p).to_owned();
            let proposal = propose(
                &world["society"],
                &world["regional_graph"],
                "institution_vote",
                &person,
                &id,
                day,
            );
            if proposal.as_object().map_or(false, |m| !m.is_empty()) {
                commit(world, &proposal)?;
            }
        }
        let person = crate::util::s(&bill["incumbent"]).to_owned();
        let proposal = propose(
            &world["society"],
            &world["regional_graph"],
            "institution_respond",
            &person,
            &id,
            day,
        );
        if proposal.as_object().map_or(false, |m| !m.is_empty()) {
            commit(world, &proposal)?;
        }
    }
    let mut site_ids = crate::util::array(&world["regional_graph"]["sites"])
        .iter()
        .filter(|s| {
            s["kind"] == "settlement"
                && !["abandoned", "ruined"].contains(&crate::util::s(&s["status"]))
        })
        .map(|s| crate::util::s(&s["id"]).to_owned())
        .collect::<Vec<_>>();
    site_ids.sort();
    // This complete reform pass changes authority, ballots and claims, not
    // resident addresses or registry identities. Never retain candidates beyond it.
    let reform_addresses = std::cell::OnceCell::new();
    for site_id in site_ids {
        let offset = crate::geography::roll(
            crate::util::i(&world["society"]["seed"]),
            &site_id,
            "civic_review",
            7,
        ) as i64;
        if day.rem_euclid(7) != offset {
            continue;
        }
        let actors = {
            let _scope = crate::profiling::scope("government.reform_available_from_address_index");
            reform_addresses
                .get_or_init(|| locations::ResidentsByLocation::new(&world["society"]))
                .available_at(&world["society"], &world["regional_graph"], &site_id, day)
        };
        for actor in actors {
            let movements = crate::residents::organizations::memberships(&world["society"], &actor);
            for movement in movements {
                let p = propose(
                    &world["society"],
                    &world["regional_graph"],
                    "institution_reform",
                    &actor,
                    &movement,
                    day,
                );
                if p.as_object().map_or(false, |m| !m.is_empty())
                    && commit(world, &p)?["committed"] == true
                {
                    break;
                }
            }
        }
    }
    Ok(())
}
fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    let index = CitizenIndex::new();
    advance_with_index(world, day, Some(&index))
}

fn advance_with_index(
    world: &mut Value,
    day: i64,
    index: Option<&CitizenIndex>,
) -> Result<(), String> {
    let _profile_scope = crate::profiling::scope("government.advance");
    if crate::util::i(&world["society"]["institutions"]["last_day"]) >= day {
        return Ok(());
    }
    reconcile(world, day)?;
    if world["society"]["institutions"]["autonomous"] == true {
        let mut bill_ids = world["society"]["institutions"]["proposals"]
            .as_object()
            .map(|m| m.keys().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        bill_ids.sort();
        for bid in bill_ids {
            let bill = world["society"]["institutions"]["proposals"][&bid].clone();
            if bill["status"] != "open" {
                continue;
            }
            for voter in crate::util::array(&bill["electorate"]) {
                let person = crate::util::s(voter).to_owned();
                let p = propose_with_index(
                    &world["society"],
                    &world["regional_graph"],
                    "institution_vote",
                    &person,
                    &bid,
                    day,
                    index,
                );
                if p.as_object().map_or(false, |m| !m.is_empty()) {
                    commit_with_index(world, &p, index)?;
                }
            }
            let bill = world["society"]["institutions"]["proposals"][&bid].clone();
            let actor = if ["charter", "election"].contains(&crate::util::s(&bill["bill_kind"])) {
                crate::util::s(&bill["candidate"]).to_owned()
            } else {
                crate::util::s(
                    &world["society"]["institutions"]["polities"][crate::util::s(&bill["polity"])]
                        ["leader_id"],
                )
                .to_owned()
            };
            let p = propose_with_index(
                &world["society"],
                &world["regional_graph"],
                "institution_enact",
                &actor,
                &bid,
                day,
                index,
            );
            if p.as_object().map_or(false, |m| !m.is_empty()) {
                commit_with_index(world, &p, index)?;
            }
            if bill["bill_kind"] == "reform" {
                let p = propose_with_index(
                    &world["society"],
                    &world["regional_graph"],
                    "institution_respond",
                    &actor,
                    &bid,
                    day,
                    index,
                );
                if p.as_object().map_or(false, |m| !m.is_empty()) {
                    commit_with_index(world, &p, index)?;
                }
            }
        }
        let mut site_ids = crate::util::array(&world["regional_graph"]["sites"])
            .iter()
            .filter(|s| {
                s["kind"] == "settlement"
                    && !["abandoned", "ruined"].contains(&crate::util::s(&s["status"]))
            })
            .map(|s| crate::util::s(&s["id"]).to_owned())
            .collect::<Vec<_>>();
        site_ids.sort();
        // Institution commits below do not change resident identities or
        // addresses. Index those once, while keeping eligibility queries live.
        let residents_by_location = locations::ResidentsByLocation::new(&world["society"]);
        for site_id in site_ids {
            let actors = residents_by_location.available_at(
                &world["society"],
                &world["regional_graph"],
                &site_id,
                day,
            );
            for actor in &actors {
                let p = propose_with_index(
                    &world["society"],
                    &world["regional_graph"],
                    "institution_contribute",
                    actor,
                    "",
                    day,
                    index,
                );
                if p.as_object().map_or(false, |m| !m.is_empty()) {
                    commit_with_index(world, &p, index)?;
                }
            }
            let offset = crate::geography::roll(
                crate::util::i(&world["society"]["seed"]),
                &site_id,
                "civic_review",
                7,
            ) as i64;
            if day.rem_euclid(7) != offset {
                continue;
            }
            for actor in actors {
                let mut opened = false;
                let movements =
                    crate::residents::organizations::memberships(&world["society"], &actor);
                for movement in movements {
                    let p = propose_with_index(
                        &world["society"],
                        &world["regional_graph"],
                        "institution_reform",
                        &actor,
                        &movement,
                        day,
                        index,
                    );
                    if p.as_object().map_or(false, |m| !m.is_empty())
                        && commit_with_index(world, &p, index)?["committed"] == true
                    {
                        opened = true;
                        break;
                    }
                }
                if opened {
                    break;
                }
                let p = propose_with_index(
                    &world["society"],
                    &world["regional_graph"],
                    "institution_propose",
                    &actor,
                    "",
                    day,
                    index,
                );
                if p.as_object().map_or(false, |m| !m.is_empty())
                    && commit_with_index(world, &p, index)?["committed"] == true
                {
                    break;
                }
            }
        }
    }
    world["society"]["institutions"]["last_day"] = json!(day);
    Ok(())
}

pub fn validate(world: &Value) -> Vec<String> {
    let mut errors=validate_at(&world["society"], &world["regional_graph"], crate::util::i(&world["regional_graph"]["simulation_day"]));
    errors.extend(food_grants::errors(world));errors.extend(food_notices::errors(world));errors.extend(food_stores::errors(world));errors
}
// Same institutional checks at an actual opened-day boundary. The public
// validator retains its original completed-day clock and behavior.
pub(crate) fn validate_at(state: &Value, graph: &Value, observed_day: i64) -> Vec<String> {
    if !state["institutions"].is_object() {
        return Vec::new();
    }
    let root = &state["institutions"];
    if root.as_object().map_or(0, |m| m.len()) != 9 + usize::from(root.get("food_stores").is_some())
        || root.get("food_stores").is_some_and(|v| !v.is_object())
        || root["version"] != 1
        || !root["proposals"].is_object()
        || !root["polities"].is_object()
        || !root["treasuries"].is_object()
        || !root["mandates"].is_object()
        || !crate::util::whole(
            &root["started_day"],
            0,
            observed_day,
        )
        || !crate::util::whole(
            &root["last_day"],
            crate::util::i(&root["started_day"]),
            observed_day,
        )
        || !crate::util::whole(&root["sequence"], 0, 100_000_000)
        || !root["autonomous"].is_boolean()
    {
        return vec!["Invalid municipal institutions".into()];
    }
    if ["proposals", "polities", "treasuries", "mandates"]
        .iter()
        .any(|k| root[*k].as_object().map_or(0, |m| m.len()) > LIMIT)
    {
        return vec!["Municipal civic ledger exceeds capacity".into()];
    }
    let mut total = 0i64;
    for (id, w) in root["treasuries"].as_object().unwrap() {
        if w.as_object().map_or(0, |m| m.len()) != 7
            || crate::util::s(&w["owner"]) != id
            || crate::util::s(&w["location"]).is_empty()
            || ["opening", "coins", "escrow", "received", "spent"]
                .iter()
                .any(|k| !crate::util::whole(&w[*k], 0, 100_000_000))
            || crate::util::i(&w["coins"]) < 0
            || crate::util::i(&w["escrow"]) < 0
            || crate::util::i(&w["coins"]) + crate::util::i(&w["escrow"])
                != crate::util::i(&w["received"]) - crate::util::i(&w["spent"])
        {
            return vec!["Public money is not conserved".into()];
        }
        total += crate::util::i(&w["coins"]) + crate::util::i(&w["escrow"]);
    }
    let _ = total;
    if !state.get("commerce").is_some()
        && root["treasuries"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .any(|w| crate::util::i(&w["received"]) != 0 || crate::util::i(&w["spent"]) != 0)
    {
        return vec!["Public money has no finite commercial source".into()];
    }
    for (id, p) in root["polities"].as_object().unwrap() {
        if p.as_object().map_or(0, |m| m.len()) < 11
            || crate::util::s(&p["id"]) != id
            || !root["treasuries"].get(id).is_some()
            || !["assembly", "personal_rule"].contains(&crate::util::s(&p["template"]))
            || !["active", "inactive"].contains(&crate::util::s(&p["status"]))
            || !p["economy"].is_object()
            || !p["selection"].is_object()
            || !p["contributions"].is_object()
            || !crate::util::whole(&p["term_end"], -1, 100_000_000)
            || !crate::util::whole(&p["economy"]["contribution_cap"], 1, 2)
            || p["economy"]["ownership"] != "private_household"
            || p["economy"]["budget_rule"] != "cash_only"
        {
            return vec!["Invalid municipality".into()];
        }
        let charter = &p["charter"];
        if !bill_errors(state, charter, observed_day).is_empty()
            || charter["status"] != "enacted"
            || charter["bill_kind"] != "charter"
            || charter["site"] != p["seat"]
            || id.strip_prefix("polity/")
                != crate::util::s(&charter["id"]).strip_prefix("civic-bill/")
        {
            return vec!["Municipality has no adopted charter".into()];
        }
        let mut previous = charter.clone();
        let amendments = crate::util::array(&p["amendments"]).to_vec();
        if p.get("amendments").is_some()
            && (!p["amendments"].is_array() || amendments.len() > LIMIT)
        {
            return vec!["Invalid constitutional history".into()];
        }
        for (index, amendment) in amendments.iter().enumerate() {
            if !bill_errors(state, amendment, observed_day).is_empty()
                || amendment["bill_kind"] != "reform"
                || amendment["status"] != "enacted"
                || amendment["polity"] != p["id"]
                || amendment["site"] != p["seat"]
                || crate::util::i(&amendment["prior_revision"]) != index as i64
                || amendment["prior_template"] != previous["template"]
                || !crate::util::same(&amendment["prior_economy"], &previous["economy"])
            {
                return vec!["Constitutional revision has no adopted predecessor".into()];
            }
            previous = amendment.clone();
        }
        if previous["template"] != p["template"]
            || !crate::util::same(&previous["economy"], &p["economy"])
        {
            return vec!["Current policy lacks an enacted constitution".into()];
        }
        if p.get("last_reform_day").is_some()
            && !crate::util::whole(
                &p["last_reform_day"],
                crate::util::i(&charter["closed_day"]),
                observed_day,
            )
        {
            return vec!["Invalid reform review cursor".into()];
        }
        let selection_errors = crate::households::handover::selection_errors(
            state,
            &p["selection"],
            observed_day,
            0,
        );
        if !selection_errors.is_empty() {
            return vec![format!(
                "Office {} has no valid selection proof: {}",
                crate::util::s(&p["id"]),
                selection_errors.join("; ")
            )];
        }
        if p["selection"]["status"] != "enacted" {
            return vec![format!(
                "Office {} has no enacted selection proof",
                crate::util::s(&p["id"])
            )];
        }
        if !crate::util::s(&p["leader_id"]).is_empty() {
            let leader = crate::util::s(&p["leader_id"]);
            if state["people"].get(leader).is_none()
                || p["selection"]["candidate"] != p["leader_id"]
                || crate::util::i(&p["term_end"])
                    != crate::households::handover::selection_term(&p["selection"])
            {
                return vec!["Invalid office holder".into()];
            }
        } else if p["term_end"] != -1 {
            return vec!["Vacant office has a live term".into()];
        }
        for (person, day) in p["contributions"].as_object().unwrap() {
            if state["people"].get(person).is_none()
                || !crate::util::whole(
                    day,
                    crate::util::i(&charter["closed_day"]),
                    observed_day,
                )
            {
                return vec!["Invalid contribution history".into()];
            }
        }
        let wallet = &root["treasuries"][id];
        if wallet["owner"] != p["id"] || wallet["location"] != p["seat"] {
            return vec!["Public treasury moved without authority".into()];
        }
        if p["status"] == "active"
            && site(graph, crate::util::s(&p["seat"]))
                .map_or(true, |s| crate::util::s(&s["controller"]) != id)
        {
            return vec!["Municipal control is stale".into()];
        }
    }
    for (id, b) in root["proposals"].as_object().unwrap() {
        if !bill_errors(state, b, observed_day).is_empty()
            || crate::util::s(&b["id"]) != id
            || !record_id(id, "civic-bill/", crate::util::i(&root["sequence"]))
        {
            return vec!["Invalid civic proposal".into()];
        }
    }
    let mut reserved = std::collections::BTreeMap::<String, i64>::new();
    for (id, m) in root["mandates"].as_object().unwrap() {
        if m.as_object().map_or(0, |m| m.len()) < 16
            || crate::util::s(&m["id"]) != id
            || !record_id(id, "public-mandate/", crate::util::i(&root["sequence"]))
            || root["polities"].get(crate::util::s(&m["polity"])).is_none()
            || state["people"]
                .get(crate::util::s(&m["issuer_id"]))
                .is_none()
            || !m["allowed_workers"].is_array()
            || crate::util::array(&m["allowed_workers"]).is_empty()
            || !["active", "completed", "expired"].contains(&crate::util::s(&m["status"]))
            || crate::util::i(&m["price"]) != REPAIR_PRICE
            || !crate::util::whole(&m["paid"], 0, REPAIR_PRICE)
            || !crate::util::whole(
                &m["issued_day"],
                0,
                observed_day,
            )
            || crate::util::i(&m["expires"]) != crate::util::i(&m["issued_day"]) + MANDATE_DAYS
            || !crate::util::whole(
                &m["closed_day"],
                -1,
                observed_day,
            )
            || (m["status"] == "active") != (crate::util::i(&m["closed_day"]) == -1)
        {
            return vec!["Invalid funded mandate".into()];
        }
        let approval = &m["approval"];
        if !bill_errors(state, approval, observed_day).is_empty()
            || approval["status"] != "enacted"
            || approval["bill_kind"] != "road_repair"
            || approval["polity"] != m["polity"]
            || approval["offer"]["road"] != m["road"]
            || approval["offer"]["household"] != m["household"]
            || !crate::util::same(&m["allowed_workers"], &approval["offer"]["workers"])
        {
            return vec!["Mandate has no actual approval".into()];
        }
        if m["status"] == "completed"
            && (m["paid"] != m["price"]
                || crate::util::s(&m["work_action"]).is_empty()
                || crate::util::i(&m["work_receipt"]) < 1
                || !m["work_proof"]["receipt"].is_object()
                || !m["work_proof"]["decision"].is_object())
            || m["status"] != "completed"
                && (m["paid"] != 0 || m["work_action"] != "" || m["work_receipt"] != 0)
        {
            return vec!["Mandate paid without committed work".into()];
        }
        if m["status"] == "active" {
            *reserved
                .entry(crate::util::s(&m["polity"]).to_owned())
                .or_default() += REPAIR_PRICE;
        }
    }
    for (id, w) in root["treasuries"].as_object().unwrap() {
        if crate::util::i(&w["escrow"]) != *reserved.get(id).unwrap_or(&0) {
            return vec!["Public escrow has no active mandate".into()];
        }
    }
    Vec::new()
}

fn record_id(id: &str, prefix: &str, sequence: i64) -> bool {
    id.strip_prefix(prefix)
        .and_then(|v| v.parse::<i64>().ok())
        .map(|n| n > 0 && n <= sequence)
        .unwrap_or(false)
}

#[cfg(test)]
mod citizen_queries_tests;
