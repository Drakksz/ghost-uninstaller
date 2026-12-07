use crate::app::{ConfirmAction, GhostApp, LeftoverFilterTab};
use crate::icons::IconKind;
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke};
use egui_extras::{Column, TableBuilder};
use ghost_core::models::{format_bytes, ConfidenceLevel, LeftoverKind, ScanMode};
use ghost_core::system_tools;

enum LeftoverCtxAction {
    OpenExplorer(String, bool),
    OpenRegEdit(String),
    CopyPath(String),
    Exclude {
        idx: usize,
        is_reg: bool,
        path: String,
    },
}

pub fn show(app: &mut GhostApp, ctx: &egui::Context) {
    if !app.leftover_modal.open {
        return;
    }

    if app.leftover_modal.opened_at <= 0.0 {
        app.leftover_modal.opened_at = ctx.input(|i| i.time);
    }

    let tr = app.tr();
    let eased = theme::modal_motion_progress(ctx, app.leftover_modal.opened_at);
    let y_offset = theme::modal_glide_offset(eased);

    // Compact, tightly framed footprint that NEVER clips and fills 100% of its inner width.
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() - 120.0).clamp(680.0, 840.0);
    let modal_h = (screen.height() - 120.0).clamp(380.0, 490.0);

    theme::paint_modal_scrim(ctx, "ghost_leftover_scrim", egui::Order::Middle, eased);

    let mut open = app.leftover_modal.open;
    let mut close_btn = false;
    let mut trigger_rescan = false;
    let mut trigger_delete = false;
    let mut ctx_action: Option<LeftoverCtxAction> = None;

    egui::Window::new(tr.leftover_modal_title(&app.leftover_modal.program_name))
        .id(egui::Id::new("ghost_leftover_scanner_modal"))
        .order(egui::Order::Middle)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .constrain_to(screen.shrink(16.0))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, y_offset])
        .fixed_size([modal_w, modal_h])
        .show(ctx, |ui| {
            ui.multiply_opacity(0.28 + 0.72 * eased);

            let content_w = (modal_w - 24.0).max(640.0);
            ui.set_min_width(content_w);
            ui.set_max_width(content_w);

            theme::paint_modal_accent_bar(ui, eased);
            ui.add_space(6.0);

            // Row 1: Compact Mode & Selection Controls
            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if !app.leftover_modal.preloaded_trace {
                    ui.label(RichText::new(tr.scan_mode_label()).size(12.0).color(palette::TEXT_SECONDARY));
                    egui::ComboBox::from_id_salt("modal_scan_mode")
                        .selected_text(tr.scan_mode(app.leftover_modal.scan_mode))
                        .width(96.0)
                        .show_ui(ui, |ui| {
                            for m in [ScanMode::Safe, ScanMode::Moderate, ScanMode::Advanced] {
                                ui.selectable_value(&mut app.leftover_modal.scan_mode, m, tr.scan_mode(m));
                            }
                        });
                    if theme::violet_icon_button(ui, IconKind::Refresh, tr.btn_rescan()).clicked() {
                        trigger_rescan = true;
                    }
                    ui.separator();
                }

                if theme::secondary_button(ui, tr.btn_select_all()).clicked() {
                    for it in &mut app.leftover_modal.items {
                        it.selected = true;
                    }
                }
                if theme::secondary_button(ui, tr.btn_none()).clicked() {
                    for it in &mut app.leftover_modal.items {
                        it.selected = false;
                    }
                }
                if theme::secondary_button(ui, tr.btn_high_confidence()).clicked() {
                    for it in &mut app.leftover_modal.items {
                        it.selected = it.confidence == ConfidenceLevel::High;
                    }
                }
                theme::fluent_checkbox(ui, &mut app.leftover_modal.send_to_recycle_bin, tr.chk_recycle_bin());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    theme::fluent_search_box(ui, &mut app.leftover_modal.filter_text, tr.filter_artifacts_hint(), 145.0);
                });
            });

            ui.add_space(6.0);

            // Row 2: Category Tabs (All | Registry | Files & Folders) + Selection Pill
            let reg_count = app
                .leftover_modal
                .items
                .iter()
                .filter(|i| matches!(i.kind, LeftoverKind::RegistryKey | LeftoverKind::RegistryValue))
                .count();
            let fs_count = app.leftover_modal.items.len() - reg_count;

            theme::aligned_row(ui, 26.0, |ui| {
                for (tab, lbl) in [
                    (LeftoverFilterTab::All, tr.tab_all(app.leftover_modal.items.len())),
                    (LeftoverFilterTab::Registry, tr.tab_registry(reg_count)),
                    (LeftoverFilterTab::Files, tr.tab_files(fs_count)),
                ] {
                    let active = app.leftover_modal.kind_tab == tab;
                    let b = egui::Button::new(
                        RichText::new(lbl)
                            .size(11.5)
                            .color(if active { Color32::WHITE } else { palette::TEXT_SECONDARY }),
                    )
                    .fill(if active { palette::ACCENT_WINE } else { palette::BG_ELEVATED })
                    .stroke(Stroke::new(
                        1.0,
                        if active { palette::ACCENT_WINE_BRIGHT } else { palette::BORDER_SUBTLE },
                    ))
                    .corner_radius(CornerRadius::same(13));
                    if ui.add(b).clicked() {
                        app.leftover_modal.kind_tab = tab;
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if app.leftover_modal.scanning {
                        ui.add(egui::Spinner::new().size(14.0).color(palette::ACCENT_WINE_BRIGHT));
                        ui.label(RichText::new(tr.scanning_safely()).size(12.0).color(palette::ACCENT_WINE_SOFT));
                    } else {
                        let sel_count = app.leftover_modal.items.iter().filter(|i| i.selected).count();
                        let sel_bytes: u64 = app
                            .leftover_modal
                            .items
                            .iter()
                            .filter(|i| i.selected)
                            .map(|i| i.size_bytes)
                            .sum();
                        theme::pill_badge(
                            ui,
                            &tr.selected_pill(sel_count, app.leftover_modal.items.len(), &format_bytes(sel_bytes)),
                            palette::ACCENT_WINE_SOFT,
                        );
                    }
                });
            });

            ui.add_space(6.0);

            let q = app.leftover_modal.filter_text.trim().to_lowercase();
            let kind_tab = app.leftover_modal.kind_tab;
            let visible: Vec<usize> = app
                .leftover_modal
                .items
                .iter()
                .enumerate()
                .filter(|(_, it)| {
                    let tab_ok = match kind_tab {
                        LeftoverFilterTab::All => true,
                        LeftoverFilterTab::Registry => {
                            matches!(it.kind, LeftoverKind::RegistryKey | LeftoverKind::RegistryValue)
                        }
                        LeftoverFilterTab::Files => matches!(it.kind, LeftoverKind::File | LeftoverKind::Folder),
                    };
                    tab_ok && (q.is_empty() || it.path.to_lowercase().contains(&q))
                })
                .map(|(i, _)| i)
                .collect();

            // Compact, strictly bounded height & 100% full-width table (zero right-side gap!)
            let table_h = (modal_h - 190.0).clamp(165.0, 300.0);
            let inner_table_w = (content_w - 14.0).max(620.0);
            let path_col_w = (inner_table_w - 372.0).max(260.0);

            theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.set_min_width(inner_table_w);
                ui.set_max_width(inner_table_w);
                ui.set_min_height(table_h);
                ui.set_max_height(table_h);

                if visible.is_empty() && !app.leftover_modal.scanning {
                    ui.centered_and_justified(|ui| {
                        ui.label(RichText::new(tr.no_leftovers_found()).color(palette::SUCCESS));
                    });
                } else {
                    TableBuilder::new(ui)
                        .auto_shrink([false, false])
                        .striped(true)
                        .resizable(false)
                        .max_scroll_height(table_h - 8.0)
                        .cell_layout(Layout::left_to_right(Align::Center))
                        .column(Column::exact(28.0))
                        .column(Column::exact(74.0))
                        .column(Column::exact(52.0))
                        .column(Column::remainder().at_least(path_col_w).clip(true))
                        .column(Column::exact(72.0))
                        .column(Column::exact(92.0))
                        .sense(egui::Sense::click())
                        .header(24.0, |mut h| {
                            for t in [
                                tr.col_del(),
                                tr.col_type(),
                                tr.col_conf(),
                                tr.col_artifact_path(),
                                tr.col_size(),
                                tr.col_lock_status(),
                            ] {
                                h.col(|ui| {
                                    ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(11.5));
                                });
                            }
                        })
                        .body(|body| {
                            body.rows(24.0, visible.len(), |mut row| {
                                let idx = visible[row.index()];
                                let item = &mut app.leftover_modal.items[idx];
                                row.col(|ui| {
                                    theme::fluent_checkbox(ui, &mut item.selected, "");
                                });
                                row.col(|ui| {
                                    let col = match item.kind {
                                        LeftoverKind::RegistryKey | LeftoverKind::RegistryValue => {
                                            palette::ACCENT_VIOLET_SOFT
                                        }
                                        LeftoverKind::Folder => palette::ACCENT_WINE_SOFT,
                                        LeftoverKind::File => palette::TEXT_PRIMARY,
                                    };
                                    ui.label(RichText::new(tr.leftover_kind(item.kind)).color(col).strong().size(11.0));
                                });
                                row.col(|ui| {
                                    let col = match item.confidence {
                                        ConfidenceLevel::High => palette::SUCCESS,
                                        ConfidenceLevel::Medium => palette::WARNING,
                                        ConfidenceLevel::Low => palette::TEXT_MUTED,
                                    };
                                    ui.label(RichText::new(tr.confidence(item.confidence)).size(11.5).color(col));
                                });
                                row.col(|ui| {
                                    ui.add(egui::Label::new(RichText::new(&item.path).size(12.0)).truncate())
                                        .on_hover_text(&item.path);
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(item.size_display()).size(11.5).color(palette::TEXT_SECONDARY));
                                });
                                row.col(|ui| {
                                    let col = if item.is_locked { palette::DANGER } else { palette::SUCCESS };
                                    let lock_txt = tr.lock_status(item.is_locked, &item.locking_processes);
                                    ui.label(RichText::new(lock_txt).color(col).size(11.0));
                                });
                                let item_kind = item.kind;
                                let item_path = item.path.clone();
                                row.response().context_menu(|ui| {
                                    match item_kind {
                                        LeftoverKind::File | LeftoverKind::Folder => {
                                            if ui.button(tr.ctx_open_containing_folder()).clicked() {
                                                ctx_action = Some(LeftoverCtxAction::OpenExplorer(
                                                    item_path.clone(),
                                                    item_kind == LeftoverKind::File,
                                                ));
                                                ui.close_menu();
                                            }
                                        }
                                        LeftoverKind::RegistryKey | LeftoverKind::RegistryValue => {
                                            if ui.button(tr.ctx_open_in_regedit()).clicked() {
                                                ctx_action = Some(LeftoverCtxAction::OpenRegEdit(item_path.clone()));
                                                ui.close_menu();
                                            }
                                        }
                                    }
                                    if ui.button(tr.ctx_copy_path()).clicked() {
                                        ctx_action = Some(LeftoverCtxAction::CopyPath(item_path.clone()));
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if ui.button(tr.ctx_add_to_exclusions()).clicked() {
                                        let is_reg = matches!(
                                            item_kind,
                                            LeftoverKind::RegistryKey | LeftoverKind::RegistryValue
                                        );
                                        ctx_action = Some(LeftoverCtxAction::Exclude {
                                            idx,
                                            is_reg,
                                            path: item_path.clone(),
                                        });
                                        ui.close_menu();
                                    }
                                });
                            });
                        });
                }
            });

            ui.add_space(8.0);

            // Always-visible Compact Footer Bar
            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                ui.label(RichText::new(tr.hover_paths_hint()).size(11.0).color(palette::TEXT_MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let has_sel = !app.leftover_modal.scanning && app.leftover_modal.items.iter().any(|i| i.selected);
                    ui.add_enabled_ui(has_sel, |ui| {
                        if theme::danger_icon_button(ui, IconKind::Uninstall, tr.btn_delete_selected_leftovers()).clicked() {
                            trigger_delete = true;
                        }
                    });
                    if theme::secondary_button(ui, tr.btn_close()).clicked() {
                        close_btn = true;
                    }
                });
            });
        });

    app.leftover_modal.open = open && !close_btn;

    if trigger_rescan {
        let name = app.leftover_modal.program_name.clone();
        let pub_str = app.leftover_modal.publisher.clone();
        let loc = app.leftover_modal.install_location.clone();
        let reg = app.leftover_modal.registry_key_path.clone();
        let uninst = app.leftover_modal.uninstall_string.clone();
        let mode = app.leftover_modal.scan_mode;
        let opened_at = app.leftover_modal.opened_at;
        app.spawn_scan_leftovers_full(name, pub_str, loc, reg, uninst, mode, opened_at);
    }
    if trigger_delete {
        app.confirm_dialog = Some(ConfirmAction::DeleteLeftovers);
    }
    if let Some(action) = ctx_action {
        match action {
            LeftoverCtxAction::OpenExplorer(path, is_file) => {
                system_tools::open_in_explorer(&path, is_file);
            }
            LeftoverCtxAction::OpenRegEdit(path) => {
                let _ = system_tools::open_in_regedit(&path);
            }
            LeftoverCtxAction::CopyPath(path) => {
                ctx.copy_text(path);
            }
            LeftoverCtxAction::Exclude { idx, is_reg, path } => {
                if is_reg {
                    app.add_registry_exclusion(path);
                } else {
                    app.add_folder_exclusion(path);
                }
                if idx < app.leftover_modal.items.len() {
                    app.leftover_modal.items.remove(idx);
                }
            }
        }
    }
}
