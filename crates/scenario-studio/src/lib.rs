// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Scenario Design, Dialogue Creation, and Branching Environment Logic Studio.
//!
//! Enables creators to design interactive stories, civics scenarios, and guided 3D
//! experiences attached to a Place manifold:
//! - Actors bound to placed 3D semantic entities (`actor.bound_instance_id`)
//! - Typed world-state variables (`Bool`, `Int`, `Text`)
//! - Branching Dialogue Nodes & Choices with composable `LogicExpr` visibility guards
//! - Environment Triggers (`OnEnterPlace`, `OnPick3dEntity`, `OnProximity`, `OnStateCondition`)
//! - Live interactive dry-run simulator (`ScenarioSimulator`)
//! - Graph validator (`validate_scenario`) + dual compilers to **VibeScript (`.vibe`)** & **N3 Logic (`.n3`)**

pub mod compiler;
pub mod model;
pub mod simulator;

pub use compiler::{
    ScenarioExportBundle, compile_to_n3, compile_to_vibescript, load_scenario_from_place,
    save_scenario_to_place,
};
pub use model::{
    DialogueChoice, DialogueNode, EnvironmentTrigger, LogicExpr, ScenarioActor, ScenarioGraph,
    ScenarioIssue, StateEffect, StateValue, TriggerKind, starter_civics_scenario,
    validate_scenario,
};
pub use simulator::{AvailableChoice, ScenarioSimulator, SimulationStepOutcome};
