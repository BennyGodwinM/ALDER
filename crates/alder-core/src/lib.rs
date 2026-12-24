//! ALDER core (Airframe Loads, Design Envelopes and Reporting).
//!
//! ALDER orchestrates existing open-source tools and AVIDES/StokesFOAM results into consistent,
//! traceable structural loads. It is not a solver. The data contract lives in `contract` (M0).

pub mod appendix_a;
pub mod atmosphere;
pub mod basis;
pub mod boxjoint;
pub mod cabin;
pub mod cancel;
pub mod contract;
pub mod controls;
pub mod empennage;
pub mod engine;
pub mod engine_failure;
pub mod flaps;
pub mod flight_effects;
pub mod fuel;
pub mod fusebox;
pub mod fuselage;
pub mod gear_drop;
pub mod gear_dyn;
pub mod ground;
pub mod ground23;
pub mod ground25;
pub mod ground_airframe;
pub mod gust25;
pub mod gustdyn;
pub mod gustlat;
pub mod gustnacelle;
pub mod highlift;
pub mod hinge;
pub mod import;
pub mod input;
pub mod jssg;
pub mod loading;
pub mod manifest;
pub mod massprops;
pub mod milspec;
pub mod milspec_barricade;
pub mod milspec_bumper;
pub mod milspec_cg;
pub mod milspec_check;
pub mod milspec_crack;
pub mod milspec_deck;
pub mod milspec_divergence;
pub mod milspec_drop;
pub mod milspec_fatigue;
pub mod milspec_field;
pub mod milspec_flight;
pub mod milspec_flutter;
pub mod milspec_gear;
pub mod milspec_general;
pub mod milspec_ground;
pub mod milspec_gust;
pub mod milspec_hoist;
pub mod milspec_hook;
pub mod milspec_landing;
pub mod milspec_misc;
pub mod milspec_multivariate;
pub mod milspec_oei;
pub mod milspec_pitch;
pub mod milspec_retract;
pub mod milspec_ski;
pub mod milspec_spin;
pub mod milspec_stores;
pub mod milspec_supp;
pub mod milspec_test;
pub mod milspec_translate;
pub mod milspec_vibro;
pub mod pitch;
pub mod plot;
pub mod residual;
pub mod rolling;
pub mod span_load;
pub mod special;
pub mod speeds;
pub mod tail;
pub mod tail25;
pub mod tailbox;
pub mod tiedown;
pub mod truss;
pub mod turbulence;
pub mod units;
pub mod update;
pub mod verification;
pub mod vn;
pub mod vn25;
pub mod vn_user;
pub mod water;
pub mod wing;
pub mod wingbox;
pub mod yaw;

/// The crate version, single source of truth for the CLI and the run manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_semver() {
        let parts: Vec<&str> = super::VERSION.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.parse::<u32>().is_ok()));
    }
}
