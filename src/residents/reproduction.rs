//! Explicit family choices, supported pregnancies, genetic inheritance, and births.
use super::{integer, organizations, politics, strv};
use serde_json::{json, Value};

pub const TRAITS: [&str; 3] = ["vigor", "stature", "temperament"];
pub const DEFAULTS: ValueRules = ValueRules {
    adult_years: 18,
    maternal_max_years: 45,
    paternal_max_years: 65,
    supported_days: 30,
    gestation_days: 270,
    birth_spacing_days: 365,
    attempt_interval_days: 30,
    twins_bps: 200,
    triplets_bps: 20,
    mutation_bps: 100,
    related_mutation_bps: 500,
    close_mutation_bps: 1000,
};
#[derive(Clone, Copy)]
pub struct ValueRules {
    pub adult_years: i64,
    pub maternal_max_years: i64,
    pub paternal_max_years: i64,
    pub supported_days: i64,
    pub gestation_days: i64,
    pub birth_spacing_days: i64,
    pub attempt_interval_days: i64,
    pub twins_bps: i64,
    pub triplets_bps: i64,
    pub mutation_bps: i64,
    pub related_mutation_bps: i64,
    pub close_mutation_bps: i64,
}
impl ValueRules {
    fn json(self) -> Value {
        json!({"adult_years":self.adult_years,"maternal_max_years":self.maternal_max_years,"paternal_max_years":self.paternal_max_years,"supported_days":self.supported_days,"gestation_days":self.gestation_days,"birth_spacing_days":self.birth_spacing_days,"attempt_interval_days":self.attempt_interval_days,"twins_bps":self.twins_bps,"triplets_bps":self.triplets_bps,"mutation_bps":self.mutation_bps,"related_mutation_bps":self.related_mutation_bps,"close_mutation_bps":self.close_mutation_bps})
    }
}
fn roll(seed: i64, id: &str, salt: &str, n: usize) -> usize {
    crate::geography::roll(seed, id, salt, n)
}
pub fn initialize(state: &mut Value, day: i64) {
    if state.get("reproduction").is_some() {
        return;
    }
    state["reproduction"] =
        json!({"version":1,"started_day":day,"last_day":day,"rules":DEFAULTS.json()});
    let seed = integer(&state["seed"], 0);
    if let Some(people) = state["people"].as_object_mut() {
        for (id, p) in people {
            if p.get("sex").is_none() {
                p["sex"] = json!(if roll(seed, id, "sex", 2) == 0 {
                    "female"
                } else {
                    "male"
                });
                p["sex_source"] = json!(if day == 0 {
                    "opening simulation assignment"
                } else {
                    "legacy simulation assignment; earlier sex unrecorded"
                });
            }
            if p.get("genes").is_none() {
                p["genes"] = json!({});
                for t in TRAITS {
                    p["genes"][t] = json!([
                        30 + roll(seed, id, &format!("{t}/a"), 41),
                        30 + roll(seed, id, &format!("{t}/b"), 41)
                    ]);
                }
            }
            if p.get("reproductive").is_none() {
                p["reproductive"] = json!({"supported_days":0,"last_birth_day":-10000,"attempt_counter":0,"pregnancy":{}});
            }
            if p["weights"].get("family").is_none() {
                p["weights"]["family"] = json!(40 + roll(seed, id, "family", 41));
            }
        }
    }
}
pub fn initialize_person(state: &mut Value, id: &str) {
    let seed = integer(&state["seed"], 0);
    if state["people"][id].get("sex").is_none() {
        state["people"][id]["sex"] = json!(if roll(seed, id, "sex", 2) == 0 {
            "female"
        } else {
            "male"
        });
        state["people"][id]["sex_source"] = json!(if integer(&state["started_day"], 0) == 0 {
            "opening simulation assignment"
        } else {
            "legacy simulation assignment; earlier sex unrecorded"
        });
    }
    if state["people"][id].get("genes").is_none() {
        state["people"][id]["genes"] = json!({});
        for t in TRAITS {
            state["people"][id]["genes"][t] = json!([
                30 + roll(seed, id, &format!("{t}/a"), 41),
                30 + roll(seed, id, &format!("{t}/b"), 41)
            ]);
        }
    }
    if state["people"][id].get("reproductive").is_none() {
        state["people"][id]["reproductive"] =
            json!({"supported_days":0,"last_birth_day":-10000,"attempt_counter":0,"pregnancy":{}})
    }
    if state["people"][id]["weights"].get("family").is_none() {
        state["people"][id]["weights"]["family"] = json!(40 + roll(seed, id, "family", 41));
    }
}

/// Save each named person's share of a real communal meal as family support evidence.
pub fn meal(
    state: &mut Value,
    location: &str,
    day: i64,
    quantity: i64,
    population: i64,
    cause: &str,
) {
    let _ = meal_and_members(state, location, day, quantity, population, cause);
}

/// Observe reproductive support and return the roster already read for this
/// meal. Observations do not change membership, so another meal observer may
/// reuse it immediately. No roster survives the operation or a save boundary.
pub(super) fn meal_and_members(
    state: &mut Value,
    location: &str,
    day: i64,
    quantity: i64,
    population: i64,
    cause: &str,
) -> Option<Vec<String>> {
    meal_and_members_with_roster(state, location, day, quantity, population, cause, None)
}

/// The hint contains complete physical identities for this same atomic food job.
/// Membership authority and living/location facts are read when the meal occurs.
pub(super) fn meal_and_members_with_roster(
    state: &mut Value,
    location: &str,
    day: i64,
    quantity: i64,
    population: i64,
    cause: &str,
    physical: Option<&[String]>,
) -> Option<Vec<String>> {
    let _profile_scope = crate::profiling::scope("reproduction.meal");
    if state.get("reproduction").is_none() || population <= 0 {
        return None;
    }
    let ids = physical.map_or_else(
        || crate::residents::members_in_state(state, location),
        |roster| super::workers::members_from_physical_roster(state, location, roster),
    );
    for id in &ids {
        let previous = state["people"][id]["reproductive"]["food"].clone();
        let old = if integer(&previous["day"], -1) == day {
            previous["received"].as_f64().unwrap_or(0.0)
        } else {
            0.0
        };
        let received = ((old + quantity as f64 / population as f64).min(1.0)
            * 1_000_000_000_000.0)
            .round()
            / 1_000_000_000_000.0;
        state["people"][id]["reproductive"]["food"] = json!({"day":day,"received":received,"score":(received*100.0).round() as i64,"cause":cause,"location":location});
    }
    Some(ids)
}

pub fn grandparents(state: &Value, id: &str) -> Vec<String> {
    let mut out = Vec::new();
    for p in state["people"][id]["parent_ids"]
        .as_array()
        .into_iter()
        .flatten()
    {
        for g in state["people"][strv(p)]["parent_ids"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let id = strv(g).to_owned();
            if !out.contains(&id) {
                out.push(id)
            }
        }
    }
    out.sort();
    out
}
pub fn kinship(state: &Value, a: &str, b: &str) -> Value {
    let aa = state["people"][a]["parent_ids"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let bb = state["people"][b]["parent_ids"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let ga = grandparents(state, a);
    let gb = grandparents(state, b);
    let shared: Vec<_> = ga.iter().filter(|id| gb.contains(id)).cloned().collect();
    let mut close = a == b
        || aa.iter().any(|x| strv(x) == b)
        || bb.iter().any(|x| strv(x) == a)
        || ga.iter().any(|x| x == b)
        || gb.iter().any(|x| x == a);
    for id in &aa {
        close |= bb.iter().any(|x| x == id) || gb.iter().any(|x| x == id)
    }
    for id in &bb {
        close |= ga.iter().any(|x| x == id)
    }
    json!({"shared_grandparents":shared,"close_relative":close,"ancestry_complete":aa.len()==2&&bb.len()==2&&ga.len()==4&&gb.len()==4})
}
pub fn mutation_rate(rules: &Value, relation: &Value) -> i64 {
    if relation["close_relative"] == true {
        integer(&rules["close_mutation_bps"], 1000)
    } else if relation["shared_grandparents"]
        .as_array()
        .is_some_and(|a| a.len() >= 2)
    {
        integer(&rules["related_mutation_bps"], 500)
    } else {
        integer(&rules["mutation_bps"], 100)
    }
}
pub fn litter_size(rules: &Value, draw: usize) -> i64 {
    let tri = integer(&rules["triplets_bps"], 20) as usize;
    let twin = integer(&rules["twins_bps"], 200) as usize;
    if draw < tri {
        3
    } else if draw < tri + twin {
        2
    } else {
        1
    }
}
fn eligible(p: &Value, day: i64, female: bool, rules: &Value) -> bool {
    let age = day - integer(&p["born_day"], day);
    p["alive"] == true
        && p["sex"] == if female { "female" } else { "male" }
        && age >= integer(&rules["adult_years"], 18) * 365
        && age
            < integer(
                &rules[if female {
                    "maternal_max_years"
                } else {
                    "paternal_max_years"
                }],
                if female { 45 } else { 65 },
            ) * 365
}
fn site_or_group_mut<'a>(world: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    let field = if world["regional_graph"]["sites"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| strv(&x["id"]) == id))
    {
        "sites"
    } else {
        "groups"
    };
    world["regional_graph"][field]
        .as_array_mut()?
        .iter_mut()
        .find(|x| strv(&x["id"]) == id)
}
fn conception_needs(
    state: &Value,
    world: &Value,
    mother: &Value,
    father: &Value,
    day: i64,
    roster: &[String],
) -> Option<Value> {
    if mother["location"] != father["location"] {
        return None;
    }
    let loc = strv(&mother["location"]);
    let site = world["regional_graph"]["sites"]
        .as_array()?
        .iter()
        .find(|s| strv(&s["id"]) == loc)?;
    if strv(&site["kind"]) != "settlement"
        || !["stable", "growing", "founded"].contains(&strv(&site["status"]))
        || integer(&site["condition"], 0) < 60
    {
        return None;
    }
    let pop = integer(&site["population"], 0);
    let reserve = integer(&site["food_reserve"], 0);
    let forage = integer(&site["forage_rate"], 0);
    let enabled = crate::economy::food_support::enabled(state);
    let support = enabled
        .then(|| crate::economy::food_support::evidence_for_roster(state, site, day, 0, 0, roster));
    let foodcap = support
        .as_ref()
        .map(crate::economy::food_support::from_evidence)
        .unwrap_or_else(|| forage.max(reserve / 120));
    let mut reserved = 0;
    for id in roster {
        let p = &state["people"][id];
        if p["alive"] == true && p["location"] == loc {
            reserved += integer(&p["reproductive"]["pregnancy"]["count"], 0)
        }
    }
    let housing = integer(&site["housing_capacity"], 0);
    let free = housing - pop - reserved;
    if pop <= 0
        || reserve < pop * 2
        || (!enabled && forage <= pop && reserve < pop * 120)
        || free <= 0
        || foodcap <= pop + reserved
    {
        return None;
    }
    for p in [mother, father] {
        if integer(&p["reproductive"]["food"]["day"], -1) != day
            || integer(&p["reproductive"]["food"]["score"], 0) < 100
        {
            return None;
        }
    }
    let mut observation = json!({"site":loc,"food_reserve":reserve,"population":pop,"housing":housing,"reserved_births":reserved,"free_beds":free,"condition":site["condition"],"observed_day":day,"forage_rate":forage,"food_capacity":foodcap});
    if let Some(support) = support {
        observation["support"] = support;
    }
    Some(observation)
}

fn partner(
    state: &Value,
    mother: &Value,
    ids: &[String],
    day: i64,
    rules: &Value,
) -> Option<String> {
    let mut choices: Vec<_> = ids
        .iter()
        .filter(|id| eligible(&state["people"][id.as_str()], day, false, rules))
        .cloned()
        .collect();
    if choices.is_empty() {
        return None;
    }
    let seed = integer(&state["seed"], 0);
    let m = strv(&mother["id"]);
    let household = strv(&mother["household_id"]);
    choices.sort_by_key(|id| {
        let r = mutation_rate(rules, &kinship(state, m, id));
        let same =
            if !household.is_empty() && strv(&state["people"][id]["household_id"]) == household {
                0
            } else {
                1
            };
        (r, same, roll(seed, m, &format!("partner/{id}"), 1_000_000))
    });
    choices.into_iter().next()
}

/// Advance actual recorded pregnancies and adult family choices for one day.
pub fn advance(world: &mut Value, day: i64) -> Result<(), String> {
    let graph_day = integer(&world["regional_graph"]["simulation_day"], -1);
    if graph_day != day - 1 {
        return Ok(());
    }
    if !world["society"].is_object() || world["society"]["people"].as_object().is_none() {
        return Ok(());
    }
    initialize(&mut world["society"], graph_day);
    if integer(&world["society"]["reproduction"]["last_day"], -1) >= day {
        return Ok(());
    }
    let rules = world["society"]["reproduction"]["rules"].clone();
    let seed = integer(&world["society"]["seed"], 0);
    let mut ids: Vec<_> = world["society"]["people"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    ids.sort();
    let mut rosters = std::collections::BTreeMap::<String, Vec<String>>::new();
    for (id, p) in world["society"]["people"].as_object().unwrap() {
        if p["alive"] == true {
            rosters
                .entry(strv(&p["location"]).to_owned())
                .or_default()
                .push(id.clone())
        }
    }
    for id in &ids {
        let mother = world["society"]["people"][id].clone();
        let preg = mother["reproductive"]["pregnancy"].clone();
        if !preg.is_object() || preg.as_object().is_some_and(|o| !o.is_empty()) {
            if mother["alive"] != true {
                let lost = preg.clone();
                world["society"]["people"][id]["reproductive"]["pregnancy"] = json!({});
                crate::history::record(
                    world,
                    "population",
                    "pregnancy_ended",
                    id,
                    json!({"mother_id":id,"mother_name":mother["name"],"pregnancy":lost,"reason":"maternal death"}),
                    day,
                    "maternal_death",
                    json!([]),
                );
            } else if day >= integer(&preg["due_day"], i64::MAX) {
                deliver(world, id, day)?;
            }
            continue;
        }
        if !eligible(&mother, day, true, &rules)
            || day - integer(&mother["reproductive"]["last_birth_day"], -10000)
                < integer(&rules["birth_spacing_days"], 365)
        {
            continue;
        }
        let roster = rosters
            .get(strv(&mother["location"]))
            .cloned()
            .unwrap_or_default();
        let father_id = partner(&world["society"], &mother, &roster, day, &rules);
        let father = father_id
            .as_ref()
            .map(|f| world["society"]["people"][f].clone())
            .unwrap_or(Value::Null);
        let needs = father_id
            .as_ref()
            .and_then(|_| {
                // This stage's only new people are newborns: they contribute
                // neither adult labor nor pregnancy reservations. Existing
                // people's live facts and all site balances are reread below.
                conception_needs(&world["society"], world, &mother, &father, day, &roster)
            });
        let r = &mut world["society"]["people"][id]["reproductive"];
        r["supported_days"] = json!(if needs.is_some() {
            integer(&r["supported_days"], 0) + 1
        } else {
            0
        });
        if integer(&r["supported_days"], 0) < integer(&rules["supported_days"], 30) {
            continue;
        }
        let phase = roll(
            seed,
            id,
            "family_phase",
            integer(&rules["attempt_interval_days"], 30).max(1) as usize,
        ) as i64;
        if (day + phase).rem_euclid(integer(&rules["attempt_interval_days"], 30).max(1)) != 0 {
            continue;
        }
        if let Some(fid) = father_id {
            conceive(world, id, &fid, needs.unwrap(), day, &rules)?;
        }
    }
    world["society"]["reproduction"]["last_day"] = json!(day);
    Ok(())
}
fn conceive(
    world: &mut Value,
    mother_id: &str,
    father_id: &str,
    needs: Value,
    day: i64,
    rules: &Value,
) -> Result<(), String> {
    let seed = integer(&world["society"]["seed"], 0);
    let action = format!(
        "{}/family/{mother_id}/day/{day}",
        strv(&world["regional_graph"]["world"])
    );
    let mut votes = vec![];
    let mut consent = true;
    for id in [mother_id, father_id] {
        let p = &world["society"]["people"][id];
        let family = integer(&p["weights"]["family"], 0).max(0);
        let wait = integer(&p["weights"]["wait"], 20).max(1) + 20;
        let counter = integer(&p["reproductive"]["attempt_counter"], 0);
        let draw = roll(
            seed,
            id,
            &format!("{action}/{counter}"),
            (family + wait).max(1) as usize,
        ) as i64;
        world["society"]["people"][id]["reproductive"]["attempt_counter"] = json!(counter + 1);
        let yes = draw < family;
        consent &= yes;
        let group_id = strv(&world["society"]["people"][id]["location"]);
        let group_name = world["society"]["sites"][group_id]
            .get("name")
            .or_else(|| world["society"]["groups"][group_id].get("name"))
            .cloned()
            .unwrap_or(json!(group_id));
        let decision = json!({"id":format!("{action}/{id}"),"day":day,"action":"family_plan","chosen":if yes{"family_plan"}else{"wait"},"accepted":yes,"actor_id":id,"actor_name":world["society"]["people"][id]["name"],"group_id":group_id,"group_name":group_name,"member_ids":[mother_id,father_id],"options":{"family":family,"wait":wait},"roll":draw,"reason":"adult family choice with observed food and shelter","needs":needs});
        votes.push(decision.clone());
        world["society"]["decisions"][decision["id"].as_str().unwrap()] = decision.clone();
        if !world["society"]["decision_order"].is_array() {
            world["society"]["decision_order"] = json!([])
        }
        world["society"]["decision_order"]
            .as_array_mut()
            .unwrap()
            .push(decision["id"].clone());
        crate::history::record(
            world,
            "decision",
            "family_plan",
            id,
            json!({"action_id":decision["id"],"decision":decision}),
            day,
            "weighted_choice",
            json!([]),
        );
    }
    if !consent {
        return Ok(());
    }
    let litter = litter_size(rules, roll(seed, &action, "offspring_count", 10000));
    if litter > integer(&needs["free_beds"], 0)
        || litter
            > integer(&needs["food_capacity"], 0)
                - integer(&needs["population"], 0)
                - integer(&needs["reserved_births"], 0)
    {
        return Ok(());
    }
    let relation = kinship(&world["society"], mother_id, father_id);
    let pregnancy = json!({"id":action,"mother_id":mother_id,"father_id":father_id,"conceived_day":day,"due_day":day+integer(&rules["gestation_days"],270),"count":litter,"relatedness":relation,"mutation_bps":mutation_rate(rules,&relation),"receipt":0,"parent_decisions":votes});
    let receipt = crate::history::record(
        world,
        "population",
        "conception",
        mother_id,
        json!({"mother_id":mother_id,"mother_name":world["society"]["people"][mother_id]["name"],"father_id":father_id,"father_name":world["society"]["people"][father_id]["name"],"pregnancy":pregnancy.clone(),"action_id":votes[0]["id"]}),
        day,
        &format!("decision/{}", strv(&votes[0]["id"])),
        json!([]),
    );
    world["society"]["people"][mother_id]["reproductive"]["pregnancy"] = pregnancy;
    world["society"]["people"][mother_id]["reproductive"]["pregnancy"]["receipt"] = json!(receipt);
    Ok(())
}
fn deliver(world: &mut Value, mother_id: &str, day: i64) -> Result<(), String> {
    let preg = world["society"]["people"][mother_id]["reproductive"]["pregnancy"].clone();
    let father = strv(&preg["father_id"]).to_owned();
    let location = strv(&world["society"]["people"][mother_id]["location"]).to_owned();
    if world["society"]["people"].get(&father).is_none() {
        return Err("pregnancy father is missing".into());
    }
    // A household can migrate after conception. Its living roster is the
    // authoritative census while traveling/camped; there is no graph group row.
    let party = &world["society"]["frontier"]["parties"][&location];
    let household_residence = party["id"] == location
        && world["society"]["people"][mother_id]["household_id"] == location
        && ["searching", "camped"].contains(&strv(&party["status"]))
        && party["household_members"].as_array().is_some_and(|members| members.contains(&json!(mother_id)));
    if site_or_group_mut(world, &location).is_none() && !household_residence {
        return Err("pregnancy residence is missing".into());
    }
    let mut babies = vec![];
    for _ in 0..integer(&preg["count"], 0).clamp(0, 8) {
        let seq = integer(&world["society"]["sequence"], 0);
        let id = format!("person/birth/{seq}");
        world["society"]["sequence"] = json!(seq + 1);
        let seed = integer(&world["society"]["seed"], 0);
        let base = crate::geography::names::character(seed, &id);
        let mut name = base.clone();
        let mut suffix = 2;
        while world["society"]["used_names"].get(&name).is_some() {
            name = format!("{base} {suffix}");
            suffix += 1
        }
        world["society"]["used_names"][&name] = json!(true);
        let mut genes = json!({});
        for t in TRAITS {
            genes[t] = json!([
                30 + roll(seed, &id, &format!("{t}/a"), 41),
                30 + roll(seed, &id, &format!("{t}/b"), 41)
            ])
        }
        let starting_weights = world["society"]["people"][mother_id]["weights"].clone();
        let mut starting_weights = starting_weights;
        if world["society"]["organizations"].is_object() {
            starting_weights["organize"] = json!(10 + roll(seed, &id, "organize", 21));
            starting_weights["associate"] = json!(60 + roll(seed, &id, "associate", 31));
            starting_weights["political_exit"] = json!(30);
            starting_weights["contribute"] = json!(20);
        }
        world["society"]["people"][&id] = json!({"id":id,"name":name,"location":location,"origin":location,"alive":true,"born_day":day,"decision_counter":0,"weights":starting_weights,"sex":if roll(seed,&id,"sex",2)==0{"female"}else{"male"},"sex_source":"offspring sex draw","genes":genes,"reproductive":{"supported_days":0,"last_birth_day":-10000,"attempt_counter":0,"pregnancy":{}}});
        inherit(&mut world["society"], &id, mother_id, &father, &preg)?;
        politics::new_person(&mut world["society"], &id, day);
        world["society"]["people"][&id]["caregiver_ids"] = json!([mother_id, father]);
        world["society"]["people"][&id]["parent_ids"] = json!([mother_id, father]);
        super::magic::newborn(&mut world["society"], &id, day)?;
        if let Some(owner) = world["society"]["people"][mother_id]["household_id"]
            .as_str()
            .filter(|x| !x.is_empty())
            .map(str::to_owned)
        {
            world["society"]["people"][&id]["household_id"] = json!(owner);
            if let Some(roster) =
                world["society"]["frontier"]["parties"][&owner]["household_members"].as_array_mut()
            {
                roster.push(json!(id));
            }
        }
        for parent in [mother_id, father.as_str()] {
            if world["society"]["people"][parent]["alive"] == true
                && world["society"]["people"][parent]["location"] == location
            {
                organizations::met(
                    &mut world["society"],
                    &id,
                    parent,
                    day,
                    &location,
                    "recorded parent",
                );
            }
        }
        if let Some(site) = site_or_group_mut(world, &location) {
            site["population"] = json!(integer(&site["population"], 0) + 1)
        }
        babies.push(json!({"id":id,"name":world["society"]["people"][&id]["name"],"sex":world["society"]["people"][&id]["sex"],"parent_ids":[mother_id,father],"genes":world["society"]["people"][&id]["genes"],"inheritance":world["society"]["people"][&id]["inheritance"]}));
        if super::magic::enabled(&world["society"]) {
            babies.last_mut().unwrap()["magic"] = world["society"]["people"][&id]["magic"].clone();
        }
    }
    world["society"]["people"][mother_id]["reproductive"]["last_birth_day"] = json!(day);
    world["society"]["people"][mother_id]["reproductive"]["supported_days"] = json!(0);
    world["society"]["people"][mother_id]["reproductive"]["pregnancy"] = json!({});
    let magical_babies: Vec<String> = if super::magic::enabled(&world["society"]) {
        babies.iter().map(|p| strv(&p["id"]).to_owned()).collect()
    } else {
        vec![]
    };
    let receipt = crate::history::record(
        world,
        "population",
        "birth",
        &location,
        json!({"mother_id":mother_id,"mother_name":world["society"]["people"][mother_id]["name"],"father_id":father,"father_name":world["society"]["people"][&father]["name"],"quantity":babies.len(),"offspring":babies,"source":"recorded pregnancy","conception_id":preg["id"],"parent_decisions":preg["parent_decisions"]}),
        day,
        &format!("history/{}", integer(&preg["receipt"], 0)),
        json!([]),
    );
    super::magic::bind_birth(&mut world["society"], &magical_babies, receipt)?;
    Ok(())
}
pub fn inherit(
    state: &mut Value,
    baby: &str,
    mother: &str,
    father: &str,
    preg: &Value,
) -> Result<(), String> {
    let seed = integer(&state["seed"], 0);
    let mut mutations = vec![];
    let mut newgenes = json!({});
    for t in TRAITS {
        let mut pair = vec![];
        for parent in [mother, father] {
            let salt = format!("{t}/{parent}");
            let allele = integer(
                &state["people"][parent]["genes"][t]
                    [roll(seed, baby, &format!("{salt}/allele"), 2)],
                0,
            );
            let variation = roll(seed, baby, &format!("{salt}/variation"), 3) as i64 - 1;
            let mutation = if roll(seed, baby, &format!("{salt}/mutation"), 10000)
                < integer(&preg["mutation_bps"], 100) as usize
            {
                (5 + roll(seed, baby, &format!("{salt}/magnitude"), 6) as i64)
                    * if roll(seed, baby, &format!("{salt}/sign"), 2) == 0 {
                        -1
                    } else {
                        1
                    }
            } else {
                0
            };
            let value = (allele + variation + mutation).clamp(0, 100);
            pair.push(value);
            if mutation != 0 {
                mutations.push(json!({"trait":t,"parent_id":parent,"inherited":allele,"variation":variation,"mutation":mutation,"result":value}))
            }
        }
        newgenes[t] = json!(pair)
    }
    state["people"][baby]["genes"] = newgenes;
    let keys: Vec<String> = state["people"][baby]["weights"]
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    for key in keys {
        let fallback = integer(&state["people"][baby]["weights"][&key], 0);
        let a = integer(&state["people"][mother]["weights"][&key], fallback);
        let b = integer(&state["people"][father]["weights"][&key], fallback);
        let v = ((a + b) / 2 + roll(seed, baby, &format!("weight/{key}"), 11) as i64 - 5)
            .clamp(0, 1_000_000);
        state["people"][baby]["weights"][&key] = json!(v);
    }
    let relation = preg["relatedness"].clone();
    state["people"][baby]["parent_ids"] = json!([mother, father]);
    state["people"][baby]["caregiver_ids"] = json!([mother, father]);
    state["people"][baby]["inheritance"] = json!({"relatedness":relation,"mutation_bps":preg["mutation_bps"],"mutations":mutations,"conception_id":preg["id"]});
    let old = strv(&state["people"][baby]["name"]).to_owned();
    state["used_names"].as_object_mut().map(|m| m.remove(&old));
    let seed = integer(&state["seed"], 0);
    let surname_source = if roll(seed, baby, "surname", 2) == 0 {
        strv(&state["people"][mother]["name"])
    } else {
        strv(&state["people"][father]["name"])
    };
    let surname = surname_source.split_whitespace().nth(1).unwrap_or("");
    let first = old.split_whitespace().next().unwrap_or("Child");
    let base = format!("{first} {surname}");
    let mut name = base.clone();
    let mut suffix = 2;
    while state["used_names"].get(&name).is_some() {
        name = format!("{base} {suffix}");
        suffix += 1;
    }
    state["people"][baby]["name"] = json!(name);
    state["used_names"][name] = json!(true);
    Ok(())
}

/// Check persisted pedigree, genetics, consent, and pregnancy evidence.
pub fn validate(state: &Value, graph: &Value) -> Vec<String> {
    if !state.get("reproduction").is_some_and(Value::is_object) {
        return vec![];
    }
    let model = &state["reproduction"];
    let day = integer(&graph["simulation_day"], 0);
    if integer(&model["version"], 0) != 1
        || !model["rules"].is_object()
        || !crate::util::whole(&model["started_day"], 0, day)
        || !crate::util::whole(&model["last_day"], integer(&model["started_day"], 0), day)
    {
        return vec!["Invalid reproduction model/cursor".into()];
    }
    let rules = &model["rules"];
    for k in [
        "adult_years",
        "maternal_max_years",
        "paternal_max_years",
        "supported_days",
        "gestation_days",
        "birth_spacing_days",
        "attempt_interval_days",
        "twins_bps",
        "triplets_bps",
        "mutation_bps",
        "related_mutation_bps",
        "close_mutation_bps",
    ] {
        if !crate::util::whole(&rules[k], 0, 10000) {
            return vec![format!("Invalid reproduction rule {k}")];
        }
    }
    if integer(&rules["adult_years"], 0) < 18
        || integer(&rules["maternal_max_years"], 0) <= integer(&rules["adult_years"], 0)
        || integer(&rules["paternal_max_years"], 0) <= integer(&rules["adult_years"], 0)
        || integer(&rules["supported_days"], 0) < 1
        || integer(&rules["gestation_days"], 0) < 1
        || integer(&rules["birth_spacing_days"], 0) < 1
        || integer(&rules["attempt_interval_days"], 0) < 1
        || integer(&rules["twins_bps"], 0) + integer(&rules["triplets_bps"], 0) > 10000
        || integer(&rules["mutation_bps"], 0) > integer(&rules["related_mutation_bps"], 0)
        || integer(&rules["related_mutation_bps"], 0) > integer(&rules["close_mutation_bps"], 0)
    {
        return vec!["Inconsistent reproduction rules".into()];
    }
    for (id, p) in state["people"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.iter())
    {
        if !["female", "male"].contains(&strv(&p["sex"]))
            || !p["genes"].is_object()
            || !p["reproductive"].is_object()
        {
            return vec![format!(
                "Missing resident sex/genetics/reproductive state for {id}"
            )];
        }
        for t in TRAITS {
            let a = p["genes"][t].as_array();
            if a.map_or(true, |a| a.len() != 2)
                || a.unwrap().iter().any(|v| !crate::util::whole(v, 0, 100))
            {
                return vec![format!("Invalid inherited trait pair for {id}")];
            }
        }
        let r = &p["reproductive"];
        if !crate::util::whole(&r["supported_days"], 0, 1_000_000)
            || !crate::util::whole(&r["attempt_counter"], 0, 1_000_000)
            || !crate::util::whole(&r["last_birth_day"], -10000, day)
            || !r["pregnancy"].is_object()
        {
            return vec![format!("Invalid reproductive counters for {id}")];
        }
        if let Some(parents) = p["parent_ids"].as_array() {
            if parents.len() != 2 || parents[0] == parents[1] {
                return vec![format!("Invalid biological parents for {id}")];
            };
            for (n, parent) in parents.iter().enumerate() {
                let parent_id = strv(parent);
                let parent = &state["people"][parent_id];
                if parent.is_null()
                    || integer(&p["born_day"], 0) - integer(&parent["born_day"], 0) < 18 * 365
                    || strv(&parent["sex"]) != if n == 0 { "female" } else { "male" }
                {
                    return vec![format!("Invalid biological parent age/identity for {id}")];
                }
            }
        }
        if let Some(preg) = r["pregnancy"].as_object().filter(|o| !o.is_empty()) {
            let preg = Value::Object(preg.clone());
            let father_id = strv(&preg["father_id"]);
            if strv(&preg["mother_id"]) != id
                || strv(&p["sex"]) != "female"
                || state["people"]
                    .get(father_id)
                    .map_or(true, |f| strv(&f["sex"]) != "male")
            {
                return vec![format!("Invalid pregnancy parents for {id}")];
            }
            if !crate::util::whole(&preg["conceived_day"], 0, day)
                || !crate::util::whole(
                    &preg["due_day"],
                    integer(&preg["conceived_day"], 0) + 1,
                    1_000_000,
                )
                || !crate::util::whole(&preg["count"], 1, 3)
                || !crate::util::whole(&preg["receipt"], 1, 1_000_000_000)
                || !crate::util::whole(&preg["mutation_bps"], 0, 10000)
                || !preg["parent_decisions"]
                    .as_array()
                    .is_some_and(|a| a.len() == 2)
            {
                return vec![format!("Invalid pregnancy dates/count for {id}")];
            }
            let relation = kinship(state, id, father_id);
            if !crate::util::same(&preg["relatedness"], &relation) {
                return vec![format!(
                    "Pregnancy kinship disagrees with pedigree for {id}"
                )];
            }
            for (n, vote) in preg["parent_decisions"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
            {
                let parent = if n == 0 { id } else { father_id };
                if strv(&vote["actor_id"]) != parent
                    || vote["accepted"] != true
                    || vote["action"] != "family_plan"
                    || vote["chosen"] != "family_plan"
                    || integer(&vote["day"], -1) != integer(&preg["conceived_day"], -2)
                    || vote["actor_name"] != state["people"][parent]["name"]
                    || !vote["needs"].is_object()
                {
                    return vec![format!("Pregnancy lacks actual parental consent for {id}")];
                }
            }
        }
    }
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules_and_kinship_match_source_boundaries() {
        assert_eq!(DEFAULTS.maternal_max_years, 45);
        assert_eq!(DEFAULTS.paternal_max_years, 65);
        let s = json!({"people":{"a":{"parent_ids":["p1","p2"]},"b":{"parent_ids":["p3","p4"]},"p1":{"parent_ids":["g1","g2"]},"p2":{"parent_ids":["g3","g4"]},"p3":{"parent_ids":["g1","g5"]},"p4":{"parent_ids":["g6","g7"]}}});
        let one = kinship(&s, "a", "b");
        assert_eq!(one["shared_grandparents"].as_array().unwrap().len(), 1);
        assert_eq!(mutation_rate(&DEFAULTS.json(), &one), 100);
        let mut s = s;
        s["people"]["p3"]["parent_ids"] = json!(["g1", "g2"]);
        let two = kinship(&s, "a", "b");
        assert_eq!(mutation_rate(&DEFAULTS.json(), &two), 500);
        assert_eq!(litter_size(&DEFAULTS.json(), 0), 3);
        assert_eq!(litter_size(&DEFAULTS.json(), 19), 3);
        assert_eq!(litter_size(&DEFAULTS.json(), 20), 2);
        assert_eq!(litter_size(&DEFAULTS.json(), 219), 2);
        assert_eq!(litter_size(&DEFAULTS.json(), 220), 1);
    }
    #[test]
    fn supported_meals_are_per_person_and_idempotent_for_same_receipt() {
        let mut state = json!({"reproduction":{},"people":{"p":{"alive":true,"location":"s","reproductive":{}},"x":{"alive":true,"location":"other","reproductive":{}}}});
        meal(&mut state, "s", 1, 1, 2, "test");
        assert_eq!(state["people"]["p"]["reproductive"]["food"]["score"], 50);
        assert!(state["people"]["x"]["reproductive"].get("food").is_none());
        meal(&mut state, "s", 1, 1, 2, "test");
        assert_eq!(state["people"]["p"]["reproductive"]["food"]["score"], 100);
    }
    fn family_world() -> Value {
        json!({"seed":42,"world":"w","regional_graph":{"world":"w","simulation_day":0,"sites":[{"id":"s","kind":"settlement","population":2,"status":"stable","condition":100,"food_reserve":500,"forage_rate":100,"housing_capacity":8}],"groups":[]},"society":{"version":1,"world":"w","seed":42,"started_day":0,"sequence":0,"used_names":{},"people":{"mother":{"id":"mother","name":"Ada Ashley","alive":true,"location":"s","origin":"s","born_day":-8000,"decision_counter":0,"weights":{"family":1000,"wait":0},"sex":"female","genes":{"vigor":[50,50],"stature":[50,50],"temperament":[50,50]},"reproductive":{"supported_days":0,"last_birth_day":-10000,"attempt_counter":0,"pregnancy":{}}},"father":{"id":"father","name":"Bram Birch","alive":true,"location":"s","origin":"s","born_day":-8000,"decision_counter":0,"weights":{"family":1000,"wait":0},"sex":"male","genes":{"vigor":[50,50],"stature":[50,50],"temperament":[50,50]},"reproductive":{"supported_days":0,"last_birth_day":-10000,"attempt_counter":0,"pregnancy":{}}}},"sites":{},"decisions":{},"decision_order":[],"reproduction":{"version":1,"started_day":0,"last_day":0,"rules":{"adult_years":18,"maternal_max_years":45,"paternal_max_years":65,"supported_days":1,"gestation_days":1,"birth_spacing_days":365,"attempt_interval_days":1,"twins_bps":0,"triplets_bps":0,"mutation_bps":100,"related_mutation_bps":500,"close_mutation_bps":1000}}}})
    }
    #[test]
    fn conception_roster_keeps_current_birth_reservations_and_newborn_balances() {
        let mut world = family_world();
        world["society"]["food_support"] = json!({"version":2,"started_day":0,"sites":{}});
        for id in ["mother", "father"] {
            world["society"]["people"][id]["weights"]["work"] = json!(100);
        }
        meal(&mut world["society"], "s", 1, 2, 2, "actual meal");
        let mut pregnant = world["society"]["people"]["mother"].clone();
        pregnant["id"] = json!("pregnant");
        pregnant["name"] = json!("Other Mother");
        pregnant["reproductive"]["pregnancy"] = json!({"count":2});
        world["society"]["people"]["pregnant"] = pregnant;
        world["regional_graph"]["sites"][0]["population"] = json!(3);
        world["regional_graph"]["sites"][0]["housing_capacity"] = json!(7);
        let roster = vec!["father".into(), "mother".into(), "pregnant".into()];
        let observe = |w: &Value| {
            conception_needs(
                &w["society"],
                w,
                &w["society"]["people"]["mother"],
                &w["society"]["people"]["father"],
                1,
                &roster,
            )
        };
        let before = observe(&world).unwrap();
        assert_eq!(before["reserved_births"], 2);
        assert_eq!(before["free_beds"], 2);
        assert_eq!(before["food_capacity"], 9);

        // A birth earlier in this stage changes the actual population, but its
        // newborn supplies no adult work or further pregnancy reservation.
        world["society"]["people"]["newborn"] = json!({"id":"newborn","alive":true,"location":"s","born_day":1,"weights":{"work":100,"wait":0},"reproductive":{"pregnancy":{}}});
        world["regional_graph"]["sites"][0]["population"] = json!(4);
        let after = observe(&world).unwrap();
        assert_eq!(after["free_beds"], 1);
        assert_eq!(
            after["support"],
            crate::economy::food_support::evidence(
                &world["society"],
                &world["regional_graph"]["sites"][0],
                1,
                0,
                0
            )
        );
        world["society"]["people"]["pregnant"]["reproductive"]["pregnancy"]["count"] = json!(3);
        assert!(observe(&world).is_none());
        world["society"]["people"]["pregnant"]["alive"] = json!(false);
        world["regional_graph"]["sites"][0]["population"] = json!(3);
        let after = observe(&world).unwrap();
        assert_eq!(after["reserved_births"], 0);
        assert_eq!(after["support"]["adults"], 2);
        world["society"]["people"]["father"]["weights"]["work"] = json!(0);
        assert!(observe(&world).is_none());
    }

    #[test]
    fn real_parent_consent_resumes_through_birth_and_keeps_provenance() {
        let mut world = family_world();
        meal(&mut world["society"], "s", 1, 2, 2, "recorded meal");
        advance(&mut world, 1).unwrap();
        let pregnancy = world["society"]["people"]["mother"]["reproductive"]["pregnancy"].clone();
        assert!(pregnancy.is_object());
        assert_eq!(pregnancy["parent_decisions"].as_array().unwrap().len(), 2);
        assert_eq!(pregnancy["parent_decisions"][0]["actor_id"], "mother");
        assert_eq!(pregnancy["parent_decisions"][1]["actor_id"], "father");
        world["regional_graph"]["simulation_day"] = json!(1);
        meal(&mut world["society"], "s", 2, 2, 2, "recorded meal");
        advance(&mut world, 2).unwrap();
        assert_eq!(world["regional_graph"]["sites"][0]["population"], 3);
        let baby = &world["society"]["people"]["person/birth/0"];
        assert_eq!(baby["parent_ids"], json!(["mother", "father"]));
        assert_eq!(baby["caregiver_ids"], json!(["mother", "father"]));
        assert_eq!(baby["inheritance"]["conception_id"], pregnancy["id"]);
        assert!(baby["genes"]["vigor"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| crate::util::whole(a, 0, 100)));
    }
    #[test]
    fn due_births_follow_actual_household_migration_without_a_graph_group() {
        for status in ["searching", "camped"] {
            let mut world=family_world();
            meal(&mut world["society"],"s",1,2,2,"recorded meal");
            advance(&mut world,1).unwrap();
            world["regional_graph"]["simulation_day"]=json!(1);
            world["regional_graph"]["sites"][0]["population"]=json!(0);
            world["society"]["frontier"]=json!({"parties":{"household":{"id":"household","status":status,"household_members":["mother","father"]}}});
            for parent in ["mother","father"] {
                world["society"]["people"][parent]["location"]=json!("household");
                world["society"]["people"][parent]["household_id"]=json!("household");
            }
            let mut resumed:Value=serde_json::from_slice(&serde_json::to_vec(&world).unwrap()).unwrap();
            advance(&mut world,2).unwrap();advance(&mut resumed,2).unwrap();
            assert!(crate::util::same(&world,&resumed));
            assert_eq!(world["society"]["people"]["person/birth/0"]["location"],"household");
            assert_eq!(world["society"]["people"]["person/birth/0"]["household_id"],"household");
            assert_eq!(world["society"]["frontier"]["parties"]["household"]["household_members"],json!(["mother","father","person/birth/0"]));
            assert_eq!(world["regional_graph"]["groups"],json!([]));
            assert_eq!(world["regional_graph"]["sites"][0]["population"],0);
            assert_eq!(world["setting_history"]["events"].as_array().unwrap().last().unwrap()["data"]["parent_decisions"].as_array().unwrap().len(),2);
        }
    }
    #[test]
    fn missing_or_inconsistent_mobile_residence_still_rejects_delivery() {
        let mut world=family_world();
        meal(&mut world["society"],"s",1,2,2,"recorded meal");advance(&mut world,1).unwrap();
        world["society"]["people"]["mother"]["location"]=json!("missing");
        world["society"]["people"]["mother"]["household_id"]=json!("missing");
        world["society"]["frontier"]=json!({"parties":{"missing":{"id":"missing","status":"searching","household_members":["father"]}}});
        let before=world.clone();assert!(deliver(&mut world,"mother",2).is_err());assert_eq!(world,before);
        world["society"]["frontier"]["parties"]["missing"]["household_members"]=json!(["mother","father"]);
        world["society"]["frontier"]["parties"]["missing"]["status"]=json!("established");
        let before=world.clone();assert!(deliver(&mut world,"mother",2).is_err());assert_eq!(world,before);
    }

}
