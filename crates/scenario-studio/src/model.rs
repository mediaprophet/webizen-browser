// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Core scenario graph data model: actors, world-state variables, dialogue trees,
//! composable logic expressions, environment triggers, and graph validation.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::instructive_direction::{
    COHORT_TARGET_ALL, CohortTargetSpec, InstructiveDirectionSpec, ScenarioMaturityHeader,
    validate_pulse_trigger_cadence,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StateValue {
    Bool(bool),
    Int(i64),
    Text(String),
}

/// Composable condition expression evaluated against live scenario world state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogicExpr {
    Always,
    FlagEquals { key: String, expected: bool },
    CounterGte { key: String, min: i64 },
    TextEquals { key: String, expected: String },
    HasVisitedNode(String),
    And(Vec<LogicExpr>),
    Or(Vec<LogicExpr>),
    Not(Box<LogicExpr>),
}

/// World-state mutation or environment action triggered by a choice or trigger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StateEffect {
    SetFlag { key: String, value: bool },
    AddCounter { key: String, delta: i64 },
    SetText { key: String, value: String },
    ToggleAssetVisibility { instance_id: String, visible: bool },
    EmitWorldEvent {
        event_name: String,
        #[serde(alias = "payload")]
        parcel: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioActor {
    pub actor_id: String,
    pub display_name: String,
    pub role: String,
    /// Optional placed Characterized Form instance ID in the active Place manifold.
    pub bound_instance_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogueChoice {
    pub choice_id: String,
    pub label: String,
    pub condition: LogicExpr,
    pub effects: Vec<StateEffect>,
    pub next_node_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogueNode {
    pub node_id: String,
    pub speaker_actor_id: String,
    pub line_text: String,
    pub tone: String,
    pub entry_effects: Vec<StateEffect>,
    pub choices: Vec<DialogueChoice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerKind {
    OnEnterPlace,
    OnPick3dEntity { instance_id: String },
    OnProximity { instance_id: String, radius_m_x10: u32 },
    OnStateCondition,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvironmentTrigger {
    pub trigger_id: String,
    pub kind: TriggerKind,
    pub condition: LogicExpr,
    pub start_dialogue_node: Option<String>,
    pub effects: Vec<StateEffect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScenarioGraph {
    pub scenario_id: String,
    pub title: String,
    pub place_uri: String,
    pub entry_node_id: String,
    pub initial_state: BTreeMap<String, StateValue>,
    pub actors: Vec<ScenarioActor>,
    pub nodes: Vec<DialogueNode>,
    pub triggers: Vec<EnvironmentTrigger>,
    #[serde(default)]
    pub maturity_header: ScenarioMaturityHeader,
    #[serde(default)]
    pub cohort_targets: Vec<CohortTargetSpec>,
    #[serde(default)]
    pub instructive_directions: Vec<InstructiveDirectionSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioIssue {
    pub severity: String,
    pub message: String,
}

impl ScenarioGraph {
    pub fn find_node(&self, node_id: &str) -> Option<&DialogueNode> {
        self.nodes.iter().find(|n| n.node_id == node_id)
    }

    pub fn add_node(&mut self, node: DialogueNode) {
        if let Some(existing) = self.nodes.iter_mut().find(|n| n.node_id == node.node_id) {
            *existing = node;
        } else {
            self.nodes.push(node);
        }
    }

    pub fn add_choice_to_node(&mut self, node_id: &str, choice: DialogueChoice) -> bool {
        if let Some(node) = self.nodes.iter_mut().find(|n| n.node_id == node_id) {
            node.choices.push(choice);
            true
        } else {
            false
        }
    }

    pub fn upsert_actor(&mut self, actor: ScenarioActor) {
        if let Some(existing) = self.actors.iter_mut().find(|a| a.actor_id == actor.actor_id) {
            *existing = actor;
        } else {
            self.actors.push(actor);
        }
    }

    pub fn remove_actor(&mut self, actor_id: &str) -> bool {
        let before = self.actors.len();
        self.actors.retain(|a| a.actor_id != actor_id);
        self.actors.len() != before
    }

    pub fn remove_node(&mut self, node_id: &str) -> bool {
        let before = self.nodes.len();
        self.nodes.retain(|n| n.node_id != node_id);
        self.nodes.len() != before
    }

    pub fn remove_choice(&mut self, node_id: &str, choice_id: &str) -> bool {
        if let Some(node) = self.nodes.iter_mut().find(|n| n.node_id == node_id) {
            let before = node.choices.len();
            node.choices.retain(|c| c.choice_id != choice_id);
            node.choices.len() != before
        } else {
            false
        }
    }

    pub fn upsert_trigger(&mut self, trigger: EnvironmentTrigger) {
        if let Some(existing) = self
            .triggers
            .iter_mut()
            .find(|t| t.trigger_id == trigger.trigger_id)
        {
            *existing = trigger;
        } else {
            self.triggers.push(trigger);
        }
    }

    pub fn remove_trigger(&mut self, trigger_id: &str) -> bool {
        let before = self.triggers.len();
        self.triggers.retain(|t| t.trigger_id != trigger_id);
        self.triggers.len() != before
    }

    pub fn upsert_cohort_target(&mut self, cohort: CohortTargetSpec) {
        if let Some(existing) = self
            .cohort_targets
            .iter_mut()
            .find(|c| c.cohort_id == cohort.cohort_id)
        {
            *existing = cohort;
        } else {
            self.cohort_targets.push(cohort);
        }
    }

    pub fn upsert_instructive_direction(&mut self, direction: InstructiveDirectionSpec) {
        if let Some(existing) = self
            .instructive_directions
            .iter_mut()
            .find(|d| d.direction_id == direction.direction_id)
        {
            *existing = direction;
        } else {
            self.instructive_directions.push(direction);
        }
    }
}

/// Validates dialogue links, actor bindings, trigger targets, v1.9 maturity/Harding
/// safety headers, cohorts, and instructive directions before compiling or publishing.
pub fn validate_scenario(graph: &ScenarioGraph) -> Vec<ScenarioIssue> {
    let mut issues = Vec::new();
    let node_ids: BTreeSet<&str> = graph.nodes.iter().map(|n| n.node_id.as_str()).collect();
    let actor_ids: BTreeSet<&str> = graph.actors.iter().map(|a| a.actor_id.as_str()).collect();
    let cohort_ids: BTreeSet<u32> = graph.cohort_targets.iter().map(|c| c.cohort_id).collect();

    if !node_ids.contains(graph.entry_node_id.as_str()) {
        issues.push(ScenarioIssue {
            severity: "error".to_string(),
            message: format!("Entry node '{}' does not exist", graph.entry_node_id),
        });
    }

    if let Err(err) = graph.maturity_header.validate() {
        issues.push(ScenarioIssue {
            severity: "error".to_string(),
            message: format!("Maturity/hospitality header invalid: {err}"),
        });
    }

    for cohort in &graph.cohort_targets {
        if let Err(err) = cohort.validate() {
            issues.push(ScenarioIssue {
                severity: "error".to_string(),
                message: format!("Cohort {} invalid: {err}", cohort.cohort_id),
            });
        }
    }

    for dir in &graph.instructive_directions {
        if let Err(err) = dir.validate() {
            issues.push(ScenarioIssue {
                severity: "error".to_string(),
                message: format!("Instructive direction '{}' invalid: {err}", dir.direction_id),
            });
        }
        if dir.target_cohort_id != COHORT_TARGET_ALL
            && !cohort_ids.is_empty()
            && !cohort_ids.contains(&dir.target_cohort_id)
        {
            issues.push(ScenarioIssue {
                severity: "warning".to_string(),
                message: format!(
                    "Instructive direction '{}' targets undeclared cohort {}",
                    dir.direction_id, dir.target_cohort_id
                ),
            });
        }
    }

    if let Err(err) = validate_pulse_trigger_cadence(&graph.instructive_directions) {
        issues.push(ScenarioIssue {
            severity: "error".to_string(),
            message: format!("Pulse trigger cadence invalid: {err}"),
        });
    }

    for node in &graph.nodes {
        if !actor_ids.contains(node.speaker_actor_id.as_str()) {
            issues.push(ScenarioIssue {
                severity: "warning".to_string(),
                message: format!(
                    "Node '{}' references unknown speaker '{}'",
                    node.node_id, node.speaker_actor_id
                ),
            });
        }
        for choice in &node.choices {
            if let Some(next) = &choice.next_node_id
                && !node_ids.contains(next.as_str())
            {
                issues.push(ScenarioIssue {
                    severity: "error".to_string(),
                    message: format!(
                        "Choice '{}' in node '{}' points to missing node '{}'",
                        choice.choice_id, node.node_id, next
                    ),
                });
            }
        }
    }

    for trig in &graph.triggers {
        if let Some(target) = &trig.start_dialogue_node
            && !node_ids.contains(target.as_str())
        {
            issues.push(ScenarioIssue {
                severity: "error".to_string(),
                message: format!(
                    "Trigger '{}' points to missing dialogue node '{}'",
                    trig.trigger_id, target
                ),
            });
        }
    }

    issues
}

/// Builds a rich starter interactive civics & ecology scenario ready for immediate editing and dry-run.
pub fn starter_civics_scenario(place_uri: &str) -> ScenarioGraph {
    let mut initial_state = BTreeMap::new();
    initial_state.insert("inspected_flora".to_string(), StateValue::Bool(false));
    initial_state.insert("community_trust".to_string(), StateValue::Int(1));

    ScenarioGraph {
        scenario_id: "commons-stewardship-intro".to_string(),
        title: "Commons Stewardship Walkthrough".to_string(),
        place_uri: place_uri.to_string(),
        entry_node_id: "welcome".to_string(),
        initial_state,
        actors: vec![
            ScenarioActor {
                actor_id: "steward".to_string(),
                display_name: "Place Steward".to_string(),
                role: "Community Guide".to_string(),
                bound_instance_id: None,
            },
            ScenarioActor {
                actor_id: "ecologist".to_string(),
                display_name: "Local Ecologist".to_string(),
                role: "Biosphere Advisor".to_string(),
                bound_instance_id: None,
            },
        ],
        nodes: vec![
            DialogueNode {
                node_id: "welcome".to_string(),
                speaker_actor_id: "steward".to_string(),
                line_text: "Welcome to the local commons! Would you like to survey the native flora or review the community pavilion plan?".to_string(),
                tone: "welcoming".to_string(),
                entry_effects: vec![],
                choices: vec![
                    DialogueChoice {
                        choice_id: "go-flora".to_string(),
                        label: "Survey the native flora first".to_string(),
                        condition: LogicExpr::Always,
                        effects: vec![
                            StateEffect::SetFlag {
                                key: "inspected_flora".to_string(),
                                value: true,
                            },
                            StateEffect::AddCounter {
                                key: "community_trust".to_string(),
                                delta: 1,
                            },
                        ],
                        next_node_id: Some("flora-survey".to_string()),
                    },
                    DialogueChoice {
                        choice_id: "go-pavilion".to_string(),
                        label: "Inspect the pavilion proposal".to_string(),
                        condition: LogicExpr::Always,
                        effects: vec![],
                        next_node_id: Some("pavilion-review".to_string()),
                    },
                ],
            },
            DialogueNode {
                node_id: "flora-survey".to_string(),
                speaker_actor_id: "ecologist".to_string(),
                line_text: "Notice how the Acacia and understory species anchor the soil. Recording this unlocks an ecological siting option at the pavilion.".to_string(),
                tone: "informative".to_string(),
                entry_effects: vec![StateEffect::EmitWorldEvent {
                    event_name: "highlight_biosphere_layer".to_string(),
                    parcel: "L5".to_string(),
                }],
                choices: vec![DialogueChoice {
                    choice_id: "to-pavilion-informed".to_string(),
                    label: "Proceed to the pavilion with ecological notes".to_string(),
                    condition: LogicExpr::Always,
                    effects: vec![],
                    next_node_id: Some("pavilion-review".to_string()),
                }],
            },
            DialogueNode {
                node_id: "pavilion-review".to_string(),
                speaker_actor_id: "steward".to_string(),
                line_text: "How should we position the pavilion within this place manifold?".to_string(),
                tone: "collaborative".to_string(),
                entry_effects: vec![],
                choices: vec![
                    DialogueChoice {
                        choice_id: "eco-siting".to_string(),
                        label: "Adopt low-impact ecological siting (requires flora survey)".to_string(),
                        condition: LogicExpr::FlagEquals {
                            key: "inspected_flora".to_string(),
                            expected: true,
                        },
                        effects: vec![StateEffect::AddCounter {
                            key: "community_trust".to_string(),
                            delta: 2,
                        }],
                        next_node_id: None,
                    },
                    DialogueChoice {
                        choice_id: "standard-siting".to_string(),
                        label: "Use default plaza siting".to_string(),
                        condition: LogicExpr::Always,
                        effects: vec![],
                        next_node_id: None,
                    },
                ],
            },
        ],
        triggers: vec![EnvironmentTrigger {
            trigger_id: "on-enter-welcome".to_string(),
            kind: TriggerKind::OnEnterPlace,
            condition: LogicExpr::Always,
            start_dialogue_node: Some("welcome".to_string()),
            effects: vec![],
        }],
        maturity_header: ScenarioMaturityHeader::default(),
        cohort_targets: Vec::new(),
        instructive_directions: Vec::new(),
    }
}
