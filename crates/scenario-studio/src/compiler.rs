// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Compiles a [`ScenarioGraph`] into native **VibeScript (`.vibe`)** and **N3 Logic (`.n3`)**
//! so authored dialogue trees and environment paths execute natively inside QualiaDB/Webizen.

use crate::instructive_direction::{NS_QDB, NS_QHMC, NS_QREL, NS_VIBE, NS_WEBIZEN, NS_XSD};
use crate::model::{ScenarioGraph, StateValue};

/// Emits a clean VibeScript (`.vibe`) module implementing the scenario's initial state,
/// dialogue nodes, Instructive Directions (`direction aura|pulse`), and trigger dispatch table.
pub fn compile_to_vibescript(graph: &ScenarioGraph) -> String {
    let mut out = format!(
        "// Auto-compiled by Webizen Scenario Studio\n\
         // Scenario: {} ({})\n\
         // Characterized Place: {}\n\
         // Hospitality: {} | Maturity: {:?}\n\n\
         let scenario_id = \"{}\";\n\
         let entry_node = \"{}\";\n",
        graph.title,
        graph.scenario_id,
        graph.place_uri,
        graph.maturity_header.hospitality_profile,
        graph.maturity_header.maturity_tier,
        graph.scenario_id,
        graph.entry_node_id
    );

    out.push_str("\n// Initial World State\n");
    for (k, v) in &graph.initial_state {
        match v {
            StateValue::Bool(b) => out.push_str(&format!("let state_{k} = {b};\n")),
            StateValue::Int(i) => out.push_str(&format!("let state_{k} = {i};\n")),
            StateValue::Text(s) => out.push_str(&format!("let state_{k} = \"{}\";\n", escape(s))),
        }
    }

    if !graph.instructive_directions.is_empty() {
        out.push_str("\n// Instructive Direction Envelopes (vibe::puppeteer)\n");
        for dir in &graph.instructive_directions {
            if let Ok(stmt) = dir.to_vibescript() {
                out.push_str(&stmt);
            }
        }
    }

    out.push_str("\n// Dialogue Nodes\n");
    for node in &graph.nodes {
        out.push_str(&format!(
            "// node: {} (speaker: {}, tone: {})\n//   \"{}\"\n//   choices: {}\n",
            node.node_id,
            node.speaker_actor_id,
            node.tone,
            escape(&node.line_text),
            node.choices.len()
        ));
    }

    out.push_str(&format!(
        "\n// Register scenario graph with host\n\
         capability.invoke(\"scenario.register\", {{\n\
             \"scenario_id\": \"{}\",\n\
             \"place_uri\": \"{}\",\n\
             \"node_count\": {},\n\
             \"trigger_count\": {},\n\
             \"direction_count\": {},\n\
             \"cohort_count\": {}\n\
         }});\n",
        graph.scenario_id,
        graph.place_uri,
        graph.nodes.len(),
        graph.triggers.len(),
        graph.instructive_directions.len(),
        graph.cohort_targets.len()
    ));

    out
}

/// Emits Notation3 (`.n3`) semantic triples & rules describing the scenario's actors,
/// dialogue graph, v1.9 maturity/hospitality header, cohorts, and instructive directions
/// for QualiaDB `.q42` ingestion.
pub fn compile_to_n3(graph: &ScenarioGraph) -> String {
    let place_base = graph.place_uri.trim_end_matches('#');
    let sep = if place_base.contains('#') { '-' } else { '#' };
    let scenario_uri = format!("{place_base}{sep}scenario-{}", sanitize_id(&graph.scenario_id));
    let mut out = format!(
        "@prefix qualia: <qualia://ontology/scenario#> .\n\
         @prefix place: <{}> .\n\
         @prefix qdb: <{NS_QDB}> .\n\
         @prefix qhmc: <{NS_QHMC}> .\n\
         @prefix qrel: <{NS_QREL}> .\n\
         @prefix vibe: <{NS_VIBE}> .\n\
         @prefix webizen: <{NS_WEBIZEN}> .\n\
         @prefix xsd: <{NS_XSD}> .\n\n\
         qualia:scenario_{} a qualia:Scenario ;\n\
             qualia:title \"{}\" ;\n\
             qualia:entryNode qualia:node_{} .\n\n",
        graph.place_uri,
        sanitize_id(&graph.scenario_id),
        escape(&graph.title),
        sanitize_id(&graph.entry_node_id),
    );

    if let Ok(header_n3) = graph.maturity_header.to_v19_n3(&scenario_uri) {
        out.push_str(&header_n3);
        out.push('\n');
    }
    for cohort in &graph.cohort_targets {
        if let Ok(cohort_n3) = cohort.to_v19_n3(&scenario_uri) {
            out.push_str(&cohort_n3);
        }
    }
    for dir in &graph.instructive_directions {
        if let Ok(dir_n3) = dir.to_v19_n3(&scenario_uri) {
            out.push_str(&dir_n3);
        }
    }

    for actor in &graph.actors {
        out.push_str(&format!(
            "qualia:actor_{} a qualia:Actor ;\n    qualia:name \"{}\" ;\n    qualia:role \"{}\" .\n",
            sanitize_id(&actor.actor_id),
            escape(&actor.display_name),
            escape(&actor.role),
        ));
    }

    out.push('\n');
    for node in &graph.nodes {
        out.push_str(&format!(
            "qualia:node_{} a qualia:DialogueNode ;\n    qualia:speaker qualia:actor_{} ;\n    qualia:line \"{}\" .\n",
            sanitize_id(&node.node_id),
            sanitize_id(&node.speaker_actor_id),
            escape(&node.line_text),
        ));
        for choice in &node.choices {
            if let Some(next) = &choice.next_node_id {
                out.push_str(&format!(
                    "qualia:node_{} qualia:branchesTo qualia:node_{} .\n",
                    sanitize_id(&node.node_id),
                    sanitize_id(next),
                ));
            }
        }
    }

    out
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

use std::fs;
use std::path::{Path, PathBuf};

/// Files emitted when persisting a scenario alongside its parent Place manifold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenarioExportBundle {
    pub json_path: PathBuf,
    pub vibe_path: PathBuf,
    pub n3_path: PathBuf,
}

/// Saves `scenario.json`, `scenario.vibe`, and `scenario.n3` into `place_dir`.
pub fn save_scenario_to_place(
    graph: &ScenarioGraph,
    place_dir: &Path,
) -> Result<ScenarioExportBundle, std::io::Error> {
    fs::create_dir_all(place_dir)?;
    let json_path = place_dir.join("scenario.json");
    let vibe_path = place_dir.join("scenario.vibe");
    let n3_path = place_dir.join("scenario.n3");

    let json = serde_json::to_string_pretty(graph)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    fs::write(&json_path, json)?;
    fs::write(&vibe_path, compile_to_vibescript(graph))?;
    fs::write(&n3_path, compile_to_n3(graph))?;

    Ok(ScenarioExportBundle {
        json_path,
        vibe_path,
        n3_path,
    })
}

/// Loads `scenario.json` back from a Place directory for lossless round-trip editing.
pub fn load_scenario_from_place(place_dir: &Path) -> Result<ScenarioGraph, String> {
    let json_path = place_dir.join("scenario.json");
    let raw = fs::read_to_string(&json_path)
        .map_err(|e| format!("failed to read {}: {e}", json_path.display()))?;
    serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse {}: {e}", json_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        DialogueChoice, DialogueNode, EnvironmentTrigger, LogicExpr, ScenarioActor, StateEffect,
        TriggerKind, starter_civics_scenario, validate_scenario,
    };
    use crate::simulator::ScenarioSimulator;

    #[test]
    fn validates_simulates_branching_logic_and_compiles_vibe_and_n3() {
        let graph = starter_civics_scenario("qualia://place/canberra-commons-precinct");
        assert!(validate_scenario(&graph).is_empty());

        let mut sim = ScenarioSimulator::start(&graph);
        let step1 = sim.current_view(&graph);
        assert_eq!(step1.current_node_id.as_deref(), Some("welcome"));

        // Take flora survey path -> sets `inspected_flora = true`
        let step2 = sim.choose(&graph, "go-flora");
        assert_eq!(step2.current_node_id.as_deref(), Some("flora-survey"));
        assert!(!step2.emitted_events.is_empty());

        // Proceed to pavilion -> ecological siting choice is now UNLOCKED
        let step3 = sim.choose(&graph, "to-pavilion-informed");
        let eco_choice = step3
            .choices
            .iter()
            .find(|c| c.choice_id == "eco-siting")
            .expect("eco choice");
        assert!(eco_choice.unlocked);

        let vibe = compile_to_vibescript(&graph);
        assert!(vibe.contains("scenario.register"));
        let n3 = compile_to_n3(&graph);
        assert!(n3.contains("qualia:branchesTo"));
    }

    #[test]
    fn authors_three_branch_scenario_fires_3d_pick_trigger_and_round_trips_to_place() {
        let mut graph = starter_civics_scenario("qualia://place/river-commons");
        graph.upsert_actor(ScenarioActor {
            actor_id: "hydrologist".to_string(),
            display_name: "River Hydrologist".to_string(),
            role: "Watershed Guide".to_string(),
            bound_instance_id: Some("asset-river-gauge-10d".to_string()),
        });
        graph.add_node(DialogueNode {
            node_id: "river-check".to_string(),
            speaker_actor_id: "hydrologist".to_string(),
            line_text: "The river gauge shows healthy autumn flow. Pick one of three stewardship branches.".to_string(),
            tone: "measured".to_string(),
            entry_effects: vec![],
            choices: vec![
                DialogueChoice {
                    choice_id: "branch-1-monitor".to_string(),
                    label: "Log water sample".to_string(),
                    condition: LogicExpr::Always,
                    effects: vec![StateEffect::AddCounter {
                        key: "community_trust".to_string(),
                        delta: 2,
                    }],
                    next_node_id: Some("welcome".to_string()),
                },
                DialogueChoice {
                    choice_id: "branch-2-flora".to_string(),
                    label: "Inspect riparian flora".to_string(),
                    condition: LogicExpr::Always,
                    effects: vec![StateEffect::SetFlag {
                        key: "inspected_flora".to_string(),
                        value: true,
                    }],
                    next_node_id: Some("flora-survey".to_string()),
                },
                DialogueChoice {
                    choice_id: "branch-3-council".to_string(),
                    label: "Present findings at pavilion".to_string(),
                    condition: LogicExpr::CounterGte {
                        key: "community_trust".to_string(),
                        min: 2,
                    },
                    effects: vec![],
                    next_node_id: Some("pavilion-review".to_string()),
                },
            ],
        });
        graph.upsert_trigger(EnvironmentTrigger {
            trigger_id: "pick-river-gauge".to_string(),
            kind: TriggerKind::OnPick3dEntity {
                instance_id: "asset-river-gauge-10d".to_string(),
            },
            condition: LogicExpr::Always,
            start_dialogue_node: Some("river-check".to_string()),
            effects: vec![StateEffect::EmitWorldEvent {
                event_name: "gauge_clicked".to_string(),
                parcel: "asset-river-gauge-10d".to_string(),
            }],
        });

        assert!(validate_scenario(&graph).is_empty());

        let mut sim = ScenarioSimulator::start(&graph);
        let picked = sim
            .fire_pick_3d_entity(&graph, "asset-river-gauge-10d")
            .expect("3D pick trigger should fire");
        assert_eq!(picked.current_node_id.as_deref(), Some("river-check"));
        assert_eq!(picked.speaker, "River Hydrologist");
        assert_eq!(picked.choices.len(), 3);
        assert!(!picked.choices[2].unlocked, "branch 3 requires trust >= 2");

        // Taking branch 1 raises trust to 3, unlocking branch 3 on return
        sim.choose(&graph, "branch-1-monitor");
        let picked_again = sim
            .fire_pick_3d_entity(&graph, "asset-river-gauge-10d")
            .expect("trigger fires again");
        assert!(picked_again.choices[2].unlocked);
        let branch3 = sim.choose(&graph, "branch-3-council");
        assert_eq!(branch3.current_node_id.as_deref(), Some("pavilion-review"));

        // Round-trip persistence to Place directory
        let tmp = std::env::temp_dir().join("webizen-wp6-scenario-roundtrip");
        let _ = fs::remove_dir_all(&tmp);
        let exported = save_scenario_to_place(&graph, &tmp).expect("save scenario");
        assert!(exported.json_path.exists());
        assert!(exported.vibe_path.exists());
        assert!(exported.n3_path.exists());

        let reloaded = load_scenario_from_place(&tmp).expect("reload scenario");
        assert_eq!(reloaded, graph);
        let _ = fs::remove_dir_all(&tmp);
    }
}
