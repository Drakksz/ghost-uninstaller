use crate::app::{ConfirmAction, GhostApp};
use crate::icons::IconKind;
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Layout, Margin, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use ghost_core::autorun;
use ghost_core::models::AutorunSourceKind;
use ghost_core::system_tools;

enum AutorunCtxAction {
    OpenRegEdit(String),
    OpenFile(String),
    CopyCommand(String),
}

pub fn show_traced(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    theme::card_frame().show(ui, |ui| {
        theme::aligned_row(ui, 46.0, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(tr.tracer_banner_title()).size(15.0).strong().color(palette::ACCENT_WINE_SOFT));
                ui.label(RichText::new(tr.tracer_banner_desc()).color(palette::TEXT_SECONDARY).size(12.0));
            });
            let has_trace_sel = app.selected_trace_idx.is_some();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(has_trace_sel, |ui| {
                    if theme::secondary_button(ui, tr.btn_delete_trace()).clicked() {
                        if let Some(idx) = app.selected_trace_idx {
                            if let Some(t) = app.traces.get(idx).cloned() {
                                app.store.delete_trace(&t.id);
                                app.traces = app.store.load_all_traces();
                                app.selected_trace_idx = None;
                                app.status_text = tr.deleted_trace(&t.program_name);
                            }
                        }
                    }
                    if theme::danger_icon_button(ui, IconKind::Uninstall, tr.btn_traced_uninstall()).clicked() {
                        if let Some(idx) = app.selected_trace_idx {
                            if let Some(t) = app.traces.get(idx).cloned() {
                                app.open_preloaded_trace_leftovers(&t);
                            }
                        }
                    }
                });
                if theme::primary_icon_button(ui, IconKind::Plus, tr.btn_install_trace()).clicked() {
                    if let Some(file) = rfd::FileDialog::new()
                        .add_filter(tr.filter_installers(), &["exe", "msi"])
                        .pick_file()
                    {
                        app.spawn_trace_installer(file.to_string_lossy().to_string());
                    }
                }
            });
        });
    });

    ui.add_space(10.0);

    theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .auto_shrink([false, false])
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::remainder().at_least(180.0))
            .column(Column::initial(135.0))
            .column(Column::initial(70.0))
            .column(Column::initial(70.0))
            .column(Column::initial(85.0))
            .column(Column::remainder().at_least(220.0))
            .sense(egui::Sense::click())
            .header(28.0, |mut h| {
                for t in [
                    tr.col_program_name(),
                    tr.col_captured_at(),
                    tr.col_files(),
                    tr.col_folders(),
                    tr.col_reg_keys(),
                    tr.col_installer_path(),
                ] {
                    h.col(|ui| {
                        ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(12.0));
                    });
                }
            })
            .body(|body| {
                body.rows(29.0, app.traces.len(), |mut row| {
                    let idx = row.index();
                    row.set_selected(app.selected_trace_idx == Some(idx));
                    let t = &app.traces[idx];
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(&t.program_name).truncate());
                        if !t.program_name.is_empty() {
                            r.on_hover_text(&t.program_name);
                        }
                    });
                    row.col(|ui| {
                        ui.label(
                            RichText::new(t.completed_utc.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
                                .color(palette::TEXT_MUTED),
                        );
                    });
                    row.col(|ui| { ui.label(RichText::new(t.added_files.len().to_string()).color(palette::ACCENT_WINE_SOFT)); });
                    row.col(|ui| { ui.label(RichText::new(t.added_folders.len().to_string()).color(palette::ACCENT_WINE_SOFT)); });
                    row.col(|ui| { ui.label(RichText::new(t.added_registry_keys.len().to_string()).color(palette::ACCENT_VIOLET_SOFT)); });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&t.installer_path).color(palette::TEXT_SECONDARY)).truncate());
                        if !t.installer_path.is_empty() {
                            r.on_hover_text(&t.installer_path);
                        }
                    });
                    if row.response().clicked() {
                        app.selected_trace_idx = Some(idx);
                    }
                });
            });
    });
}

pub fn show_autorun(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    let has_sel = app.selected_autorun_idx.is_some();
    let has_exe = app
        .selected_autorun_idx
        .and_then(|idx| app.autoruns.get(idx))
        .is_some_and(|e| !e.executable_path.is_empty());
    let has_invalid = app.autoruns.iter().any(|a| !a.file_exists);

    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            ui.add_enabled_ui(has_sel, |ui| {
                if theme::primary_icon_button(ui, IconKind::Power, tr.btn_enable_disable()).clicked() {
                    if let Some(idx) = app.selected_autorun_idx {
                        if let Some(entry) = app.autoruns.get_mut(idx) {
                            let target = !entry.is_enabled;
                            let (_, msg) = autorun::set_entry_enabled(entry, target);
                            app.status_text = msg;
                        }
                    }
                }
                if theme::danger_icon_button(ui, IconKind::Uninstall, tr.btn_delete_entry()).clicked() {
                    if let Some(idx) = app.selected_autorun_idx {
                        if let Some(entry) = app.autoruns.get(idx).cloned() {
                            app.confirm_dialog = Some(ConfirmAction::DeleteAutorun { entry });
                        }
                    }
                }
            });
            ui.add_enabled_ui(has_sel && has_exe, |ui| {
                if theme::icon_button(ui, IconKind::Folder, tr.btn_open_file_location(), None).clicked() {
                    if let Some(idx) = app.selected_autorun_idx {
                        if let Some(entry) = app.autoruns.get(idx) {
                            if !entry.executable_path.is_empty() && std::path::Path::new(&entry.executable_path).exists() {
                                system_tools::open_in_explorer(&entry.executable_path, true);
                            }
                        }
                    }
                }
            });
            ui.add_enabled_ui(has_invalid, |ui| {
                if theme::icon_button(ui, IconKind::Warning, tr.btn_remove_invalid_autoruns(), Some(palette::WARNING)).clicked() {
                    let broken: Vec<_> = app.autoruns.iter().filter(|a| !a.file_exists).cloned().collect();
                    for entry in broken {
                        let _ = autorun::delete_entry(&entry);
                    }
                    app.selected_autorun_idx = None;
                    app.spawn_load_autoruns();
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::fluent_search_box(ui, &mut app.autorun_search, tr.search_autorun_hint(), 220.0);
            });
        });
    });

    ui.add_space(8.0);
    let q = app.autorun_search.trim().to_lowercase();
    let visible: Vec<usize> = app
        .autoruns
        .iter()
        .enumerate()
        .filter(|(_, a)| q.is_empty() || a.name.to_lowercase().contains(&q) || a.command.to_lowercase().contains(&q))
        .map(|(i, _)| i)
        .collect();

    let mut ctx_action: Option<AutorunCtxAction> = None;

    theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .auto_shrink([false, false])
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::initial(92.0))
            .column(Column::initial(175.0).at_least(120.0))
            .column(Column::initial(185.0))
            .column(Column::remainder().at_least(260.0))
            .sense(egui::Sense::click())
            .header(28.0, |mut h| {
                for t in [tr.col_status(), tr.col_startup_name(), tr.col_location(), tr.col_command()] {
                    h.col(|ui| {
                        ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(12.0));
                    });
                }
            })
            .body(|body| {
                body.rows(29.0, visible.len(), |mut row| {
                    let idx = visible[row.index()];
                    row.set_selected(app.selected_autorun_idx == Some(idx));
                    let a = &app.autoruns[idx];
                    row.col(|ui| {
                        let (lbl, col) = if !a.file_exists {
                            (tr.status_invalid_file(), palette::DANGER)
                        } else if a.is_enabled {
                            (tr.status_enabled(), palette::SUCCESS)
                        } else {
                            (tr.status_disabled(), palette::WARNING)
                        };
                        ui.label(RichText::new(lbl).color(col).strong());
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(&a.name).truncate());
                        if !a.name.is_empty() {
                            r.on_hover_text(&a.name);
                        }
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&a.location_display).color(palette::ACCENT_VIOLET_SOFT)).truncate());
                        if !a.location_display.is_empty() {
                            r.on_hover_text(&a.location_display);
                        }
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&a.command).color(palette::TEXT_SECONDARY)).truncate());
                        if !a.command.is_empty() {
                            r.on_hover_text(&a.command);
                        }
                    });
                    let resp = row.response();
                    if resp.clicked() {
                        app.selected_autorun_idx = Some(idx);
                    }
                    let full_reg = if a.key_path.is_empty() {
                        String::new()
                    } else if matches!(a.source_kind, AutorunSourceKind::RegistryWow6432Run) {
                        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run".to_string()
                    } else {
                        format!("{}\\{}", a.registry_hive, a.key_path)
                    };
                    let exe_path = a.executable_path.clone();
                    let file_exists = a.file_exists;
                    let cmd_str = a.command.clone();
                    resp.context_menu(|ui| {
                        if !full_reg.is_empty() && ui.button(tr.ctx_open_in_regedit()).clicked() {
                            ctx_action = Some(AutorunCtxAction::OpenRegEdit(full_reg.clone()));
                            ui.close_menu();
                        }
                        if !exe_path.is_empty() && file_exists && ui.button(tr.btn_open_file_location()).clicked() {
                            ctx_action = Some(AutorunCtxAction::OpenFile(exe_path.clone()));
                            ui.close_menu();
                        }
                        if !cmd_str.is_empty() && ui.button(tr.ctx_copy_path()).clicked() {
                            ctx_action = Some(AutorunCtxAction::CopyCommand(cmd_str.clone()));
                            ui.close_menu();
                        }
                    });
                });
            });
    });

    if let Some(action) = ctx_action {
        match action {
            AutorunCtxAction::OpenRegEdit(reg) => {
                let _ = system_tools::open_in_regedit(&reg);
            }
            AutorunCtxAction::OpenFile(exe) => {
                system_tools::open_in_explorer(&exe, true);
            }
            AutorunCtxAction::CopyCommand(cmd) => {
                ui.ctx().copy_text(cmd);
            }
        }
    }
}
