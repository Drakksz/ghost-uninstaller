use crate::app::{BgEvent, GhostApp};
use crate::icons::{self, IconKind};
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, StrokeKind, Ui};
use egui_extras::{Column, TableBuilder};
use ghost_core::models::{format_bytes, ScanMode};
use ghost_core::system_tools;
use ghost_core::updater;

pub fn show_tools(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();
    let mut launch_idx: Option<usize> = None;

    // Win11 Category Filter Pills (centered, localized)
    theme::win11_toolbar_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for &cat in &["All", "Diagnostics", "System", "Storage", "Security", "Recovery", "Hardware", "Network", "Shell"] {
                let active = app.tools_category_filter == cat;
                let btn = egui::Button::new(
                    RichText::new(tr.tool_cat(cat))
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
                    app.tools_category_filter = cat.to_string();
                }
            }
        });
    });

    ui.add_space(10.0);

    let filtered: Vec<usize> = app
        .windows_tools
        .iter()
        .enumerate()
        .filter(|(_, t)| app.tools_category_filter == "All" || t.category == app.tools_category_filter)
        .map(|(i, _)| i)
        .collect();

    egui::ScrollArea::vertical().show(ui, |ui| {
        let avail_w = ui.available_width().max(320.0);
        let spacing = 12.0;
        let cols = ((avail_w + spacing) / 320.0).floor().clamp(1.0, 4.0) as usize;
        let card_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).floor().max(240.0);
        let card_h = 132.0;

        for row_chunk in filtered.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing;
                for &idx in row_chunk {
                    let tool = &app.windows_tools[idx];
                    let icon_kind = icons::tool_icon_kind(tool.id);
                    ui.allocate_ui_with_layout(
                        egui::vec2(card_w, card_h),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            Frame::new()
                                .fill(palette::BG_SURFACE)
                                .stroke(Stroke::new(1.0, palette::BORDER_SUBTLE))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::same(14))
                                .show(ui, |ui| {
                                    ui.set_min_size(egui::vec2(card_w - 28.0, card_h - 28.0));
                                    ui.set_max_size(egui::vec2(card_w - 28.0, card_h - 28.0));

                                    // Top Row: Vector Win11 Icon Tile + Localized Tool Name & Category
                                    ui.horizontal(|ui| {
                                        let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                                        let p = ui.painter();
                                        p.rect_filled(icon_rect, CornerRadius::same(8), Color32::from_rgb(46, 18, 34));
                                        p.rect_stroke(
                                            icon_rect,
                                            CornerRadius::same(8),
                                            Stroke::new(1.0, Color32::from_rgb(138, 32, 66)),
                                            StrokeKind::Inside,
                                        );
                                        icons::paint_icon_in_rect(p, icon_rect.shrink(8.0), icon_kind, palette::ACCENT_WINE_SOFT);

                                        ui.add_space(4.0);
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(tr.tool_name(tool.id)).strong().size(13.5).color(Color32::WHITE));
                                            ui.label(RichText::new(tr.tool_cat(tool.category)).size(11.0).color(palette::ACCENT_VIOLET_SOFT));
                                        });
                                    });

                                    ui.add_space(6.0);

                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(tr.tool_desc(tool.id))
                                                .color(palette::TEXT_SECONDARY)
                                                .size(11.8),
                                        )
                                        .wrap(),
                                    );

                                    ui.with_layout(Layout::bottom_up(Align::RIGHT), |ui| {
                                        if theme::primary_icon_button(ui, IconKind::ExternalLink, tr.btn_launch()).clicked() {
                                            launch_idx = Some(idx);
                                        }
                                    });
                                });
                        },
                    );
                }
            });
            ui.add_space(spacing);
        }
    });

    if let Some(i) = launch_idx {
        let (_, msg) = system_tools::launch_windows_tool(&app.windows_tools[i]);
        app.status_text = msg;
    }
}

pub fn show_backups(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    let has_backup_sel = app.selected_backup_idx.is_some();

    theme::aligned_row(ui, 24.0, |ui| {
        ui.label(RichText::new(tr.backups_heading()).strong().size(14.5));
    });
    ui.add_space(4.0);

    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            if theme::primary_icon_button(ui, IconKind::Restore, tr.btn_new_restore_point()).clicked() {
                app.busy = true;
                app.status_text = tr.status_creating_restore_point().into();
                let tx = app.tx.clone();
                let store = app.store.clone();
                std::thread::spawn(move || {
                    let (_, msg) = system_tools::create_restore_point(
                        &store,
                        &format!("Ghost Manual Restore Point ({})", chrono::Local::now().format("%Y-%m-%d %H:%M")),
                    );
                    let _ = tx.send(BgEvent::SimpleToast(msg));
                });
            }
            if theme::violet_icon_button(ui, IconKind::Plus, tr.btn_backup_hklm()).clicked() {
                app.busy = true;
                app.status_text = tr.status_exporting_hklm().into();
                let tx = app.tx.clone();
                let store = app.store.clone();
                std::thread::spawn(move || {
                    let (_, _, msg) = system_tools::export_registry_backup(
                        &store,
                        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                        "Full_HKLM_Uninstall_Branch",
                    );
                    let _ = tx.send(BgEvent::SimpleToast(msg));
                });
            }
            ui.add_enabled_ui(has_backup_sel, |ui| {
                if theme::secondary_button(ui, tr.btn_restore_selected()).clicked() {
                    if let Some(idx) = app.selected_backup_idx {
                        if let Some(rec) = app.backups.get(idx).cloned() {
                            if rec.kind == "RegistryBackup" {
                                let (_, msg) = system_tools::restore_registry_backup(&rec);
                                app.status_text = msg;
                            }
                        }
                    }
                }
                if theme::danger_button(ui, tr.btn_delete_selected()).clicked() {
                    if let Some(idx) = app.selected_backup_idx {
                        if let Some(rec) = app.backups.get(idx).cloned() {
                            system_tools::delete_backup(&app.store, &rec);
                            app.backups = app.store.load_backups();
                            app.selected_backup_idx = None;
                            app.status_text = tr.deleted_backup(&rec.description);
                        }
                    }
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::icon_button(ui, IconKind::ExternalLink, tr.btn_open_rstrui(), Some(palette::ACCENT_VIOLET_SOFT)).clicked() {
                    let _ = std::process::Command::new("rstrui.exe").spawn();
                }
            });
        });
    });

    ui.add_space(6.0);
    let half_h = (ui.available_height() * 0.42).max(140.0);

    theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
        ui.push_id("backups_tbl", |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .auto_shrink([false, false])
                .max_scroll_height(half_h)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::initial(135.0))
                .column(Column::initial(145.0))
                .column(Column::initial(220.0))
                .column(Column::initial(85.0))
                .column(Column::remainder().at_least(200.0))
                .sense(egui::Sense::click())
                .header(26.0, |mut h| {
                    for t in [
                        tr.col_created(),
                        tr.col_kind(),
                        tr.col_description(),
                        tr.col_size(),
                        tr.col_backup_file(),
                    ] {
                        h.col(|ui| {
                            ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(12.0));
                        });
                    }
                })
                .body(|body| {
                    body.rows(27.0, app.backups.len(), |mut row| {
                        let idx = row.index();
                        row.set_selected(app.selected_backup_idx == Some(idx));
                        let b = &app.backups[idx];
                        row.col(|ui| {
                            ui.label(
                                RichText::new(b.created_utc.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
                                    .color(palette::TEXT_MUTED),
                            );
                        });
                        row.col(|ui| { ui.label(RichText::new(tr.backup_kind_label(&b.kind)).color(palette::ACCENT_WINE_SOFT)); });
                        row.col(|ui| {
                            let r = ui.add(egui::Label::new(&b.description).truncate());
                            if !b.description.is_empty() {
                                r.on_hover_text(&b.description);
                            }
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(if b.size_bytes > 0 { format_bytes(b.size_bytes) } else { "—".into() })
                                    .color(palette::TEXT_SECONDARY),
                            );
                        });
                        row.col(|ui| {
                            let r = ui.add(egui::Label::new(RichText::new(&b.file_path).color(palette::TEXT_MUTED)).truncate());
                            if !b.file_path.is_empty() {
                                r.on_hover_text(&b.file_path);
                            }
                        });
                        if row.response().clicked() {
                            app.selected_backup_idx = Some(idx);
                        }
                    });
                });
        });
    });

    ui.add_space(10.0);
    theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
        ui.label(RichText::new(tr.history_heading()).strong().size(14.5));
        if theme::secondary_button(ui, tr.btn_clear_history()).clicked() {
            app.store.clear_history();
            app.history.clear();
            app.status_text = tr.history_cleared().into();
        }
    });
    ui.add_space(6.0);

    theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
        ui.push_id("history_tbl", |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .auto_shrink([false, false])
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::initial(135.0))
                .column(Column::initial(135.0))
                .column(Column::initial(200.0))
                .column(Column::initial(65.0))
                .column(Column::initial(85.0))
                .column(Column::remainder().at_least(200.0))
                .header(26.0, |mut h| {
                    for t in [
                        tr.col_timestamp(),
                        tr.col_action(),
                        tr.col_program(),
                        tr.col_items(),
                        tr.col_freed(),
                        tr.col_notes(),
                    ] {
                        h.col(|ui| {
                            ui.label(RichText::new(t).strong().color(palette::TEXT_SECONDARY).size(12.0));
                        });
                    }
                })
                .body(|body| {
                    body.rows(27.0, app.history.len(), |mut row| {
                        let h = &app.history[row.index()];
                        row.col(|ui| {
                            ui.label(
                                RichText::new(h.timestamp_utc.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
                                    .color(palette::TEXT_MUTED),
                            );
                        });
                        row.col(|ui| { ui.label(RichText::new(&h.action_type).color(palette::ACCENT_VIOLET_SOFT)); });
                        row.col(|ui| {
                            let r = ui.add(egui::Label::new(&h.program_name).truncate());
                            if !h.program_name.is_empty() {
                                r.on_hover_text(&h.program_name);
                            }
                        });
                        row.col(|ui| { ui.label(h.leftovers_removed.to_string()); });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(if h.bytes_freed > 0 { format_bytes(h.bytes_freed) } else { "—".into() })
                                    .color(palette::SUCCESS),
                            );
                        });
                        row.col(|ui| {
                            let r = ui.add(egui::Label::new(RichText::new(&h.notes).color(palette::TEXT_SECONDARY)).truncate());
                            if !h.notes.is_empty() {
                                r.on_hover_text(&h.notes);
                            }
                        });
                    });
                });
        });
    });
}

pub fn show_settings(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    egui::ScrollArea::vertical().show(ui, |ui| {
        let card_w = (ui.available_width() - 28.0).clamp(520.0, 760.0);

        // Card 1: General Settings
        theme::card_frame().show(ui, |ui| {
            ui.set_min_width(card_w);
            ui.set_max_width(card_w);
            ui.label(RichText::new(tr.settings_heading()).size(17.0).strong().color(palette::ACCENT_WINE_SOFT));
            ui.add_space(12.0);

            // Language row (EN | PT-BR)
            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                ui.label(RichText::new(tr.language_label()).color(palette::TEXT_SECONDARY));
                if theme::language_switcher(ui, &mut app.settings.language) {
                    let _ = app.store.save_settings(&app.settings);
                    app.status_text = app.tr().status_language_changed().into();
                }
                ui.label(RichText::new(tr.language_hint()).size(11.5).color(palette::TEXT_MUTED));
            });

            ui.add_space(12.0);
            ui.label(RichText::new(tr.portable_dir_label()).color(palette::TEXT_SECONDARY));
            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                let mut dir_str = app.store.root_dir.to_string_lossy().to_string();
                let dir_w = (card_w - 150.0).clamp(320.0, 560.0);
                ui.add_enabled(
                    false,
                    egui::TextEdit::singleline(&mut dir_str)
                        .desired_width(dir_w)
                        .min_size(egui::vec2(dir_w, CONTROL_HEIGHT))
                        .vertical_align(Align::Center),
                );
                if theme::icon_button(ui, IconKind::Folder, tr.open_folder(), None).clicked() {
                    system_tools::open_in_explorer(&app.store.root_dir.to_string_lossy(), false);
                }
            });
            ui.add_space(12.0);

            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                ui.label(RichText::new(tr.default_scan_mode_label()).color(palette::TEXT_SECONDARY));
                egui::ComboBox::from_id_salt("default_scan_mode")
                    .selected_text(tr.scan_mode(app.settings.default_scan_mode))
                    .show_ui(ui, |ui| {
                        for m in [ScanMode::Safe, ScanMode::Moderate, ScanMode::Advanced] {
                            ui.selectable_value(&mut app.settings.default_scan_mode, m, tr.scan_mode(m));
                        }
                    });
            });
            ui.add_space(10.0);

            theme::fluent_checkbox(ui, &mut app.settings.send_leftovers_to_recycle_bin, tr.chk_recycle_bin_default());
            theme::fluent_checkbox(ui, &mut app.settings.create_registry_backup_before_uninstall, tr.chk_auto_reg_backup());
            theme::fluent_checkbox(ui, &mut app.settings.create_restore_point_before_uninstall, tr.chk_auto_restore_point());
            theme::fluent_checkbox(ui, &mut app.settings.shell_context_menu_enabled, tr.chk_shell_context_menu());
            theme::fluent_checkbox(ui, &mut app.settings.auto_check_updates, tr.chk_auto_check_updates());

            ui.add_space(14.0);
            if theme::primary_icon_button(ui, IconKind::Check, tr.btn_save_settings()).clicked() {
                let exe = std::env::current_exe()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                let (shell_ok, shell_msg) = system_tools::set_shell_context_menu(app.settings.shell_context_menu_enabled, &exe);
                if !shell_ok {
                    app.status_text = shell_msg;
                } else {
                    app.settings.custom_junk_patterns = app
                        .junk_patterns_input
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    match app.store.save_settings(&app.settings) {
                        Ok(()) => app.status_text = tr.settings_saved(&shell_msg),
                        Err(e) => app.status_text = tr.save_failed(&e),
                    }
                }
            }
        });

        ui.add_space(12.0);

        // Card 2: Software Updates & About
        theme::card_frame().show(ui, |ui| {
            ui.set_min_width(card_w);
            ui.set_max_width(card_w);

            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                icons::paint_icon(ui, IconKind::Refresh, 16.0, palette::ACCENT_VIOLET_SOFT);
                ui.label(RichText::new(tr.updates_heading()).size(16.5).strong().color(palette::ACCENT_WINE_SOFT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    theme::pill_badge(
                        ui,
                        &tr.updates_current_version(updater::CURRENT_VERSION),
                        palette::ACCENT_VIOLET_SOFT,
                    );
                });
            });

            ui.add_space(8.0);

            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                let busy = app.update_checking || app.update_downloading;
                if busy {
                    ui.add(egui::Spinner::new().size(14.0).color(palette::ACCENT_WINE_BRIGHT));
                    ui.label(RichText::new(&app.update_status_text).color(palette::ACCENT_WINE_SOFT).size(12.5));
                } else if app.available_update.is_some() {
                    theme::pill_badge_with_icon(ui, IconKind::QuickBolt, &app.update_status_text, palette::ACCENT_WINE_SOFT);
                } else if app.update_status_text == tr.updates_up_to_date(updater::CURRENT_VERSION) {
                    theme::pill_badge_with_icon(ui, IconKind::Check, &app.update_status_text, palette::SUCCESS);
                } else if app.update_status_text == tr.updates_no_release_yet() {
                    theme::pill_badge(ui, &app.update_status_text, palette::TEXT_SECONDARY);
                } else {
                    theme::pill_badge_with_icon(ui, IconKind::Warning, &app.update_status_text, palette::WARNING);
                }
            });

            ui.add_space(4.0);
            ui.label(RichText::new(tr.updates_sha256_note()).size(11.5).color(palette::TEXT_MUTED));
            ui.add_space(12.0);

            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                let busy = app.update_checking || app.update_downloading;
                ui.add_enabled_ui(!busy, |ui| {
                    if theme::primary_icon_button(ui, IconKind::Refresh, tr.updates_btn_check()).clicked() {
                        app.spawn_check_updates(false);
                    }
                });
                if app.available_update.is_some() {
                    ui.add_enabled_ui(!app.update_downloading, |ui| {
                        if theme::violet_icon_button(ui, IconKind::QuickBolt, tr.updates_btn_install()).clicked() {
                            app.update_modal_open = true;
                            app.update_modal_opened_at = ui.ctx().input(|i| i.time);
                        }
                    });
                }
                if theme::icon_button(ui, IconKind::ExternalLink, tr.updates_btn_open_github(), Some(palette::ACCENT_VIOLET_SOFT)).clicked() {
                    open_external_url(updater::GITHUB_REPO_URL);
                }
            });

            ui.add_space(8.0);
            ui.label(RichText::new(tr.footer_copyright()).size(11.5).color(palette::TEXT_MUTED));
        });

        ui.add_space(12.0);

        // Card 3: Scan Exclusions Manager
        theme::card_frame().show(ui, |ui| {
            ui.set_min_width(card_w);
            ui.set_max_width(card_w);

            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                icons::paint_icon(ui, IconKind::Shield, 16.0, palette::ACCENT_VIOLET_SOFT);
                ui.label(RichText::new(tr.exclusions_heading()).size(16.5).strong().color(palette::ACCENT_WINE_SOFT));
            });

            ui.add_space(4.0);
            ui.label(RichText::new(tr.exclusions_desc()).size(12.0).color(palette::TEXT_SECONDARY));
            ui.add_space(12.0);

            // Excluded Folders
            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                ui.label(RichText::new(tr.exclusions_folders_label()).strong().color(palette::TEXT_PRIMARY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::icon_button(ui, IconKind::Folder, tr.exclusions_add_folder(), Some(palette::ACCENT_WINE_SOFT)).clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            app.add_folder_exclusion(dir.to_string_lossy().to_string());
                        }
                    }
                });
            });
            ui.add_space(4.0);

            if app.settings.custom_excluded_folders.is_empty() {
                ui.label(RichText::new(tr.exclusions_empty()).size(12.0).color(palette::TEXT_MUTED));
            } else {
                let mut remove_dir_idx: Option<usize> = None;
                let path_w = (card_w - 36.0).max(180.0);
                for (idx, path) in app.settings.custom_excluded_folders.iter().enumerate() {
                    theme::aligned_row(ui, 26.0, |ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(path_w, 26.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                let r = ui.add(
                                    egui::Label::new(RichText::new(path).size(12.0).color(palette::TEXT_SECONDARY)).truncate(),
                                );
                                if !path.is_empty() {
                                    r.on_hover_text(path);
                                }
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::small_icon_button(ui, IconKind::Close, palette::TEXT_MUTED).clicked() {
                                remove_dir_idx = Some(idx);
                            }
                        });
                    });
                }
                if let Some(i) = remove_dir_idx {
                    app.settings.custom_excluded_folders.remove(i);
                    let _ = app.store.save_settings(&app.settings);
                }
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(10.0);

            // Excluded Registry Paths
            ui.label(RichText::new(tr.exclusions_registry_label()).strong().color(palette::TEXT_PRIMARY));
            ui.add_space(4.0);
            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                let reg_w = (card_w - 132.0).clamp(260.0, 580.0);
                let edit_resp = ui.add(
                    egui::TextEdit::singleline(&mut app.exclusions_reg_input)
                        .hint_text(RichText::new(tr.exclusions_reg_hint()).color(palette::TEXT_MUTED))
                        .desired_width(reg_w)
                        .min_size(egui::vec2(reg_w, CONTROL_HEIGHT))
                        .vertical_align(Align::Center),
                );
                let enter_pressed = edit_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let can_add = !app.exclusions_reg_input.trim().is_empty();
                let mut clicked_add = false;
                ui.add_enabled_ui(can_add, |ui| {
                    if theme::primary_icon_button(ui, IconKind::Plus, tr.exclusions_btn_add()).clicked() {
                        clicked_add = true;
                    }
                });
                if can_add && (clicked_add || enter_pressed) {
                    let raw = std::mem::take(&mut app.exclusions_reg_input);
                    app.add_registry_exclusion(raw.trim().to_string());
                }
            });
            ui.add_space(6.0);

            if app.settings.custom_excluded_registry_paths.is_empty() {
                ui.label(RichText::new(tr.exclusions_empty()).size(12.0).color(palette::TEXT_MUTED));
            } else {
                let mut remove_reg_idx: Option<usize> = None;
                let reg_path_w = (card_w - 36.0).max(180.0);
                for (idx, reg) in app.settings.custom_excluded_registry_paths.iter().enumerate() {
                    theme::aligned_row(ui, 26.0, |ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(reg_path_w, 26.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                let r = ui.add(
                                    egui::Label::new(RichText::new(reg).size(12.0).color(palette::ACCENT_VIOLET_SOFT)).truncate(),
                                );
                                if !reg.is_empty() {
                                    r.on_hover_text(reg);
                                }
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::small_icon_button(ui, IconKind::Close, palette::TEXT_MUTED).clicked() {
                                remove_reg_idx = Some(idx);
                            }
                        });
                    });
                }
                if let Some(i) = remove_reg_idx {
                    app.settings.custom_excluded_registry_paths.remove(i);
                    let _ = app.store.save_settings(&app.settings);
                }
            }
        });
    });
}

fn open_external_url(url: &str) {
    let mut cmd = std::process::Command::new("cmd");
    cmd.args(["/C", "start", "", url]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = cmd.spawn();
}
