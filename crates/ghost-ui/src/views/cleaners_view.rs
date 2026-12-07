use crate::app::{ConfirmAction, GhostApp};
use crate::icons::IconKind;
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, Ui};
use egui_extras::{Column, TableBuilder};
use ghost_core::models::{format_bytes, TrackCategory};

pub fn show_junk(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    let has_junk_sel = app.junk_items.iter().any(|i| i.selected);

    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            if theme::primary_icon_button(ui, IconKind::Junk, tr.btn_scan_junk()).clicked() {
                app.spawn_scan_junk();
            }
            ui.add_enabled_ui(has_junk_sel, |ui| {
                if theme::danger_icon_button(ui, IconKind::Uninstall, tr.btn_clean_selected()).clicked() {
                    app.confirm_dialog = Some(ConfirmAction::CleanJunk);
                }
            });
            if theme::secondary_button(ui, tr.btn_select_all()).clicked() {
                for i in &mut app.junk_items { i.selected = true; }
            }
            if theme::secondary_button(ui, tr.btn_select_none()).clicked() {
                for i in &mut app.junk_items { i.selected = false; }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::fluent_search_box(ui, &mut app.junk_patterns_input, "*.tmp, *.bak...", 240.0);
                ui.label(RichText::new(tr.patterns_label()).color(palette::TEXT_SECONDARY));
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
            .column(Column::exact(32.0))
            .column(Column::initial(150.0))
            .column(Column::remainder().at_least(280.0))
            .column(Column::initial(92.0))
            .column(Column::initial(125.0))
            .header(28.0, |mut h| {
                for t in [tr.col_del(), tr.col_category(), tr.col_file_path(), tr.col_size(), tr.col_modified()] {
                    h.col(|ui| {
                        ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(12.0));
                    });
                }
            })
            .body(|body| {
                body.rows(28.0, app.junk_items.len(), |mut row| {
                    let item = &mut app.junk_items[row.index()];
                    row.col(|ui| { theme::fluent_checkbox(ui, &mut item.selected, ""); });
                    row.col(|ui| { ui.label(RichText::new(&item.category).color(palette::ACCENT_VIOLET_SOFT)); });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&item.path).color(palette::TEXT_PRIMARY)).truncate());
                        if !item.path.is_empty() {
                            r.on_hover_text(&item.path);
                        }
                    });
                    row.col(|ui| { ui.label(RichText::new(format_bytes(item.size_bytes)).color(palette::ACCENT_WINE_SOFT)); });
                    row.col(|ui| { ui.label(RichText::new(&item.last_modified).color(palette::TEXT_MUTED)); });
                });
            });
    });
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
