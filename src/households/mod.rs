//! Household invitations and maintenance retain named consent, finite goods and labor.
pub mod admissions;
pub mod toolwork;
use serde_json::Value;
pub fn run_stage(world: &mut Value, stage: &str, day: i64) -> Result<(), String> {
    if stage == "crop_work" {
        admissions::advance(world, day)?;
        toolwork::advance(world, day)?;
    }
    Ok(())
}

pub mod validation;
pub use validation::validate;
