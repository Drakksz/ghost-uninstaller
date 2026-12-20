#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod i18n;
mod icons;
#[cfg(test)]
mod modal_tests;
mod theme;
mod views;

use eframe::egui;
use std::sync::Arc;

pub const WINDOW_TITLE: &str = "Ghost Uninstaller";
pub const GHOST_ICON_RGBA: &[u8] = include_bytes!("../assets/ghost_icon_64.rgba");

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Headless elevated helper mode for deleting direct HKLM Uninstall keys on demand via UAC
    if args.first().is_some_and(|a| a == "--elevated-delete-uninstall-keys") {
        let code = args
            .get(1)
            .map(|p| ghost_core::programs::run_elevated_uninstall_key_delete_manifest(std::path::Path::new(p)))
            .unwrap_or(1);
        std::process::exit(code as i32);
    }

    // Headless elevated helper mode for deleting validated leftover artifacts on demand via UAC
    if args.first().is_some_and(|a| a == "--elevated-delete-leftovers") {
        let code = args
            .get(1)
            .map(|p| ghost_core::leftovers::run_elevated_leftover_delete_manifest(std::path::Path::new(p)))
            .unwrap_or(1);
        std::process::exit(code as i32);
    }

    let icon = Arc::new(egui::IconData {
        rgba: GHOST_ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    });

    let viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_icon(icon)
        .with_inner_size([1360.0, 840.0])
        .with_min_inner_size([1040.0, 660.0])
        .with_drag_and_drop(true);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(move |cc| {
            theme::install_windows_fonts(&cc.egui_ctx);
            theme::apply_obsidian_theme(&cc.egui_ctx);
            Ok(Box::new(app::GhostApp::new(args)))
        }),
    )
}
