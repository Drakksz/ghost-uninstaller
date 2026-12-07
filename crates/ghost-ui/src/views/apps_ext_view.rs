use crate::app::{ConfirmAction, GhostApp};
use crate::icons::IconKind;
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Layout, Margin, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use ghost_core::system_tools;
use ghost_core::winapps;

enum WinAppCtxAction {
    Uninstall(usize),
    ResetApp(usize),
    OpenInStore(usize),
    OpenFolder(String),
    CopyPackageName(String),
}

pub fn show_winapps(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    let has_sel = app.selected_winapp_idx.is_some();
    let checked_count = app.win_apps.iter().filter(|a| a.selected).count();
    let can_uninstall = checked_count > 0 || has_sel;

    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            ui.add_enabled_ui(can_uninstall, |ui| {
                if theme::danger_icon_button(ui, IconKind::Uninstall, tr.btn_uninstall_winapp()).clicked() {
                    let checked: Vec<_> = app.win_apps.iter().filter(|a| a.selected).cloned().collect();
                    if !checked.is_empty() {
                        app.confirm_dialog = Some(ConfirmAction::BatchRemoveWinApps {
                            apps: checked,
                            delete_data: app.win_app_delete_data,
                        });
                    } else if let Some(idx) = app.selected_winapp_idx {
                        if let Some(pkg) = app.win_apps.get(idx).cloned() {
                            app.confirm_dialog = Some(ConfirmAction::RemoveWinApp {
                                app: pkg,
                                delete_data: app.win_app_delete_data,
                            });
                        }
                    }
                }
            });
            ui.add_enabled_ui(has_sel, |ui| {
                if theme::violet_icon_button(ui, IconKind::Restore, tr.btn_reset_winapp()).clicked() {
                    if let Some(pkg) = app.selected_winapp_idx.and_then(|i| app.win_apps.get(i).cloned()) {
                        app.spawn_reset_winapp(pkg);
                    }
                }
            });
            if theme::icon_button(ui, IconKind::WinApps, tr.btn_reset_store(), Some(palette::ACCENT_VIOLET_SOFT)).clicked() {
                let (_, msg) = winapps::reset_microsoft_store();
                app.status_text = msg;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::fluent_search_box(ui, &mut app.win_app_search, tr.search_winapps_hint(), 220.0);
            });
        });

        ui.add_space(4.0);

        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            theme::fluent_checkbox(ui, &mut app.win_app_delete_data, tr.chk_delete_appdata());
            if theme::fluent_checkbox(ui, &mut app.win_app_frameworks, tr.chk_show_frameworks()).changed()
                || theme::fluent_checkbox(ui, &mut app.win_app_non_removable, tr.chk_show_non_removable()).changed()
            {
                app.spawn_load_winapps();
            }
        });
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

    let mut ctx_action: Option<WinAppCtxAction> = None;

    theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .auto_shrink([false, false])
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(30.0))
            .column(Column::remainder().at_least(190.0))
            .column(Column::initial(160.0))
            .column(Column::initial(115.0))
            .column(Column::initial(70.0))
            .column(Column::initial(85.0))
            .column(Column::remainder().at_least(180.0))
            .sense(egui::Sense::click())
            .header(28.0, |mut h| {
                h.col(|ui| {
                    let all_checked = !visible.is_empty() && visible.iter().all(|&i| app.win_apps[i].selected);
                    let mut master = all_checked;
                    if theme::fluent_checkbox(ui, &mut master, "").changed() {
                        for &i in &visible {
                            app.win_apps[i].selected = master;
                        }
                    }
                });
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
                    let a = &mut app.win_apps[idx];
                    row.col(|ui| {
                        theme::fluent_checkbox(ui, &mut a.selected, "");
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(&a.name).truncate());
                        if !a.name.is_empty() {
                            r.on_hover_text(&a.name);
                        }
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&a.publisher).color(palette::TEXT_SECONDARY)).truncate());
                        if !a.publisher.is_empty() {
                            r.on_hover_text(&a.publisher);
                        }
                    });
                    row.col(|ui| { ui.label(RichText::new(&a.version).color(palette::ACCENT_WINE_SOFT)); });
                    row.col(|ui| { ui.label(RichText::new(&a.architecture).color(palette::TEXT_MUTED)); });
                    row.col(|ui| { ui.label(RichText::new(&a.signature_kind).color(palette::TEXT_MUTED)); });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&a.package_full_name).color(palette::TEXT_MUTED)).truncate());
                        if !a.package_full_name.is_empty() {
                            r.on_hover_text(&a.package_full_name);
                        }
                    });
                    let loc = a.install_location.clone();
                    let pkg_full = a.package_full_name.clone();
                    let resp = row.response();
                    if resp.clicked() {
                        app.selected_winapp_idx = Some(idx);
                    }
                    resp.context_menu(|ui| {
                        if ui.button(tr.ribbon_uninstall()).clicked() {
                            ctx_action = Some(WinAppCtxAction::Uninstall(idx));
                            ui.close_menu();
                        }
                        if ui.button(tr.btn_reset_winapp()).clicked() {
                            ctx_action = Some(WinAppCtxAction::ResetApp(idx));
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr.ctx_open_in_store()).clicked() {
                            ctx_action = Some(WinAppCtxAction::OpenInStore(idx));
                            ui.close_menu();
                        }
                        if !loc.is_empty() && ui.button(tr.ctx_open_install_folder()).clicked() {
                            ctx_action = Some(WinAppCtxAction::OpenFolder(loc.clone()));
                            ui.close_menu();
                        }
                        if !pkg_full.is_empty() && ui.button(tr.ctx_copy_package_name()).clicked() {
                            ctx_action = Some(WinAppCtxAction::CopyPackageName(pkg_full.clone()));
                            ui.close_menu();
                        }
                    });
                });
            });
    });

    if let Some(action) = ctx_action {
        match action {
            WinAppCtxAction::Uninstall(idx) => {
                if let Some(pkg) = app.win_apps.get(idx).cloned() {
                    app.confirm_dialog = Some(ConfirmAction::RemoveWinApp {
                        app: pkg,
                        delete_data: app.win_app_delete_data,
                    });
                }
            }
            WinAppCtxAction::ResetApp(idx) => {
                if let Some(pkg) = app.win_apps.get(idx).cloned() {
                    app.spawn_reset_winapp(pkg);
                }
            }
            WinAppCtxAction::OpenInStore(idx) => {
                if let Some(pkg) = app.win_apps.get(idx) {
                    let _ = winapps::open_in_microsoft_store(pkg);
                }
            }
            WinAppCtxAction::OpenFolder(dir) => {
                system_tools::open_in_explorer(&dir, false);
            }
            WinAppCtxAction::CopyPackageName(name) => {
                ui.ctx().copy_text(name);
            }
        }
    }
}

pub fn show_extensions(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    let has_sel = app.selected_ext_idx.is_some();
    let has_path = app
        .selected_ext_idx
        .and_then(|idx| app.extensions.get(idx))
        .is_some_and(|e| !e.path.is_empty());

    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            ui.add_enabled_ui(has_sel, |ui| {
                if theme::danger_icon_button(ui, IconKind::Uninstall, tr.btn_remove_ext()).clicked() {
                    if let Some(idx) = app.selected_ext_idx {
                        if let Some(ext) = app.extensions.get(idx).cloned() {
                            app.confirm_dialog = Some(ConfirmAction::RemoveExtension { ext });
                        }
                    }
                }
            });
            ui.add_enabled_ui(has_sel && has_path, |ui| {
                if theme::icon_button(ui, IconKind::Folder, tr.btn_open_ext_folder(), None).clicked() {
                    if let Some(idx) = app.selected_ext_idx {
                        if let Some(ext) = app.extensions.get(idx) {
                            if !ext.path.is_empty() {
                                system_tools::open_in_explorer(&ext.path, false);
                            }
                        }
                    }
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::fluent_search_box(ui, &mut app.ext_search, tr.search_ext_hint(), 250.0);
            });
        });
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
            .auto_shrink([false, false])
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
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(&x.name).truncate());
                        if !x.name.is_empty() {
                            r.on_hover_text(&x.name);
                        }
                    });
                    row.col(|ui| { ui.label(RichText::new(&x.version).color(palette::TEXT_SECONDARY)); });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&x.description).color(palette::TEXT_SECONDARY)).truncate());
                        if !x.description.is_empty() {
                            r.on_hover_text(&x.description);
                        }
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&x.id).color(palette::TEXT_MUTED)).truncate());
                        if !x.id.is_empty() {
                            r.on_hover_text(&x.id);
                        }
                    });
                    if row.response().clicked() {
                        app.selected_ext_idx = Some(idx);
                    }
                });
            });
    });
}
