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

    /// Ensures the Who-Plane identifier (`did:qi:...`) never leaks into Handle-Plane Solid LDP
    /// resources or public HTTP Turtle documents.
    pub fn assert_no_who_plane_leak(&self, payload: &str) -> Result<(), String> {
        if payload.contains(&self.identity.natural_agent_did) || payload.contains("did:qi:") {
            return Err("Who-Plane (did:qi) identifier must never leak into Handle-Plane Solid payload".to_string());
        }
        Ok(())
    }

    /// Serializes a [`SemanticAnnotation`] into W3C Web Annotation Turtle using only the
    /// public Handle-Plane WebID (never the Who-Plane `did:qi`).
    pub fn annotation_to_turtle(&self, ann: &SemanticAnnotation) -> Result<String, String> {
        let creator_webid = self
            .identity
            .solid_webid
            .as_deref()
            .unwrap_or("https://example.invalid/profile/card#me");
        let scope_iri = match ann.scope {
            RelationshipScope::PrivateSanctuary => "qualia:PrivateSanctuary",
            RelationshipScope::FamilyAndTrusted => "qualia:FamilyAndTrusted",
            RelationshipScope::CooperativeGroup => "qualia:CooperativeGroup",
            RelationshipScope::PublicCommons => "qualia:PublicCommons",
        };
        let escaped_note = ann.note.replace('\\', "\\\\").replace('"', "\\\"");
        let ttl = format!(
            "@prefix oa: <http://www.w3.org/ns/oa#> .\n\
             @prefix dcterms: <http://purl.org/dc/terms/> .\n\
             @prefix qualia: <https://webizen.au/vocab/social#> .\n\n\
             <#annotation> a oa:Annotation ;\n\
                 dcterms:creator <{creator_webid}> ;\n\
                 oa:hasTarget <{}> ;\n\
                 oa:bodyValue \"{escaped_note}\" ;\n\
                 qualia:relationshipScope {scope_iri} .\n",
            ann.target_uri
        );
        self.assert_no_who_plane_leak(&ttl)?;
        Ok(ttl)
    }

    /// Emits a Solid Web Access Control (WAC) `.acl` policy matching `scope`.
    pub fn wac_acl_for_scope(&self, resource_name: &str, scope: RelationshipScope) -> String {
        let owner_webid = self
            .identity
            .solid_webid
            .as_deref()
            .unwrap_or("https://example.invalid/profile/card#me");
        let public_clause = match scope {
            RelationshipScope::PublicCommons => {
                "\n<#public> a acl:Authorization ;\n    acl:agentClass foaf:Agent ;\n    acl:accessTo <./"
                    .to_string()
                    + resource_name
                    + "> ;\n    acl:mode acl:Read .\n"
            }
            _ => String::new(),
        };
        format!(
            "@prefix acl: <http://www.w3.org/ns/auth/acl#> .\n\
             @prefix foaf: <http://xmlns.com/foaf/0.1/> .\n\n\
             <#owner> a acl:Authorization ;\n\
                 acl:agent <{owner_webid}> ;\n\
                 acl:accessTo <./{resource_name}> ;\n\
                 acl:mode acl:Read, acl:Write, acl:Control .\n{public_clause}"
        )
    }

    /// Writes a relationship-scoped annotation + WAC `.acl` to a local [`qualia_solid_bridge::PodStore`]
    /// and verifies RDF-to-`NQuin` ingestion through `qualia_solid_bridge::turtle_to_quins`.
    pub fn sync_annotation_to_local_pod(
        &self,
        pod: &qualia_solid_bridge::PodStore,
        slug: &str,
        ann: &SemanticAnnotation,
    ) -> Result<usize, String> {
        let ttl = self.annotation_to_turtle(ann)?;
        let res_path = format!("/annotations/{slug}.ttl");
        let acl_path = format!("/annotations/{slug}.ttl.acl");
        let acl = self.wac_acl_for_scope(&format!("{slug}.ttl"), ann.scope);
        pod.write_bytes(&res_path, ttl.as_bytes())
            .map_err(|e| format!("pod write {res_path}: {e}"))?;
        pod.write_bytes(&acl_path, acl.as_bytes())
            .map_err(|e| format!("pod write {acl_path}: {e}"))?;
        let quins = qualia_solid_bridge::turtle_to_quins(&ttl);
        Ok(quins.len())
    }

    /// Convenience wrapper that initializes (if needed) a local Solid LDP pod directory and
    /// syncs a relationship-scoped annotation + WAC `.acl` without leaking Who-Plane `did:qi`.
    pub fn sync_annotation_to_pod_dir(
        &self,
        pod_dir: &std::path::Path,
        slug: &str,
        ann: &SemanticAnnotation,
    ) -> Result<usize, String> {
        let pod = qualia_solid_bridge::PodStore::new(pod_dir);
        pod.ensure_defaults("http://127.0.0.1:8080")
            .map_err(|e| format!("init pod defaults: {e}"))?;
        self.sync_annotation_to_local_pod(&pod, slug, ann)
    }

    /// Executes a live protected QDNF peer exchange via [`qualia_peer::PeerHost`] and marks
    /// `identity.qdnf_peer_ready = true` on verified round-trip.
    pub fn sync_qdnf_peer_presence(&mut self, payload: &[u8]) -> Result<usize, String> {
        let host = qualia_peer::PeerHost::new(qualia_peer::CELL_BYTES_DEFAULT)
            .map_err(|e| format!("QDNF PeerHost init failed: {e:?}"))?;
        let exchanged = host
            .exchange_protected(payload)
            .map_err(|e| format!("QDNF peer exchange failed: {e:?}"))?;
        self.identity.qdnf_peer_ready = exchanged > 0;
        Ok(exchanged)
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

    #[test]
    fn syncs_annotations_via_solid_ldp_pod_with_wac_and_qdnf_peer_without_who_plane_leak() {
        let mut host = SocialWebHost::new();
        host.connect_solid_pod("https://pod.civics.au/alice/profile/card#me".to_string());

        let ann = SemanticAnnotation {
            target_uri: "qualia://chora/universe".to_string(),
            target_kind: TabKind::World3D,
            semantic_entity_id: Some(42),
            note: "Commons stewardship note".to_string(),
            scope: RelationshipScope::PublicCommons,
        };
        host.add_annotation(ann.clone());

        // Verify local Solid LDP PodStore + WAC .acl + NQuin translation
        let tmp_pod = std::env::temp_dir().join("webizen-wp7-solid-pod-test");
        let _ = std::fs::remove_dir_all(&tmp_pod);
        let pod = qualia_solid_bridge::PodStore::new(&tmp_pod);
        pod.ensure_defaults("http://127.0.0.1:8080")
            .expect("init pod defaults");

        let quin_count = host
            .sync_annotation_to_local_pod(&pod, "commons-note-1", &ann)
            .expect("sync annotation to Solid pod");
        assert!(quin_count > 0, "Turtle annotation must translate into NQuins");

        let stored_ttl = String::from_utf8(
            pod.read_bytes("/annotations/commons-note-1.ttl")
                .expect("read stored turtle"),
        )
        .expect("utf8");
        assert!(stored_ttl.contains("Commons stewardship note"));
        assert!(
            !stored_ttl.contains("did:qi:"),
            "Who-Plane DID must never leak into Handle-Plane Solid resource"
        );

        let stored_acl = String::from_utf8(
            pod.read_bytes("/annotations/commons-note-1.ttl.acl")
                .expect("read stored WAC acl"),
        )
        .expect("utf8");
        assert!(stored_acl.contains("acl:Authorization"));
        assert!(stored_acl.contains("foaf:Agent"));

        // Verify live QDNF peer protected exchange via qualia-peer
        let exchanged = host
            .sync_qdnf_peer_presence(b"webizen-3d-presence-ping")
            .expect("QDNF protected peer exchange");
        assert!(exchanged >= 24);
        assert!(host.identity.qdnf_peer_ready);

        let _ = std::fs::remove_dir_all(&tmp_pod);
    }
}
