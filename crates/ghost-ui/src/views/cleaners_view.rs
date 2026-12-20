use crate::app::{ConfirmAction, GhostApp};
use crate::icons::{self, IconKind};
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, RichText, Sense, Stroke, Ui};
use egui_extras::{Column, TableBuilder};
use ghost_core::models::{format_bytes, TrackCategory};
use ghost_core::system_tools;

enum JunkCtxAction {
    OpenExplorer(String),
    CopyPath(String),
    ExcludeFolder(String),
}

pub fn show_junk(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    let total_files = app.junk_items.len();
    let total_bytes: u64 = app.junk_items.iter().map(|i| i.size_bytes).sum();
    let selected_bytes: u64 = app
        .junk_items
        .iter()
        .filter(|i| i.selected)
        .map(|i| i.size_bytes)
        .sum();
    let has_junk_sel = app.junk_items.iter().any(|i| i.selected);

    // Row 1 & Row 2: Scan / Clean Toolbar + Permanent Delete / Recycle Bin / Patterns Bar
    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            ui.add_enabled_ui(!app.busy, |ui| {
                if theme::primary_icon_button(ui, IconKind::Junk, tr.btn_scan_windows_temp()).clicked() {
                    app.spawn_scan_junk();
                }
            });
            ui.add_enabled_ui((has_junk_sel || app.junk_empty_recycle_bin) && !app.busy, |ui| {
                if theme::danger_icon_button(
                    ui,
                    IconKind::Uninstall,
                    &tr.btn_clean_junk_with_size(&format_bytes(selected_bytes)),
                )
                .clicked()
                {
                    app.confirm_dialog = Some(ConfirmAction::CleanJunk);
                }
            });
            if theme::secondary_button(ui, tr.btn_select_all()).clicked() {
                for i in &mut app.junk_items {
                    i.selected = true;
                }
                for c in &mut app.junk_categories {
                    c.selected = true;
                }
            }
            if theme::secondary_button(ui, tr.btn_select_none()).clicked() {
                for i in &mut app.junk_items {
                    i.selected = false;
                }
                for c in &mut app.junk_categories {
                    c.selected = false;
                }
            }
        });

        ui.add_space(4.0);

        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            theme::fluent_checkbox(ui, &mut app.junk_permanent_delete, tr.chk_junk_permanent_delete());
            theme::fluent_checkbox(ui, &mut app.junk_empty_recycle_bin, tr.chk_junk_empty_recycle_bin());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::fluent_search_box(ui, &mut app.junk_patterns_input, "*.tmp, *.bak...", 200.0);
                ui.label(RichText::new(tr.patterns_label()).color(palette::TEXT_SECONDARY));
            });
        });
    });

    // Interactive Category Summary Chips Strip
    if !app.junk_categories.is_empty() {
        ui.add_space(6.0);
        let mut toggle_cat: Option<(String, bool)> = None;
        let mut next_filter: Option<Option<String>> = None;

        theme::win11_toolbar_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);

                // All categories filter pill
                let all_active = app.junk_category_filter.is_none();
                let all_btn = egui::Button::new(
                    RichText::new(tr.junk_all_categories_pill(total_files, &format_bytes(total_bytes)))
                        .size(11.8)
                        .strong()
                        .color(if all_active { Color32::WHITE } else { palette::TEXT_SECONDARY }),
                )
                .fill(if all_active { palette::ACCENT_WINE } else { palette::BG_ELEVATED })
                .stroke(Stroke::new(
                    1.0,
                    if all_active { palette::ACCENT_WINE_BRIGHT } else { palette::BORDER_SUBTLE },
                ))
                .corner_radius(CornerRadius::same(14));
                if ui.add(all_btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    next_filter = Some(None);
                }

                // Per-category interactive toggle + filter chips
                for cat in &mut app.junk_categories {
                    let is_active = app.junk_category_filter.as_deref() == Some(cat.category.as_str());
                    let fill = if is_active {
                        palette::BG_SELECTED
                    } else if cat.selected {
                        palette::BG_ELEVATED
                    } else {
                        palette::BG_INPUT
                    };
                    let stroke_col = if is_active {
                        palette::ACCENT_WINE_BRIGHT
                    } else {
                        palette::BORDER_SUBTLE
                    };

                    Frame::new()
                        .fill(fill)
                        .stroke(Stroke::new(1.0, stroke_col))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if theme::fluent_checkbox(ui, &mut cat.selected, "").changed() {
                                    toggle_cat = Some((cat.category.clone(), cat.selected));
                                }
                                let lbl = format!(
                                    "{} • {} ({})",
                                    tr.junk_category_label(&cat.category),
                                    format_bytes(cat.total_bytes),
                                    cat.file_count
                                );
                                let text_col = if is_active {
                                    Color32::WHITE
                                } else if cat.selected {
                                    palette::TEXT_PRIMARY
                                } else {
                                    palette::TEXT_MUTED
                                };
                                let mut lbl_resp = ui
                                    .add(egui::Label::new(RichText::new(lbl).size(11.5).color(text_col)).sense(Sense::click()))
                                    .on_hover_cursor(CursorIcon::PointingHand);
                                if !cat.root_hint.is_empty() {
                                    lbl_resp = lbl_resp.on_hover_text(&cat.root_hint);
                                }
                                if lbl_resp.clicked() {
                                    next_filter = Some(Some(cat.category.clone()));
                                }
                            });
                        });
                }
            });
        });

        if let Some((cat_name, sel)) = toggle_cat {
            for item in &mut app.junk_items {
                if item.category == cat_name {
                    item.selected = sel;
                }
            }
        }
        if let Some(flt) = next_filter {
            app.junk_category_filter = flt;
        }
    }

    ui.add_space(8.0);

    // Empty or initial scanning state card
    if app.junk_items.is_empty() {
        theme::card_frame().show(ui, |ui| {
            ui.set_min_height((ui.available_height() - 16.0).max(160.0));
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    if app.busy {
                        ui.add(egui::Spinner::new().size(20.0).color(palette::ACCENT_WINE_BRIGHT));
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(tr.status_scanning_junk())
                                .color(palette::ACCENT_WINE_SOFT)
                                .size(13.0),
                        );
                    } else {
                        icons::paint_icon(ui, IconKind::Junk, 30.0, palette::ACCENT_WINE_SOFT);
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(tr.junk_empty_prompt())
                                .color(palette::TEXT_SECONDARY)
                                .size(13.0),
                        );
                    }
                });
            });
        });
        return;
    }

    const MAX_DISPLAY_ROWS: usize = 2000;
    let visible: Vec<usize> = app
        .junk_items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            app.junk_category_filter
                .as_deref()
                .is_none_or(|flt| item.category == flt)
        })
        .map(|(i, _)| i)
        .collect();
    let shown_count = visible.len().min(MAX_DISPLAY_ROWS);
    let has_cap_hint = visible.len() > MAX_DISPLAY_ROWS;
    let hint_h = if has_cap_hint { 24.0 } else { 0.0 };
    let table_body_h = (ui.available_height() - hint_h - 46.0).max(150.0);

    let mut ctx_action: Option<JunkCtxAction> = None;
    let mut toggled_item_cat: Option<String> = None;

    theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .auto_shrink([false, false])
            .max_scroll_height(table_body_h)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(32.0))
            .column(Column::initial(165.0))
            .column(Column::remainder().at_least(280.0))
            .column(Column::initial(92.0))
            .column(Column::initial(125.0))
            .sense(Sense::click())
            .header(28.0, |mut h| {
                for t in [
                    tr.col_del(),
                    tr.col_category(),
                    tr.col_file_path(),
                    tr.col_size(),
                    tr.col_modified(),
                ] {
                    h.col(|ui| {
                        ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(12.0));
                    });
                }
            })
            .body(|body| {
                body.rows(28.0, shown_count, |mut row| {
                    let idx = visible[row.index()];
                    let item = &mut app.junk_items[idx];
                    row.col(|ui| {
                        if theme::fluent_checkbox(ui, &mut item.selected, "").changed() {
                            toggled_item_cat = Some(item.category.clone());
                        }
                    });
                    row.col(|ui| {
                        let lbl = tr.junk_category_label(&item.category);
                        let r = ui.add(egui::Label::new(RichText::new(lbl).color(palette::ACCENT_VIOLET_SOFT)).truncate());
                        if !lbl.is_empty() {
                            r.on_hover_text(lbl);
                        }
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&item.path).color(palette::TEXT_PRIMARY)).truncate());
                        if !item.path.is_empty() {
                            r.on_hover_text(&item.path);
                        }
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(format_bytes(item.size_bytes)).color(palette::ACCENT_WINE_SOFT));
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&item.last_modified).color(palette::TEXT_MUTED));
                    });

                    let item_path = item.path.clone();
                    row.response().context_menu(|ui| {
                        if !item_path.is_empty() && ui.button(tr.ctx_open_containing_folder()).clicked() {
                            ctx_action = Some(JunkCtxAction::OpenExplorer(item_path.clone()));
                            ui.close_menu();
                        }
                        if !item_path.is_empty() && ui.button(tr.ctx_copy_path()).clicked() {
                            ctx_action = Some(JunkCtxAction::CopyPath(item_path.clone()));
                            ui.close_menu();
                        }
                        ui.separator();
                        if !item_path.is_empty() && ui.button(tr.ctx_add_to_exclusions()).clicked() {
                            let folder = std::path::Path::new(&item_path)
                                .parent()
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_else(|| item_path.clone());
                            ctx_action = Some(JunkCtxAction::ExcludeFolder(folder));
                            ui.close_menu();
                        }
                    });
                });
            });
    });

    if has_cap_hint {
        ui.add_space(4.0);
        ui.label(
            RichText::new(tr.junk_showing_top_hint(shown_count, visible.len()))
                .size(11.5)
                .color(palette::TEXT_MUTED),
        );
    }

    if let Some(cat_name) = toggled_item_cat {
        let any_sel = app
            .junk_items
            .iter()
            .any(|i| i.category == cat_name && i.selected);
        if let Some(cat) = app.junk_categories.iter_mut().find(|c| c.category == cat_name) {
            cat.selected = any_sel;
        }
    }

    if let Some(action) = ctx_action {
        match action {
            JunkCtxAction::OpenExplorer(path) => {
                system_tools::open_in_explorer(&path, true);
            }
            JunkCtxAction::CopyPath(path) => {
                ui.ctx().copy_text(path);
            }
            JunkCtxAction::ExcludeFolder(folder) => {
                app.add_folder_exclusion(folder);
            }
        }
    }
}

pub fn show_tracks(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    let visible: Vec<usize> = app
        .track_items
        .iter()
        .enumerate()
        .filter(|(_, t)| app.tracks_category_filter.is_none_or(|cat| t.category == cat))
        .map(|(i, _)| i)
        .collect();
    let has_track_sel = app.track_items.iter().any(|t| t.selected);

    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            if theme::primary_icon_button(ui, IconKind::Tracks, tr.btn_analyze_tracks()).clicked() {
                app.spawn_scan_tracks();
            }
            ui.add_enabled_ui(has_track_sel, |ui| {
                if theme::danger_icon_button(ui, IconKind::Uninstall, tr.btn_clean_tracks()).clicked() {
                    app.confirm_dialog = Some(ConfirmAction::CleanTracks);
                }
            });
            if theme::secondary_button(ui, tr.btn_select_all()).clicked() {
                for &idx in &visible {
                    app.track_items[idx].selected = true;
                }
            }
            if theme::secondary_button(ui, tr.btn_select_none()).clicked() {
                for &idx in &visible {
                    app.track_items[idx].selected = false;
                }
            }
            ui.label(RichText::new(tr.tracks_summary_hint()).color(palette::TEXT_MUTED).size(12.0));
        });
    });

    ui.add_space(6.0);

    // Category filter pills + Auto-Close Browsers option
    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            let filters: [(Option<TrackCategory>, &str); 4] = [
                (None, tr.tracks_filter_all()),
                (Some(TrackCategory::Windows), tr.track_category(TrackCategory::Windows)),
                (Some(TrackCategory::Browser), tr.track_category(TrackCategory::Browser)),
                (Some(TrackCategory::Office), tr.track_category(TrackCategory::Office)),
            ];
            for (flt, lbl) in filters {
                let active = app.tracks_category_filter == flt;
                let btn = egui::Button::new(
                    RichText::new(lbl)
                        .size(12.0)
                        .color(if active { Color32::WHITE } else { palette::TEXT_SECONDARY }),
                )
                .fill(if active { palette::ACCENT_WINE } else { palette::BG_ELEVATED })
                .stroke(Stroke::new(
                    1.0,
                    if active { palette::ACCENT_WINE_BRIGHT } else { palette::BORDER_SUBTLE },
                ))
                .corner_radius(CornerRadius::same(14));
                if ui.add(btn).clicked() {
                    app.tracks_category_filter = flt;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::fluent_checkbox(ui, &mut app.tracks_close_browsers, tr.chk_auto_close_browsers());
            });
        });
    });

    ui.add_space(8.0);

    theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .auto_shrink([false, false])
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(38.0))
            .column(Column::initial(86.0))
            .column(Column::initial(130.0))
            .column(Column::initial(220.0))
            .column(Column::remainder().at_least(200.0))
            .column(Column::initial(105.0))
            .header(28.0, |mut h| {
                for t in [
                    tr.col_clean(),
                    tr.col_category(),
                    tr.col_group(),
                    tr.col_track_item(),
                    tr.col_description(),
                    tr.col_detected(),
                ] {
                    h.col(|ui| {
                        ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(12.0));
                    });
                }
            })
            .body(|body| {
                body.rows(29.0, visible.len(), |mut row| {
                    let idx = visible[row.index()];
                    let t = &mut app.track_items[idx];
                    row.col(|ui| { theme::fluent_checkbox(ui, &mut t.selected, ""); });
                    row.col(|ui| { ui.label(RichText::new(tr.track_category(t.category)).color(palette::ACCENT_VIOLET_SOFT)); });
                    row.col(|ui| { ui.label(RichText::new(&t.sub_group).color(palette::ACCENT_WINE_SOFT)); });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(&t.name).truncate());
                        if !t.name.is_empty() {
                            r.on_hover_text(&t.name);
                        }
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&t.description).color(palette::TEXT_SECONDARY)).truncate());
                        if !t.description.is_empty() {
                            r.on_hover_text(&t.description);
                        }
                    });
                    row.col(|ui| { ui.label(RichText::new(t.detected_display()).color(palette::WARNING)); });
                });
            });
    });
}
