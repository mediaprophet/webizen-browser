// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Scenario Design, Dialogue Creation, and Branching Environment Logic Studio.
//!
//! Enables creators to author interactive Weaves, civics scenarios, and guided Spatial Lens
//! experiences attached to a Characterized Place manifold:
//! - Actors bound to placed Characterized Form entities (`actor.bound_instance_id`)
//! - Typed world-state variables (`Bool`, `Int`, `Text`)
//! - Branching Dialogue Nodes & Choices with composable `LogicExpr` visibility guards
//! - Environment Triggers (`OnEnterPlace`, `OnPick3dEntity`, `OnProximity`, `OnStateCondition`)
//! - v1.9 Instructive Direction ("Puppeteer") envelopes, addressable structural cohorts, and
//!   fail-closed `M0-M3` + `PC-PAYDOWN-1.0` + Harding `< 3 Hz` scenario maturity headers
//! - Live interactive dry-run simulator (`ScenarioSimulator`)
//! - Graph validator (`validate_scenario`) + dual compilers to **VibeScript (`.vibe`)** & **N3 Logic (`.n3`)**

pub mod compiler;
pub mod instructive_direction;
#[cfg(test)]
mod instructive_direction_tests;
pub mod model;
pub mod simulator;

pub use compiler::{
    ScenarioExportBundle, compile_to_n3, compile_to_vibescript, load_scenario_from_place,
    save_scenario_to_place,
};
pub use instructive_direction::{
    COHORT_FLAG_ACOUSTIC_EMITTER, COHORT_FLAG_THERMAL_ACTIVE, COHORT_FLAG_WIND_COUPLED,
    COHORT_TARGET_ALL, CohortTargetSpec, DirectionEnvelopeMode, HARDING_MAX_FLASH_RATE_HZ,
    InstructiveDirectionError, InstructiveDirectionSpec, NS_QDB, NS_QHMC, NS_QREL, NS_VIBE,
    NS_WEBIZEN, NS_XSD, SERENE_HOSPITALITY_DEFAULT_ID, ScenarioMaturityHeader,
    ScenarioMaturityTier, ScenarioPcPaydownPolicy, validate_pulse_trigger_cadence,
};
pub use model::{
    DialogueChoice, DialogueNode, EnvironmentTrigger, LogicExpr, ScenarioActor, ScenarioGraph,
    ScenarioIssue, StateEffect, StateValue, TriggerKind, starter_civics_scenario,
    validate_scenario,
};
pub use simulator::{AvailableChoice, ScenarioSimulator, SimulationStepOutcome};
