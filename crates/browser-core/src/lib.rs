// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Dual-stack browser core: unified tab lifecycle (`Web2D`, `World3D`, `Hybrid`),
//! deterministic fail-closed routing over `protocol-router`, and navigation history.

pub mod router;
pub mod tab;

pub use router::{DualStackRoute, DualStackRouter, RoutingError, normalize_omnibox_input};
pub use tab::{
    NavigationEntry, SecurityBadge, TabId, TabKind, TabManager, TabSnapshot, ViewportSurfaceKind,
};
