use crate::app::{ConfirmAction, GhostApp};
use crate::icons::IconKind;
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Layout, Margin, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use ghost_core::system_tools;

pub fn show_winapps(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    theme::win11_toolbar_frame().show(ui, |ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), CONTROL_HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                if theme::danger_icon_button(ui, IconKind::Uninstall, tr.btn_uninstall_winapp()).clicked() {
                    if let Some(idx) = app.selected_winapp_idx {
                        if let Some(pkg) = app.win_apps.get(idx).cloned() {
                            app.confirm_dialog = Some(ConfirmAction::RemoveWinApp {
                                app: pkg,
                                delete_data: app.win_app_delete_data,
                            });
                        }
                    }
                }
                theme::fluent_checkbox(ui, &mut app.win_app_delete_data, tr.chk_delete_appdata());
                if theme::fluent_checkbox(ui, &mut app.win_app_frameworks, tr.chk_show_frameworks()).changed()
                    || theme::fluent_checkbox(ui, &mut app.win_app_non_removable, tr.chk_show_non_removable()).changed()
                {
                    app.spawn_load_winapps();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    theme::fluent_search_box(ui, &mut app.win_app_search, tr.search_winapps_hint(), 220.0);
                });
            },
        );
    });

    ui.add_space(8.0);
    let q = app.win_app_search.trim().to_lowercase();
    let visible: Vec<usize> = app
        .win_apps
        .iter()
        .enumerate()
        .filter(|(_, a)| q.is_empty() || a.name.to_lowercase().contains(&q) || a.publisher.to_lowercase().contains(&q))
        .map(|(i, _)| i)
        .collect();

    theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::remainder().at_least(190.0))
            .column(Column::initial(160.0))
            .column(Column::initial(115.0))
            .column(Column::initial(70.0))
            .column(Column::initial(85.0))
            .column(Column::remainder().at_least(180.0))
            .sense(egui::Sense::click())
            .header(28.0, |mut h| {
                for t in [
                    tr.col_app_name(),
                    tr.col_publisher(),
                    tr.col_version(),
                    tr.col_arch(),
                    tr.col_signature(),
                    tr.col_package_full_name(),
                ] {
                    h.col(|ui| {
                        ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(12.0));
                    });
                }
            })
            .body(|body| {
                body.rows(29.0, visible.len(), |mut row| {
                    let idx = visible[row.index()];
                    row.set_selected(app.selected_winapp_idx == Some(idx));
                    let a = &app.win_apps[idx];
                    row.col(|ui| { ui.add(egui::Label::new(&a.name).truncate()); });
                    row.col(|ui| { ui.add(egui::Label::new(RichText::new(&a.publisher).color(palette::TEXT_SECONDARY)).truncate()); });
                    row.col(|ui| { ui.label(RichText::new(&a.version).color(palette::ACCENT_WINE_SOFT)); });
                    row.col(|ui| { ui.label(RichText::new(&a.architecture).color(palette::TEXT_MUTED)); });
                    row.col(|ui| { ui.label(RichText::new(&a.signature_kind).color(palette::TEXT_MUTED)); });
                    row.col(|ui| { ui.add(egui::Label::new(RichText::new(&a.package_full_name).color(palette::TEXT_MUTED)).truncate()); });
                    if row.response().clicked() {
                        app.selected_winapp_idx = Some(idx);
                    }
                });
            });
    });
}

pub fn show_extensions(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    theme::win11_toolbar_frame().show(ui, |ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), CONTROL_HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                if theme::danger_icon_button(ui, IconKind::Uninstall, tr.btn_remove_ext()).clicked() {
                    if let Some(idx) = app.selected_ext_idx {
                        if let Some(ext) = app.extensions.get(idx).cloned() {
                            app.confirm_dialog = Some(ConfirmAction::RemoveExtension { ext });
                        }
                    }
                }
                if theme::icon_button(ui, IconKind::Folder, tr.btn_open_ext_folder(), None).clicked() {
                    if let Some(idx) = app.selected_ext_idx {
                        if let Some(ext) = app.extensions.get(idx) {
                            if !ext.path.is_empty() {
                                system_tools::open_in_explorer(&ext.path, false);
                            }
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    theme::fluent_search_box(ui, &mut app.ext_search, tr.search_ext_hint(), 250.0);
                });
            },
        );
    });

    ui.add_space(8.0);
    let q = app.ext_search.trim().to_lowercase();
    let visible: Vec<usize> = app
        .extensions
        .iter()
        .enumerate()
        .filter(|(_, x)| q.is_empty() || x.name.to_lowercase().contains(&q) || x.browser.to_lowercase().contains(&q))
        .map(|(i, _)| i)
        .collect();

    theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::initial(130.0))
            .column(Column::initial(95.0))
            .column(Column::remainder().at_least(170.0))
            .column(Column::initial(80.0))
            .column(Column::remainder().at_least(210.0))
            .column(Column::initial(170.0))
            .sense(egui::Sense::click())
            .header(28.0, |mut h| {
                for t in [
                    tr.col_browser(),
                    tr.col_profile(),
                    tr.col_ext_name(),
                    tr.col_version(),
                    tr.col_description(),
                    tr.col_id(),
                ] {
                    h.col(|ui| {
                        ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(12.0));
                    });
                }
            })
            .body(|body| {
                body.rows(29.0, visible.len(), |mut row| {
                    let idx = visible[row.index()];
                    row.set_selected(app.selected_ext_idx == Some(idx));
                    let x = &app.extensions[idx];
                    row.col(|ui| { ui.label(RichText::new(&x.browser).color(palette::ACCENT_WINE_SOFT)); });
                    row.col(|ui| { ui.label(RichText::new(&x.profile).color(palette::TEXT_MUTED)); });
                    row.col(|ui| { ui.add(egui::Label::new(&x.name).truncate()); });
                    row.col(|ui| { ui.label(RichText::new(&x.version).color(palette::TEXT_SECONDARY)); });
                    row.col(|ui| { ui.add(egui::Label::new(RichText::new(&x.description).color(palette::TEXT_SECONDARY)).truncate()); });
                    row.col(|ui| { ui.add(egui::Label::new(RichText::new(&x.id).color(palette::TEXT_MUTED)).truncate()); });
                    if row.response().clicked() {
                        app.selected_ext_idx = Some(idx);
                    }
                });
            });
    });
}
