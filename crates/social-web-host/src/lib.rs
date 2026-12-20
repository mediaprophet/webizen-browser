// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Local-first Social-Web Host keeping Who-Plane (`NaturalAgent` / `did:qi`) distinct from
//! public Handle-Plane (`WebID` / Solid Pod URLs), wiring `HostPluggedSolidVault`,
//! `Source Whisper` (`oa:Annotation -> did:q42`), `PC-PAYDOWN-1.0` ODRL attribution,
//! and relationship-scoped annotations for traditional-web and native Spatial Lens entities.

pub mod source_whisper;

pub use source_whisper::{
    NaturalAgentRailDiagnostics, PC_PAYDOWN_ODRL_ID, SocialRailError, SourceWhisperRecord,
    evaluate_natural_agent_rail_diagnostics, scan_social_vocabulary_violations,
};

use std::collections::BTreeSet;

use browser_core::{SourceWhisperState, TabKind};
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
    #[serde(default)]
    pub source_whisper: SourceWhisperState,
    #[serde(default)]
    pub source_whisper_records: Vec<SourceWhisperRecord>,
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
            source_whisper: SourceWhisperState::default(),
            source_whisper_records: Vec::new(),
        }
    }

    pub fn connect_solid_pod(&mut self, webid: String) {
        self.identity.solid_webid = Some(webid);
        self.identity.solid_pod_connected = true;
    }

    pub fn add_annotation(&mut self, annotation: SemanticAnnotation) {
        self.annotations.push(annotation);
    }

    /// Validates and records a `Source Whisper` (`oa:Annotation -> did:q42`) provenance entry.
    /// Fails closed on isolated `http(s)` (`TabKind::Web2D`) tabs, Who-Plane leaks,
    /// prohibited vocabulary, or `PC-PAYDOWN-1.0` ODRL violations.
    pub fn publish_source_whisper(
        &mut self,
        tab_kind: TabKind,
        record: SourceWhisperRecord,
    ) -> Result<(), SocialRailError> {
        if tab_kind == TabKind::Web2D {
            return Err(SocialRailError::LegacyWebSourceWhisperForbidden);
        }
        record.validate(&self.identity)?;
        self.source_whisper.push_annotation(record.annotation.clone())?;
        self.source_whisper_records.push(record);
        Ok(())
    }

    /// Toggles opt-in `Source Whisper` presentation (`false` by default under serene hospitality).
    pub fn toggle_source_whisper(&mut self) -> bool {
        self.source_whisper.toggle()
    }

    /// Evaluates fail-closed `NaturalAgent` Social-Web rail diagnostics.
    pub fn diagnostics(&self) -> NaturalAgentRailDiagnostics {
        evaluate_natural_agent_rail_diagnostics(self)
    }

    /// Ensures the Who-Plane identifier (`did:qi:...`) never leaks into Handle-Plane Solid LDP
    /// resources or public HTTP Turtle documents.
    pub fn assert_no_who_plane_leak(&self, document: &str) -> Result<(), String> {
        let doc_lower = document.to_ascii_lowercase();
        let did_lower = self.identity.natural_agent_did.to_ascii_lowercase();
        if (!did_lower.is_empty() && doc_lower.contains(&did_lower))
            || doc_lower.contains("did:qi:")
        {
            return Err(
                "Who-Plane (did:qi) identifier must never leak into Handle-Plane Solid document"
                    .to_string(),
            );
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
        let escaped_note = ann
            .note
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t");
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

    /// Writes a validated `Source Whisper` (`oa:Annotation -> did:q42` + `PC-PAYDOWN-1.0`)
    /// Turtle graph + WAC `.acl` to a local Solid LDP pod and verifies `NQuin` translation.
    pub fn sync_source_whisper_to_local_pod(
        &self,
        pod: &qualia_solid_bridge::PodStore,
        slug: &str,
        record: &SourceWhisperRecord,
    ) -> Result<usize, SocialRailError> {
        let ttl = record.to_v19_turtle(self)?;
        let res_path = format!("/source-whisper/{slug}.ttl");
        let acl_path = format!("/source-whisper/{slug}.ttl.acl");
        let acl = self.wac_acl_for_scope(&format!("{slug}.ttl"), record.scope);
        pod.write_bytes(&res_path, ttl.as_bytes())
            .map_err(|e| SocialRailError::PodSyncFailed(format!("pod write {res_path}: {e}")))?;
        pod.write_bytes(&acl_path, acl.as_bytes())
            .map_err(|e| SocialRailError::PodSyncFailed(format!("pod write {acl_path}: {e}")))?;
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
    pub fn sync_qdnf_peer_presence(&mut self, frame_bytes: &[u8]) -> Result<usize, String> {
        let host = qualia_peer::PeerHost::new(qualia_peer::CELL_BYTES_DEFAULT)
            .map_err(|e| format!("QDNF PeerHost init failed: {e:?}"))?;
        let exchanged = host
            .exchange_protected(frame_bytes)
            .map_err(|e| format!("QDNF peer exchange failed: {e:?}"))?;
        self.identity.qdnf_peer_ready = exchanged > 0;
        Ok(exchanged)
    }

    pub fn starter_qap_manifest() -> ExtensionModuleManifest {
        ExtensionModuleManifest {
            module_id: "org.webizen.socialweb.starter".to_string(),
            version: "0.2.0".to_string(),
            abi_version: BROWSER_EXT_ABI_VERSION,
            domain: ExtensionDomain::SocialWeb,
            display_name: "Social-Web & Source Whisper (.qap)".to_string(),
            description: "Hot-updatable Solid LDP pod connector, Source Whisper oa:Annotation provenance, PC-PAYDOWN-1.0 attribution, and QDNF Spatial Lens peer presence."
                .to_string(),
            requested_capabilities: BTreeSet::from([
                CapabilityScope::ReadSolidPod,
                CapabilityScope::WriteSolidPod,
                CapabilityScope::QdnfPeerChannel,
                CapabilityScope::ReadActiveTabMetadata,
                CapabilityScope::Read3dPickSelection,
                CapabilityScope::ReadEpistemicDiagnostics,
                CapabilityScope::PublishSourceWhisper,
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
        let whisper_status = if self.source_whisper.enabled { "ON" } else { "OFF" };
        ExtensionSlotCard {
            module_id: "org.webizen.socialweb.starter".to_string(),
            slot: UiSlot::RightRail,
            title: format!("Social-Web · {pod_status}"),
            summary: format!(
                "{} · {} notes · {} whispers ({whisper_status}) · QDNF: {}",
                self.identity.display_handle,
                self.annotations.len(),
                self.source_whisper_records.len(),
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
    use browser_core::{CommonsMaturityTier, PcPaydownAttribution};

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

        let exchanged = host
            .sync_qdnf_peer_presence(b"webizen-spatial-presence-ping")
            .expect("QDNF protected peer exchange");
        assert!(exchanged >= 24);
        assert!(host.identity.qdnf_peer_ready);

        let _ = std::fs::remove_dir_all(&tmp_pod);
    }

    #[test]
    fn source_whisper_enforces_pc_paydown_dual_stack_and_natural_agent_diagnostics() {
        let mut host = SocialWebHost::new();
        host.connect_solid_pod("https://pod.civics.au/botanist/profile/card#me".to_string());
        assert!(!host.source_whisper.enabled, "serene-hospitality-default keeps Source Whisper opt-in");

        let valid_rec = SourceWhisperRecord::new(
            "urn:oa:annotation:cotter-bend-eucalypt-01",
            "qualia://places/cotter-bend#eucalypt-01",
            "did:q42:zQmCotterBendEucalyptM3",
            "https://pod.civics.au/botanist/profile/card#me",
            "Calibrated .m64 bark and foliage provenance",
            PcPaydownAttribution {
                free_for_natural_persons: true,
                discharged_to_permissive_commons: true,
                perpetual_fees_prohibited: true,
            },
            CommonsMaturityTier::M3,
            RelationshipScope::PublicCommons,
        );

        // Forbidden on isolated http(s) legacy tabs.
        assert_eq!(
            host.publish_source_whisper(TabKind::Web2D, valid_rec.clone()),
            Err(SocialRailError::LegacyWebSourceWhisperForbidden)
        );

        // Succeeds on native Spatial Lens / World3D tab and emits clean v1.9 Turtle.
        host.publish_source_whisper(TabKind::World3D, valid_rec.clone())
            .expect("native Source Whisper must succeed");
        let ttl = valid_rec.to_v19_turtle(&host).expect("v1.9 turtle");
        assert!(ttl.contains("https://ns.civics.au/webizen/fiduciary#"));
        assert!(ttl.contains("oa:Annotation, qdb:SourceWhisper"));
        assert!(ttl.contains("did:q42:zQmCotterBendEucalyptM3"));
        assert!(ttl.contains("PC-PAYDOWN-1.0"));
        assert!(!ttl.contains("did:qi:"));
        assert!(!ttl.contains("owl:sameAs"));
        assert!(!ttl.contains("owl:Thing"));

        // Sync Source Whisper to local Solid pod and verify NQuin translation.
        let tmp_pod = std::env::temp_dir().join("webizen-wp-sota18-whisper-pod-test");
        let _ = std::fs::remove_dir_all(&tmp_pod);
        let pod = qualia_solid_bridge::PodStore::new(&tmp_pod);
        pod.ensure_defaults("http://127.0.0.1:8080").unwrap();
        let quins = host
            .sync_source_whisper_to_local_pod(&pod, "cotter-eucalypt", &valid_rec)
            .expect("sync source whisper to Solid pod");
        assert!(quins > 0);
        let _ = std::fs::remove_dir_all(&tmp_pod);

        // Fail-closed on PC-PAYDOWN-1.0 violation.
        let mut bad_odrl = valid_rec.clone();
        bad_odrl.annotation.attribution.perpetual_fees_prohibited = false;
        assert!(matches!(
            host.publish_source_whisper(TabKind::World3D, bad_odrl),
            Err(SocialRailError::Epistemic(_))
        ));

        // Fail-closed on Who-Plane did:qi leak (including uppercase DID:QI:).
        let mut leaky = valid_rec.clone();
        leaky.annotation.prov_attributed_to = host.identity.natural_agent_did.clone();
        assert!(matches!(
            host.publish_source_whisper(TabKind::World3D, leaky),
            Err(SocialRailError::WhoPlaneLeakDetected(_))
        ));
        let mut leaky_upper = valid_rec.clone();
        leaky_upper.annotation.summary = "Ref DID:QI:UppercaseLeak".to_string();
        assert!(matches!(
            host.publish_source_whisper(TabKind::World3D, leaky_upper),
            Err(SocialRailError::WhoPlaneLeakDetected(_))
        ));
        assert!(host.assert_no_who_plane_leak("Leak DID:QI:abc").is_err());

        // Fail-closed on prohibited vocabulary / owl:Thing / retired spatial labels.
        for bad_sample in [
            ["Natural person as ", "owl:", "Thing"].concat(),
            ["Export ", "3D ", "Model"].concat(),
            ["Open ", "3D ", "View"].concat(),
            ["Legacy ", "Living ", "World"].concat(),
            ["Legacy ", "Living ", "Form"].concat(),
            ["Legacy ", "True", "form"].concat(),
        ] {
            let mut bad_vocab = valid_rec.clone();
            bad_vocab.annotation.summary = bad_sample;
            assert!(matches!(
                host.publish_source_whisper(TabKind::World3D, bad_vocab),
                Err(SocialRailError::ProhibitedVocabularyDetected { .. })
            ));
        }

        let diag = host.diagnostics();
        assert!(diag.is_healthy());
        assert_eq!(diag.source_whisper_count, 1);
        assert_eq!(diag.pc_paydown_compliant_count, 1);

        // Backward-compatible deserialization of legacy SocialWebHost JSON missing new fields.
        let mut val = serde_json::to_value(&host).unwrap();
        let obj = val.as_object_mut().unwrap();
        obj.remove("source_whisper");
        obj.remove("source_whisper_records");
        let reloaded: SocialWebHost = serde_json::from_value(val).unwrap();
        assert!(!reloaded.source_whisper.enabled);
        assert!(reloaded.source_whisper_records.is_empty());
    }
}
