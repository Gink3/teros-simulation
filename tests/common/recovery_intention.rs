use serde_json::{json,Value};
use teros_simulation::{actions,economy::{farming,frontier_farming},history,
    residents::{self,food_context,household_planning,recovery_review,ruins},util::{i,s}};

// Declared transaction/calendar fixture, not a valid whole scheduler checkpoint
// or natural-world outcome. Farm work, claims, finite withdrawals and meal
// allocation use ordinary public Rust operations; daily choice records are
// explicitly supplied protocol fixtures. Full-world acceptance is separate.
pub fn investment() -> (Value, String) {
    assert_eq!(["a","b","c"][teros_simulation::geography::roll(42,"h","speaker/101",3)],"a");
    let mut state=json!({"world":"w/seed/42","seed":42,"people":{},"groups":{"h":{"name":"House"}},
        "decisions":{},"pending":{},"reproduction":{},"food_support":{"version":2},
        "labor":{"day":101,"claims":{},"actions":{}},
        "frontier":{"household_planning":{"version":1,"enabled_day":0},
            "survival":{"version":2,"wild_food_access":"common","meal_order":"chosen_foraging_before_meal"},
            "farming":{"version":1,"enabled_day":0,"parcels":{}},
            "parties":{"h":{"id":"h","name":"House","status":"camped","chunk":[0,0],"travel":{},
                "household_members":["a","b","c"],"last_day":101,"food":0,"hunger":1,"fatigue":4,
                "ledger":{"frontier_harvested_food":0,"labor":0,"consumed_food":0,"gathered_food":0}}},
            "patches":{"0,0":{"food":40,"capacity":40,"rate":8,"last_day":101}}}});
    for id in ["a","b","c"] {
        state["people"][id]=json!({"id":id,"name":format!("Named {id}"),"alive":true,
            "household_id":"h","location":"h","born_day":-10000,"decision_counter":0,
            "skills":{"foraging":1,"farming":1},"reproductive":{"pregnancy":{}}});
        farming::initial_kit(&mut state["people"][id]);
    }
    let plan=json!({"profile_id":"w","seed":42,"chunk_grid":[1,1],
        "chunks":[{"elevation":0.5,"biomes":["woodland"]}],
        "cells":vec![json!({"moisture":0.5,"temperature_c":15,"latitude":30});4]});
    let graph=json!({"world":"w/seed/42","seed":42,"simulation_day":100,"chunk_grid":[1,1],
        "sites":[],"groups":[],"action_day":101,"committed_actions":{},
        "day_work":{"version":17,"day":101,"stage":20}});
    let facts=food_context::observe(&state,&graph,"h",101).unwrap(); let forecast=facts.forecast().unwrap();
    let p=frontier_farming::propose(&state,&plan,&graph,"h","a",101).unwrap().unwrap();
    assert_eq!(p["kind"],"frontier_farm_prepare");
    let action="w/seed/42/frontier/h/day/101".to_owned();
    let d=json!({"id":action,"day":101,"action":"frontier_farm_prepare","chosen":"frontier_farm_prepare",
        "accepted":true,"actor_id":"a","actor_name":"Named a","group_id":"h","group_name":"House",
        "member_ids":["a"],"options":{"frontier_farm_prepare":240,"rest":0},
        "cofounding_context":{"frontier_farm":p},
        "frontier_needs":{"version":1,"day":101,"people":3,"carried_food":0,"meal_due":3,"planning_food":0,
            "accessible_wild_food":40,"source":"habitat/0,0","access":"common","fatigue":4,"underfed_days":1,"work_before_meal":false},
        "food_planning":{"model":household_planning::MODEL,"format_version":1,"selection":{"seed":42,"counter":0},
            "reviewed":{"frontier_farm_prepare":{"retained_weight":240}},"facts":facts,"forecast":forecast}});
    assert!(household_planning::trace::decision_error(&d).is_none());
    state["decisions"][&action]=d; state["people"]["a"]["decision_counter"]=json!(1);
    let mut w=json!({"regional_graph":graph,"regional_plan":plan,"society":state,
        "generation_settings":{"frontier_farming":frontier_farming::MODEL},"setting_history":history::empty("w/seed/42")});
    // Ordinary non-food work occurs after the meal. No food is credited here.
    residents::politics::meal(&mut w["society"],"h",101,0,3,"frontier_subsistence/h/day/101");
    w["society"]["frontier"]["parties"]["h"]["hunger"]=json!(2);
    let effects=frontier_farming::execute(&mut w,&action,101).unwrap();
    assert_eq!(effects["outcome"],"frontier_farm_prepare"); assert_eq!(effects["labor"],1);
    let receipt=history::record(&mut w,"frontier","frontier_farm_prepare","h",
        json!({"action_id":action,"effects":effects}),101,&format!("decision/{action}"),json!([0,0]));
    actions::complete_action(&mut w["regional_graph"],&action,receipt);
    (w,action)
}

pub fn next_choice(w:&mut Value,day:i64,action:&str) -> (recovery_review::Review,Value) {
    w["regional_graph"]["simulation_day"]=json!(day-1);
    w["regional_graph"]["day_work"]=json!({"version":17,"day":day,"stage":20});
    w["regional_graph"]["action_day"]=json!(day); w["regional_graph"]["committed_actions"]=json!({});
    w["society"]["frontier"]["parties"]["h"]["last_day"]=json!(day);
    w["society"]["frontier"]["patches"]["0,0"]["last_day"]=json!(day);
    let actor=["a","b","c"][teros_simulation::geography::roll(42,"h",&format!("speaker/{day}"),3)];
    let review=recovery_review::prepare(&w["society"],&w["regional_plan"],&w["regional_graph"],"h",actor,day,
        &json!({action:100,"rest":0}),256).unwrap();
    let options:serde_json::Map<String,Value>=review.appraisal.actions.iter().map(|(k,v)|(k.clone(),json!(v.adjusted_weight))).collect();
    let id=format!("w/seed/42/frontier/h/day/{day}");
    let crew=if action=="forage" {review.observation.forage_crew.clone()} else {vec![actor.to_owned()]};
    let d=json!({"id":id,"day":day,"action":action,"chosen":action,"accepted":true,
        "actor_id":actor,"actor_name":w["society"]["people"][actor]["name"],"group_id":"h","group_name":"House",
        "member_ids":crew,"options":options});
    review.check_decision(&d).unwrap();
    w["society"]["people"][actor]["decision_counter"]=json!(review.counter+1);
    w["society"]["decisions"][&id]=d.clone();
    (review,d)
}

pub fn actual_meal(w:&mut Value,r:&recovery_review::Review,d:&Value) {
    let day=r.observation.meal.day; let action=s(&d["id"]).to_owned();
    let crew:Vec<_>=d["member_ids"].as_array().unwrap().iter().map(|v|s(v).to_owned()).collect();
    actions::claim_action(&mut w["regional_graph"],&action,day).unwrap();
    assert!(residents::reserve_labor_in_state(&mut w["society"],day,&action,"frontier_forage","h",&crew));
    let graph=w["regional_graph"].take(); let mut graph=graph;
    let got=ruins::take_food(&mut w["society"],&mut graph,"h",crew.len() as i64*4);
    w["regional_graph"]=graph; let n=i(&got["quantity"]);
    assert_eq!(n,12); assert_eq!(w["society"]["frontier"]["patches"]["0,0"]["food"],28);
    let opening=i(&w["society"]["frontier"]["parties"]["h"]["food"])+n;
    w["society"]["frontier"]["parties"]["h"]["food"]=json!(opening);
    w["society"]["frontier"]["parties"]["h"]["ledger"]["gathered_food"]=json!(n);
    let receipt=history::record(w,"frontier","forage","h",json!({"action_id":action,
        "effects":{"outcome":"forage","food":n,"labor":crew.len()}}),day,&format!("decision/{action}"),json!([0,0]));
    actions::complete_action(&mut w["regional_graph"],&action,receipt);
    residents::politics::meal(&mut w["society"],"h",day,3,3,&format!("frontier_subsistence/h/day/{day}"));
    w["society"]["frontier"]["parties"]["h"]["food"]=json!(opening-3);
    w["society"]["frontier"]["parties"]["h"]["hunger"]=json!(0);
    w["society"]["frontier"]["parties"]["h"]["ledger"]["consumed_food"]=json!(3);
}

