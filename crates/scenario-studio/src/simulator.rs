// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Live interactive dry-run simulator for testing dialogue trees, branching conditions,
//! and world-state mutations inside the browser before publishing.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::{LogicExpr, ScenarioGraph, StateEffect, StateValue};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvailableChoice {
    pub choice_id: String,
    pub label: String,
    pub unlocked: bool,
    pub next_node_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulationStepOutcome {
    pub current_node_id: Option<String>,
    pub speaker: String,
    pub line_text: String,
    pub emitted_events: Vec<String>,
    pub choices: Vec<AvailableChoice>,
}

/// Interactive runtime evaluator for testing a [`ScenarioGraph`] inside Scenario Studio.
#[derive(Clone, Debug)]
pub struct ScenarioSimulator {
    pub state: BTreeMap<String, StateValue>,
    pub visited_nodes: BTreeSet<String>,
    pub current_node_id: Option<String>,
    pub event_log: Vec<String>,
}

impl ScenarioSimulator {
    pub fn start(graph: &ScenarioGraph) -> Self {
        let mut sim = Self {
            state: graph.initial_state.clone(),
            visited_nodes: BTreeSet::new(),
            current_node_id: Some(graph.entry_node_id.clone()),
            event_log: Vec::new(),
        };
        if let Some(node) = graph.find_node(&graph.entry_node_id) {
            sim.visited_nodes.insert(node.node_id.clone());
            for eff in &node.entry_effects {
                sim.apply_effect(eff);
            }
        }
        sim
    }

    pub fn eval_expr(&self, expr: &LogicExpr) -> bool {
        match expr {
            LogicExpr::Always => true,
            LogicExpr::FlagEquals { key, expected } => {
                matches!(self.state.get(key), Some(StateValue::Bool(v)) if v == expected)
            }
            LogicExpr::CounterGte { key, min } => {
                matches!(self.state.get(key), Some(StateValue::Int(v)) if v >= min)
            }
            LogicExpr::TextEquals { key, expected } => {
                matches!(self.state.get(key), Some(StateValue::Text(v)) if v == expected)
            }
            LogicExpr::HasVisitedNode(id) => self.visited_nodes.contains(id),
            LogicExpr::And(parts) => parts.iter().all(|p| self.eval_expr(p)),
            LogicExpr::Or(parts) => parts.iter().any(|p| self.eval_expr(p)),
            LogicExpr::Not(inner) => !self.eval_expr(inner),
        }
    }

    pub fn apply_effect(&mut self, effect: &StateEffect) {
        match effect {
            StateEffect::SetFlag { key, value } => {
                self.state.insert(key.clone(), StateValue::Bool(*value));
            }
            StateEffect::AddCounter { key, delta } => {
                let current = match self.state.get(key) {
                    Some(StateValue::Int(v)) => *v,
                    _ => 0,
                };
                self.state
                    .insert(key.clone(), StateValue::Int(current.saturating_add(*delta)));
            }
            StateEffect::SetText { key, value } => {
                self.state
                    .insert(key.clone(), StateValue::Text(value.clone()));
            }
            StateEffect::ToggleAssetVisibility {
                instance_id,
                visible,
            } => {
                self.event_log
                    .push(format!("asset:{instance_id}:visible={visible}"));
            }
            StateEffect::EmitWorldEvent {
                event_name,
                parcel,
            } => {
                self.event_log.push(format!("{event_name}({parcel})"));
            }
        }
    }

    pub fn current_view(&self, graph: &ScenarioGraph) -> SimulationStepOutcome {
        let Some(node_id) = &self.current_node_id else {
            return SimulationStepOutcome {
                current_node_id: None,
                speaker: "System".to_string(),
                line_text: "Scenario complete. Reset to test another path.".to_string(),
                emitted_events: self.event_log.clone(),
                choices: Vec::new(),
            };
        };

        let Some(node) = graph.find_node(node_id) else {
            return SimulationStepOutcome {
                current_node_id: None,
                speaker: "Error".to_string(),
                line_text: format!("Missing dialogue node '{node_id}'"),
                emitted_events: self.event_log.clone(),
                choices: Vec::new(),
            };
        };

        let speaker = graph
            .actors
            .iter()
            .find(|a| a.actor_id == node.speaker_actor_id)
            .map(|a| a.display_name.clone())
            .unwrap_or_else(|| node.speaker_actor_id.clone());

        let choices = node
            .choices
            .iter()
            .map(|c| AvailableChoice {
                choice_id: c.choice_id.clone(),
                label: c.label.clone(),
                unlocked: self.eval_expr(&c.condition),
                next_node_id: c.next_node_id.clone(),
            })
            .collect();

        SimulationStepOutcome {
            current_node_id: Some(node.node_id.clone()),
            speaker,
            line_text: node.line_text.clone(),
            emitted_events: self.event_log.clone(),
            choices,
        }
    }

    pub fn choose(&mut self, graph: &ScenarioGraph, choice_id: &str) -> SimulationStepOutcome {
        if let Some(cur_id) = self.current_node_id.clone()
            && let Some(node) = graph.find_node(&cur_id)
            && let Some(choice) = node.choices.iter().find(|c| c.choice_id == choice_id)
            && self.eval_expr(&choice.condition)
        {
            for eff in &choice.effects {
                self.apply_effect(eff);
            }
            self.current_node_id = choice.next_node_id.clone();
            if let Some(next_id) = &self.current_node_id
                && let Some(next_node) = graph.find_node(next_id)
            {
                self.visited_nodes.insert(next_node.node_id.clone());
                for eff in &next_node.entry_effects {
                    self.apply_effect(eff);
                }
            }
        }
        self.current_view(graph)
    }

    /// Fires matching `OnPick3dEntity` triggers when the user selects a placed Characterized Form or bound actor.
    pub fn fire_pick_3d_entity(
        &mut self,
        graph: &ScenarioGraph,
        entity_id_or_label: &str,
    ) -> Option<SimulationStepOutcome> {
        let target_norm = entity_id_or_label.trim();
        if target_norm.is_empty() {
            return None;
        }
        let matching = graph.triggers.iter().find(|trig| {
            let matches_kind = match &trig.kind {
                crate::model::TriggerKind::OnPick3dEntity { instance_id } => {
                    instance_id.eq_ignore_ascii_case(target_norm)
                        || target_norm
                            .to_ascii_lowercase()
                            .contains(&instance_id.to_ascii_lowercase())
                }
                _ => false,
            };
            matches_kind && self.eval_expr(&trig.condition)
        })?;

        for eff in &matching.effects {
            self.apply_effect(eff);
        }
        if let Some(start_node) = &matching.start_dialogue_node {
            self.current_node_id = Some(start_node.clone());
            if let Some(node) = graph.find_node(start_node) {
                self.visited_nodes.insert(node.node_id.clone());
                for eff in &node.entry_effects {
                    self.apply_effect(eff);
                }
            }
            Some(self.current_view(graph))
        } else {
            Some(self.current_view(graph))
        }
    }

    /// Fires matching `OnProximity` triggers when the camera enters an entity's radius.
    pub fn fire_proximity(
        &mut self,
        graph: &ScenarioGraph,
        entity_id: &str,
        distance_m: f32,
    ) -> Option<SimulationStepOutcome> {
        let matching = graph.triggers.iter().find(|trig| {
            let matches_kind = match &trig.kind {
                crate::model::TriggerKind::OnProximity {
                    instance_id,
                    radius_m_x10,
                } => {
                    instance_id.eq_ignore_ascii_case(entity_id)
                        && distance_m <= (*radius_m_x10 as f32) * 0.1
                }
                _ => false,
            };
            matches_kind && self.eval_expr(&trig.condition)
        })?;
        for eff in &matching.effects {
            self.apply_effect(eff);
        }
        if let Some(start_node) = &matching.start_dialogue_node {
            self.current_node_id = Some(start_node.clone());
            if let Some(node) = graph.find_node(start_node) {
                self.visited_nodes.insert(node.node_id.clone());
                for eff in &node.entry_effects {
                    self.apply_effect(eff);
                }
            }
        }
        Some(self.current_view(graph))
    }

    /// Fires matching `OnEnterPlace` triggers when entering a Place manifold.
    pub fn fire_enter_place(&mut self, graph: &ScenarioGraph) -> Option<SimulationStepOutcome> {
        let matching = graph.triggers.iter().find(|trig| {
            matches!(trig.kind, crate::model::TriggerKind::OnEnterPlace)
                && self.eval_expr(&trig.condition)
        })?;
        for eff in &matching.effects {
            self.apply_effect(eff);
        }
        if let Some(start_node) = &matching.start_dialogue_node {
            self.current_node_id = Some(start_node.clone());
            if let Some(node) = graph.find_node(start_node) {
                self.visited_nodes.insert(node.node_id.clone());
                for eff in &node.entry_effects {
                    self.apply_effect(eff);
                }
            }
        }
        Some(self.current_view(graph))
    }
}
