// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Unified Dual-Stack Tab Manager supporting traditional 2D Web, 3D Webizen/Qualia worlds,
//! and Hybrid Spatial-Web tabs.

use serde::{Deserialize, Serialize};

use crate::router::{DualStackRoute, DualStackRouter, RoutingError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TabId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TabKind {
    Web2D,
    World3D,
    HybridSpatialWeb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ViewportSurfaceKind {
    Chora2dEtalon,
    Webizen3dEtalon,
    HybridSpatialComposite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SecurityBadge {
    TraditionalTls,
    TraditionalInsecure,
    QualiaHumanCentric,
    SolidPodAuthenticated,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationEntry {
    pub uri: String,
    pub title: String,
    pub route: DualStackRoute,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabSnapshot {
    pub id: TabId,
    pub title: String,
    pub uri: String,
    pub kind: TabKind,
    pub surface_kind: ViewportSurfaceKind,
    pub security_badge: SecurityBadge,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub loading: bool,
    pub active: bool,
}

#[derive(Clone, Debug)]
struct TabState {
    id: TabId,
    history: Vec<NavigationEntry>,
    cursor: usize,
    loading: bool,
}

impl TabState {
    fn current(&self) -> &NavigationEntry {
        &self.history[self.cursor]
    }

    fn snapshot(&self, active: bool) -> TabSnapshot {
        let entry = self.current();
        TabSnapshot {
            id: self.id,
            title: entry.title.clone(),
            uri: entry.uri.clone(),
            kind: entry.route.tab_kind,
            surface_kind: entry.route.surface_kind,
            security_badge: entry.route.security_badge,
            can_go_back: self.cursor > 0,
            can_go_forward: self.cursor + 1 < self.history.len(),
            loading: self.loading,
            active,
        }
    }
}

/// Manages open dual-stack tabs and active selection.
#[derive(Clone, Debug)]
pub struct TabManager {
    next_id: u64,
    tabs: Vec<TabState>,
    active_tab: Option<TabId>,
    router: DualStackRouter,
}

impl Default for TabManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TabManager {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            tabs: Vec::new(),
            active_tab: None,
            router: DualStackRouter::new(),
        }
    }

    pub fn open_tab(&mut self, target: &str) -> Result<TabId, RoutingError> {
        let route = self.router.resolve(target, None)?;
        let id = TabId(self.next_id);
        self.next_id += 1;

        let title = default_title_for_route(&route);
        let entry = NavigationEntry {
            uri: route.normalized_uri.clone(),
            title,
            route,
        };
        self.tabs.push(TabState {
            id,
            history: vec![entry],
            cursor: 0,
            loading: true,
        });
        self.active_tab = Some(id);
        Ok(id)
    }

    pub fn navigate_active(&mut self, target: &str) -> Result<TabSnapshot, RoutingError> {
        let active_id = match self.active_tab {
            Some(id) => id,
            None => self.open_tab(target)?,
        };
        self.navigate_tab(active_id, target)
    }

    pub fn navigate_tab(&mut self, id: TabId, target: &str) -> Result<TabSnapshot, RoutingError> {
        let route = self.router.resolve(target, None)?;
        let title = default_title_for_route(&route);
        let tab = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or(RoutingError::EmptyTarget)?;

        tab.history.truncate(tab.cursor + 1);
        tab.history.push(NavigationEntry {
            uri: route.normalized_uri.clone(),
            title,
            route,
        });
        tab.cursor = tab.history.len() - 1;
        tab.loading = true;
        Ok(tab.snapshot(self.active_tab == Some(id)))
    }

    pub fn go_back(&mut self, id: TabId) -> Option<TabSnapshot> {
        let active = self.active_tab == Some(id);
        let tab = self.tabs.iter_mut().find(|t| t.id == id)?;
        if tab.cursor > 0 {
            tab.cursor -= 1;
            tab.loading = true;
            return Some(tab.snapshot(active));
        }
        None
    }

    pub fn go_forward(&mut self, id: TabId) -> Option<TabSnapshot> {
        let active = self.active_tab == Some(id);
        let tab = self.tabs.iter_mut().find(|t| t.id == id)?;
        if tab.cursor + 1 < tab.history.len() {
            tab.cursor += 1;
            tab.loading = true;
            return Some(tab.snapshot(active));
        }
        None
    }

    pub fn set_active(&mut self, id: TabId) -> bool {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active_tab = Some(id);
            true
        } else {
            false
        }
    }

    pub fn close_tab(&mut self, id: TabId) -> bool {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            self.tabs.remove(pos);
            if self.active_tab == Some(id) {
                self.active_tab = self
                    .tabs
                    .get(pos.saturating_sub(1))
                    .or_else(|| self.tabs.first())
                    .map(|t| t.id);
            }
            true
        } else {
            false
        }
    }

    pub fn mark_loaded(&mut self, id: TabId, title: Option<String>) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.loading = false;
            if let Some(t) = title
                && !t.trim().is_empty()
            {
                tab.history[tab.cursor].title = t;
            }
        }
    }

    pub fn active_snapshot(&self) -> Option<TabSnapshot> {
        let active_id = self.active_tab?;
        self.tabs
            .iter()
            .find(|t| t.id == active_id)
            .map(|t| t.snapshot(true))
    }

    pub fn snapshots(&self) -> Vec<TabSnapshot> {
        self.tabs
            .iter()
            .map(|t| t.snapshot(self.active_tab == Some(t.id)))
            .collect()
    }
}

fn default_title_for_route(route: &DualStackRoute) -> String {
    match route.tab_kind {
        TabKind::World3D => format!("3D · {}", route.normalized_uri),
        TabKind::HybridSpatialWeb => format!("Spatial · {}", route.normalized_uri),
        TabKind::Web2D => route.normalized_uri.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manages_dual_stack_tabs_and_history() {
        let mut mgr = TabManager::new();
        let t1 = mgr.open_tab("qualia://chora/universe").expect("3d tab");
        let t2 = mgr.open_tab("https://example.org").expect("2d tab");

        assert_eq!(mgr.snapshots().len(), 2);
        assert_eq!(mgr.active_snapshot().unwrap().id, t2);
        assert_eq!(mgr.active_snapshot().unwrap().kind, TabKind::Web2D);

        assert!(mgr.set_active(t1));
        assert_eq!(mgr.active_snapshot().unwrap().kind, TabKind::World3D);

        let nav = mgr
            .navigate_active("https://w3.org")
            .expect("switch tab to 2d");
        assert_eq!(nav.kind, TabKind::Web2D);
        assert!(nav.can_go_back);

        let back = mgr.go_back(t1).expect("back to 3d");
        assert_eq!(back.kind, TabKind::World3D);
        assert!(back.can_go_forward);
    }
}
