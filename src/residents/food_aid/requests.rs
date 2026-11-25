//! Named household food requests, individual communication and finite responses.
//! World execution requires an explicit saved policy; absence keeps old behavior.
//! Withdrawal preparation remains read-only and is not offered by the chooser.
use super::{meal::BeforeMeal, Refusal};
use crate::util::{canonical, s};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[path = "requests/meal.rs"]
pub mod meal;
#[path = "requests/public_need.rs"]
pub mod public_need;
#[path = "requests/book.rs"]
pub mod book;
#[path = "requests/communication.rs"]
pub mod communication;
#[path = "requests/choices.rs"]
pub mod choices;
#[path = "requests/policy.rs"]
pub mod policy;
#[path = "requests/retraction.rs"]
pub mod retraction;

pub const ACTION: &str = "food_help_request";
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error { Context(Refusal), Meal, NoDeficit, Shape, Stale, Decision, Overflow }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub version: u32,
    pub world: String,
    pub household: String,
    pub household_name: String,
    pub author: String,
    pub author_name: String,
    pub observed_day: i64,
    pub expires_day: i64,
    pub chunk: [i64; 2],
    pub before_meal: BeforeMeal,
    /// Exactly the current owned-food deficit, not a future yield or private
    /// neighbor stock query. Requested food is never credited to any account.
    pub quantity: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub request: Draft,
    pub decision: Value,
}

impl Draft {
    /// Retained arithmetic/identity consistency only. A serialized draft grants
    /// no current authority and proves no message ever reached another person.
    pub fn check_shape(&self) -> Result<(), Error> {
        self.before_meal.check_shape().map_err(|_| Error::Meal)?;
        let b = &self.before_meal;
        let population = i64::try_from(b.members.len()).map_err(|_| Error::Overflow)?;
        if self.version != 1 || self.world.is_empty() || self.household.is_empty()
            || self.household_name.is_empty() || self.world != b.world
            || self.household != b.household || self.observed_day != b.day
            || self.expires_day < self.observed_day || self.chunk.iter().any(|n| *n < 0)
            || self.quantity <= 0 || population.checked_sub(b.carried_food) != Some(self.quantity)
            || !b.members.iter().any(|m| m.id == self.author && m.name == self.author_name
                && self.observed_day.checked_sub(m.born_day).is_some_and(|age| age >= 16 * 365))
        { return Err(Error::Shape); }
        Ok(())
    }

    /// Recheck at the SAME actual pre-meal boundary before publishing a future
    /// message. Changed stock, roster, meal support, location, work or clock
    /// cannot silently inherit this draft. No publication is performed here.
    pub fn recheck_for_publication(&self, state: &Value, graph: &Value) -> Result<(), Error> {
        self.check_shape()?;
        let fresh = draft(state, graph, &self.household, &self.author,
            self.observed_day, self.expires_day)?;
        if canonical(&json!(fresh)) != canonical(&json!(self)) { return Err(Error::Stale); }
        Ok(())
    }
}

/// Observe this household's own current physical meal only. The existing
/// frontier frame/roster/speaker rules remain authoritative. Established-site
/// reserve rights, incoming cargo and other household stocks are outside scope.
pub fn draft(state: &Value, graph: &Value, household: &str, author: &str,
    day: i64, expires_day: i64) -> Result<Draft, Error>
{
    let _scope = crate::profiling::scope("food_request.observe");
    super::frame(state, graph, day).map_err(Error::Context)?;
    let own = super::household(state, graph, household, day).map_err(Error::Context)?;
    super::speaker(state, &own, household, author, day).map_err(Error::Context)?;
    let before_meal = BeforeMeal::observe(state, graph, household, day).map_err(|_| Error::Meal)?;
    let population = i64::try_from(before_meal.members.len()).map_err(|_| Error::Overflow)?;
    let quantity = population.checked_sub(before_meal.carried_food).ok_or(Error::Overflow)?;
    if quantity <= 0 { return Err(Error::NoDeficit); }
    let request = Draft { version: 1, world: s(&state["world"]).into(), household: household.into(),
        household_name: s(&state["frontier"]["parties"][household]["name"]).into(),
        author: author.into(), author_name: s(&state["people"][author]["name"]).into(),
        observed_day: day, expires_day, chunk: own.chunk, before_meal, quantity };
    request.check_shape()?;
    Ok(request)
}

impl Intent {
    /// Captured choice consistency, not archived existence, work, publication,
    /// donor acceptance, transfer or meal proof. Unknown decision fields survive.
    pub fn check_retained(&self) -> Result<(), Error> {
        self.request.check_shape()?;
        let r = &self.request;
        let d = &self.decision;
        if d["id"] != format!("{}/frontier/{}/day/{}", r.world, r.household, r.observed_day)
            || d["day"] != r.observed_day || d["accepted"] != true
            || d["action"] != ACTION || d["chosen"] != ACTION
            || d["actor_id"] != r.author || d["actor_name"] != r.author_name
            || d["group_id"] != r.household || d["group_name"] != r.household_name
            || d["member_ids"] != json!([r.author])
            || !d["options"].as_object().is_some_and(|options| !options.is_empty()
                && options.iter().all(|(k, v)| !k.is_empty() && v.as_i64().is_some_and(|n| n >= 0)))
            || !d["options"][ACTION].as_i64().is_some_and(|n| n > 0)
            || canonical(&d["food_request_context"]["request"]) != canonical(&json!(r))
        { return Err(Error::Decision); }
        Ok(())
    }
}

/// Bind only an actual currently saved named choice to its freshly rechecked
/// observation. This does not run a chooser or insert a hand-authored decision.
/// The later dispatcher must still claim the actual work, publish and retain
/// the message, and independently validate every donor response/transfer.
pub fn bind(world: &Value, request: &Draft, decision_id: &str) -> Result<Intent, Error> {
    let _scope = crate::profiling::scope("food_request.bind_choice");
    if world["setting_history"]["world"] != request.world { return Err(Error::Context(Refusal::Frame)); }
    request.recheck_for_publication(&world["society"], &world["regional_graph"])?;
    let decision = &world["society"]["decisions"][decision_id];
    if decision["id"] != decision_id { return Err(Error::Decision); }
    let intent = Intent { request: request.clone(), decision: decision.clone() };
    intent.check_retained()?;
    Ok(intent)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> Value {
        let mut w = super::super::choices::tests::world();
        w["society"]["frontier"]["parties"]["recipient"]["last_day"] = json!(10);
        w
    }
    fn request(w: &Value) -> Draft {
        draft(&w["society"], &w["regional_graph"], "recipient", "recipient/adult", 10, 11).unwrap()
    }
    // Controlled saved choice fixture, not a naturally generated weighted
    // request or a dispatched/published action. Integration remains explicit.
    fn choice(w: &mut Value, r: &Draft) -> String {
        let id = "world/frontier/recipient/day/10";
        w["society"]["decisions"][id] = json!({"id":id,"day":10,"accepted":true,
            "action":ACTION,"chosen":ACTION,"actor_id":r.author,"actor_name":r.author_name,
            "group_id":r.household,"group_name":r.household_name,"member_ids":[r.author],
            "options":{ACTION:3,"rest":2},"food_request_context":{"request":r},"future_extension":{"kept":true}});
        id.into()
    }
    #[test]
    fn own_meal_deficit_and_named_intent_are_read_only_not_a_food_credit() {
        let mut w = world(); let r = request(&w); assert_eq!(r.quantity, 2);
        let id = choice(&mut w, &r); let before = w.clone(); let intent = bind(&w, &r, &id).unwrap();
        assert_eq!(intent.decision["future_extension"]["kept"], true);
        assert_eq!(w, before); assert!(intent.check_retained().is_ok());
        let restored: Intent = serde_json::from_slice(&serde_json::to_vec(&intent).unwrap()).unwrap();
        assert_eq!(restored, intent); assert!(restored.check_retained().is_ok());
    }
    #[test]
    fn private_granaries_cargo_and_neighbor_food_do_not_change_the_request() {
        let mut w = world(); let r = request(&w);
        w["regional_graph"]["sites"] = json!([{"id":"town","food_reserve":999999}]);
        w["society"]["commerce"] = json!({"incoming_food":999999});
        w["society"]["frontier"]["parties"]["donor"]["food"] = json!(999999);
        assert_eq!(request(&w), r);
        w["society"]["frontier"]["parties"]["recipient"]["food"] = json!(1);
        assert_eq!(request(&w).quantity, 1);
        w["society"]["frontier"]["parties"]["recipient"]["food"] = json!(2);
        assert_eq!(draft(&w["society"], &w["regional_graph"], "recipient", "recipient/adult", 10, 11), Err(Error::NoDeficit));
    }
    #[test]
    fn current_food_and_meal_changes_do_not_inherit_old_request_facts() {
        for key in ["food", "hunger"] {
            let mut w = world(); let r = request(&w);
            w["society"]["frontier"]["parties"]["recipient"][key] = json!(1);
            assert!(r.recheck_for_publication(&w["society"], &w["regional_graph"]).is_err());
        }
        let mut w = world(); let r = request(&w);
        w["society"]["frontier"]["parties"]["recipient"]["last_day"] = json!(9);
        assert!(r.recheck_for_publication(&w["society"], &w["regional_graph"]).is_err());
    }
    #[test]
    fn absent_foreign_or_unselected_choices_cannot_bind() {
        for key in ["accepted", "chosen", "author", "options", "context", "day", "members"] {
            let mut w = world(); let r = request(&w); let id = choice(&mut w, &r);
            let d = &mut w["society"]["decisions"][&id];
            match key {
                "accepted" => d["accepted"] = json!(false), "chosen" => d["chosen"] = json!("rest"),
                "author" => d["actor_id"] = json!("recipient/child"), "options" => d["options"][ACTION] = json!(0),
                "context" => d["food_request_context"]["request"]["quantity"] = json!(1),
                "day" => d["day"] = json!(9), _ => d["member_ids"] = json!(["recipient/adult","donor/adult"]),
            }
            let before = w.clone(); assert!(bind(&w, &r, &id).is_err(), "{key}"); assert_eq!(w, before);
        }
        let w = world(); assert!(bind(&w, &request(&w), "absent").is_err());
    }
    #[test]
    fn children_required_rest_claimed_work_and_travel_cannot_author_requests() {
        let w = world();
        assert_eq!(draft(&w["society"], &w["regional_graph"], "recipient", "recipient/child", 10, 11), Err(Error::Context(Refusal::Actor)));
        for key in ["rest", "claim", "travel", "service"] {
            let mut w = world();
            match key {
                "rest" => w["society"]["frontier"]["parties"]["recipient"]["fatigue"] = json!(6),
                "claim" => {w["society"]["labor"]["day"] = json!(10); w["society"]["labor"]["claims"]["recipient/adult"] = json!("spent");},
                "travel" => w["society"]["frontier"]["parties"]["recipient"]["travel"] = json!({"remaining":1}),
                _ => w["society"]["militia"] = json!({"assignments":{"recipient/adult":"lease"},"records":{"lease":{"status":"enlisted"}}}),
            }
            let before = w.clone(); assert!(draft(&w["society"], &w["regional_graph"], "recipient", "recipient/adult", 10, 11).is_err(), "{key}"); assert_eq!(w, before);
        }
    }
    #[test]
    fn changed_roster_names_locations_and_worlds_invalidate_publication() {
        for key in ["death", "name", "location", "chunk", "world", "established"] {
            let mut w = world(); let r = request(&w);
            match key {
                "death" => w["society"]["people"]["recipient/child"]["alive"] = json!(false),
                "name" => w["society"]["people"]["recipient/adult"]["name"] = json!("Other"),
                "location" => w["society"]["people"]["recipient/child"]["location"] = json!("elsewhere"),
                "chunk" => w["society"]["frontier"]["parties"]["recipient"]["chunk"] = json!([2,1]),
                "world" => w["regional_graph"]["world"] = json!("foreign"),
                _ => w["society"]["frontier"]["parties"]["recipient"]["status"] = json!("established"),
            }
            assert!(r.recheck_for_publication(&w["society"], &w["regional_graph"]).is_err(), "{key}");
        }
    }
    #[test]
    fn partial_clock_expired_draft_and_forged_shape_are_not_authority() {
        let mut w = world(); let r = request(&w);
        w["regional_graph"]["day_work"]["stage"] = json!(19);
        assert!(r.recheck_for_publication(&w["society"], &w["regional_graph"]).is_err());
        let mut r = r; r.expires_day = 9; assert!(r.check_shape().is_err());
        let w = world(); let r = request(&w); let mut raw = json!(r); raw["validated"] = json!(true);
        assert!(serde_json::from_value::<Draft>(raw).is_err());
        let mut r = request(&w); r.quantity += 1; assert!(r.check_shape().is_err());
    }
}
