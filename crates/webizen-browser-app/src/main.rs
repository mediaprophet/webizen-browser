// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

#![forbid(unsafe_code)]

//! Executable entrypoint for the Webizen Dual-Stack Browser.
//! Uses a custom frameless window (`with_decorations(false)`) so the styled
//! Webizen tab strip & integrated window controls serve as the native titlebar.

use std::any::Any;

use browser_chrome_aether::WebizenBrowserApp;
use winit::dpi::LogicalSize;
use winit::window::WindowAttributes;

fn main() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();

    let window_attrs = WindowAttributes::default()
        .with_title("Webizen Dual-Stack Browser")
        .with_decorations(false)
        .with_resizable(true)
        .with_min_surface_size(LogicalSize::new(960, 620))
        .with_surface_size(LogicalSize::new(1366, 860));

    let config: Vec<Box<dyn Any>> = vec![Box::new(window_attrs)];
    aether_native::launch_cfg(WebizenBrowserApp, Vec::new(), config);
}
