//! A bounded forecast, not permission to work or a source of food.
//!
//! The caller supplies a current local observation, real household meal demand
//! and capable forager capacity. Other households' possible withdrawals are
//! deducted before ours. No other household's carried food, crop yield, tool or
//! labor promise enters this budget. World adapters must establish those inputs
//! and execution must still recheck its ordinary authority and resource rules.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub day: i64,
    pub observed_day: i64,
    /// Actual owned food BEFORE today's meal, not the post-meal planning copy
    /// that frontier choice passes to its existing urgency filter.
    pub carried_food: i64,
    pub underfed_days: i64,
    pub fatigue: i64,
    /// Today, tomorrow, and the following day. Include known imminent births;
    /// do not improve a forecast by assuming somebody will die or disappear.
    pub meal_demand: [i64; 3],
    pub habitat_food: i64,
    pub habitat_capacity: i64,
    pub habitat_renewal: i64,
    pub own_foraging_capacity: i64,
    /// Remaining possible withdrawals today, then upper bounds on each future
    /// day. Today's already completed withdrawals are already in habitat_food.
    pub other_withdrawals: [i64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    Investment,
    Rest,
    Forage,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meal {
    pub day: i64,
    pub activity: Activity,
    pub opening_food: i64,
    pub needed: i64,
    pub consumed: i64,
    pub closing_food: i64,
    pub underfed_days: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Forecast {
    pub recovery_day: i64,
    pub mandatory_rests: u8,
    pub projected_gather: i64,
    pub habitat_before_gather: i64,
    pub habitat_after_gather: i64,
    pub meals: Vec<Meal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    InvalidInput,
    StaleObservation,
    Fatigued,
    NoForagers,
    UnderfedBeforeRecovery { day_offset: u8 },
    RecoveryMealUnavailable,
    ArithmeticOverflow,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid_food_budget",
            Self::StaleObservation => "stale_local_food_observation",
            Self::Fatigued => "investment_worker_fatigued",
            Self::NoForagers => "no_local_food_recovery_crew",
            Self::UnderfedBeforeRecovery { .. } => "underfed_before_food_recovery",
            Self::RecoveryMealUnavailable => "local_food_recovery_insufficient",
            Self::ArithmeticOverflow => "food_budget_overflow",
        }
    }
}

fn meal(
    day: i64,
    offset: u8,
    activity: Activity,
    demand: i64,
    food: &mut i64,
    hunger: &mut i64,
) -> Result<Meal, Refusal> {
    let opening = *food;
    let consumed = opening.min(demand);
    *food -= consumed;
    *hunger = if consumed == demand {
        0
    } else {
        hunger.checked_add(1).ok_or(Refusal::ArithmeticOverflow)?
    };
    // Matches frontier consume_meal: the third consecutive short meal can kill
    // a resident before the proposed non-food work happens.
    if *hunger >= 3 {
        return Err(Refusal::UnderfedBeforeRecovery { day_offset: offset });
    }
    Ok(Meal {
        day,
        activity,
        opening_food: opening,
        needed: demand,
        consumed,
        closing_food: *food,
        underfed_days: *hunger,
    })
}

/// Consider one existing +1-fatigue investment and the earliest legal return to
/// foraging. Current farm preparation/sowing/tending and frontier building have
/// that cost. At fatigue six, exactly one ordinary -2 rest is needed first.
/// The forecast ends at the first full recovery meal, at most two days ahead.
/// A success is conditional on the observed resource/crew bounds; it reserves
/// nothing, does not guarantee another resident's future decisions, and does
/// not claim that the eventual crop will be productive or sufficient.
pub fn forecast(input: &Input) -> Result<Forecast, Refusal> {
    if input.day < 0
        || input.observed_day < 0
        || input.carried_food < 0
        || input.underfed_days < 0
        || input.fatigue < 0
        || input.habitat_food < 0
        || input.habitat_capacity < input.habitat_food
        || input.habitat_renewal < 0
        || input.own_foraging_capacity < 0
        || input.other_withdrawals.iter().any(|n| *n < 0)
        || input.meal_demand.iter().any(|n| *n <= 0)
        || input.meal_demand.windows(2).any(|w| w[1] < w[0])
    {
        return Err(Refusal::InvalidInput);
    }
    if input.observed_day != input.day {
        return Err(Refusal::StaleObservation);
    }
    if input.fatigue >= 6 {
        return Err(Refusal::Fatigued);
    }
    if input.own_foraging_capacity == 0 {
        return Err(Refusal::NoForagers);
    }
    let rests = u8::from(input.fatigue + 1 == 6);
    let recovery_offset = 1 + rests;
    let recovery_day = input
        .day
        .checked_add(i64::from(recovery_offset))
        .ok_or(Refusal::ArithmeticOverflow)?;
    let mut food = input.carried_food;
    let mut hunger = input.underfed_days;
    let mut meals = vec![meal(
        input.day,
        0,
        Activity::Investment,
        input.meal_demand[0],
        &mut food,
        &mut hunger,
    )?];
    let mut habitat = (input.habitat_food - input.other_withdrawals[0]).max(0);
    for offset in 1..=recovery_offset {
        // Add only the empty capacity. This remains exact even near i64::MAX.
        habitat += input.habitat_renewal.min(input.habitat_capacity - habitat);
        habitat = (habitat - input.other_withdrawals[offset as usize]).max(0);
        if offset == recovery_offset {
            let gathered = input.own_foraging_capacity.min(habitat);
            if gathered == 0 {
                return Err(Refusal::RecoveryMealUnavailable);
            }
            food = food.checked_add(gathered).ok_or(Refusal::ArithmeticOverflow)?;
            meals.push(meal(
                recovery_day,
                offset,
                Activity::Forage,
                input.meal_demand[offset as usize],
                &mut food,
                &mut hunger,
            )?);
            if hunger != 0 {
                return Err(Refusal::RecoveryMealUnavailable);
            }
            return Ok(Forecast {
                recovery_day,
                mandatory_rests: rests,
                projected_gather: gathered,
                habitat_before_gather: habitat,
                habitat_after_gather: habitat - gathered,
                meals,
            });
        }
        meals.push(meal(
            input.day + i64::from(offset),
            offset,
            Activity::Rest,
            input.meal_demand[offset as usize],
            &mut food,
            &mut hunger,
        )?);
    }
    unreachable!("the bounded recovery day always returns")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camp() -> Input {
        Input {
            day: 101,
            observed_day: 101,
            carried_food: 0,
            underfed_days: 1,
            fatigue: 4,
            meal_demand: [6; 3],
            habitat_food: 40,
            habitat_capacity: 40,
            habitat_renewal: 8,
            own_foraging_capacity: 8,
            other_withdrawals: [0; 3],
        }
    }

    #[test]
    fn thin_reserves_can_recover_before_a_third_short_meal() {
        let plan = forecast(&camp()).unwrap();
        assert_eq!(plan.recovery_day, 102);
        assert_eq!(plan.mandatory_rests, 0);
        assert_eq!(plan.projected_gather, 8);
        assert_eq!(plan.habitat_after_gather, 32);
        assert_eq!(plan.meals[0].consumed, 0);
        assert_eq!(plan.meals[0].underfed_days, 2);
        assert_eq!(plan.meals[1].consumed, 6);
        assert_eq!(plan.meals[1].closing_food, 2);
        assert_eq!(plan.meals[1].underfed_days, 0);
    }

    #[test]
    fn mandatory_rest_cannot_be_financed_with_food_gathered_later() {
        let mut input = camp();
        input.fatigue = 5;
        assert_eq!(forecast(&input), Err(Refusal::UnderfedBeforeRecovery { day_offset: 1 }));
    }

    #[test]
    fn actual_carried_food_pays_today_and_resets_existing_underfeeding() {
        let mut input = camp();
        input.underfed_days = 2;
        input.fatigue = 5;
        input.carried_food = 6;
        let plan = forecast(&input).unwrap();
        assert_eq!(plan.meals[0].opening_food, 6);
        assert_eq!(plan.meals[0].closing_food, 0);
        assert_eq!(plan.meals[0].underfed_days, 0);
        assert_eq!(plan.meals[1].underfed_days, 1);
        assert_eq!(plan.meals[2].underfed_days, 0);
    }

    #[test]
    fn a_fed_history_allows_one_rest_then_a_real_full_meal() {
        let mut input = camp();
        input.underfed_days = 0;
        input.fatigue = 5;
        let plan = forecast(&input).unwrap();
        assert_eq!(plan.recovery_day, 103);
        assert_eq!(plan.mandatory_rests, 1);
        assert_eq!(plan.meals.len(), 3);
        assert_eq!(plan.meals[1].activity, Activity::Rest);
        assert_eq!(plan.meals[1].underfed_days, 2);
        assert_eq!(plan.meals[2].underfed_days, 0);
    }

    #[test]
    fn depleted_habitat_cannot_supply_a_workers_nominal_yield() {
        let mut input = camp();
        input.habitat_food = 0;
        input.habitat_renewal = 2;
        assert_eq!(forecast(&input), Err(Refusal::UnderfedBeforeRecovery { day_offset: 1 }));
        input.underfed_days = 0;
        assert_eq!(forecast(&input), Err(Refusal::RecoveryMealUnavailable));
    }

    #[test]
    fn competitors_are_deducted_before_counting_our_recovery_food() {
        let mut input = camp();
        input.underfed_days = 0;
        input.habitat_food = 16;
        input.habitat_capacity = 24;
        input.habitat_renewal = 4;
        input.other_withdrawals = [8; 3];
        assert_eq!(forecast(&input), Err(Refusal::RecoveryMealUnavailable));
        input.habitat_food = 24;
        let plan = forecast(&input).unwrap();
        assert_eq!(plan.habitat_before_gather, 12);
        assert_eq!(plan.projected_gather, 8);
        assert_eq!(plan.habitat_after_gather, 4);
    }

    #[test]
    fn upcoming_mouths_increase_demand_without_creating_workers() {
        let mut input = camp();
        input.meal_demand = [6, 9, 9];
        assert_eq!(forecast(&input), Err(Refusal::UnderfedBeforeRecovery { day_offset: 1 }));
        input.meal_demand = [6, 8, 8];
        assert_eq!(forecast(&input).unwrap().meals[1].consumed, 8);
        input.meal_demand = [6, 4, 4];
        assert_eq!(forecast(&input), Err(Refusal::InvalidInput));
    }

    #[test]
    fn stale_and_future_observations_never_finance_investment() {
        for observed in [100, 102] {
            let mut input = camp();
            input.observed_day = observed;
            assert_eq!(forecast(&input), Err(Refusal::StaleObservation));
        }
    }

    #[test]
    fn invalid_stock_missing_workers_and_fatigue_are_explicit() {
        let mut input = camp();
        input.habitat_food = input.habitat_capacity + 1;
        assert_eq!(forecast(&input), Err(Refusal::InvalidInput));
        input = camp();
        input.own_foraging_capacity = 0;
        assert_eq!(forecast(&input), Err(Refusal::NoForagers));
        input = camp();
        input.fatigue = 6;
        assert_eq!(forecast(&input), Err(Refusal::Fatigued));
    }

    #[test]
    fn renewal_respects_capacity_at_the_integer_boundary() {
        let mut input = camp();
        input.habitat_food = i64::MAX - 2;
        input.habitat_capacity = i64::MAX;
        input.habitat_renewal = i64::MAX;
        assert_eq!(forecast(&input).unwrap().habitat_before_gather, i64::MAX);
        input.day = i64::MAX;
        input.observed_day = i64::MAX;
        assert_eq!(forecast(&input), Err(Refusal::ArithmeticOverflow));
    }
}
