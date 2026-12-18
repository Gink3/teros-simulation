//! Source-faithful frontier patch regeneration, option generation and named choice.
use super::{frontier, integer, ruins, strv, survival};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

type SharedOffers = BTreeMap<String, super::cofounding::daily::Offer>;

/// Day-local occupancy lookup. It is derived from the current world and is
/// updated as each household finishes its action; it is never serialized.
#[derive(Default)]
struct OccupationIndex {
    sites: HashMap<String, HashMap<String, usize>>,
    site_by_id: HashMap<String, (String, String)>,
    inhabited: HashMap<String, HashSet<String>>,
    track_local_claims: bool,
    camped: HashMap<String, HashSet<String>>,
    arrivals: HashMap<String, HashSet<String>>,
}

impl OccupationIndex {
    fn new(state: &Value, graph: &Value) -> Self {
        let mut index = Self {
            track_local_claims: state["frontier"]["founding_spacing"] == "local_claims_v1",
            ..Self::default()
        };
        if let Some(sites) = graph["sites"].as_array() {
            for site in sites {
                index.update_site(site);
            }
        }
        if let Some(parties) = state["frontier"]["parties"].as_object() {
            for (id, party) in parties {
                index.update_party(id, &Value::Null, party);
            }
        }
        index
    }

    fn update_site(&mut self, site: &Value) {
        let id = strv(&site["id"]).to_owned();
        if let Some((old_chunk, old_claim)) = self.site_by_id.remove(&id) {
            if let Some(ids) = self.inhabited.get_mut(&old_chunk) {
                ids.remove(&id);
                if ids.is_empty() {
                    self.inhabited.remove(&old_chunk);
                }
            }
            if let Some(claims) = self.sites.get_mut(&old_chunk) {
                if let Some(count) = claims.get_mut(&old_claim) {
                    *count -= 1;
                    if *count == 0 {
                        claims.remove(&old_claim);
                    }
                }
                if claims.is_empty() {
                    self.sites.remove(&old_chunk);
                }
            }
        }
        if site["kind"] != "settlement" {
            return;
        }
        let chunk = key(&site["chunk"]);
        let claim = strv(&site["frontier_claim"]).to_owned();
        *self
            .sites
            .entry(chunk.clone())
            .or_default()
            .entry(claim.clone())
            .or_default() += 1;
        if self.track_local_claims && inhabited(site) {
            self.inhabited.entry(chunk.clone()).or_default().insert(id.clone());
        }
        self.site_by_id.insert(id, (chunk, claim));
    }

    fn update_party(&mut self, id: &str, old: &Value, party: &Value) {
        if old["status"] == "camped" {
            let old_chunk = &old["chunk"];
            if let Some(rows) = self.camped.get_mut(&key(old_chunk)) {
                rows.remove(id);
                if rows.is_empty() {
                    self.camped.remove(&key(old_chunk));
                }
            }
        }
        if old["status"] != "dissolved" && old["arrival_group"].is_string() {
            let arrival_key = Self::arrival_key(&old["arrival_group"], &old["chunk"]);
            if let Some(rows) = self.arrivals.get_mut(&arrival_key) {
                rows.remove(id);
                if rows.is_empty() {
                    self.arrivals.remove(&arrival_key);
                }
            }
        }
        if party["status"] == "camped" {
            self.camped
                .entry(key(&party["chunk"]))
                .or_default()
                .insert(id.to_owned());
        }
        if party["status"] != "dissolved" && party["arrival_group"].is_string() {
            self.arrivals
                .entry(Self::arrival_key(&party["arrival_group"], &party["chunk"]))
                .or_default()
                .insert(id.to_owned());
        }
    }

    fn arrival_key(group: &Value, chunk: &Value) -> String {
        format!("{}@{}", strv(group), key(chunk))
    }

    fn same_arrival_group(&self, party: &Value) -> bool {
        party["arrival_group"].is_string()
            && self
                .arrivals
                .get(&Self::arrival_key(&party["arrival_group"], &party["chunk"]))
                .is_some_and(|ids| ids.iter().any(|id| id != strv(&party["id"])))
    }

    fn occupied(&self, chunk: &Value, self_id: &str) -> bool {
        let chunk = key(chunk);
        self.sites.get(&chunk).is_some_and(|claims| {
            claims
                .iter()
                .any(|(claim, count)| *count > 0 && claim != self_id)
        }) || self
            .camped
            .get(&chunk)
            .is_some_and(|parties| parties.iter().any(|id| id != self_id))
    }
}

fn inhabited(site: &Value) -> bool {
    integer(&site["population"], 0) > 0
        && !["abandoned", "ruined"].contains(&strv(&site["status"]))
}

/// The immediate atlas neighborhood is the minimum founding clearance. This
/// does not query a rival's food stock or other information beyond the site of
/// a locally visible camp or settlement.
fn competing_camp(state: &Value, party: &Value, other: &str) -> bool {
    if other == strv(&party["id"]) { return false; }
    let own = party["cofounding_camp"].as_str();
    own.is_none() || state["frontier"]["parties"][other]["cofounding_camp"].as_str() != own
}

fn local_claims(
    state: &Value,
    graph: &Value,
    occupation: Option<&OccupationIndex>,
    party: &Value,
) -> Vec<Value> {
    if state["frontier"]["founding_spacing"] != "local_claims_v1" {
        return vec![];
    }
    let x = integer(&party["chunk"][0], 0);
    let y = integer(&party["chunk"][1], 0);
    let mut claims = Vec::new();
    for dy in -1..=1 {
        for dx in -1..=1 {
            let chunk = json!([x + dx, y + dy]);
            let chunk_key = key(&chunk);
            let (town, camp) = if let Some(index) = occupation {
                (
                    index.inhabited.contains_key(&chunk_key),
                    index.camped.get(&chunk_key).is_some_and(|ids| ids.iter().any(|id| competing_camp(state, party, id))),
                )
            } else {
                (
                    crate::util::array(&graph["sites"]).iter().any(|site| {
                        site["kind"] == "settlement" && site["chunk"] == chunk && inhabited(site)
                    }),
                    state["frontier"]["parties"].as_object().is_some_and(|parties| {
                        parties.values().any(|other| {
                            competing_camp(state, party, strv(&other["id"])) && other["status"] == "camped" && other["chunk"] == chunk
                        })
                    }),
                )
            };
            if town || camp {
                claims.push(json!({"chunk":chunk,"inhabited":town,"camped":camp}));
            }
        }
    }
    claims
}

fn key(chunk: &Value) -> String {
    format!("{},{}", integer(&chunk[0], 0), integer(&chunk[1], 0))
}
fn neighbors(plan: &Value, chunk: &Value) -> Vec<Value> {
    let x = integer(&chunk[0], 0);
    let y = integer(&chunk[1], 0);
    let cols = integer(&plan["chunk_grid"][0], 0);
    let rows = integer(&plan["chunk_grid"][1], 0);
    let mut out = vec![];
    for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
        let (nx, ny) = (x + dx, y + dy);
        let nx=if crate::geography::wraps(plan) {nx.rem_euclid(cols)} else {nx};
        if nx < 0 || ny < 0 || nx >= cols || ny >= rows {
            continue;
        }
        if !crate::geography::watershed::blocked(&plan["chunks"][(ny*cols+nx) as usize]) {
            out.push(json!([nx, ny]));
        }
    }
    out
}
pub fn patch(state: &mut Value, plan: &Value, chunk: &Value, day: i64, graph: &Value) -> Value {
    let _profile_scope = crate::profiling::scope("frontier.patch");
    if crate::geography::living(plan) {
        return crate::geography::watershed::patch(state,plan,chunk,day,graph);
    }
    let id = key(chunk);
    if state["frontier"]["patches"].get(&id).is_none() {
        let x = integer(&chunk[0], 0) as usize;
        let y = integer(&chunk[1], 0) as usize;
        let mut facts = frontier::facts(plan, x, y);
        if ruins::site_index(graph, chunk).is_some() {
            facts["food_rate"] = json!(0);
            facts["timber"] = json!(0);
        } else if crate::economy::food_support::enabled(state) {
            let ecology = crate::economy::food_support::ecology(plan, x as i64, y as i64);
            facts["food_rate"] = ecology["renewal_rate"].clone();
        }
        let rate = integer(&facts["food_rate"], 0);
        let timber = integer(&facts["timber"], 0);
        let opening = if rate>0 && crate::geography::watershed::active(plan) {
            let h=crate::geography::watershed::habitat(plan,x,y);
            (integer(&h["daily_milli"],0)*20/1000).max(1)
        } else {rate*20};
        state["frontier"]["patches"][&id] = json!({"food":opening,"capacity":opening,"timber":timber,"rate":rate,"last_day":day,"opening_food":opening,"opening_timber":timber,"regrown":0,"gathered_food":0,"gathered_timber":0});
    }
    let p = &mut state["frontier"]["patches"][&id];
    let last=integer(&p["last_day"], day);
    let production = if integer(&p["rate"],0)>0 && crate::geography::watershed::active(plan) {
        let h=crate::geography::watershed::habitat(plan,integer(&chunk[0],0) as usize,integer(&chunk[1],0) as usize);
        crate::geography::watershed::growth(integer(&h["daily_milli"],0),h["latitude"].as_f64().unwrap_or_default(),last,day)
    } else {(day-last).max(0)*integer(&p["rate"],0)};
    let regrown = (integer(&p["capacity"], 0) - integer(&p["food"], 0))
        .max(0)
        .min(production);
    p["food"] = json!(integer(&p["food"], 0) + regrown);
    p["regrown"] = json!(integer(&p["regrown"], 0) + regrown);
    p["last_day"] = json!(day);
    p.clone()
}
fn capable(state: &Value, workers: &[String], action: &str) -> Vec<String> {
    let skill = match action {
        "forage" => "foraging",
        "timber" => "woodcutting",
        "build" | "help_build" => "building",
        _ => return workers.to_vec(),
    };
    workers
        .iter()
        .filter(|id| integer(&state["people"][*id]["skills"][skill], 0) >= 1)
        .cloned()
        .collect()
}
fn occupied(state: &Value, graph: &Value, chunk: &Value, self_id: &str) -> bool {
    if graph["sites"].as_array().is_some_and(|sites| {
        sites.iter().any(|s| {
            s["kind"] == "settlement"
                && s["chunk"] == *chunk
                && strv(&s["frontier_claim"]) != self_id
        })
    }) {
        return true;
    }
    state["frontier"]["parties"]
        .as_object()
        .is_some_and(|parties| {
            parties
                .values()
                .any(|p| p["id"] != self_id && p["status"] == "camped" && p["chunk"] == *chunk)
        })
}
fn is_occupied(
    state: &Value,
    graph: &Value,
    occupation: Option<&OccupationIndex>,
    chunk: &Value,
    self_id: &str,
) -> bool {
    occupation.map_or_else(
        || occupied(state, graph, chunk, self_id),
        |index| index.occupied(chunk, self_id),
    )
}
fn quote_timber(party: &Value) -> i64 {
    integer(&party["project"]["required_timber"], 4)
}
fn quote_labor(party: &Value) -> i64 {
    integer(&party["project"]["required_labor"], 8)
}
fn merge_effects(target: &mut Value, extra: Value) {
    if let (Some(target), Some(extra)) = (target.as_object_mut(), extra.as_object()) {
        target.extend(
            extra
                .iter()
                .map(|(key, value)| (key.clone(), value.clone())),
        );
    }
}
pub fn options(
    state: &Value,
    plan: &Value,
    graph: &Value,
    party: &Value,
    patch: &Value,
    population: i64,
    workers: &[String],
    day: i64,
) -> Result<Value, String> {
    options_indexed(
        state, plan, graph, party, patch, population, workers, day, None,
    )
}

fn options_indexed(
    state: &Value, plan: &Value, graph: &Value, party: &Value, patch: &Value,
    population: i64, workers: &[String], day: i64, occupation: Option<&OccupationIndex>,
) -> Result<Value, String> {
    prepared_options_indexed(state,plan,graph,party,patch,population,workers,day,occupation)
        .map(|(options,_)|options)
}

/// This result lives only inside one immutable option/choice query. Execution
/// always prepares a fresh result against its current people, stocks and claims.
fn prepared_options_indexed(
    state: &Value, plan: &Value, graph: &Value, party: &Value, patch: &Value,
    population: i64, workers: &[String], day: i64, occupation: Option<&OccupationIndex>,
) -> Result<(Value, SharedOffers), String> {
    let mut shared=SharedOffers::new();
    let mut result = base_options_indexed(state, plan, graph, party, patch, population, workers, day, occupation, &mut shared)?;
    shared.extend(super::cofounding::policy::coordinate_options_prepared(state, graph, party, workers, day, &mut result)?);
    for (kind,offer) in crate::economy::frontier_farming::offers(state,plan,graph,party,workers,day)? {result[&kind]=json!(offer.weight);}
    Ok((result,shared))
}

fn base_options_indexed(
    state: &Value,
    plan: &Value,
    graph: &Value,
    party: &Value,
    patch: &Value,
    population: i64,
    workers: &[String],
    day: i64,
    occupation: Option<&OccupationIndex>,
    prepared: &mut SharedOffers,
) -> Result<Value, String> {
    let _profile_scope = crate::profiling::scope("frontier.options");
    let mut o = json!({"rest":1});
    let chunk = &party["chunk"];
    let at = key(chunk);
    let known = &party["known"];
    // All arguments are immutable for this query. Resolve the same first
    // settlement once, retaining current rule checks in the ruin helpers.
    let chunk_site = ruins::site_index(graph, chunk).map(|i| &graph["sites"][i]);
    let food = ruins::food_available_at(state, graph, party, patch, chunk_site);
    // A depleted patch still permits a risky day of scouting for food.
    // Only the labor-funded execution learns what is actually present.
    let search = crate::geography::living(plan) && chunk_site.is_none()
        && integer(&party["food"],0) < population*2 && known[&at].is_object()
        && day>integer(&party["search_retry_day"],-1);
    if (food > 0 || search)
        && integer(&party["fatigue"], 0) < 6
        && !capable(state, workers, "forage").is_empty()
    {
        o["forage"] = json!(if food == 0 {6} else if integer(&party["food"], 0) < population * 3 {
            30
        } else {
            2
        });
    }
    if integer(&party["fatigue"], 0) >= 4 {
        o["rest"] = json!(20);
    }
    if super::cofounding::daily::has_camp(party) {
        let offers = super::cofounding::daily::offers(state, graph, party, workers, day)?;
        for (kind, offer) in &offers { o[kind] = json!(offer.weight); }
        *prepared=offers;
        // Gathering is still personal, finite and uses the ordinary tool rules.
        // No individual shelter or rival-claim abandonment applies to this pact.
        if integer(&party["fatigue"], 0) < 6
            && integer(&party["tools"]["axe"], 0) > 0 && integer(&party["tool_uses"], 0) > 0
            && integer(&patch["timber"], 0) > 0 && !capable(state, workers, "timber").is_empty()
        {
            let book = super::cofounding::registry::load(state, graph, day)?;
            let entry = &book.records[strv(&party["cofounding_camp"])];
            let delivered: i64 = entry.camp.as_ref().unwrap().deposits.iter().map(|d| d.quantity).sum();
            if delivered + integer(&party["timber"], 0) < entry.agreement.proposal.timber { o["timber"] = json!(20); }
        }
        return Ok(o);
    }
    if party["travel"].as_object().is_some_and(|x| !x.is_empty()) {
        if integer(&party["fatigue"], 0) < 6 {
            o["travel"] = json!(20);
        }
        return Ok(o);
    }
    if known.get(&at).is_none() && integer(&party["fatigue"], 0) < 6 {
        o["survey"] = json!(30);
        return Ok(o);
    }
    if integer(&party["fatigue"], 0) < 6 && day - integer(&known[&at]["observed_day"], 0) >= 7 {
        o["survey"] = json!(3);
    }
    let claims = local_claims(state, graph, occupation, party);
    if party["status"] == "camped" {
        if !claims.is_empty() {
            o["abandon"] = json!(60);
            return Ok(o);
        }
        if party.get("arrival_group").is_some()
            && is_occupied(state, graph, occupation, chunk, strv(&party["id"]))
        {
            o["abandon"] = json!(60);
            return Ok(o);
        }
        let site_id = strv(&party["project"]["site_id"]);
        let site = graph["sites"]
            .as_array()
            .and_then(|sites| sites.iter().find(|s| strv(&s["id"]) == site_id));
        let uses_ruin = !site_id.is_empty();
        let valid = !uses_ruin || ruins::project_valid_at(state, graph, party, population, chunk_site);
        let tool = integer(&party["tools"]["axe"], 0) > 0 && integer(&party["tool_uses"], 0) > 0;
        let wood = ruins::timber_available_at(state, graph, party, patch, chunk_site);
        if !valid {
            if site.is_some_and(|s| ruins::eligible(state, graph, party, s)) {
                o["reassess"] = json!(30);
            }
            o["abandon"] = json!(10);
            return Ok(o);
        }
        if integer(&party["project"]["reserved_timber"], 0) == 0
            && integer(&party["timber"], 0) < quote_timber(party)
            && wood > 0
            && tool
            && integer(&party["fatigue"], 0) < 6
            && !capable(state, workers, "timber").is_empty()
        {
            o["timber"] = json!(20);
        }
        if (integer(&party["timber"], 0) >= quote_timber(party)
            || integer(&party["project"]["reserved_timber"], 0) == quote_timber(party))
            && tool
            && integer(&party["fatigue"], 0) < 6
            && !capable(state, workers, "build").is_empty()
        {
            o["build"] = json!(25);
        }
        if !tool
            || (wood <= 0
                && integer(&party["timber"], 0) + integer(&party["project"]["reserved_timber"], 0)
                    < quote_timber(party))
            || (integer(&party["food"], 0) < population && food < population)
        {
            o["abandon"] = json!(10);
        }
        return Ok(o);
    }
    if party.get("arrival_group").is_some() {
        if let Some(site) = chunk_site {
            if known[&at]["ruin"]["id"] != site["id"] && integer(&party["fatigue"], 0) < 6 {
                o["survey"] = json!(40);
            }
        }
    }
    if crate::households::admissions::enabled(state, graph) {
        let pending = crate::households::admissions::pending(state, strv(&party["id"]));
        let quote = crate::households::admissions::quote(state, graph, party, day);
        if quote.as_object().is_some_and(|m| !m.is_empty()) {
            o["seek_admission"] = json!(if claims.is_empty() { 20 } else { 100 });
        }
        if pending.as_object().is_some_and(|m| !m.is_empty())
            && crate::households::admissions::current(state, graph, &pending, day)
        {
            if integer(&party["food"], 0) >= population * 2 {
                o["wait_admission"] = json!(25);
            }
            if !capable(state, workers, "help_build").is_empty()
                && crate::households::guest_housing::quote(state, graph, strv(&party["id"]), day).is_some()
            {
                o["help_build"] = json!(25);
            }
            if crate::households::admissions::can_enter(state, graph, party, day) {
                o["enter_settlement"] = json!(50);
            }
        }
    }
    if crate::geography::living(plan) {super::migration::prioritize_admission(party, day, &mut o);}
    let avoid = &party["avoid_chunk"];
    let avoiding = avoid.as_array().is_some_and(|a| {
        a.len() == 2
            && *avoid == *chunk
            && integer(&party["last_day"], 0) < integer(&party["avoid_until"], 0)
    });
    if !avoiding && claims.is_empty() {
        if known[&at]["viable"] == true
            && !is_occupied(state, graph, occupation, chunk, strv(&party["id"]))
        {
            o["claim"] = json!(20);
        }
        let site = chunk_site;
        if !known[&at]["ruin"].is_null()
            && site.is_some_and(|s| ruins::eligible(state, graph, party, s))
            && known[&at]["water"] == true
        {
            let returning = party["refuge_from"].is_string()
                && site.is_some_and(|t| t["id"] == party["refuge_from"]);
            o["claim_ruin"] = json!(if returning { 90 } else { 24 });
        }
    }
    if party.get("arrival_group").is_some() {
        let pending = crate::households::admissions::pending(state, strv(&party["id"]));
        if pending.as_object().is_some_and(|m| !m.is_empty())
            && crate::households::admissions::current(state, graph, &pending, day)
            && integer(&party["hunger"], 0) < 2
        {
            if integer(&party["food"], 0) >= population * 2 {
                o["wait_admission"] = json!(60);
            }
            super::communities::coordinate_options(state,graph,party,population,workers,&mut o);
            return Ok(o);
        }
        if let Some(host) = chunk_site {
            if integer(&host["population"], 0) > 0 && integer(&party["hunger"], 0) < 2 {
                let owner = &state["frontier"]["parties"][strv(&host["owner_household"])];
                if owner["arrival_group"] == party["arrival_group"] || (super::communities::enabled(state) && super::communities::related_host(state,party,host)) {
                    o["rest"] = json!(integer(&o["rest"], 1).max(40));
                }
            }
        }
    }
    if integer(&party["fatigue"], 0) < 6 && !neighbors(plan, chunk).is_empty() {
        let same = occupation.map_or_else(
            || {
                party.get("arrival_group").is_some()
                    && state["frontier"]["parties"]
                        .as_object()
                        .is_some_and(|parties| {
                            parties.values().any(|other| {
                                other["id"] != party["id"]
                                    && other["arrival_group"] == party["arrival_group"]
                                    && other["chunk"] == party["chunk"]
                                    && other["status"] != "dissolved"
                            })
                        })
            },
            |index| index.same_arrival_group(party),
        );
        o["explore"] = json!(if !claims.is_empty() {
            if o.get("seek_admission").is_some() { 4 } else { 20 }
        } else if same { 1 } else { 4 });
    }
    super::communities::coordinate_options(state,graph,party,population,workers,&mut o);
    Ok(o)
}

pub fn choose(
    state: &Value,
    plan: &Value,
    graph: &Value,
    party: &Value,
    patch: &Value,
    population: i64,
    adults: &[String],
    day: i64,
) -> Result<Value, String> {
    choose_indexed(
        state, plan, graph, party, patch, population, adults, day, None, None, None, None,
    )
}

pub(crate) fn choose_with_aid_query(
    state:&Value,plan:&Value,graph:&Value,party:&Value,patch:&Value,population:i64,adults:&[String],day:i64,
    query:&super::food_aid::choices::Query<'_>,
)->Result<Value,String>{
    choose_indexed(state,plan,graph,party,patch,population,adults,day,None,None,None,Some(query))
}

fn choose_indexed(
    state: &Value,
    plan: &Value,
    graph: &Value,
    party: &Value,
    patch: &Value,
    population: i64,
    adults: &[String],
    day: i64,
    occupation: Option<&OccupationIndex>,
    food_index: Option<&super::food_context::LocalIndex>,
    recovery: Option<&super::recovery_planning::Session>,
    aid:Option<&super::food_aid::choices::Query<'_>>,
) -> Result<Value, String> {
    let _profile_scope = crate::profiling::scope("frontier.choose");
    if adults.is_empty() {
        return Err("frontier choice requires an adult".into());
    }
    let seed = integer(&state["seed"], 0);
    let pid = strv(&party["id"]);
    let speaker = adults[crate::geography::roll(seed,pid,&format!("speaker/{day}"),adults.len())].clone();
    let (mut raw,mut camp_offers) = prepared_options_indexed(state,plan,graph,party,patch,population,adults,day,occupation)?;
    raw.as_object_mut().unwrap().retain(|kind,_|!kind.starts_with("frontier_farm_"));
    // The actual selected farmer performs the work, rather than appointing
    // another household member to spend that person's private kit.
    for (kind,offer) in crate::economy::frontier_farming::offers(state,plan,graph,party,&[speaker.clone()],day)? {
        raw[&kind]=json!(offer.weight);camp_offers.insert(kind,offer);
    }
    let aid_offers=aid.map(|query|query.offers(state,graph,pid,&speaker,patch,day)).transpose()?.unwrap_or_default();
    for(kind,offer)in &aid_offers{raw[kind]=json!(offer.weight);}
    let mut opts=survival::prioritize(state,party,population,&raw);
    // A recipient can consider conditional aid without pretending it fed the
    // current meal. Voluntary withdrawal must remain a choice under hardship.
    for kind in ["food_aid_accept","food_aid_revoke",super::food_aid::requests::ACTION,super::food_aid::requests::retraction::ACTION]{if let Some(offer)=aid_offers.get(kind){opts[kind]=json!(offer.weight);}}
    let food_review = super::household_planning::retain_investments(
        state, graph, pid, &speaker, day, &raw, &mut opts, &camp_offers, food_index)?;
    // Every selected action must be performed by its named speaker. A speaker
    // without the skill/consent age cannot appoint an unrelated proxy crew.
    for (kind, offer) in &camp_offers {
        if !offer.crew.contains(&speaker) { opts.as_object_mut().unwrap().remove(kind); }
    }
    let actor = &state["people"][&speaker];
    let mut weighted = Map::new();
    let mut total = 0i64;
    let mut names: Vec<_> = opts
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    names.sort();
    for option in names {
        let category = match option.as_str() {
            "explore" | "travel" | "survey" | "abandon" => "travel",
            "claim" => "settle",
            "build" | "help_build" | "reassess" | "cofounding_build" => "construction",
            "timber" | "forage" => "work",
            "rest" => "wait",
            "claim_ruin" => "reuse",
            "seek_admission" | "enter_settlement" => "settlement_join",
            "wait_admission" | "cofounding_withdraw" => "wait",
            "cofounding_found" | "cofounding_camp" | "cofounding_propose" => "settle",
            "cofounding_consent" => "settlement_join",
            "cofounding_cancel" => "wait",
            "cofounding_reconsider" => "travel",
            _ => "work",
        };
        let fallback = if ["reuse", "settlement_join"].contains(&category) {
            integer(&actor["weights"]["settle"], 0)
        } else {
            0
        };
        let weight = if aid_offers.contains_key(&option){
            super::food_aid::choices::actor_weight(state,&speaker,&option)?.checked_mul(integer(&opts[&option],0)).ok_or("food aid choice weight overflow")?
        }else{integer(&actor["weights"][category], fallback).max(0) * integer(&opts[&option], 0)};
        total=total.checked_add(weight).ok_or("frontier choice total overflow")?;
        weighted.insert(option, json!(weight));
    }
    let recovery_review = if super::recovery_planning::enabled(state) {
        super::recovery_planning::prepare_choice(state,plan,graph,pid,&speaker,day,
            &Value::Object(weighted.clone()),recovery)?
    } else { None };
    if let Some((review,_)) = &recovery_review {
        weighted = review.appraisal.actions.iter().map(|(k,a)|(k.clone(),json!(a.adjusted_weight))).collect();
        total = review.appraisal.adjusted_total;
    }
    let mut chosen = "rest".to_owned();
    if total > 0 {
        let counter = integer(&actor["decision_counter"], 0);
        let mut draw = crate::geography::roll(
            seed,
            &speaker,
            &format!("frontier/{day}/{counter}"),
            total as usize,
        ) as i64;
        for (action, w) in &weighted {
            draw -= integer(w, 0);
            if draw < 0 {
                chosen = action.clone();
                break;
            }
        }
    }
    let crew = if let Some(offer)=aid_offers.get(&chosen){offer.crew.clone()}
        else{camp_offers.get(&chosen).map_or_else(|| capable(state, adults, &chosen), |offer| offer.crew.clone())};
    crate::profiling::counts(|| {
        [
            ("frontier_choice.evaluations", 1),
            ("frontier_choice.speaker_entries", adults.len() as u64),
            (
                "frontier_choice.offered_actions",
                opts.as_object().map_or(0, |v| v.len()) as u64,
            ),
            (
                "frontier_choice.positive_weight_actions",
                weighted.values().filter(|v| integer(v, 0) > 0).count() as u64,
            ),
            ("frontier_choice.selected_crew_entries", crew.len() as u64),
            (
                "frontier_choice.weighted_action_draws",
                u64::from(total > 0),
            ),
        ]
    });
    let mut choice = json!({"speaker":speaker,"chosen":chosen,"crew":crew,"weighted":weighted});
    if let Some((review,hint)) = recovery_review {
        choice["recovery_policy"] = json!({"version":1,"enabled_day":state["frontier"]["recovery_planning"]["enabled_day"],
            "danger_scale":review.appraisal.danger_scale});
        choice["recovery_review"] = serde_json::to_value(review).map_err(|e|e.to_string())?;
        if let Some(hint) = hint { choice["recovery_intention"] = hint; }
    }
    if let Some(offer) = camp_offers.get(&chosen) { choice["cofounding_context"] = offer.context.clone(); }
    if let Some(offer)=aid_offers.get(&chosen){
        let field=if chosen==super::food_aid::requests::ACTION{"food_request_context"}else if chosen==super::food_aid::requests::retraction::ACTION{"food_request_retraction"}else{"food_aid_context"};
        choice[field]=offer.context.clone();choice["survival_priority"]=offer.priority.clone();
    }
    if let Some(mut review) = food_review {
        review["format_version"] = json!(1);
        review["selection"] = json!({"seed":seed,"counter":integer(&actor["decision_counter"],0)});
        // Keep full local facts only for the selected restored investment.
        // Refused/unchosen reviews retain compact, named decision diagnostics.
        if review["reviewed"][&chosen].get("retained_weight").is_none() {
            review.as_object_mut().unwrap().remove("facts");
            review.as_object_mut().unwrap().remove("forecast");
        }
        choice["food_planning"] = review;
    }
    super::cofounding::policy::select_invitees(&mut choice, state, day)?;
    Ok(choice)

}

/// Advance the mobile founding households for one source scheduler day.
/// Each household has its own finite patch, stores, labor, and action receipt.
pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    super::food_aid::ensure_execution_available(world)?;
    if let Some(rules)=super::food_aid::requests::policy::saved_rules(world)?{
        super::food_aid::stores::policy::advance(world,day)?;
        // The scheduler runs the second store pass after the frontier cursor
        // advances, when newly founded sites can legally exist off roster.
        return super::food_aid::requests::policy::advance(world,day,&rules);
    }
    if let Some(rules)=super::food_aid::policy::saved_rules(world)?{return super::food_aid::offers::advance_frontier(world,day,&rules);}
    advance_scoped(world,day,None)
}
// Only the food-aid component can construct this pass, after actual full
// history/account validation under its uninterrupted exclusive world borrow.
pub(crate) fn advance_with_aid(world:&mut Value,day:i64,pass:&mut super::food_aid::offers::DailyPass<'_>)->Result<(),String>{
    advance_scoped(world,day,Some(pass))
}
fn advance_scoped(world:&mut Value,day:i64,mut aid:Option<&mut super::food_aid::offers::DailyPass<'_>>)->Result<(),String>{
    let recovery_errors = super::recovery_planning::capability_errors(world);
    if !recovery_errors.is_empty() { return Err(recovery_errors.join("; ")); }
    let planning_errors = super::household_planning::capability_errors(world);
    if !planning_errors.is_empty() { return Err(planning_errors.join("; ")); }
    if !world["society"]["frontier"]["parties"].is_object() {
        return Ok(());
    }
    let farming_errors=crate::economy::frontier_farming::capability_errors(world);
    if !farming_errors.is_empty(){return Err(farming_errors.join("; "));}
    super::cofounding::daily::validate_camps(&world["society"], &world["regional_graph"], day)?;
    if let Some(pass)=aid.as_deref_mut(){pass.expire_due(world)?;}
    let mut plan = world["regional_plan"].take();
    let mut state = world["society"].take();
    let mut graph = world["regional_graph"].take();
    let result = advance_owned(world, &mut state, &mut plan, &mut graph, day,aid);
    world["society"] = state;
    world["regional_graph"] = graph;
    world["regional_plan"] = plan;
    result
}

fn advance_owned(
    history_world: &mut Value,
    state: &mut Value,
    plan: &mut Value,
    graph: &mut Value,
    day: i64,
    aid:Option<&mut super::food_aid::offers::DailyPass<'_>>,
) -> Result<(), String> {
    let mut recovery = super::recovery_planning::Session::load(state)?;
    // Closed synchronous operation: registry writers invalidate parsed data;
    // no caller callback/book mutation can run between these household queries.
    let _registry_pass = super::cofounding::registry::ParsedPass::begin(state,graph);
    let result = advance_parties(history_world,state,plan,graph,day,&mut recovery,aid);
    if let Some(session) = recovery { session.store(state)?; }
    result
}

fn advance_parties(
    history_world: &mut Value, state: &mut Value, plan: &mut Value, graph: &mut Value,
    day: i64, recovery: &mut Option<super::recovery_planning::Session>,
    mut aid:Option<&mut super::food_aid::offers::DailyPass<'_>>,
) -> Result<(), String> {
    let _profile_scope = crate::profiling::scope("frontier.advance");
    let mut ids: Vec<String> = state["frontier"]["parties"]
        .as_object()
        .map(|p| p.keys().cloned().collect())
        .unwrap_or_default();
    ids.sort();
    let mut occupation = OccupationIndex::new(state, graph);
    let mut food_index = if super::household_planning::enabled(state) {
        Some(super::food_context::LocalIndex::new(state, graph, day).map_err(|e| e.code().to_owned())?)
    } else { None };
    if let Some(pass)=aid.as_deref_mut(){pass.attach(state,graph)?;}
    let mut pending_foundations = Vec::new();
    for id in ids {
        let party0 = state["frontier"]["parties"][&id].clone();
        if integer(&party0["last_day"], 0) >= day
            || ["established", "dissolved"].contains(&strv(&party0["status"]))
        {
            if let Some(pass)=aid.as_deref_mut(){pass.refresh(&id,&state["frontier"]["parties"][&id])?;}
            continue;
        }
        let roster = members(state, &id);
        state["frontier"]["parties"][&id]["last_day"] = json!(day);
        if roster.is_empty() {
            state["frontier"]["parties"][&id]["status"] = json!("dissolved");
            occupation.update_party(&id, &party0, &state["frontier"]["parties"][&id]);
            if let Some(index) = &mut food_index {
                index.update_party(&id, &state["frontier"]["parties"][&id]).map_err(|e| e.code().to_owned())?;
            }
            if let Some(pass)=aid.as_deref_mut(){pass.refresh(&id,&state["frontier"]["parties"][&id])?;}
            continue;
        }
        let adults: Vec<String> = roster
            .iter()
            .filter(|pid| day - integer(&state["people"][*pid]["born_day"], day) >= 16 * 365)
            .cloned()
            .collect();
        let survival_on = survival::enabled(state, graph);
        if !survival_on {
            consume_meal(
                history_world,
                state,
                graph,
                &id,
                day,
                None,
                &party0["chunk"],
            );
        }
        if adults.is_empty() {
            if survival_on {
                consume_meal(
                    history_world,
                    state,
                    graph,
                    &id,
                    day,
                    None,
                    &party0["chunk"],
                );
            }
            if let Some(pass)=aid.as_deref_mut(){pass.refresh(&id,&state["frontier"]["parties"][&id])?;}
            continue;
        }
        let chunk = party0["chunk"].clone();
        let patch = patch(state, plan, &chunk, day, graph);
        let mut forecast = Value::Null;
        if survival_on {
            forecast = party0.clone();
            forecast["food"] = json!(integer(&party0["food"], 0)
                .saturating_sub(roster.len() as i64)
                .max(0));
        }
        let choice = choose_indexed(
            state,
            plan,
            graph,
            if survival_on { &forecast } else { &party0 },
            &patch,
            roster.len() as i64,
            &adults,
            day,
            Some(&occupation),
            food_index.as_ref(),
            recovery.as_ref(),
            aid.as_deref().map(|pass|pass.query()).as_ref(),
        )?;
        let action_id = format!("{}/frontier/{}/day/{day}", strv(&graph["world"]), id);
        let speaker = strv(&choice["speaker"]).to_owned();
        let action = strv(&choice["chosen"]).to_owned();
        state["people"][&speaker]["decision_counter"] =
            json!(integer(&state["people"][&speaker]["decision_counter"], 0) + 1);
        let mut decision = json!({"id":action_id,"day":day,"action":action,"accepted":true,"actor_id":speaker,"actor_name":state["people"][&speaker]["name"],"group_id":id,"group_name":party0["name"],"member_ids":choice["crew"],"options":choice["weighted"],"chosen":action,"reason":"known sites, food need, fatigue, tools and finite work inputs","known":party0["known"],"choice_rule":"sorted_string_actions_v1"});
        if let Some(context) = choice.get("cofounding_context") {
            decision["cofounding_context"] = context.clone();
            decision["choice_rule"] = json!(if context.get("frontier_farm").is_some(){"frontier_farming_v1"}else{"shared_camp_actions_v4"});
            if action == "cofounding_consent" {
                let counters: Map<String,Value> = choice["crew"].as_array().unwrap().iter()
                    .map(|id| (strv(id).to_owned(), state["people"][strv(id)]["decision_counter"].clone())).collect();
                decision["cofounding_context"]["counters"] = json!(counters);
            }
        }
        if let Some(review) = choice.get("food_planning") {
            decision["food_planning"] = review.clone();
        }
        for field in ["food_aid_context","food_request_context","food_request_retraction","survival_priority"]{if let Some(value)=choice.get(field){decision[field]=value.clone();}}
        for field in ["recovery_review","recovery_intention","recovery_policy"] {
            if let Some(value) = choice.get(field) { decision[field] = value.clone(); }
        }
        let local = local_claims(state, graph, Some(&occupation), &party0);
        if !local.is_empty() {
            decision["local_founding_claims"] = json!(local);
        }
        if survival_on {
            let mut observed_party = party0.clone();
            observed_party["last_day"] = json!(day);
            decision["frontier_needs"] = survival::observe(
                state,
                graph,
                &observed_party,
                &patch,
                roster.len() as i64,
                roster.len() as i64,
                ["forage","frontier_farm_harvest"].contains(&action.as_str()),
            );
        }
        super::remember_decision(state, &decision, graph);
        let cause = "frontier_needs";
        let action_cause = format!("decision/{action_id}");
        {
            std::mem::swap(&mut history_world["society"], state);
            std::mem::swap(&mut history_world["regional_graph"], graph);
            crate::history::record(
                history_world,
                "decision",
                &action,
                &id,
                json!({"action_id":action_id,"decision":decision}),
                day,
                cause,
                chunk.clone(),
            );
            std::mem::swap(&mut history_world["regional_graph"], graph);
            std::mem::swap(&mut history_world["society"], state);
        }
        if action==super::food_aid::requests::ACTION||action==super::food_aid::requests::retraction::ACTION{
            let pass=aid.as_deref_mut().ok_or("Food request choice without entered pass")?;
            with_cofounding_world(history_world,state,plan,graph,|w|pass.remember_request(w,&action_id))?;
        }
        let mut empty_after_meal = false;
        if let Some(session) = recovery.as_mut() {
            with_cofounding_world(history_world,state,plan,graph,|w|session.before_action(w,&decision))?;
        }
        if survival_on && !["forage","frontier_farm_harvest"].contains(&action.as_str()) {
            consume_meal(
                history_world,
                state,
                graph,
                &id,
                day,
                Some(&action_id),
                &chunk,
            );
            empty_after_meal = members(state, &id).is_empty();
        }
        if action == "cofounding_found" {
            // This entire frontier pass is one uninterrupted persisted job.
            // Retain the selected actor/action and revalidate at its end, after
            // every other household has foraged/eaten/acted. No new actor vote
            // or random draw is manufactured at commit.
            if empty_after_meal {
                state["frontier"]["parties"][&id]["status"] = json!("dissolved");
                if let Some(index) = &mut food_index {
                    index.update_party(&id, &state["frontier"]["parties"][&id]).map_err(|e| e.code().to_owned())?;
                }
            }
            let refusal = with_cofounding_world(history_world, state, plan, graph,
                |world| super::cofounding::daily::prepare(world, &action_id, day))?;
            if let Some(effects) = refusal {
                record_effect(history_world, state, graph, &id, &action_id, &effects, day,
                    &action_cause, &chunk)?;
            } else {
                pending_foundations.push((id.clone(), action_id, chunk));
            }
            if let Some(pass)=aid.as_deref_mut(){pass.refresh(&id,&state["frontier"]["parties"][&id])?;}
            continue;
        }
        let previous_site_count = graph["sites"].as_array().map_or(0, Vec::len);
        let planning_refusal = food_index.as_ref().and_then(|index|
            super::household_planning::execution_refusal(state, graph, &decision, day, index));
        let mut effects = if let Some(reason) = planning_refusal {
            json!({"outcome":"household_investment_unavailable","reason":reason,"labor":0})
        } else if action.starts_with("food_aid_")||action==super::food_aid::requests::ACTION||action==super::food_aid::requests::retraction::ACTION {
            let pass=aid.as_deref_mut().ok_or("Food aid action without entered pass")?;
            with_cofounding_world(history_world,state,plan,graph,|world|pass.execute(world,&action_id))?
        } else if action.starts_with("frontier_farm_") {
            with_cofounding_world(history_world,state,plan,graph,
                |world|crate::economy::frontier_farming::execute(world,&action_id,day))?
        } else if action.starts_with("cofounding_") {
            with_cofounding_world(history_world, state, plan, graph,
                |world| super::cofounding::daily::execute(world, &action_id, day))?
        } else { execute(
            state,
            plan,
            graph,
            &id,
            &action,
            &choice["crew"],
            &patch,
            day,
            &action_id,
            Some(&occupation),
        )? };
        if action == "forage" && effects["outcome"]=="forage" && crate::geography::living(plan)
            && ruins::site_index(graph,&chunk).is_none() {
            let local=integer(&effects["food"],0);
            let spare=integer(&effects["labor"],0)*4-local;
            if spare>0 {
                let extra=crate::geography::watershed::supplement(
                    state,plan,graph,&mut history_world["regional_wildlife"],&chunk,day,
                    strv(&choice["crew"][0]),spare);
                let n=integer(&extra["quantity"],0);
                if n==0 && local==0 {
                    // An empty trip leaves time to explore or seek admission.
                    state["frontier"]["parties"][&id]["search_retry_day"]=json!(day+2);
                }
                if n>0 {
                    let party=&mut state["frontier"]["parties"][&id];
                    party["food"]=json!(integer(&party["food"],0)+n);
                    party["ledger"]["gathered_food"]=json!(integer(&party["ledger"]["gathered_food"],0)+n);
                    effects["food"]=json!(local+n);
                    effects["local_food"]=json!(local);
                    effects["supplement"]=extra;
                }
            }
        }
        if survival_on && ["forage","frontier_farm_harvest"].contains(&action.as_str()) {
            let post_chunk = state["frontier"]["parties"][&id]["chunk"].clone();
            record_effect(
                history_world,
                state,
                graph,
                &id,
                &action_id,
                &effects,
                day,
                &action_cause,
                &post_chunk,
            )?;
            consume_meal(
                history_world,
                state,
                graph,
                &id,
                day,
                Some(&action_id),
                &chunk,
            );
            empty_after_meal = members(state, &id).is_empty();
        } else if !action.starts_with("food_aid_")&&action!=super::food_aid::requests::ACTION&&action!=super::food_aid::requests::retraction::ACTION {
            let post_chunk = state["frontier"]["parties"][&id]["chunk"].clone();
            record_effect(
                history_world,
                state,
                graph,
                &id,
                &action_id,
                &effects,
                day,
                &action_cause,
                &post_chunk,
            )?;
        }
        if let Some(session) = recovery.as_mut() {
            with_cofounding_world(history_world,state,plan,graph,|w|session.after_action(w,&decision,&effects))?;
        }
        if crate::economy::frontier_farming::enabled(state) {
            with_cofounding_world(history_world,state,plan,graph,
                |world|crate::economy::frontier_farming::adopt(world,&action_id,day))?;
        }
        // Source finishes the selected action after a starvation death, then
        // releases a ruin claim and retires the party if the morning roster
        // became empty.
        if empty_after_meal {
            let site_id = strv(&state["frontier"]["parties"][&id]["project"]["site_id"]);
            if !site_id.is_empty() {
                if let Some(site) = graph["sites"]
                    .as_array_mut()
                    .and_then(|sites| sites.iter_mut().find(|site| strv(&site["id"]) == site_id))
                {
                    if strv(&site["frontier_claim"]) == id {
                        site["frontier_claim"] = json!("");
                    }
                }
            }
            state["frontier"]["parties"][&id]["status"] = json!("dissolved");
        }
        if action.starts_with("cofounding_") {
            // Release can change every member household, not just the speaker.
            occupation = OccupationIndex::new(state, graph);
            if let Some(pass)=aid.as_deref_mut(){pass.attach(state,graph)?;}
            if food_index.is_some() {
                food_index = Some(super::food_context::LocalIndex::new(state, graph, day)
                    .map_err(|e| e.code().to_owned())?);
            }
        } else {
            occupation.update_party(&id, &party0, &state["frontier"]["parties"][&id]);
            if let Some(index) = &mut food_index {
                index.update_party(&id, &state["frontier"]["parties"][&id]).map_err(|e| e.code().to_owned())?;
            }
        }
        if let Some(pass)=aid.as_deref_mut(){pass.refresh(&id,&state["frontier"]["parties"][&id])?;}
        if let Some(sites) = graph["sites"].as_array() {
            for site in sites.iter().skip(previous_site_count) {
                occupation.update_site(site);
                if let Some(index) = &mut food_index {
                    index.update_site(site).map_err(|e| e.code().to_owned())?;
                }
            }
        }
        let effect_site = strv(&effects["site_id"]);
        let affected_site = if effect_site.is_empty() {
            strv(&party0["project"]["site_id"])
        } else {
            effect_site
        };
        if !affected_site.is_empty() {
            if let Some(site) = graph["sites"]
                .as_array()
                .and_then(|sites| sites.iter().find(|site| strv(&site["id"]) == affected_site))
            {
                occupation.update_site(site);
                if let Some(index) = &mut food_index {
                    index.update_site(site).map_err(|e| e.code().to_owned())?;
                }
            }
        }
    }
    for (id, action_id, chunk) in pending_foundations {
        let effects = with_cofounding_world(history_world, state, plan, graph,
            |world| super::cofounding::daily::execute_reserved(world, &action_id, day))?;
        record_effect(history_world, state, graph, &id, &action_id, &effects, day,
            &format!("decision/{action_id}"), &chunk)?;
        if crate::economy::frontier_farming::enabled(state) {
            with_cofounding_world(history_world,state,plan,graph,
                |world|crate::economy::frontier_farming::adopt(world,&action_id,day))?;
        }
    }
    Ok(())
}

fn with_cofounding_world<T>(world: &mut Value, state: &mut Value, plan: &mut Value, graph: &mut Value,
    run: impl FnOnce(&mut Value) -> Result<T, String>) -> Result<T, String>
{
    std::mem::swap(&mut world["society"], state);
    std::mem::swap(&mut world["regional_graph"], graph);
    std::mem::swap(&mut world["regional_plan"], plan);
    let result = run(world);
    std::mem::swap(&mut world["regional_plan"], plan);
    std::mem::swap(&mut world["regional_graph"], graph);
    std::mem::swap(&mut world["society"], state);
    result
}

fn record_effect(
    world: &mut Value,
    state: &mut Value,
    graph: &mut Value,
    subject: &str,
    action_id: &str,
    effects: &Value,
    day: i64,
    cause: &str,
    chunk: &Value,
) -> Result<(),String> {
    let _profile_scope = crate::profiling::scope("frontier.record_effect");
    std::mem::swap(&mut world["society"], state);
    std::mem::swap(&mut world["regional_graph"], graph);
    let receipt = if ["frontier_farm_sow","frontier_farm_harvest"].contains(&strv(&effects["outcome"])) {
        let result=crate::economy::frontier_farming::record_crop_effect(world,subject,action_id,effects,day,cause,chunk);
        // Restore the detached execution fields on every error as well.
        match result {
            Ok(receipt)=>receipt,
            Err(e)=>{
                std::mem::swap(&mut world["regional_graph"], graph);
                std::mem::swap(&mut world["society"], state);
                return Err(e);
            }
        }
    } else { crate::history::record(
        world,
        "frontier",
        strv(&effects["outcome"]),
        subject,
        json!({"action_id":action_id,"effects":effects}),
        day,
        cause,
        chunk.clone(),
    ) };
    crate::actions::complete_action(&mut world["regional_graph"], action_id, receipt);
    std::mem::swap(&mut world["regional_graph"], graph);
    std::mem::swap(&mut world["society"], state);
    Ok(())
}

fn consume_meal(
    history_world: &mut Value,
    state: &mut Value,
    graph: &mut Value,
    id: &str,
    day: i64,
    action_id: Option<&str>,
    chunk: &Value,
) {
    let _profile_scope = crate::profiling::scope("frontier.meal");
    let living = members(state, id);
    if living.is_empty() {
        return;
    }
    let opening = integer(&state["frontier"]["parties"][id]["food"], 0);
    let consumed = opening.min(living.len() as i64);
    state["frontier"]["parties"][id]["food"] = json!(opening - consumed);
    state["frontier"]["parties"][id]["ledger"]["consumed_food"] = json!(
        integer(
            &state["frontier"]["parties"][id]["ledger"]["consumed_food"],
            0
        ) + consumed
    );
    super::politics::meal(
        state,
        id,
        day,
        consumed,
        living.len() as i64,
        &format!("frontier_subsistence/{id}/day/{day}"),
    );
    let hunger = if consumed < living.len() as i64 {
        integer(&state["frontier"]["parties"][id]["hunger"], 0) + 1
    } else {
        0
    };
    state["frontier"]["parties"][id]["hunger"] = json!(hunger);
    if hunger < 3 {
        return;
    }
    let victim = living.last().unwrap().clone();
    let mut data = json!({"person_id":victim,"person_name":state["people"][&victim]["name"],"reason":"three underfed days"});
    let cause = if let Some(action) = action_id {
        data["action_id"] = json!(action);
        data["meal"] = json!({"needed":living.len(),"opening_food":opening,"consumed":consumed,"closing_food":opening-consumed});
        format!("decision/{action}")
    } else {
        "frontier_subsistence".to_owned()
    };
    state["people"][&victim]["alive"] = json!(false);
    state["people"][&victim]["died_day"] = json!(day);
    std::mem::swap(&mut history_world["society"], state);
    std::mem::swap(&mut history_world["regional_graph"], graph);
    crate::history::record(
        history_world,
        "population",
        "frontier_starvation",
        id,
        data,
        day,
        &cause,
        chunk.clone(),
    );
    std::mem::swap(&mut history_world["regional_graph"], graph);
    std::mem::swap(&mut history_world["society"], state);
}

fn members(state: &Value, location: &str) -> Vec<String> {
    super::members_in_state(state, location)
}

fn forget_distant(memory: &mut Value, center: &Value, limit: usize) {
    let cx = integer(&center[0], 0);
    let cy = integer(&center[1], 0);
    while memory.as_object().is_some_and(|m| m.len() > limit) {
        let mut farthest: Option<(i64, String)> = None;
        for id in memory.as_object().into_iter().flat_map(|m| m.keys()) {
            let mut parts = id.split(',');
            let (Some(x), Some(y)) = (
                parts.next().and_then(|x| x.parse::<i64>().ok()),
                parts.next().and_then(|y| y.parse::<i64>().ok()),
            ) else {
                continue;
            };
            let distance = (x - cx).pow(2) + (y - cy).pow(2);
            if farthest
                .as_ref()
                .map_or(true, |(d, k)| distance > *d || distance == *d && id > k)
            {
                farthest = Some((distance, id.clone()));
            }
        }
        let Some((_, id)) = farthest else { break };
        if let Some(object) = memory.as_object_mut() {
            object.remove(&id);
        }
    }
}

// Both explicit cooperation policies can record ordinary local facts. This
// does not activate V1 cohort coordination or grant shared-charter rights.
fn local_settlement_facts_enabled(state: &Value) -> bool {
    super::communities::enabled(state) || super::cofounding::policy::enabled(state)
}

// A completed local gathering action can reveal the settlement whose land the
// household used. It reveals no neighboring site and grants no admission rights.
fn learn_foraged_settlement(
    state: &mut Value,
    plan: &Value,
    graph: &Value,
    id: &str,
    day: i64,
) -> Option<Value> {
    if !local_settlement_facts_enabled(state) {
        return None;
    }
    let chunk = state["frontier"]["parties"][id]["chunk"].clone();
    let observed = ruins::observed(graph, &chunk);
    if integer(&observed["population"], 0) <= 0
        || ["abandoned", "ruined"].contains(&strv(&observed["status"]))
    {
        return None;
    }
    let at = key(&chunk);
    let party = &mut state["frontier"]["parties"][id];
    if party["known"][&at]["ruin"]["id"] == observed["id"] {
        return None;
    }
    if !party["known"][&at].is_object() {
        let x = integer(&chunk[0], -1);
        let y = integer(&chunk[1], -1);
        if x < 0
            || y < 0
            || x >= integer(&plan["chunk_grid"][0], 0)
            || y >= integer(&plan["chunk_grid"][1], 0)
        {
            return None;
        }
        party["known"][&at] = frontier::facts(plan, x as usize, y as usize);
    }
    party["known"][&at]["observed_day"] = json!(day);
    party["known"][&at]["ruin"] = observed.clone();
    forget_distant(&mut party["known"], &chunk, 128);
    Some(observed)
}

fn execute(
    state: &mut Value,
    plan: &Value,
    graph: &mut Value,
    id: &str,
    action: &str,
    crew: &Value,
    patch: &Value,
    day: i64,
    action_id: &str,
    occupation: Option<&OccupationIndex>,
) -> Result<Value, String> {
    let _profile_scope = crate::profiling::scope("frontier.execute");
    let workers: Vec<String> = crew
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| strv(v).to_owned())
        .collect();
    let party = state["frontier"]["parties"][id].clone();
    let roster = members(state, id);
    let count = roster.len() as i64;
    let k = key(&party["chunk"]);
    let mut effects = json!({"outcome":action,"labor":0});
    if integer(&graph["simulation_day"], -1) != day - 1 {
        return Ok(json!({"outcome":"stale_frontier","labor":0}));
    }
    if action == "build" && is_occupied(state, graph, occupation, &party["chunk"], id) {
        return Ok(json!({"outcome":"site_occupied","labor":0}));
    }
    let mut seen = std::collections::BTreeSet::new();
    for worker in &workers {
        let person = &state["people"][worker];
        if !seen.insert(worker)
            || person.is_null()
            || person["alive"] != true
            || strv(&person["location"]) != id
            || day - integer(&person["born_day"], day) < 16 * 365
        {
            return Ok(json!({"outcome":"worker_unavailable","labor":0}));
        }
    }
    let valid_options = options_indexed(
        state, plan, graph, &party, patch, count, &workers, day, occupation,
    )?;
    if workers.is_empty()
        || capable(state, &workers, action).len() != workers.len()
        || valid_options.get(action).is_none()
    {
        return Ok(json!({"outcome":"preconditions_changed","labor":0}));
    }
    if let Err(error) = crate::actions::claim_action(graph, action_id, day) {
        // Frontier execution returns action-lease failures in its effects row;
        // the caller still records the decision/effects and continues the day.
        return Ok(json!({"outcome":error.to_string(),"labor":0}));
    }
    if action == "rest" {
        state["frontier"]["parties"][id]["fatigue"] =
            json!(integer(&party["fatigue"], 0).saturating_sub(2).max(0));
        return Ok(effects);
    }
    if action == "seek_admission" {
        return Ok(crate::households::admissions::request(
            state, graph, id, &workers, day, action_id,
        ));
    }
    if action == "help_build" {
        return Ok(crate::households::guest_housing::execute(state, graph, id, &workers, day, action_id));
    }
    if action == "enter_settlement" {
        return Ok(crate::households::admissions::enter(
            state, graph, id, &workers, day, action_id,
        ));
    }
    if action == "wait_admission" {
        if !super::reserve_labor_in_state(state, day, action_id, "admission_wait", id, &workers) {
            // The source treats a named labor refusal as this action's receipt,
            // then completes its lease. It is a valid daily outcome, not a
            // scheduler error (notably when a worker has another same-day claim).
            return Ok(json!({"outcome":"workers_unavailable","labor":0}));
        }
        state["frontier"]["parties"][id]["fatigue"] =
            json!(integer(&party["fatigue"], 0).saturating_sub(2).max(0));
        return Ok(effects);
    }
    if survival::enabled(state, graph)
        && !super::reserve_labor_in_state(
            state,
            day,
            action_id,
            &format!("frontier_{action}"),
            id,
            &workers,
        )
    {
        return Ok(json!({"outcome":"workers_unavailable","labor":0}));
    }
    state["frontier"]["parties"][id]["fatigue"] = json!((integer(&party["fatigue"], 0) + 1).min(6));
    state["frontier"]["parties"][id]["ledger"]["labor"] =
        json!(integer(&party["ledger"]["labor"], 0) + workers.len() as i64);
    effects["labor"] = json!(workers.len());
    match action {
        "forage" => {
            let r = ruins::take_food(
                state,
                graph,
                id,
                workers.len() as i64
                    * if crate::economy::food_support::enabled(state) {
                        4
                    } else {
                        3
                    },
            );
            let n = integer(&r["quantity"], 0);
            state["frontier"]["parties"][id]["food"] = json!(integer(&party["food"], 0) + n);
            state["frontier"]["parties"][id]["ledger"]["gathered_food"] =
                json!(integer(&party["ledger"]["gathered_food"], 0) + n);
            effects["food"] = json!(n);
            effects["source"] = r["source"].clone();
            if n > 0 {
                if let Some(observed) = learn_foraged_settlement(state, plan, graph, id, day) {
                    effects["encountered_settlement"] = observed;
                }
            }
        }
        "timber" => {
            let r = ruins::take_timber(state, graph, id, workers.len() as i64);
            let n = integer(&r["quantity"], 0);
            state["frontier"]["parties"][id]["timber"] = json!(integer(&party["timber"], 0) + n);
            state["frontier"]["parties"][id]["tool_uses"] =
                json!(integer(&party["tool_uses"], 0).saturating_sub(1));
            state["frontier"]["parties"][id]["ledger"]["tool_uses"] =
                json!(integer(&party["ledger"]["tool_uses"], 0) + 1);
            state["frontier"]["parties"][id]["ledger"]["gathered_timber"] =
                json!(integer(&party["ledger"]["gathered_timber"], 0) + n);
            effects["timber"] = json!(n);
            effects["source"] = r["source"].clone();
        }
        "survey" => {
            let mut qs = vec![party["chunk"].clone()];
            qs.extend(neighbors(plan, &party["chunk"]));
            for q in &qs {
                let x = integer(&q[0], 0);
                let y = integer(&q[1], 0);
                let facts = frontier::facts(plan, x.max(0) as usize, y.max(0) as usize);
                let mut f = facts;
                f["observed_day"] = json!(day);
                f["ruin"] = ruins::observed(graph, q);
                let qk = key(q);
                state["frontier"]["parties"][id]["known"][&qk] = f;
            }
            state["frontier"]["parties"][id]["visited"][&k] = json!(true);
            forget_distant(
                &mut state["frontier"]["parties"][id]["known"],
                &party["chunk"],
                128,
            );
            forget_distant(
                &mut state["frontier"]["parties"][id]["visited"],
                &party["chunk"],
                256,
            );
            effects["inspected"] = json!(qs.len());
        }
        "claim" => {
            state["frontier"]["parties"][id]["status"] = json!("camped");
            state["frontier"]["parties"][id]["camp_day"] = json!(day);
            effects["outcome"] = json!("camp_established");
        }
        "claim_ruin" => {
            merge_effects(&mut effects, ruins::claim(state, graph, id, day)?);
        }
        "reassess" => {
            let i = ruins::site_index(graph, &party["chunk"]).ok_or("ruin site missing")?;
            merge_effects(
                &mut effects,
                ruins::reassess(
                    &mut state["frontier"]["parties"][id],
                    &graph["sites"][i],
                    count,
                ),
            );
        }
        "abandon" => {
            merge_effects(&mut effects, ruins::abandon(state, graph, id, day));
        }
        "explore" => {
            let ns = neighbors(plan, &party["chunk"]);
            let claims = local_claims(state, graph, occupation, &party);
            let mut target: Option<Value> = None;
            let mut best = f64::NEG_INFINITY;
            let mut best_priority = -1;
            for candidate in ns {
                if state["frontier"]["founding_spacing"] == "local_claims_v1"
                    && party["avoid_chunk"] == candidate
                    && integer(&party["avoid_until"], 0) > day
                {
                    continue;
                }
                let candidate_key = key(&candidate);
                let known = &party["known"][&candidate_key];
                let mut score = if party["visited"].get(&candidate_key).is_some() {
                    -100.0
                } else {
                    known["score"].as_f64().unwrap_or(0.0) + 40.0
                };
                if ["abandoned", "ruined"].contains(&strv(&known["ruin"]["status"])) {
                    score += 50.0;
                }
                // Admissions-enabled households give additional value to a
                // remembered occupied host settlement, except their own
                // former home (source FrontierSettlement._execute explore).
                if crate::households::admissions::enabled(state, graph)
                    && known["ruin"]["id"] != party["settlement_id"]
                    && integer(&known["ruin"]["population"], 0) > 0
                    && !["abandoned", "ruined"].contains(&strv(&known["ruin"]["status"]))
                {
                    score += 25.0;
                }
                // Displaced families prefer a known refuge. A remembered
                // ruined home is worth returning to after the danger passes.
                let refuge = party["refuge_from"].as_str();
                let known_site = &known["ruin"];
                let reclaim = refuge.is_some_and(|home| known_site["id"] == home
                    && matches!(strv(&known_site["status"]), "ruined" | "abandoned")
                    && known["water"] == true);
                let safety = refuge.is_some() && integer(&known_site["population"], 0) > 0
                    && matches!(strv(&known_site["status"]), "growing" | "stable")
                    && known_site["id"] != party["refuge_from"]
                    && crate::households::admissions::enabled(state, graph);
                let priority = if reclaim { 5 } else if safety { 4 } else if claims.is_empty() {
                    0
                } else {
                    let fresh_target = party["visited"].get(&candidate_key).is_none();
                    let known_host = fresh_target && crate::households::admissions::enabled(state, graph)
                        && integer(&known["ruin"]["population"], 0) > 0
                        && known["ruin"]["id"] != party["settlement_id"]
                        && integer(&party["food"], 0) >= count * 4;
                    let coarrival = fresh_target
                        && super::communities::enabled(state)
                        && party["arrival_group"].is_string()
                        && integer(&party["food"], 0) >= count * 4
                        && state["frontier"]["cooperation"]["cohorts"][strv(&party["arrival_group"])]
                            .as_array().is_some_and(|ids| ids.iter().any(|id| {
                                let peer = &state["frontier"]["parties"][strv(id)];
                                peer["status"] == "camped" && peer["chunk"] == candidate
                            }));
                    let distance = claims.iter().map(|claim| {
                        let dx = (integer(&candidate[0], 0) - integer(&claim["chunk"][0], 0)).abs();
                        let dy = (integer(&candidate[1], 0) - integer(&claim["chunk"][1], 0)).abs();
                        dx.max(dy)
                    }).min().unwrap_or(0);
                    if known_host || coarrival { 3 } else { distance }
                };
                if priority > best_priority || (priority == best_priority && score > best) {
                    best_priority = priority;
                    best = score;
                    target = Some(candidate);
                }
            }
            if let Some(target) = target {
                let km = plan["climate"]["width_km"].as_f64().unwrap_or(256.0)
                    / integer(&plan["chunk_grid"][0], 1).max(1) as f64;
                let days = (km / 25.0).ceil().max(1.0) as i64;
                state["frontier"]["parties"][id]["travel"] =
                    json!({"target":target,"remaining_days":days});
                effects["target"] = target.clone();
                effects["travel_days"] = json!(days);
            }
        }
        "travel" => {
            let rem = integer(&party["travel"]["remaining_days"], 1) - 1;
            state["frontier"]["parties"][id]["ledger"]["travel_days"] =
                json!(integer(&party["ledger"]["travel_days"], 0) + 1);
            if rem <= 0 {
                state["frontier"]["parties"][id]["chunk"] = party["travel"]["target"].clone();
                state["frontier"]["parties"][id]["travel"] = json!({});
                effects["outcome"] = json!("arrived");
            } else {
                state["frontier"]["parties"][id]["travel"]["remaining_days"] = json!(rem);
            }
        }
        "build" => {
            if integer(&party["project"]["reserved_timber"], 0) == 0 {
                let need = quote_timber(&party);
                state["frontier"]["parties"][id]["timber"] =
                    json!(integer(&party["timber"], 0) - need);
                state["frontier"]["parties"][id]["project"]["reserved_timber"] = json!(need);
            }
            let need = quote_labor(&party);
            let labor = (workers.len() as i64).min(need - integer(&party["project"]["labor"], 0));
            state["frontier"]["parties"][id]["project"]["labor"] =
                json!(integer(&party["project"]["labor"], 0) + labor);
            state["frontier"]["parties"][id]["tool_uses"] =
                json!(integer(&party["tool_uses"], 0).saturating_sub(1));
            state["frontier"]["parties"][id]["ledger"]["tool_uses"] =
                json!(integer(&party["ledger"]["tool_uses"], 0) + 1);
            effects["construction_labor"] = json!(labor);
            if integer(&state["frontier"]["parties"][id]["project"]["labor"], 0) >= need {
                let roster = members(state, id);
                let site_id;
                let site_name;
                if !strv(&party["project"]["site_id"]).is_empty() {
                    let completed = ruins::complete(state, graph, id, &roster, day, action_id)?;
                    site_id = strv(&completed["site_id"]).to_owned();
                    site_name = completed["site_name"].clone();
                    merge_effects(&mut effects, completed);
                } else {
                    let x = integer(&party["chunk"][0], 0) as usize;
                    let y = integer(&party["chunk"][1], 0) as usize;
                    let chunk =
                        &plan["chunks"][y * integer(&plan["chunk_grid"][0], 1) as usize + x];
                    let theme = crate::geography::names::theme(&json!({"biomes":chunk["biomes"]}));
                    let candidate = crate::geography::names::settlement(
                        integer(&state["seed"], 0),
                        &format!("settlement/{k}"),
                        theme,
                    );
                    let mut used = std::collections::BTreeSet::new();
                    for row in graph["sites"].as_array().into_iter().flatten() {
                        if let Some(n) = row["name"].as_str() {
                            used.insert(n.to_owned());
                        }
                    }
                    let name = crate::geography::names::unique(&candidate, &mut used);
                    let mut site = crate::geography::regional_graph::settlement_record(
                        plan,
                        x,
                        y,
                        roster.len() as i64,
                        &name,
                    );
                    // The shared constructor's legacy lookup accepts an integer chunk grid;
                    // normalized exports may store that grid as integral floats.
                    site["elevation"] = chunk["elevation"].clone();
                    site["founding_day"] = json!(day);
                    site["founder_ids"] = json!(roster);
                    if local_settlement_facts_enabled(state) { site["owner_household"] = json!(id); }
                    site["structures"] = json!([{"kind":"lean_to","capacity":roster.len(),"labor":need,"timber":quote_timber(&party)}]);
                    site["food_workers"] = json!(roster.len());
                    site["food_reserve"] = json!(integer(&party["food"], 0));
                    if crate::economy::food_support::enabled(state) {
                        site["food_ecology"] =
                            crate::economy::food_support::ecology(plan, x as i64, y as i64);
                    }
                    site["forage_stock"] = patch["food"].clone();
                    site["forage_capacity"] = patch["capacity"].clone();
                    site["forage_rate"] = patch["rate"].clone();
                    site["forage_last_day"] = json!(day);
                    state["frontier"]["patches"][&k]["transferred_food"] = patch["food"].clone();
                    state["frontier"]["patches"][&k]["food"] = json!(0);
                    state["frontier"]["patches"][&k]["capacity"] = json!(0);
                    state["frontier"]["patches"][&k]["rate"] = json!(0);
                    state["frontier"]["patches"][&k]["transferred_timber"] =
                        patch["timber"].clone();
                    site_id = strv(&site["id"]).to_owned();
                    site_name = site["name"].clone();
                    state["sites"][&site_id] = json!({"name":site_name,"theme":theme,"tools":state["frontier"]["parties"][id]["tools"],"tool_uses":state["frontier"]["parties"][id]["tool_uses"],"timber":state["frontier"]["parties"][id]["timber"],"founding_day":day,"standing_timber":patch["timber"]});
                    state["frontier"]["patches"][&k]["timber"] = json!(0);
                    graph["sites"]
                        .as_array_mut()
                        .ok_or("regional sites must be an array")?
                        .push(site);
                    effects = json!({"outcome":"settlement_founded","site_id":site_id,"site_name":site_name,"founder_ids":roster,"labor":workers.len()});
                    effects["construction_labor"] = json!(labor);
                }
                let party_now = state["frontier"]["parties"][id].clone();
                super::assets::deposit(state, &site_id, &party_now);
                for pid in &roster {
                    state["people"][pid]["location"] = json!(site_id);
                }
                let transferred_axe = integer(&party_now["tools"]["axe"], 0);
                let transferred_uses = integer(&party_now["tool_uses"], 0);
                let transferred_timber = integer(&party_now["timber"], 0);
                let transferred_food = integer(&party_now["food"], 0);
                let p = &mut state["frontier"]["parties"][id];
                p["ledger"]["transferred_axe"] =
                    json!(integer(&p["ledger"]["transferred_axe"], 0) + transferred_axe);
                p["ledger"]["transferred_tool_uses"] =
                    json!(integer(&p["ledger"]["transferred_tool_uses"], 0) + transferred_uses);
                p["ledger"]["transferred_timber"] =
                    json!(integer(&p["ledger"]["transferred_timber"], 0) + transferred_timber);
                p["ledger"]["transferred_food"] =
                    json!(integer(&p["ledger"]["transferred_food"], 0) + transferred_food);
                p["ledger"]["construction_timber"] =
                    json!(integer(&p["ledger"]["construction_timber"], 0) + quote_timber(&party));
                p["tools"] = json!({});
                p["tool_uses"] = json!(0);
                p["timber"] = json!(0);
                p["food"] = json!(0);
                p["project"]["reserved_timber"] = json!(0);
                p["project"]["completed"] = json!(true);
                p["status"] = json!("established");
                p["settlement_id"] = json!(site_id);
                p["review_day"] = json!(day);
                let _ = site_name;
            }
        }
        _ => return Err(format!("frontier action {action} remains unported")),
    }
    Ok(effects)
}

#[cfg(test)]
mod refusal_tests {
    use super::*;

    fn encounter_world() -> (Value, Value, Value) {
        let mut state = json!({"seed":42,"people":{
            "worker":{"name":"Willow","alive":true,"location":"household","household_id":"household","born_day":-7300,"weights":{"work":100,"settle":100,"wait":0},"skills":{"foraging":1}},
            "child":{"name":"Reed","alive":true,"location":"household","household_id":"household","born_day":-2920}},
            "frontier":{"cooperation":{"version":1,"enabled_day":0,"cohorts":{"arrival/0":["household","host"]}},"survival":{"version":2,"wild_food_access":"common"},"parties":{
                "household":{"id":"household","status":"searching","arrival_group":"arrival/0","chunk":[0,0],"food":0,"fatigue":0,"travel":{},"project":{},"household_members":["worker","child"],"ledger":{"labor":0,"gathered_food":0},"known":{"0,0":{"viable":true,"water":true,"observed_day":1,"ruin":{}}}}},
                "patches":{"0,0":{"food":20,"capacity":20,"rate":0,"gathered_food":0}}},
            "admissions":{"records":{},"pending":{}}});
        let ids: Vec<String> = (0..4).map(|n| format!("host/{n}")).collect();
        for (n, id) in ids.iter().enumerate() {
            state["people"][id] = json!({"name":format!("Resident {n}"),"alive":true,"location":"town","household_id":"host","born_day":if n<2 {-10000} else {-2000}});
        }
        state["frontier"]["parties"]["host"] = json!({"id":"host","status":"established","arrival_group":"arrival/0","settlement_id":"town","household_members":ids});
        let graph = json!({"world":"test","simulation_day":0,"sites":[{"id":"town","name":"Copperbell","kind":"settlement","status":"stable","population":4,"chunk":[0,0],"condition":75,"controller":"","forage_stock":20,"forage_capacity":20,"forage_rate":0,"forage_last_day":1,"food_reserve":100,"housing_capacity":8,"wild_food_access":"common","owner_household":"host"}]});
        let plan = json!({"chunk_grid":[2,1],"chunks":vec![json!({"biomes":["woodland"]});2]});
        (state, plan, graph)
    }

    fn v4_encounter_world() -> (Value, Value, Value) {
        let (mut state, plan, graph) = encounter_world();
        state["world"] = graph["world"].clone();
        for (id, person) in state["people"].as_object_mut().unwrap() {
            person["id"] = json!(id);
        }
        state["frontier"].as_object_mut().unwrap().remove("cooperation");
        state["frontier"]["cofounding_policy"] = json!({"version":4,"enabled_day":0});
        state["frontier"]["cofounding_drafts"] = serde_json::to_value(
            super::super::cofounding::registry::Registry::new("test", 42, 0).unwrap()
        ).unwrap();
        (state, plan, graph)
    }

    #[test]
    fn v4_successful_local_forage_records_observation_without_admission_or_v1_policy() {
        let (mut state, plan, mut graph) = v4_encounter_world();
        let effects = execute(&mut state, &plan, &mut graph, "household", "forage",
            &json!(["worker"]), &json!({"food":20}), 1, "v4/forage/encounter", None).unwrap();
        assert_eq!(effects["food"], 3);
        assert_eq!(effects["encountered_settlement"]["id"], "town");
        let known = &state["frontier"]["parties"]["household"]["known"];
        assert_eq!(known["0,0"]["ruin"]["id"], "town");
        assert_eq!(known["0,0"]["observed_day"], 1);
        assert!(known.get("1,0").is_none());
        assert!(state["frontier"].get("cooperation").is_none());
        assert!(!super::super::communities::enabled(&state));
        assert_eq!(graph["sites"][0]["forage_stock"], 17);
        assert_eq!(graph["sites"][0]["food_reserve"], 100);
        assert_eq!(graph["sites"][0]["population"], 4);
        assert_eq!(state["people"]["worker"]["location"], "household");
        assert!(state["admissions"]["records"].as_object().unwrap().is_empty());
        assert!(!crate::households::admissions::quote(&state, &graph,
            &state["frontier"]["parties"]["household"], 1).as_object().unwrap().is_empty());
        assert!(!crate::households::admissions::can_enter(&state, &graph,
            &state["frontier"]["parties"]["household"], 1));
    }

    #[test]
    fn v4_failed_remote_empty_and_ruined_forage_do_not_create_a_town_observation() {
        for mode in 0..6 {
            let (mut state, plan, mut graph) = v4_encounter_world();
            match mode {
                0 => graph["sites"][0]["chunk"] = json!([1,0]),
                1 => graph["sites"][0]["forage_stock"] = json!(0),
                2 => { graph["sites"][0]["status"] = json!("ruined");
                    graph["sites"][0]["population"] = json!(0); },
                3 => { graph["sites"][0]["population"] = json!(0);
                    for n in 0..4 {state["people"].as_object_mut().unwrap().remove(&format!("host/{n}"));} },
                4 => state["labor"] = json!({"version":1,"day":1,"claims":{"worker":"earlier-work"},"actions":{}}),
                _ => {state["frontier"].as_object_mut().unwrap().remove("cofounding_policy");},
            }
            let effects = execute(&mut state, &plan, &mut graph, "household", "forage",
                &json!(["worker"]), &json!({"food":20}), 1, "v4/forage/no-encounter", None).unwrap();
            assert!(effects.get("encountered_settlement").is_none(), "mode {mode}: {effects}");
            let known = &state["frontier"]["parties"]["household"]["known"];
            assert!(known["0,0"]["ruin"].as_object().unwrap().is_empty(), "mode {mode}");
            assert!(known.get("1,0").is_none());
        }
    }

    #[test]
    fn hungry_foragers_can_consider_ready_entry_but_not_unfunded_or_cramped_entry() {
        let (mut state, plan, mut graph) = encounter_world();
        state["frontier"]["survival"]["version"] = json!(2);
        state["frontier"]["parties"]["household"]["hunger"] = json!(1);
        state["frontier"]["parties"]["household"]["known"]["0,0"]["ruin"] = ruins::observed(&graph, &json!([0,0]));
        state["food_support"] = json!({"version":2,"started_day":0,"sites":{}});
        graph["sites"][0]["forage_rate"] = json!(20);
        for id in ["host/0","host/1"] {
            state["people"][id]["weights"] = json!({"work":100,"wait":0});
        }
        state["admissions"]["records"]["request"] = json!({"id":"request","household":"household","site":"town","status":"approved","issued_day":0,"expires":21,"roster":["child","worker"],"adults":["worker"],"hosts":{"host":"host/0"}});
        state["admissions"]["pending"]["household"] = json!("request");
        let weighted = |state: &Value, graph: &Value| {
            choose(state, &plan, graph, &state["frontier"]["parties"]["household"],
                &json!({"food":20}), 2, &["worker".into()], 1).unwrap()["weighted"].clone()
        };
        assert!(crate::households::admissions::can_enter(&state,&graph,&state["frontier"]["parties"]["household"],1));
        let offered = weighted(&state,&graph);
        assert!(integer(&offered["forage"],0)>0);
        assert!(integer(&offered["enter_settlement"],0)>0);
        graph["sites"][0]["food_reserve"] = json!(23);
        assert!(weighted(&state,&graph).get("enter_settlement").is_none());
        graph["sites"][0]["food_reserve"] = json!(100);
        graph["sites"][0]["housing_capacity"] = json!(5);
        assert!(weighted(&state,&graph).get("enter_settlement").is_none());
    }

    #[test]
    fn successful_local_foraging_reveals_a_host_without_granting_entry() {
        let (mut state, plan, mut graph) = encounter_world();
        assert!(crate::households::admissions::quote(
            &state,
            &graph,
            &state["frontier"]["parties"]["household"],
            1
        )
        .as_object()
        .unwrap()
        .is_empty());
        let effects = execute(
            &mut state,
            &plan,
            &mut graph,
            "household",
            "forage",
            &json!(["worker"]),
            &json!({"food":20}),
            1,
            "forage/encounter",
            None,
        )
        .unwrap();
        assert_eq!(effects["food"], 3);
        assert_eq!(effects["encountered_settlement"]["id"], "town");
        assert_eq!(
            state["frontier"]["parties"]["household"]["known"]["0,0"]["ruin"]["id"],
            "town"
        );
        assert!(!crate::households::admissions::quote(
            &state,
            &graph,
            &state["frontier"]["parties"]["household"],
            1
        )
        .as_object()
        .unwrap()
        .is_empty());
        assert_eq!(graph["sites"][0]["forage_stock"], 17);
        assert_eq!(graph["sites"][0]["food_reserve"], 100);
        assert_eq!(graph["sites"][0]["population"], 4);
        assert_eq!(state["people"]["worker"]["location"], "household");
        assert!(state["admissions"]["records"]
            .as_object()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn legacy_remote_and_refused_foraging_do_not_reveal_settlements() {
        for mode in 0..3 {
            let (mut state, plan, mut graph) = encounter_world();
            match mode {
                0 => {
                    state["frontier"]
                        .as_object_mut()
                        .unwrap()
                        .remove("cooperation");
                }
                1 => {
                    graph["sites"][0]["chunk"] = json!([1, 0]);
                }
                _ => {
                    state["labor"] = json!({"version":1,"day":1,"claims":{"worker":"earlier-work"},"actions":{}});
                }
            }
            let effects = execute(
                &mut state,
                &plan,
                &mut graph,
                "household",
                "forage",
                &json!(["worker"]),
                &json!({"food":20}),
                1,
                "forage/no-encounter",
                None,
            )
            .unwrap();
            assert!(
                effects.get("encountered_settlement").is_none(),
                "mode {mode}"
            );
            assert!(
                state["frontier"]["parties"]["household"]["known"]["0,0"]["ruin"]
                    .as_object()
                    .unwrap()
                    .is_empty()
            );
            assert!(state["frontier"]["parties"]["household"]["known"]
                .get("1,0")
                .is_none());
        }
    }

    #[test]
    fn local_claims_gate_foundation_but_keep_outward_exploration() {
        let plan = json!({"chunk_grid":[4,4],"chunks":vec![json!({"biomes":["woodland"]});16]});
        let town = json!({"id":"town","kind":"settlement","chunk":[2,2],"status":"stable","population":4});
        let graph = json!({"sites":[town]});
        let mut party = json!({"id":"guest","status":"searching","chunk":[1,1],"known":{"1,1":{"viable":true,"observed_day":1}}});
        let mut state = json!({"frontier":{"founding_spacing":"local_claims_v1"}});
        let contested = options(&state,&plan,&graph,&party,&json!({}),4,&[],1).unwrap();
        assert!(contested.get("claim").is_none());
        assert_eq!(contested["explore"],20);
        party["status"] = json!("camped");
        let camped = options(&state,&plan,&graph,&party,&json!({}),4,&[],1).unwrap();
        assert_eq!(camped["abandon"],60);
        assert!(camped.get("build").is_none());
        state["frontier"] = json!({});
        party["status"] = json!("searching");
        assert_eq!(options(&state,&plan,&graph,&party,&json!({}),4,&[],1).unwrap()["claim"],20);
    }

    #[test]
    fn local_claims_exclude_self_and_ruins_and_match_the_daily_index() {
        let household = json!({"id":"self","status":"camped","chunk":[5,5]});
        let state = json!({"frontier":{"founding_spacing":"local_claims_v1","parties":{
            "self":household,"peer":{"id":"peer","status":"camped","chunk":[6,6]},
            "searcher":{"id":"searcher","status":"searching","chunk":[5,4]}
        }}});
        let graph = json!({"sites":[
            {"id":"town","kind":"settlement","chunk":[4,5],"status":"stable","population":3},
            {"id":"ruin","kind":"settlement","chunk":[4,4],"status":"ruined","population":0},
            {"id":"distant","kind":"settlement","chunk":[7,5],"status":"stable","population":8}
        ]});
        let index = OccupationIndex::new(&state,&graph);
        let expected = json!([
            {"chunk":[4,5],"inhabited":true,"camped":false},
            {"chunk":[6,6],"inhabited":false,"camped":true}
        ]);
        assert_eq!(json!(local_claims(&state,&graph,Some(&index),&household)),expected);
        assert_eq!(json!(local_claims(&state,&graph,None,&household)),expected);
        let mut legacy = state.clone();
        legacy["frontier"].as_object_mut().unwrap().remove("founding_spacing");
        assert!(local_claims(&legacy,&graph,None,&household).is_empty());
    }


    #[test]
    fn a_valid_frontier_labor_refusal_is_a_receipt_not_a_stage_error() {
        let worker = "person/household/adult";
        let mut state = json!({
            "seed": 1,
            "frontier": {
                "survival": {"version": 2},
                "parties": {"household": {
                    "id":"household", "chunk":[0,0], "food":0, "timber":0,
                    "fatigue":0, "ledger":{"labor":0,"gathered_food":0},
                    "project":{}, "tools":{}, "tool_uses":0,"known":{"0,0":{"observed_day":19,"viable":true,"water":true,"ruin":{}}},"travel":{}
                }}
            },
            "people": {worker:{"alive":true,"location":"household","born_day":-10000,"skills":{"foraging":1}}},
            "labor": {"version":1,"day":19,"claims":{worker:"other-action"},"actions":{}}
        });
        let mut graph = json!({"simulation_day":18});
        let effects = execute(
            &mut state,
            &json!({}),
            &mut graph,
            "household",
            "forage",
            &json!([worker]),
            &json!({"food":10}),
            19,
            "world/frontier/household/day/19",
            None,
        )
        .expect("source records labor refusal as a valid action outcome");
        assert_eq!(effects, json!({"outcome":"workers_unavailable","labor":0}));
        assert_eq!(
            graph["committed_actions"]["world/frontier/household/day/19"],
            0
        );
        assert_eq!(state["frontier"]["parties"]["household"]["food"], 0);
    }

    #[test]
    fn action_capacity_refusal_does_not_abort_frontier_advance() {
        let worker = "person/household/adult";
        let mut claims = serde_json::Map::new();
        for n in 0..crate::actions::MAX_ACTION_RECEIPTS {
            claims.insert(format!("used/{n}"), json!(0));
        }
        let mut state = json!({
            "frontier": {"survival":{"version":2},"parties":{"household":{
                "id":"household","chunk":[0,0],"food":0,"timber":0,"fatigue":0,
                "ledger":{"labor":0,"gathered_food":0},"project":{},"tools":{},"tool_uses":0,"known":{"0,0":{"observed_day":19,"viable":true,"water":true,"ruin":{}}},"travel":{}
            }}},
            "people": {worker:{"alive":true,"location":"household","born_day":-10000,"skills":{"foraging":1}}},
            "labor": {"version":1,"day":19,"claims":{},"actions":{}}
        });
        let mut graph = json!({"simulation_day":18,"action_day":19,"committed_actions":claims});
        let effects = execute(
            &mut state,
            &json!({}),
            &mut graph,
            "household",
            "forage",
            &json!([worker]),
            &json!({"food":10}),
            19,
            "world/frontier/household/day/19",
            None,
        )
        .expect("source records exhausted receipt capacity as an outcome");
        assert_eq!(effects, json!({"outcome":"action_capacity","labor":0}));
        assert_eq!(graph["committed_actions"].as_object().unwrap().len(), 2048);
        assert_eq!(state["frontier"]["parties"]["household"]["food"], 0);
    }

    #[test]
    fn explore_prefers_known_hosts_when_admissions_are_enabled() {
        let worker = "person/household/adult";
        let neighbors = ["1,0", "2,1", "1,2", "0,1"];
        let mut known = serde_json::Map::new();
        known.insert(
            "1,1".into(),
            json!({"observed_day":1,"viable":false,"water":true,"ruin":{}}),
        );
        for (index, key) in neighbors.iter().enumerate() {
            known.insert(
                (*key).into(),
                json!({
                    "score":70,"observed_day":1,"viable":false,"water":true,
                    "ruin":if index==2 {json!({"id":"settlement/1/2","status":"founded","population":4})} else {json!({})}
                }),
            );
        }
        let mut state = json!({
            "seed":1,
            "admissions":{"version":1},
            "frontier":{"survival":{"version":2},"parties":{"household":{
                "id":"household","chunk":[1,1],"food":20,"fatigue":0,"hunger":0,
                "status":"searching","settlement_id":"old-home","known":known,"visited":{},
                "travel":{},"avoid_chunk":[],"project":{},"tools":{},"tool_uses":0,
                "ledger":{"labor":0}
            }}},
            "people":{worker:{"alive":true,"location":"household","born_day":-10000}},
            "labor":{"version":1,"day":1,"claims":{},"actions":{}}
        });
        let plan = json!({"chunk_grid":[3,3],"chunks":[{"biomes":[]},{"biomes":[]},{"biomes":[]},{"biomes":[]},{"biomes":[]},{"biomes":[]},{"biomes":[]},{"biomes":[]},{"biomes":[]}],"climate":{"width_km":75}});
        let mut graph = json!({"simulation_day":0,"sites":[]});
        let result = execute(
            &mut state,
            &plan,
            &mut graph,
            "household",
            "explore",
            &json!([worker]),
            &json!({"food":0}),
            1,
            "world/frontier/household/day/1",
            None,
        )
        .unwrap();
        assert_eq!(result["target"], json!([1, 2]));
        let p = &mut state["frontier"]["parties"]["household"];
        p["travel"] = json!({});
        p["refuge_from"] = json!("old-home");
        p["known"]["2,1"]["ruin"] = json!({"id":"old-home","status":"ruined","population":0});
        p["visited"]["2,1"] = json!(1);
        p["known"]["1,2"]["ruin"]["status"] = json!("stable");
        graph["simulation_day"] = json!(1);
        state["labor"] = json!({"version":1,"day":2,"claims":{},"actions":{}});
        let home = execute(&mut state,&plan,&mut graph,"household","explore",&json!([worker]),&json!({"food":0}),2,"world/frontier/household/day/2",None).unwrap();
        assert_eq!(home["target"], json!([2,1]));
    }
}

#[cfg(test)]
mod food_aid_meal_tests {
    use super::*;
    #[test]
    fn accepted_food_is_eaten_only_by_a_later_real_frontier_meal() {
        let mut world=crate::residents::food_aid::offers::tests::accepted_fixture();
        world["society"]["frontier"]["parties"]["recipient"]["ledger"]["initial_food"]=json!(0);
        let opening=crate::residents::food_aid::accounts::Account::observe(&world["society"],"recipient").unwrap();
        let old=world["society"]["people"]["recipient/adult"]["reproductive"]["food"].clone();
        assert_eq!(old["day"],10);assert_eq!(old["score"],0);
        let mut state=world["society"].take();let mut graph=world["regional_graph"].take();
        graph["simulation_day"]=json!(10);graph["day_work"]["day"]=json!(11);
        state["frontier"]["parties"]["recipient"]["last_day"]=json!(11);
        consume_meal(&mut world,&mut state,&mut graph,"recipient",11,None,&json!([1,1]));
        assert_eq!(state["frontier"]["parties"]["recipient"]["food"],2);
        assert_eq!(state["frontier"]["parties"]["recipient"]["ledger"]["consumed_food"],2);
        assert_eq!(state["frontier"]["parties"]["recipient"]["ledger"]["aid_received_food"],4);
        assert_eq!(state["people"]["recipient/adult"]["reproductive"]["food"]["day"],11);
        assert_eq!(state["people"]["recipient/adult"]["reproductive"]["food"]["score"],100);
        world["society"]=state;world["regional_graph"]=graph;
        let closing=crate::residents::food_aid::accounts::Account::observe(&world["society"],"recipient").unwrap();
        assert_eq!(closing.unexplained_food(),0);assert!(closing.check_change(&opening).is_ok());
        assert!(crate::residents::food_aid::offers::load(&world,11).unwrap().active.is_empty());
        let row=crate::util::array(&world["setting_history"]["events"]).iter().find(|r|r["kind"]=="food_aid_accepted").unwrap();
        assert_eq!(row["data"]["aid_event"]["change"]["facts"]["meal"]["support"]["recipient/adult"],crate::util::canonical(&old));
    }
}

#[cfg(test)]
pub(crate) fn consume_meal_for_aid_test(world:&mut Value,household:&str,day:i64,action:&str){
    let mut state=world["society"].take();let mut graph=world["regional_graph"].take();
    let chunk=state["frontier"]["parties"][household]["chunk"].clone();
    consume_meal(world,&mut state,&mut graph,household,day,Some(action),&chunk);
    world["society"]=state;world["regional_graph"]=graph;
}
