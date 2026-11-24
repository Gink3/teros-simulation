//! Read-only current-meal arithmetic and experimental consequence appraisal.
//! Callers supply actually offered actions and freshly observed facts. A quote
//! never authorizes work, proves access, reserves resources, or changes a world.
//! The explicit recovery_planning adapter supplies authoritative observations
//! and invokes this arithmetic before the ordinary weighted choice.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MealContext {
    pub day: i64,
    pub observed_day: i64,
    pub population: i64,
    pub carried_food: i64,
    pub underfed_days: i64,
    pub fatigue: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "facts", rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    Rest,
    Forage { workers: i64, yield_per_worker: i64, accessible_food: i64 },
    Harvest { ripe_biomass: i64 },
    /// The current meal precedes execution. Later action effects stay unknown.
    AfterMeal,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MealProjection {
    pub day: i64,
    pub food_before_meal: i64,
    pub consumed: i64,
    pub closing_food: i64,
    pub underfed_days: i64,
    pub would_starve: bool,
    pub acquired_food: i64,
    pub habitat_remainder: Option<i64>,
    pub retained_seed: Option<i64>,
    pub fatigue_after_action: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidContext,
    StaleObservation,
    InvalidEffect,
    FatiguedWorker,
    ArithmeticOverflow,
    InvalidCalibration,
    InvalidOptions,
}

fn context_valid(c: &MealContext) -> Result<(), Error> {
    if c.day < 0 || c.observed_day < 0 || c.population <= 0 || c.carried_food < 0
        || c.underfed_days < 0 || !(0..=6).contains(&c.fatigue)
    { return Err(Error::InvalidContext); }
    if c.observed_day != c.day { return Err(Error::StaleObservation); }
    Ok(())
}

/// Foraging and harvest acquire real quoted food before this meal; every other
/// supported choice eats first. Unknown effects cannot certify a safer option.
pub fn project(c: &MealContext, effect: &Effect) -> Result<Option<MealProjection>, Error> {
    context_valid(c)?;
    let mut habitat_remainder = None;
    let mut retained_seed = None;
    let (acquired_food, fatigue_after_action) = match *effect {
        Effect::Unknown => return Ok(None),
        Effect::Rest => (0, Some((c.fatigue - 2).max(0))),
        Effect::AfterMeal => (0, None),
        Effect::Forage { workers, yield_per_worker, accessible_food } => {
            if workers <= 0 || workers > c.population || ![3, 4].contains(&yield_per_worker) || accessible_food < 0 {
                return Err(Error::InvalidEffect);
            }
            if c.fatigue == 6 { return Err(Error::FatiguedWorker); }
            let capacity = workers.checked_mul(yield_per_worker).ok_or(Error::ArithmeticOverflow)?;
            let food = capacity.min(accessible_food);
            habitat_remainder = Some(accessible_food - food);
            (food, Some(c.fatigue + 1))
        }
        Effect::Harvest { ripe_biomass } => {
            let seed = crate::economy::farming::SEED;
            if ripe_biomass <= seed { return Err(Error::InvalidEffect); }
            if c.fatigue == 6 { return Err(Error::FatiguedWorker); }
            retained_seed = Some(seed);
            (ripe_biomass - seed, Some(c.fatigue + 1))
        }
    };
    let food = c.carried_food.checked_add(acquired_food).ok_or(Error::ArithmeticOverflow)?;
    let consumed = food.min(c.population);
    let hunger = if consumed == c.population { 0 } else {
        c.underfed_days.checked_add(1).ok_or(Error::ArithmeticOverflow)?
    };
    Ok(Some(MealProjection {
        day: c.day, food_before_meal: food, consumed, closing_food: food - consumed,
        underfed_days: hunger, would_starve: hunger >= 3, acquired_food,
        habitat_remainder, retained_seed, fatigue_after_action,
    }))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferedAction {
    pub action: String,
    pub weight: i64,
    pub effect: Effect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    ProtectedRight,
    ZeroPreference,
    UnknownOutcome,
    NoSaferAlternative,
    AvoidsImmediateStarvation,
    ImminentStarvation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionReview {
    pub original_weight: i64,
    pub adjusted_weight: i64,
    pub reason: Reason,
    pub projection: Option<MealProjection>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Appraisal {
    pub danger_scale: i64,
    pub has_safer_alternative: bool,
    pub original_total: i64,
    pub adjusted_total: i64,
    pub actions: BTreeMap<String, ActionReview>,
}

fn protected(action: &str) -> bool {
    matches!(action, "cofounding_withdraw" | "cofounding_cancel" | "cofounding_reconsider")
}

fn compatible(action: &str, effect: &Effect) -> bool {
    match effect {
        Effect::Rest => action == "rest",
        Effect::Forage { .. } => action == "forage",
        Effect::Harvest { .. } => action == "frontier_farm_harvest",
        Effect::AfterMeal => !matches!(action, "rest" | "forage" | "frontier_farm_harvest"),
        Effect::Unknown => true,
    }
}

/// Review existing effective weights without taking a draw or changing inputs.
/// The three scales are declared experiments, not an activated policy default.
/// Unsupported alternatives and explicit agreement rights retain their weights.
pub fn appraise(c: &MealContext, offered: &[OfferedAction], danger_scale: i64) -> Result<Appraisal, Error> {
    context_valid(c)?;
    if ![16, 64, 256].contains(&danger_scale) { return Err(Error::InvalidCalibration); }
    if offered.is_empty() { return Err(Error::InvalidOptions); }
    let mut actions = BTreeMap::new();
    let mut original_total = 0i64;
    for option in offered {
        if option.action.is_empty() || option.weight < 0 || actions.contains_key(&option.action)
            || !compatible(&option.action, &option.effect)
        { return Err(Error::InvalidOptions); }
        original_total = original_total.checked_add(option.weight).ok_or(Error::ArithmeticOverflow)?;
        actions.insert(option.action.clone(), ActionReview {
            original_weight: option.weight, adjusted_weight: option.weight,
            reason: Reason::UnknownOutcome, projection: project(c, &option.effect)?,
        });
    }
    let safer = actions.values().any(|r| r.original_weight > 0
        && r.projection.as_ref().is_some_and(|p| !p.would_starve));
    // New versioned aid observations classify withdrawal as after-meal work.
    // Preserve that consent right. Legacy unknown-aid snapshots keep their
    // original reasons/weights, as do every existing non-aid observation.
    let aid_withdrawal_right = offered.iter().any(|a|
        a.action == "food_aid_revoke" && a.effect == Effect::AfterMeal);
    let mut adjusted_total = 0i64;
    for (action, review) in &mut actions {
        review.reason = if protected(action) || (action == "food_aid_revoke" && aid_withdrawal_right) { Reason::ProtectedRight }
            else if review.original_weight == 0 { Reason::ZeroPreference }
            else if review.projection.is_none() { Reason::UnknownOutcome }
            else if !safer { Reason::NoSaferAlternative }
            else if !review.projection.as_ref().unwrap().would_starve { Reason::AvoidsImmediateStarvation }
            else {
                review.adjusted_weight = (review.original_weight / danger_scale).max(1);
                Reason::ImminentStarvation
            };
        adjusted_total = adjusted_total.checked_add(review.adjusted_weight).ok_or(Error::ArithmeticOverflow)?;
    }
    Ok(Appraisal { danger_scale, has_safer_alternative: safer,
        original_total, adjusted_total, actions })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn context() -> MealContext {
        MealContext { day: 105, observed_day: 105, population: 7, carried_food: 0, underfed_days: 2, fatigue: 5 }
    }
    fn forage(food: i64) -> Effect { Effect::Forage { workers: 2, yield_per_worker: 4, accessible_food: food } }
    fn action(name: &str, weight: i64, effect: Effect) -> OfferedAction {
        OfferedAction { action: name.into(), weight, effect }
    }
    fn options() -> Vec<OfferedAction> {
        vec![action("rest", 360, Effect::Rest), action("forage", 32040, forage(620))]
    }

    #[test]
    fn rest_and_after_meal_entry_do_not_credit_future_food() {
        let c = context();
        for effect in [Effect::Rest, Effect::AfterMeal] {
            let p = project(&c, &effect).unwrap().unwrap();
            assert_eq!((p.consumed, p.underfed_days, p.would_starve), (0, 3, true));
            assert_eq!(p.acquired_food, 0);
        }
        assert_eq!(project(&c, &Effect::Rest).unwrap().unwrap().fatigue_after_action, Some(3));
        let p = project(&c, &forage(620)).unwrap().unwrap();
        assert_eq!((p.acquired_food, p.consumed, p.closing_food, p.underfed_days), (8, 7, 1, 0));
        assert_eq!(p.fatigue_after_action, Some(6));
    }

    #[test]
    fn one_missing_unit_still_counts_as_a_short_meal() {
        let mut c = context(); c.carried_food = 6;
        assert!(project(&c, &Effect::Rest).unwrap().unwrap().would_starve);
        let p = project(&c, &forage(1)).unwrap().unwrap();
        assert_eq!((p.consumed, p.closing_food, p.underfed_days), (7, 0, 0));
    }

    #[test]
    fn actual_finite_stock_and_active_yield_bound_current_food() {
        let c = context();
        for food in [0, 1, 6] {
            let p = project(&c, &forage(food)).unwrap().unwrap();
            assert_eq!(p.acquired_food, food); assert!(p.would_starve);
            assert_eq!(p.habitat_remainder, Some(0));
        }
        let legacy = Effect::Forage { workers: 2, yield_per_worker: 3, accessible_food: 620 };
        assert!(project(&c, &legacy).unwrap().unwrap().would_starve);
        assert!(!project(&c, &forage(620)).unwrap().unwrap().would_starve);
    }

    #[test]
    fn harvest_keeps_seed_before_the_actual_current_meal() {
        let p = project(&context(), &Effect::Harvest { ripe_biomass: 11 }).unwrap().unwrap();
        assert_eq!((p.acquired_food, p.consumed, p.closing_food), (7, 7, 0));
        assert_eq!(p.retained_seed, Some(4)); assert!(!p.would_starve);
        assert_eq!(project(&context(), &Effect::Harvest { ripe_biomass: 4 }), Err(Error::InvalidEffect));
    }

    #[test]
    fn mandatory_rest_does_not_authorize_fatigued_work() {
        let mut c = context(); c.fatigue = 6;
        assert_eq!(project(&c, &forage(620)), Err(Error::FatiguedWorker));
        assert_eq!(project(&c, &Effect::Harvest { ripe_biomass: 100 }), Err(Error::FatiguedWorker));
        let r = appraise(&c, &[action("rest", 360, Effect::Rest)], 256).unwrap();
        assert!(!r.has_safer_alternative); assert_eq!(r.actions["rest"].adjusted_weight, 360);
    }

    #[test]
    fn declared_scales_keep_positive_risk_choices_and_zero_preferences() {
        for (scale, expected) in [(16, 22), (64, 5), (256, 1)] {
            let r = appraise(&context(), &options(), scale).unwrap();
            assert_eq!(r.actions["rest"].adjusted_weight, expected);
            assert_eq!(r.actions["rest"].reason, Reason::ImminentStarvation);
            assert_eq!(r.actions["forage"].adjusted_weight, 32040);
            assert_eq!((r.original_total, r.adjusted_total), (32400, 32040 + expected));
        }
        let mut opts = options(); opts[1].weight = 0;
        let r = appraise(&context(), &opts, 256).unwrap();
        assert!(!r.has_safer_alternative); assert_eq!(r.actions["forage"].adjusted_weight, 0);
        assert_eq!(r.actions["rest"].adjusted_weight, 360);
    }

    #[test]
    fn rights_and_unknown_choices_remain_available_without_certifying_food() {
        let mut opts = options();
        for right in ["cofounding_withdraw", "cofounding_cancel", "cofounding_reconsider"] {
            opts.push(action(right, 5, Effect::AfterMeal));
        }
        opts.push(action("seek_admission", 13, Effect::Unknown));
        let r = appraise(&context(), &opts, 256).unwrap();
        for right in ["cofounding_withdraw", "cofounding_cancel", "cofounding_reconsider"] {
            assert_eq!(r.actions[right].adjusted_weight, 5);
            assert_eq!(r.actions[right].reason, Reason::ProtectedRight);
            assert!(r.actions[right].projection.as_ref().unwrap().would_starve);
        }
        assert_eq!(r.actions["seek_admission"].adjusted_weight, 13);
        assert_eq!(r.actions["seek_admission"].projection, None);
    }

    #[test]
    fn insufficient_habitat_and_unknown_promises_do_not_create_a_safer_alternative() {
        let opts = vec![action("rest", 360, Effect::Rest), action("forage", 32040, forage(6)),
            action("enter_settlement", 500, Effect::Unknown)];
        let r = appraise(&context(), &opts, 256).unwrap();
        assert!(!r.has_safer_alternative);
        for option in opts { assert_eq!(r.actions[&option.action].adjusted_weight, option.weight); }
    }

    #[test]
    fn healthy_current_meals_preserve_every_effective_weight() {
        let mut c = context(); c.carried_food = 7;
        let opts = options(); let r = appraise(&c, &opts, 256).unwrap();
        for option in opts { assert_eq!(r.actions[&option.action].adjusted_weight, option.weight); }
        assert_eq!(r.original_total, r.adjusted_total);
    }

    #[test]
    fn stale_negative_and_overflow_inputs_refuse_explicitly() {
        for observed in [104, 106] {
            let mut c = context(); c.observed_day = observed;
            assert_eq!(project(&c, &Effect::Rest), Err(Error::StaleObservation));
        }
        let mut c = context(); c.carried_food = -1;
        assert_eq!(project(&c, &Effect::Rest), Err(Error::InvalidContext));
        let mut c = context(); c.underfed_days = i64::MAX;
        assert_eq!(project(&c, &Effect::Rest), Err(Error::ArithmeticOverflow));
        let mut c = context(); c.carried_food = i64::MAX;
        assert_eq!(project(&c, &forage(620)), Err(Error::ArithmeticOverflow));
        let mut c = context(); c.population = i64::MAX;
        assert_eq!(project(&c, &Effect::Forage { workers: i64::MAX, yield_per_worker: 4, accessible_food: 1 }), Err(Error::ArithmeticOverflow));
        let opts = vec![action("rest", i64::MAX, Effect::Rest), action("forage", 1, forage(620))];
        assert_eq!(appraise(&context(), &opts, 256), Err(Error::ArithmeticOverflow));
    }

    #[test]
    fn invalid_effects_options_and_undeclared_calibration_refuse() {
        for effect in [Effect::Forage { workers: 0, yield_per_worker: 4, accessible_food: 10 },
            Effect::Forage { workers: 8, yield_per_worker: 4, accessible_food: 10 },
            Effect::Forage { workers: 2, yield_per_worker: 5, accessible_food: 10 },
            Effect::Forage { workers: 2, yield_per_worker: 4, accessible_food: -1 }]
        { assert_eq!(project(&context(), &effect), Err(Error::InvalidEffect)); }
        assert_eq!(appraise(&context(), &options(), 1), Err(Error::InvalidCalibration));
        assert_eq!(appraise(&context(), &[], 256), Err(Error::InvalidOptions));
        let mut opts = options(); opts.push(opts[0].clone());
        assert_eq!(appraise(&context(), &opts, 256), Err(Error::InvalidOptions));
        assert_eq!(appraise(&context(), &[action("rest", -1, Effect::Rest)], 256), Err(Error::InvalidOptions));
        assert_eq!(appraise(&context(), &[action("rest", 1, forage(620))], 256), Err(Error::InvalidOptions));
    }

    #[test]
    fn reviews_have_stable_order_and_strict_roundtrips_without_input_mutation() {
        let c = context(); let opts = options(); let before = (c.clone(), opts.clone());
        let r = appraise(&c, &opts, 256).unwrap(); let mut reverse = opts.clone(); reverse.reverse();
        assert_eq!(r, appraise(&c, &reverse, 256).unwrap()); assert_eq!((c, opts), before);
        let mut value = serde_json::to_value(&r).unwrap();
        assert_eq!(serde_json::from_value::<Appraisal>(value.clone()).unwrap(), r);
        value["actions"]["rest"]["projection"]["future_food"] = serde_json::json!(100);
        assert!(serde_json::from_value::<Appraisal>(value).is_err());
        assert!(serde_json::from_value::<Effect>(serde_json::json!({"kind":"rest","food":100})).is_err());
        assert!(serde_json::from_value::<Effect>(serde_json::json!({"kind":"rest","facts":{"food":100}})).is_err());
        assert!(serde_json::from_value::<Effect>(serde_json::json!({"kind":"forage","facts":{
            "workers":2,"yield_per_worker":4,"accessible_food":620,"future_food":100}})).is_err());
    }
}
