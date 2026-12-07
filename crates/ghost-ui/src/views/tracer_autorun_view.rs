use crate::app::{AutorunSubTab, ConfirmAction, GhostApp};
use crate::icons::IconKind;
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui};
use egui_extras::{Column, TableBuilder};
use ghost_core::autorun;
use ghost_core::models::AutorunSourceKind;
use ghost_core::system_tools;
use ghost_core::tracer;

enum AutorunCtxAction {
    OpenRegEdit(String),
    OpenFile(String),
    CopyCommand(String),
}

pub fn show_traced(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();
    let has_active_trace = app.active_trace.is_some();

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
                ui.add_enabled_ui(!has_active_trace, |ui| {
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
    });

    ui.add_space(8.0);

    // Manual Start/Stop Live Trace Bar & Export/Import Trace Logs
    if let Some(ref sess) = app.active_trace {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        let (files, folders) = tracer::active_trace_counts(sess);
        let elapsed = tracer::active_trace_elapsed_secs(sess);
        let live_msg = tr.tracer_live_monitoring(&sess.program_name, files, folders, elapsed);
        let mut stop_and_save = false;
        let mut cancel_manual = false;

        Frame::new()
            .fill(Color32::from_rgb(36, 15, 28))
            .stroke(Stroke::new(1.5, palette::ACCENT_WINE_BRIGHT))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                    ui.add(egui::Spinner::new().size(14.0).color(palette::ACCENT_WINE_BRIGHT));
                    ui.label(RichText::new(&live_msg).strong().size(12.5).color(Color32::WHITE));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::secondary_button(ui, tr.btn_cancel_trace()).clicked() {
                            cancel_manual = true;
                        }
                        if theme::primary_icon_button(ui, IconKind::Check, tr.btn_stop_save_trace()).clicked() {
                            stop_and_save = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(RichText::new(tr.tracer_live_hint()).size(11.5).color(palette::TEXT_SECONDARY));
            });

        if stop_and_save {
            app.stop_and_save_manual_trace();
        } else if cancel_manual {
            app.cancel_manual_trace();
        }
    } else {
        let mut start_manual = false;
        let mut import_clicked = false;
        let mut export_clicked = false;
        let has_trace_sel = app.selected_trace_idx.is_some();

        theme::win11_toolbar_frame().show(ui, |ui| {
            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                theme::fluent_search_box(ui, &mut app.manual_trace_name, tr.tracer_manual_name_hint(), 220.0);
                if theme::violet_icon_button(ui, IconKind::Tracer, tr.btn_start_manual_trace()).clicked() {
                    start_manual = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(has_trace_sel, |ui| {
                        if theme::icon_button(
                            ui,
                            IconKind::ExportHtml,
                            tr.btn_export_trace(),
                            Some(palette::ACCENT_VIOLET_SOFT),
                        )
                        .clicked()
                        {
                            export_clicked = true;
                        }
                    });
                    if theme::icon_button(ui, IconKind::Folder, tr.btn_import_trace(), None).clicked() {
                        import_clicked = true;
                    }
                });
            });
        });

        if start_manual {
            app.start_manual_trace();
        }
        if import_clicked {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Trace Log (JSON)", &["json"])
                .pick_file()
            {
                match tracer::import_trace_log(&app.store, &path) {
                    Ok(log) => {
                        app.traces = app.store.load_all_traces();
                        app.status_text = tr.status_trace_imported(&log.program_name);
                    }
                    Err(err) => app.status_text = err,
                }
            }
        }
        if export_clicked {
            if let Some(trace) = app.selected_trace_idx.and_then(|i| app.traces.get(i)).cloned() {
                let safe_name: String = trace
                    .program_name
                    .chars()
                    .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
                    .collect();
                let default_file = format!("{safe_name}.tracelog.json");
                if let Some(dest) = rfd::FileDialog::new()
                    .set_file_name(&default_file)
                    .add_filter("Trace Log (JSON)", &["json"])
                    .save_file()
                {
                    match tracer::export_trace_log(&trace, &dest) {
                        Ok(()) => app.status_text = tr.status_trace_exported(&dest.display().to_string()),
                        Err(err) => app.status_text = err,
                    }
                }
            }
        }
    }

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

    // Top sub-tab pill selector: Startup Items | Scheduled Tasks
    theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
        for (tab, lbl) in [
            (AutorunSubTab::Startup, tr.autorun_tab_startup()),
            (AutorunSubTab::ScheduledTasks, tr.autorun_tab_tasks()),
        ] {
            let active = app.autorun_sub_tab == tab;
            let btn = egui::Button::new(
                RichText::new(lbl)
                    .size(12.5)
                    .strong()
                    .color(if active { Color32::WHITE } else { palette::TEXT_SECONDARY }),
            )
            .fill(if active { palette::ACCENT_WINE } else { palette::BG_ELEVATED })
            .stroke(Stroke::new(
                1.0,
                if active { palette::ACCENT_WINE_BRIGHT } else { palette::BORDER_SUBTLE },
            ))
            .corner_radius(CornerRadius::same(14));
            if ui.add(btn).clicked() {
                app.autorun_sub_tab = tab;
                if tab == AutorunSubTab::ScheduledTasks && !app.scheduled_tasks_loaded {
                    app.spawn_load_scheduled_tasks();
                }
            }
        }
    });

    ui.add_space(6.0);

    match app.autorun_sub_tab {
        AutorunSubTab::Startup => show_autorun_startup(app, ui),
        AutorunSubTab::ScheduledTasks => show_autorun_tasks(app, ui),
    }
}

fn show_autorun_startup(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();
    let has_sel = app.selected_autorun_idx.is_some();
    let has_exe = app
        .selected_autorun_idx
        .and_then(|idx| app.autoruns.get(idx))
        .is_some_and(|e| !e.executable_path.is_empty());
    let has_invalid = app.autoruns.iter().any(|a| !a.file_exists);

    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            if theme::primary_icon_button(ui, IconKind::Plus, tr.btn_add_startup_entry()).clicked() {
                app.add_autorun_open = true;
                app.add_autorun_opened_at = ui.ctx().input(|i| i.time);
            }
            ui.add_enabled_ui(has_sel, |ui| {
                if theme::violet_icon_button(ui, IconKind::Power, tr.btn_enable_disable()).clicked() {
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
                theme::fluent_search_box(ui, &mut app.autorun_search, tr.search_autorun_hint(), 200.0);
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
            .column(Column::initial(96.0))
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
                        } else if a.is_running {
                            (tr.status_running(), palette::SUCCESS)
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

fn show_autorun_tasks(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();
    let has_sel = app.selected_task_idx.is_some();

    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            ui.add_enabled_ui(has_sel, |ui| {
                if theme::primary_icon_button(ui, IconKind::Power, tr.btn_enable_disable()).clicked() {
                    if let Some(idx) = app.selected_task_idx {
                        if let Some(task) = app.scheduled_tasks.get_mut(idx) {
                            let target = !task.is_enabled;
                            let (ok, msg) = autorun::set_scheduled_task_enabled(&task.task_path, &task.task_name, target);
                            if ok {
                                task.is_enabled = target;
                            }
                            app.status_text = msg;
                        }
                    }
                }
                if theme::danger_icon_button(ui, IconKind::Uninstall, tr.btn_delete_entry()).clicked() {
                    if let Some(idx) = app.selected_task_idx {
                        if let Some(task) = app.scheduled_tasks.get(idx).cloned() {
                            app.confirm_dialog = Some(ConfirmAction::DeleteScheduledTask { task });
                        }
                    }
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::fluent_search_box(ui, &mut app.task_search, tr.search_tasks_hint(), 240.0);
            });
        });
    });

    ui.add_space(8.0);
    let q = app.task_search.trim().to_lowercase();
    let visible: Vec<usize> = app
        .scheduled_tasks
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            q.is_empty()
                || t.task_name.to_lowercase().contains(&q)
                || t.task_path.to_lowercase().contains(&q)
                || t.author.to_lowercase().contains(&q)
                || t.action.to_lowercase().contains(&q)
        })
        .map(|(i, _)| i)
        .collect();

    let mut copy_action: Option<String> = None;

    theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .auto_shrink([false, false])
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::initial(92.0))
            .column(Column::initial(195.0).at_least(130.0))
            .column(Column::initial(145.0).at_least(90.0))
            .column(Column::initial(135.0).at_least(90.0))
            .column(Column::remainder().at_least(220.0))
            .sense(egui::Sense::click())
            .header(28.0, |mut h| {
                for t in [
                    tr.col_status(),
                    tr.col_task_name(),
                    tr.col_task_path(),
                    tr.col_task_author(),
                    tr.col_task_action(),
                ] {
                    h.col(|ui| {
                        ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(12.0));
                    });
                }
            })
            .body(|body| {
                body.rows(29.0, visible.len(), |mut row| {
                    let idx = visible[row.index()];
                    row.set_selected(app.selected_task_idx == Some(idx));
                    let t = &app.scheduled_tasks[idx];
                    row.col(|ui| {
                        let (lbl, col) = if t.is_enabled {
                            (tr.status_enabled(), palette::SUCCESS)
                        } else {
                            (tr.status_disabled(), palette::WARNING)
                        };
                        let r = ui.label(RichText::new(lbl).color(col).strong());
                        if !t.status.is_empty() {
                            r.on_hover_text(&t.status);
                        }
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(&t.task_name).truncate());
                        if !t.task_name.is_empty() {
                            r.on_hover_text(&t.task_name);
                        }
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&t.task_path).color(palette::ACCENT_VIOLET_SOFT)).truncate());
                        if !t.task_path.is_empty() {
                            r.on_hover_text(&t.task_path);
                        }
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&t.author).color(palette::TEXT_MUTED)).truncate());
                        if !t.author.is_empty() {
                            r.on_hover_text(&t.author);
                        }
                    });
                    row.col(|ui| {
                        let r = ui.add(egui::Label::new(RichText::new(&t.action).color(palette::TEXT_SECONDARY)).truncate());
                        if !t.action.is_empty() {
                            r.on_hover_text(&t.action);
                        }
                    });
                    let resp = row.response();
                    if resp.clicked() {
                        app.selected_task_idx = Some(idx);
                    }
                    let act = t.action.clone();
                    resp.context_menu(|ui| {
                        if !act.is_empty() && ui.button(tr.ctx_copy_path()).clicked() {
                            copy_action = Some(act.clone());
                            ui.close_menu();
                        }
                    });
                });
            });
    });

    if let Some(cmd) = copy_action {
        ui.ctx().copy_text(cmd);
    }
}
