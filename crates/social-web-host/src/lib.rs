// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Local-first Social-Web Host keeping Who-Plane (`NaturalAgent` / `did:qi`) distinct from
//! public Handle-Plane (`WebID` / Solid Pod URLs), wiring `HostPluggedSolidVault` and
//! relationship-scoped annotations for both 2D web pages and 3D `qualia://` entities.

use std::collections::BTreeSet;

use browser_core::TabKind;
use browser_ext_abi::{
    BROWSER_EXT_ABI_VERSION, CapabilityScope, ExtensionDomain, ExtensionModuleManifest,
    ExtensionSlotCard, UiSlot,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelationshipScope {
    PrivateSanctuary,
    FamilyAndTrusted,
    CooperativeGroup,
    PublicCommons,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocialIdentityProfile {
    /// Who-Plane identifier (`did:qi:...`), never implicitly exposed to `http(s)` tabs.
    pub natural_agent_did: String,
    /// Public Handle-Plane Solid WebID (optional).
    pub solid_webid: Option<String>,
    pub display_handle: String,
    pub solid_pod_connected: bool,
    pub qdnf_peer_ready: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticAnnotation {
    pub target_uri: String,
    pub target_kind: TabKind,
    pub semantic_entity_id: Option<u64>,
    pub note: String,
    pub scope: RelationshipScope,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SocialWebHost {
    pub identity: SocialIdentityProfile,
    pub annotations: Vec<SemanticAnnotation>,
}

impl Default for SocialWebHost {
    fn default() -> Self {
        Self::new()
    }
}

impl SocialWebHost {
    pub fn new() -> Self {
        Self {
            identity: SocialIdentityProfile {
                natural_agent_did: "did:qi:local-sanctuary-pending".to_string(),
                solid_webid: None,
                display_handle: "Local Natural Person".to_string(),
                solid_pod_connected: false,
                qdnf_peer_ready: false,
            },
            annotations: Vec::new(),
        }
    }

    pub fn connect_solid_pod(&mut self, webid: String) {
        self.identity.solid_webid = Some(webid);
        self.identity.solid_pod_connected = true;
    }

    pub fn add_annotation(&mut self, annotation: SemanticAnnotation) {
        self.annotations.push(annotation);
    }

    pub fn starter_qap_manifest() -> ExtensionModuleManifest {
        ExtensionModuleManifest {
            module_id: "org.webizen.socialweb.starter".to_string(),
            version: "0.1.0".to_string(),
            abi_version: BROWSER_EXT_ABI_VERSION,
            domain: ExtensionDomain::SocialWeb,
            display_name: "Social-Web & Solid Pod (.qap)".to_string(),
            description: "Hot-updatable Solid LDP pod connector, relationship-scoped annotations, and QDNF 3D peer presence."
                .to_string(),
            requested_capabilities: BTreeSet::from([
                CapabilityScope::ReadSolidPod,
                CapabilityScope::WriteSolidPod,
                CapabilityScope::QdnfPeerChannel,
                CapabilityScope::ReadActiveTabMetadata,
                CapabilityScope::Read3dPickSelection,
            ]),
            ui_slots: vec![UiSlot::RightRail, UiSlot::ContextMenu],
            vibe_entrypoint: "qaps/social-web-starter/vibe/main.vibe".to_string(),
            qecp_verified: true,
        }
    }

    pub fn render_rail_card(&self) -> ExtensionSlotCard {
        let pod_status = if self.identity.solid_pod_connected {
            "Solid Pod Connected"
        } else {
            "Local Sanctuary Only"
        };
        ExtensionSlotCard {
            module_id: "org.webizen.socialweb.starter".to_string(),
            slot: UiSlot::RightRail,
            title: format!("Social-Web · {pod_status}"),
            summary: format!(
                "{} · {} annotations · QDNF Peer: {}",
                self.identity.display_handle,
                self.annotations.len(),
                if self.identity.qdnf_peer_ready {
                    "ONLINE"
                } else {
                    "STANDBY"
                }
            ),
            action_label: Some("Annotate Active Tab".to_string()),
            action_command: Some("social:annotate_active".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connects_solid_pod_and_records_relationship_scoped_annotations() {
        let mut host = SocialWebHost::new();
        host.connect_solid_pod("https://pod.civics.au/alice/profile/card#me".to_string());
        host.add_annotation(SemanticAnnotation {
            target_uri: "qualia://chora/universe".to_string(),
            target_kind: TabKind::World3D,
            semantic_entity_id: Some(99),
            note: "Shared commons plaza".to_string(),
            scope: RelationshipScope::CooperativeGroup,
        });
        assert!(host.identity.solid_pod_connected);
        assert_eq!(host.annotations.len(), 1);
    }
}
