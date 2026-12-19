//! A small, read-only handshake for standalone clients. No world loading or Git access.
use serde_json::{json, Value};

pub fn report() -> Value {
    json!({
        "kind": "teros_simulation_capabilities",
        "format_version": 1,
        "package_version": env!("CARGO_PKG_VERSION"),
        "build": {
            "source_fingerprint_version": 1,
            "source_sha256": env!("TEROS_SOURCE_SHA256"),
            "source_file_count": env!("TEROS_SOURCE_FILES").parse::<usize>().unwrap(),
            "profile": env!("TEROS_BUILD_PROFILE"),
            "target": env!("TEROS_BUILD_TARGET"),
            "rustc": env!("TEROS_BUILD_RUSTC")
        },
        "commands": ["daemon","construction-export","generate", "advance", "step", "validate", "inspect", "inspect-session", "benchmark", "probe", "capabilities"],
        "world_export": {"kind": "teros_setting_export", "format_version": 1},
        "protocols": {"campaign_daemon":1,"live_encounters":1,"live_observation_cache":1,"telemetry":1,"periodic_checkpoints":1,"checkpoint_retention":1,"terminal_checkpoint_publication":1,"cycle_profiling":1,"workload_inspection":1,"decision_inspection":1,"event_inspection":1,"inspection_session":1,"benchmark_workload":1,"stage_profiling":1,"function_profiling":1,"function_callers":1,"validation_profiling":1,"atlas_capacity":1,"cooperative_founding":1,"social_friction":1,"household_planning":1,"recovery_planning":1,"food_aid":1,"food_requests":1,"store_food_responses":1},
        "inspection_session": {"format_version":1,"transport":"json_lines_stdio","max_request_bytes":crate::inspection_session::MAX_REQUEST_BYTES,"operations":["summary","workload","decision","event","reload","close"],"snapshot_semantics":"immutable_until_successful_reload"},
        "execution": {"standalone_rust": true, "persisted_partial_day_resume": true},
        "optional_features": ["civic_contacts_v1", "living_v1", "living_v2", "living_v3", "community_history_v1", "physical_settlement_v1", "persistent_settlements_v1", "settlement_materials_v1", "monster_infestations_v1", "watershed_v1", "learned_values_v2", "social_learning_v1", "value_salience_v1",
            "upbringing_v1", "cultural_backgrounds_v1", "latent_magic_v1", "established_catchments_v1", "cooperative_founding_v1", "cofounding_v4", "frontier_farming_v1", "household_planning_v1", "recovery_planning_v1", "household_food_aid_v1","household_food_requests_v1","settlement_food_responses_v1", "neighbors_v1", "atlas_capacity_v1"],
        "food_aid":{"model":crate::residents::food_aid::MODEL,"required_parameters":crate::residents::food_aid::policy::OPTION_KEYS,"defaults_selected":false,"completed_boundary_activation":true},
        "store_food_responses":{"model":crate::residents::food_aid::stores::policy::MODEL,"requires":["household_food_aid_v1","household_food_requests_v1"],"defaults_selected":false,"completed_boundary_activation":true},
        "food_requests":{"model":crate::residents::food_aid::requests::policy::MODEL,"required_parameters":crate::residents::food_aid::requests::policy::OPTION_KEYS,"requires":"household_food_aid_v1","defaults_selected":false,"completed_boundary_activation":true},
        "magic": {"latent_potential": true, "awakening": false, "spell_casting": false},
        "compatibility": {"validate_each_world": true, "all_godot_exports_supported": false}
    })
}
