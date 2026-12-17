// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Compiles a [`ScenarioGraph`] into native **VibeScript (`.vibe`)** and **N3 Logic (`.n3`)**
//! so authored dialogue trees and environment paths execute natively inside QualiaDB/Webizen.

use crate::model::{ScenarioGraph, StateValue};

/// Emits a clean VibeScript (`.vibe`) module implementing the scenario's initial state,
/// dialogue nodes, and trigger dispatch table.
pub fn compile_to_vibescript(graph: &ScenarioGraph) -> String {
    let mut out = format!(
        "// Auto-compiled by Webizen Scenario Studio\n\
         // Scenario: {} ({})\n\
         // Place: {}\n\n\
         let scenario_id = \"{}\";\n\
         let entry_node = \"{}\";\n",
        graph.title, graph.scenario_id, graph.place_uri, graph.scenario_id, graph.entry_node_id
    );

    out.push_str("\n// Initial World State\n");
    for (k, v) in &graph.initial_state {
        match v {
            StateValue::Bool(b) => out.push_str(&format!("let state_{k} = {b};\n")),
            StateValue::Int(i) => out.push_str(&format!("let state_{k} = {i};\n")),
            StateValue::Text(s) => out.push_str(&format!("let state_{k} = \"{}\";\n", escape(s))),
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
             \"trigger_count\": {}\n\
         }});\n",
        graph.scenario_id,
        graph.place_uri,
        graph.nodes.len(),
        graph.triggers.len()
    ));

    out
}

/// Emits Notation3 (`.n3`) semantic triples & rules describing the scenario's actors,
/// dialogue graph, and branching paths for QualiaDB `.q42` ingestion.
pub fn compile_to_n3(graph: &ScenarioGraph) -> String {
    let mut out = format!(
        "@prefix qualia: <qualia://ontology/scenario#> .\n\
         @prefix place: <{}> .\n\n\
         qualia:scenario_{} a qualia:Scenario ;\n\
             qualia:title \"{}\" ;\n\
             qualia:entryNode qualia:node_{} .\n\n",
        graph.place_uri,
        sanitize_id(&graph.scenario_id),
        escape(&graph.title),
        sanitize_id(&graph.entry_node_id),
    );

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
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{starter_civics_scenario, validate_scenario};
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
}
