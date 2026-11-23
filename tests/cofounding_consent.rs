use serde_json::{json, Value};
use teros_simulation::residents::{self, cofounding::{Agreement, Proposal}};

fn fixture() -> (Value, Value, Vec<String>) {
    let mut state = json!({"seed":42,"people":{},"decisions":{},"frontier":{"parties":{}},
        "admissions":{"pending":{},"records":{}},"labor":{}});
    let households: Vec<_> = ["a", "b"].iter().map(|id| id.to_string()).collect();
    for household in &households {
        let members: Vec<_> = (0..3).map(|n| format!("{household}/{n}")).collect();
        state["frontier"]["parties"][household] = json!({"id":household,"status":"searching",
            "household_members":members,"arrival_group":"known co-arrivals","chunk":[4,5],
            "travel":{},"project":{"reserved_timber":0,"labor":0},"food":42,"timber":0,
            "tools":{"axe":1},"tool_uses":40,
            "known":{"4,5":{"viable":true,"water":true,"observed_day":0}}});
        for (n, person) in members.iter().enumerate() {
            state["people"][person] = json!({"id":person,"name":format!("Named {person}"),
                "alive":true,"household_id":household,"location":household,
                "born_day":if n<2 {-30*365} else {-5*365},"decision_counter":n,
                "weights":{"settlement_join":100,"wait":0},"reproductive":{"pregnancy":{}}});
        }
    }
    (state, json!({"simulation_day":0,"sites":[]}), households)
}

fn proposal(state: &Value, graph: &Value, ids: &[String]) -> Proposal {
    Proposal::local(state, graph, "pact/1", "a", ids, 1).unwrap()
}

fn action(state: &mut Value, pact: &Agreement, household: &str, day: i64) -> String {
    let action = format!("cofounding/{household}/day/{day}");
    let adults = &pact.proposal.households[household].adults;
    let speaker = &adults[0];
    let counters: serde_json::Map<String,Value> = adults.iter()
        .map(|id| (id.clone(), state["people"][id]["decision_counter"].clone())).collect();
    state["decisions"][&action] = json!({"id":action,"day":day,"accepted":true,
        "action":"cofounding_consent","chosen":"cofounding_consent","group_id":household,
        "member_ids":adults,"actor_id":speaker,"actor_name":state["people"][speaker]["name"],
        "cofounding_context":{"proposal":pact.proposal,"counters":counters}});
    assert!(residents::reserve_labor_in_state(state, day, &action, "cofounding_consent", household, adults));
    action
}

#[test]
fn quote_is_canonical_local_and_charges_each_four_places_including_reserved_births() {
    let (mut state, graph, ids) = fixture();
    state["people"]["a/0"]["reproductive"]["pregnancy"] = json!({"count":3});
    let before = state.clone();
    let p = proposal(&state, &graph, &ids);
    let mut reversed = ids.clone(); reversed.reverse();
    assert_eq!(p, proposal(&state, &graph, &reversed));
    assert_eq!((p.planned_places, p.structures, p.timber, p.person_days), (9,3,12,24));
    assert!(p.valid());
    assert_eq!(state,before,"a quote must not pool stock, build beds or create history");
}

#[test]
fn every_households_adults_vote_and_consent_alone_moves_no_people_or_assets() {
    let (mut state, graph, ids) = fixture();
    let before_parties = state["frontier"]["parties"].clone();
    let mut pact = Agreement::new(proposal(&state,&graph,&ids));
    for household in &ids {
        assert!(!pact.consent_complete());
        let a = action(&mut state,&pact,household,1);
        assert!(pact.respond(&mut state,&graph,household,&a,1).unwrap());
        assert!(pact.valid());
    }
    assert!(pact.consent_complete());
    assert_eq!(state["frontier"]["parties"],before_parties);
    assert_eq!(graph["sites"],json!([]));
    for household in &ids {
        assert_eq!(pact.responses[household].votes.len(),2);
        for n in 0..3 {
            assert_eq!(state["people"][format!("{household}/{n}")]["location"],*household);
            assert_eq!(state["people"][format!("{household}/{n}")]["decision_counter"],n+ i32::from(n<2));
        }
    }
}

#[test]
fn one_adults_refusal_cannot_be_overridden_by_a_household_or_cohort() {
    let (mut state, graph, ids) = fixture();
    state["people"]["b/1"]["weights"] = json!({"settlement_join":0,"wait":100});
    let mut pact = Agreement::new(proposal(&state,&graph,&ids));
    for household in &ids {
        let a=action(&mut state,&pact,household,1);
        assert_eq!(pact.respond(&mut state,&graph,household,&a,1).unwrap(),household=="a");
    }
    assert!(!pact.consent_complete());
    assert!(!pact.responses["b"].votes[1].accepts);
    assert!(pact.valid());
}

#[test]
fn duplicate_response_and_replayed_action_do_not_consume_more_draws() {
    let (mut state, graph, ids) = fixture();
    let mut pact = Agreement::new(proposal(&state,&graph,&ids));
    let a=action(&mut state,&pact,"a",1);
    assert!(pact.respond(&mut state,&graph,"a",&a,1).unwrap());
    let before=state.clone();
    assert!(pact.respond(&mut state,&graph,"a",&a,1).is_err());
    let mut replay=Agreement::new(pact.proposal.clone());
    assert!(replay.respond(&mut state,&graph,"a",&a,1).is_err());
    assert_eq!(state,before);
}

#[test]
fn invalid_final_voter_leaves_every_counter_and_response_unchanged() {
    let (mut state, graph, ids) = fixture();
    let mut pact = Agreement::new(proposal(&state,&graph,&ids));
    state["people"]["a/1"]["decision_counter"]=json!(i64::MAX);
    let a=action(&mut state,&pact,"a",1);
    let before=state.clone();
    assert!(pact.respond(&mut state,&graph,"a",&a,1).is_err());
    assert_eq!(state,before);
    assert!(pact.responses.is_empty());
}

#[test]
fn ballots_require_current_named_decisions_reserved_workers_and_matching_terms() {
    let (state, graph, ids) = fixture();
    for mutation in 0..6 {
        let mut state=state.clone();
        let mut pact=Agreement::new(proposal(&state,&graph,&ids));
        let a=action(&mut state,&pact,"a",1);
        match mutation {
            0=>state["decisions"][&a]["actor_name"]=json!("Someone else"),
            1=>state["labor"]["claims"]["a/1"]=json!("other work"),
            2=>state["decisions"][&a]["cofounding_context"]["proposal"]["timber"]=json!(0),
            3=>state["decisions"][&a]["accepted"]=json!(false),
            4=>state["decisions"][&a]["member_ids"]=json!(["a/0"]),
            _=>state["people"]["a/1"]["decision_counter"]=json!(2),
        }
        let before=state.clone();
        assert!(pact.respond(&mut state,&graph,"a",&a,1).is_err(),"mutation {mutation}");
        assert_eq!(state,before);
        assert!(pact.responses.is_empty());
    }
}

#[test]
fn changes_to_rosters_sites_location_knowledge_or_birth_reservations_stale_the_proposal() {
    let (state, graph, ids) = fixture();
    let p=proposal(&state,&graph,&ids);
    for mutation in 0..7 {
        let mut state=state.clone(); let mut graph=graph.clone();
        match mutation {
            0=>state["people"]["b/0"]["alive"]=json!(false),
            1=>state["people"]["b/0"]["location"]=json!("elsewhere"),
            2=>state["frontier"]["parties"]["b"]["travel"]=json!({"target":[5,5]}),
            3=>state["frontier"]["parties"]["b"]["known"]["4,5"]["viable"]=json!(false),
            4=>state["people"]["b/0"]["reproductive"]["pregnancy"]=json!({"count":2}),
            5=>graph["sites"]=json!([{"id":"occupied","kind":"settlement","chunk":[4,5],"population":3}]),
            _=>state["frontier"]["parties"]["b"]["project"]["reserved_timber"]=json!(4),
        }
        assert!(!p.current(&state,&graph,1),"mutation {mutation}");
    }
    assert!(!p.current(&state,&graph,8),"expired observation must be refreshed");
}

#[test]
fn pending_admission_competing_claims_and_unknown_or_distant_partners_prevent_proposals() {
    let (state, graph, ids) = fixture();
    for mutation in 0..6 {
        let mut state=state.clone(); let mut graph=graph.clone();
        match mutation {
            0=>state["frontier"]["parties"]["b"]["chunk"]=json!([5,5]),
            1=>state["frontier"]["parties"]["b"]["arrival_group"]=json!("unknown"),
            2=>{state["admissions"]["pending"]["b"]=json!("invitation");state["admissions"]["records"]["invitation"]=json!({"status":"requested"});},
            3=>state["frontier"]["parties"]["b"]["known"]=json!({}),
            4=>state["frontier"]["parties"]["b"]["status"]=json!("camped"),
            _=>{state["frontier"]["founding_spacing"]=json!("local_claims_v1");graph["sites"]=json!([{"id":"nearby","kind":"settlement","chunk":[3,4],"population":3}]);},
        }
        assert!(Proposal::local(&state,&graph,"pact/1","a",&ids,1).is_err(),"mutation {mutation}");
    }
}

#[test]
fn json_reload_after_one_household_vote_preserves_second_households_draws_and_evidence() {
    let (mut state, mut graph, ids) = fixture();
    let mut pact=Agreement::new(proposal(&state,&graph,&ids));
    let a=action(&mut state,&pact,"a",1);
    pact.respond(&mut state,&graph,"a",&a,1).unwrap();
    let mut restored:Agreement=serde_json::from_slice(&serde_json::to_vec(&pact).unwrap()).unwrap();
    let mut restored_state:Value=serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
    graph["simulation_day"]=json!(1);
    for (pact,state) in [(&mut pact,&mut state),(&mut restored,&mut restored_state)] {
        let b=action(state,pact,"b",2);
        pact.respond(state,&graph,"b",&b,2).unwrap();
    }
    assert_eq!(pact,restored);assert_eq!(state,restored_state);
    assert!(restored.valid()&&restored.consent_complete());
}

#[test]
fn independent_evidence_validation_rejects_tampered_ballots_terms_and_authority() {
    let (mut state, graph, ids) = fixture();
    let mut pact=Agreement::new(proposal(&state,&graph,&ids));
    for h in &ids { let a=action(&mut state,&pact,h,1);pact.respond(&mut state,&graph,h,&a,1).unwrap(); }
    for mutation in 0..7 {
        let mut broken=pact.clone();
        match mutation {
            0=>broken.responses.get_mut("b").unwrap().votes[0].draw+=1,
            1=>broken.responses.get_mut("b").unwrap().votes[0].accepts=false,
            2=>broken.proposal.timber=0,
            3=>broken.proposal.households.get_mut("a").unwrap().adults.push("b/0".into()),
            4=>broken.responses.get_mut("b").unwrap().decision["cofounding_context"]["counters"]["b/0"]=json!(500),
            5=>broken.responses.get_mut("b").unwrap().votes.reverse(),
            _=>broken.responses.get_mut("b").unwrap().work["workers"]=json!(["b/0"]),
        }
        assert!(!broken.valid(),"mutation {mutation}");
        assert!(!broken.consent_complete());
    }
    let mut unknown=serde_json::to_value(&pact).unwrap();unknown["approved"]=json!(true);
    assert!(serde_json::from_value::<Agreement>(unknown).is_err());
}

#[test]
fn no_people_no_adults_or_duplicate_participants_cannot_create_an_agreement() {
    let (state, graph, ids)=fixture();
    for mutation in 0..4 {
        let mut state=state.clone();let mut selected=ids.clone();
        match mutation {
            0=>state["people"]=json!({}),
            1=>{for n in 0..3 {state["people"][format!("b/{n}")]["born_day"]=json!(-5*365);}},
            2=>selected.push("a".into()),
            _=>state["admissions"]["pending"]["b"]=json!("missing invitation"),
        }
        let before=state.clone();
        assert!(Proposal::local(&state,&graph,"pact/1","a",&selected,1).is_err(), "mutation {mutation}");
        assert_eq!(state,before);
    }
}

#[test]
fn zero_weights_refuse_and_overflowing_weights_fail_without_partial_counter_updates() {
    let (mut state, graph, ids)=fixture();
    state["people"]["a/1"]["weights"]=json!({"settlement_join":0,"wait":0});
    let mut pact=Agreement::new(proposal(&state,&graph,&ids));
    let a=action(&mut state,&pact,"a",1);
    assert!(!pact.respond(&mut state,&graph,"a",&a,1).unwrap());
    assert!(pact.valid());
    assert!(!pact.responses["a"].votes[1].accepts);
    let (mut state, graph, ids)=fixture();
    state["people"]["a/1"]["weights"]=json!({"settlement_join":i64::MAX,"wait":1});
    let mut pact=Agreement::new(proposal(&state,&graph,&ids));
    let a=action(&mut state,&pact,"a",1);let before=state.clone();
    assert!(pact.respond(&mut state,&graph,"a",&a,1).is_err());
    assert_eq!(state,before);
    assert!(pact.responses.is_empty());
}
