//! Household invitations and maintenance retain named consent, finite goods and labor.
pub mod admissions;
pub mod guest_housing;
pub mod handover;
pub mod office;
pub mod seizure;
pub mod toolwork;
use serde_json::Value;
pub fn run_stage(world: &mut Value, stage: &str, day: i64) -> Result<(), String> {
    if stage == "reform_office_handover" {
        return handover::advance(world, day);
    }
    if stage == "reform_office_seizure" {
        return seizure::advance(world, day);
    }
    if stage == "crop_work" {
        admissions::advance(world, day)?;
        toolwork::advance(world, day)?;
    }
    Ok(())
}

pub mod validation;
pub use validation::validate;

fn reconcile_government(world: &mut Value, day: i64) -> Result<(), String> {
    crate::government::reconcile(world, day)
}

pub mod jobs;
