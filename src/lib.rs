#[cfg(test)]
extern crate self as teros_simulation;

pub mod economy;
pub mod industry;
mod textiles;
pub mod capabilities;
pub mod geography;
pub mod history;
pub mod residents;
pub mod resident_races;
pub mod scheduler;
pub mod util;

pub const DAY: i64 = 86_400;
pub type Result<T> = std::result::Result<T, String>;
pub mod actions;
pub mod chronicle;
pub mod codec;
pub mod conflict;
pub mod environment;
pub mod replay;

pub mod households;

pub mod government;

pub mod embodiment;

pub mod profiling;

pub mod capacity;

pub mod workload;

pub mod decision_inspection;

pub mod event_inspection;

pub mod inspection_session;

pub mod validation_profile;

pub mod validation_reuse;

pub mod snapshot_storage;
pub mod native_document;
pub mod projection;
pub mod heritage;
pub(crate) mod materials;

pub mod infestations;
pub mod campaign;

pub mod live_zones;
