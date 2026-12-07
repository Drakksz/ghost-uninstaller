use crate::app::{ConfirmAction, GhostApp, ProgramSortColumn, SizeFilter};
use crate::icons::IconKind;
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui};
use egui_extras::{Column, TableBuilder};
use ghost_core::programs;
use ghost_core::system_tools;

const CATEGORIES: &[&str] = &[
    "All Categories",
    "Recently Installed",
    "Games",
    "Internet",
    "Multimedia",
    "Development",
    "Utilities",
    "Other",
];

pub fn show(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    // 1. Revo-Style Modern Windows 11 Command Ribbon (100% Vector Icons, Fixed 56px Row)
    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, 56.0, |ui| {
            if theme::ribbon_tile(ui, IconKind::Uninstall, tr.ribbon_uninstall(), palette::ACCENT_WINE_BRIGHT, true).clicked() {
                if let Some(idx) = app.selected_program_idx {
                    if let Some(prog) = app.programs.get(idx).cloned() {
                        app.open_uninstall_wizard(prog, false, ui.ctx().input(|i| i.time));
                    }
                } else {
                    app.status_text = tr.select_program_first().into();
                }
            }

            if theme::ribbon_tile(ui, IconKind::QuickBolt, tr.ribbon_quick_batch(), palette::ACCENT_WINE_SOFT, false).clicked() {
                let checked: Vec<_> = app.programs.iter().filter(|p| p.selected).cloned().collect();
                if !checked.is_empty() {
                    app.confirm_dialog = Some(ConfirmAction::BatchUninstall { programs: checked });
                } else if let Some(idx) = app.selected_program_idx {
                    if let Some(prog) = app.programs.get(idx).cloned() {
                        app.open_uninstall_wizard(prog, true, ui.ctx().input(|i| i.time));
                    }
                } else {
                    app.status_text = tr.select_programs_batch().into();
                }
            }

            if theme::ribbon_tile(ui, IconKind::ForcedScan, tr.ribbon_forced_scan(), palette::ACCENT_VIOLET_SOFT, false).clicked() {
                app.forced_panel_open = !app.forced_panel_open;
            }

            if theme::ribbon_tile(ui, IconKind::Hunter, tr.ribbon_hunter_mode(), palette::ACCENT_WINE_SOFT, false).clicked() {
                app.hunter.active = !app.hunter.active;
            }

            if theme::ribbon_tile(ui, IconKind::ExportHtml, tr.ribbon_export_html(), palette::ACCENT_VIOLET_SOFT, false).clicked() {
                export_report(app, "html");
            }

            if theme::ribbon_tile(ui, IconKind::ExportCsv, tr.ribbon_export_csv(), palette::ACCENT_VIOLET_SOFT, false).clicked() {
                export_report(app, "csv");
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (view_icon, view_lbl) = if app.program_grid_mode {
                    (IconKind::DetailsList, tr.ribbon_details())
                } else {
                    (IconKind::IconsGrid, tr.ribbon_icons())
                };
                if theme::ribbon_tile(ui, view_icon, view_lbl, palette::TEXT_PRIMARY, false).clicked() {
                    app.program_grid_mode = !app.program_grid_mode;
                }
            });
        });
    });

    ui.add_space(8.0);

    // 2. Pixel-Aligned Windows 11 Filter Bar (all controls locked to one 30px center axis!)
    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            theme::fluent_search_box(ui, &mut app.program_search, tr.search_programs_hint(), 240.0);

            egui::ComboBox::from_id_salt("prog_cat")
                .selected_text(tr.program_category(&app.program_category))
                .width(142.0)
                .show_ui(ui, |ui| {
                    for &cat in CATEGORIES {
                        ui.selectable_value(&mut app.program_category, cat.to_string(), tr.program_category(cat));
                    }
                });

            egui::ComboBox::from_id_salt("prog_size_flt")
                .selected_text(app.program_size_filter.label(tr))
                .width(126.0)
                .show_ui(ui, |ui| {
                    for f in [
                        SizeFilter::Any,
                        SizeFilter::Over10Mb,
                        SizeFilter::Over100Mb,
                        SizeFilter::Over500Mb,
                        SizeFilter::Over1Gb,
                        SizeFilter::Unknown,
                    ] {
                        ui.selectable_value(&mut app.program_size_filter, f, f.label(tr));
                    }
                });

            egui::ComboBox::from_id_salt("prog_arch_flt")
                .selected_text(tr.arch_display(&app.program_arch_filter))
                .width(92.0)
                .show_ui(ui, |ui| {
                    for &a in &["All Arch", "x64", "x86"] {
                        ui.selectable_value(&mut app.program_arch_filter, a.to_string(), tr.arch_display(a));
                    }
                });

            if theme::fluent_checkbox(ui, &mut app.show_system_comp, tr.chk_system()).changed()
                || theme::fluent_checkbox(ui, &mut app.show_updates, tr.chk_updates()).changed()
            {
                app.spawn_load_programs();
            }

            let any_filter = !app.program_search.is_empty()
                || app.program_category != "All Categories"
                || app.program_size_filter != SizeFilter::Any
                || app.program_arch_filter != "All Arch";
            if any_filter && theme::secondary_button(ui, tr.reset_filters()).clicked() {
                app.program_search.clear();
                app.program_category = "All Categories".into();
                app.program_size_filter = SizeFilter::Any;
                app.program_arch_filter = "All Arch".into();
            }
        });
    });

    // 3. Collapsible Forced Uninstall Bar
    if app.forced_panel_open {
        ui.add_space(6.0);
        theme::win11_toolbar_frame().show(ui, |ui| {
            theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                ui.label(RichText::new(tr.forced_uninstall_label()).strong().color(palette::ACCENT_WINE_SOFT));
                theme::fluent_search_box(ui, &mut app.forced_name, tr.forced_name_hint(), 210.0);
                theme::fluent_search_box(ui, &mut app.forced_path, tr.forced_path_hint(), 250.0);
                if theme::icon_button(ui, IconKind::Folder, tr.browse(), None).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        app.forced_path = dir.to_string_lossy().to_string();
                        if app.forced_name.trim().is_empty() {
                            app.forced_name = dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        }
                    }
                }
                if theme::primary_icon_button(ui, IconKind::ForcedScan, tr.scan_leftovers()).clicked() {
                    let name = if app.forced_name.trim().is_empty() {
                        std::path::Path::new(&app.forced_path)
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default()
                    } else {
                        app.forced_name.trim().to_string()
                    };
                    if !name.is_empty() || !app.forced_path.trim().is_empty() {
                        let path = app.forced_path.trim().to_string();
                        let mode = app.settings.default_scan_mode;
                        app.spawn_scan_leftovers(name, String::new(), path, String::new(), mode);
                    }
                }
            });
        });
    }

    ui.add_space(8.0);

    // 4. Filter + Sort Visible Indices
    let q = app.program_search.trim().to_lowercase();
    let cat = app.program_category.clone();
    let size_flt = app.program_size_filter;
    let arch_flt = app.program_arch_filter.clone();

    let mut visible_indices: Vec<usize> = app
        .programs
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            let cat_ok = if cat == "All Categories" {
                true
            } else if cat == "Recently Installed" {
                p.is_recently_installed()
            } else {
                p.category.eq_ignore_ascii_case(&cat)
            };
            if !cat_ok {
                return false;
            }
            if !size_flt.matches_kb(p.estimated_size_kb) {
                return false;
            }
            if arch_flt != "All Arch" && p.arch_display() != arch_flt {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            p.display_name.to_lowercase().contains(&q)
                || p.publisher.to_lowercase().contains(&q)
                || p.install_location.to_lowercase().contains(&q)
        })
        .map(|(i, _)| i)
        .collect();

    let sort_col = app.program_sort_col;
    let sort_asc = app.program_sort_asc;
    visible_indices.sort_by(|&a_idx, &b_idx| {
        let a = &app.programs[a_idx];
        let b = &app.programs[b_idx];
        let ord = match sort_col {
            ProgramSortColumn::Name => a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()),
            ProgramSortColumn::Publisher => a.publisher.to_lowercase().cmp(&b.publisher.to_lowercase()),
            ProgramSortColumn::Version => a.version.to_lowercase().cmp(&b.version.to_lowercase()),
            ProgramSortColumn::Size => a.estimated_size_kb.cmp(&b.estimated_size_kb),
            ProgramSortColumn::InstallDate => a.install_date.cmp(&b.install_date),
            ProgramSortColumn::Category => a.category.to_lowercase().cmp(&b.category.to_lowercase()),
            ProgramSortColumn::Arch => a.is_64bit.cmp(&b.is_64bit),
        };
        if sort_asc { ord } else { ord.reverse() }
    });

    let mut trigger_scan: Option<usize> = None;
    let mut trigger_uninstall: Option<(usize, bool)> = None;
    let mut copy_reg: Option<String> = None;
    let mut open_folder: Option<String> = None;
    let mut clicked_sort: Option<ProgramSortColumn> = None;

    let inspector_h = if app.selected_program_idx.is_some() { 66.0 } else { 0.0 };
    let list_h = (ui.available_height() - inspector_h - 6.0).max(200.0);

    if app.program_grid_mode {
        // Large Icon Grid Mode (Revo-style Icons view)
        theme::card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(list_h).show(ui, |ui| {
                let avail_w = ui.available_width().max(260.0);
                let spacing = 10.0;
                let cols = ((avail_w + spacing) / 185.0).floor().clamp(2.0, 6.0) as usize;
                let tile_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).floor().max(150.0);

                for chunk in visible_indices.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for &idx in chunk {
                            let is_sel = app.selected_program_idx == Some(idx);
                            let prog = &app.programs[idx];
                            let icon_tex = app.program_icons.get(&prog.registry_key_path).and_then(|o| o.as_ref());

                            let bg = if is_sel { palette::BG_SELECTED } else { palette::BG_ELEVATED };
                            let border = if is_sel { palette::ACCENT_WINE_BRIGHT } else { palette::BORDER_SUBTLE };

                            let resp = ui
                                .allocate_ui_with_layout(
                                    egui::vec2(tile_w, 106.0),
                                    Layout::top_down(Align::Center),
                                    |ui| {
                                        Frame::new()
                                            .fill(bg)
                                            .stroke(Stroke::new(1.0, border))
                                            .corner_radius(CornerRadius::same(9))
                                            .inner_margin(Margin::same(10))
                                            .show(ui, |ui| {
                                                ui.set_min_size(egui::vec2(tile_w - 20.0, 86.0));
                                                ui.set_max_size(egui::vec2(tile_w - 20.0, 86.0));
                                                ui.vertical_centered(|ui| {
                                                    if let Some(tex) = icon_tex {
                                                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(36.0, 36.0)));
                                                    } else {
                                                        let ch = prog.display_name.chars().next().unwrap_or('A');
                                                        theme::paint_fallback_app_icon(ui, ch, 36.0);
                                                    }
                                                    ui.add_space(5.0);
                                                    ui.add(egui::Label::new(RichText::new(&prog.display_name).size(12.0).strong().color(Color32::WHITE)).truncate())
                                                        .on_hover_text(&prog.display_name);
                                                    ui.label(
                                                        RichText::new(format!("{} • {}", prog.size_display(), prog.arch_display()))
                                                            .size(10.5)
                                                            .color(palette::TEXT_MUTED),
                                                    );
                                                });
                                            })
                                            .response
                                    },
                                )
                                .inner;

                            let click = resp.interact(egui::Sense::click());
                            if click.clicked() {
                                app.selected_program_idx = Some(idx);
                            }
                            if click.double_clicked() {
                                app.selected_program_idx = Some(idx);
                                trigger_uninstall = Some((idx, false));
                            }
                        }
                    });
                    ui.add_space(spacing);
                }
            });
        });
    } else {
        // Details Table with Real Windows Icons & Full-Cell Clickable Sort Headers
        theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .auto_shrink([false, false])
                .max_scroll_height(list_h)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(32.0))
                .column(Column::remainder().at_least(240.0))
                .column(Column::initial(165.0).at_least(100.0))
                .column(Column::initial(95.0).at_least(65.0))
                .column(Column::initial(94.0))
                .column(Column::initial(98.0))
                .column(Column::initial(112.0))
                .column(Column::exact(58.0))
                .sense(egui::Sense::click())
                .header(30.0, |mut header| {
                    header.col(|ui| {
                        // Batch select-all toggle right in the header checkbox column
                        let all_checked = !visible_indices.is_empty()
                            && visible_indices.iter().all(|&i| app.programs[i].selected);
                        let mut master = all_checked;
                        if theme::fluent_checkbox(ui, &mut master, "").changed() {
                            for &i in &visible_indices {
                                app.programs[i].selected = master;
                            }
                        }
                    });
                    let cols = [
                        (tr.col_program_name(), ProgramSortColumn::Name),
                        (tr.col_publisher(), ProgramSortColumn::Publisher),
                        (tr.col_version(), ProgramSortColumn::Version),
                        (tr.col_size(), ProgramSortColumn::Size),
                        (tr.col_installed(), ProgramSortColumn::InstallDate),
                        (tr.col_category(), ProgramSortColumn::Category),
                        (tr.col_arch(), ProgramSortColumn::Arch),
                    ];
                    for (title, col_id) in cols {
                        header.col(|ui| {
                            if theme::sortable_header_cell(ui, title, sort_col == col_id, sort_asc).clicked() {
                                clicked_sort = Some(col_id);
                            }
                        });
                    }
                })
                .body(|body| {
                    body.rows(31.0, visible_indices.len(), |mut row| {
                        let idx = visible_indices[row.index()];
                        let is_sel = app.selected_program_idx == Some(idx);
                        row.set_selected(is_sel);

                        let key_clone = app.programs[idx].registry_key_path.clone();
                        let icon_tex = app.program_icons.get(&key_clone).and_then(|o| o.as_ref()).cloned();
                        let prog = &mut app.programs[idx];

                        row.col(|ui| {
                            theme::fluent_checkbox(ui, &mut prog.selected, "");
                        });
                        row.col(|ui| {
                            if let Some(ref tex) = icon_tex {
                                ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(20.0, 20.0)));
                            } else {
                                let ch = prog.display_name.chars().next().unwrap_or('A');
                                theme::paint_fallback_app_icon(ui, ch, 20.0);
                            }
                            ui.add_space(5.0);
                            let col = if is_sel { Color32::WHITE } else { palette::TEXT_PRIMARY };
                            let name_resp = ui.add(egui::Label::new(RichText::new(&prog.display_name).color(col)).truncate());
                            if !prog.display_name.is_empty() {
                                name_resp.on_hover_text(&prog.display_name);
                            }
                        });
                        row.col(|ui| {
                            let pub_resp = ui.add(egui::Label::new(RichText::new(&prog.publisher).color(palette::TEXT_SECONDARY)).truncate());
                            if !prog.publisher.is_empty() {
                                pub_resp.on_hover_text(&prog.publisher);
                            }
                        });
                        row.col(|ui| {
                            let ver_resp = ui.add(egui::Label::new(RichText::new(&prog.version).color(palette::TEXT_SECONDARY)).truncate());
                            if !prog.version.is_empty() {
                                ver_resp.on_hover_text(&prog.version);
                            }
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(prog.size_display()).color(palette::ACCENT_WINE_SOFT));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(prog.install_date.as_deref().unwrap_or("—")).color(palette::TEXT_MUTED));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(tr.program_category(&prog.category)).color(palette::ACCENT_VIOLET_SOFT));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(prog.arch_display()).color(palette::TEXT_MUTED));
                        });

                        let resp = row.response();
                        if resp.clicked() {
                            app.selected_program_idx = Some(idx);
                        }
                        if resp.double_clicked() {
                            app.selected_program_idx = Some(idx);
                            trigger_uninstall = Some((idx, false));
                        }
                        let loc = prog.install_location.clone();
                        let reg = prog.registry_key_path.clone();
                        resp.context_menu(|ui| {
                            if ui.button(tr.ctx_uninstall_deep()).clicked() {
                                trigger_uninstall = Some((idx, false));
                                ui.close_menu();
                            }
                            if ui.button(tr.ctx_quick_uninstall()).clicked() {
                                trigger_uninstall = Some((idx, true));
                                ui.close_menu();
                            }
                            if ui.button(tr.ctx_scan_leftovers_only()).clicked() {
                                trigger_scan = Some(idx);
                                ui.close_menu();
                            }
                            ui.separator();
                            if !loc.is_empty() && ui.button(tr.ctx_open_install_folder()).clicked() {
                                open_folder = Some(loc.clone());
                                ui.close_menu();
                            }
                            if !reg.is_empty() && ui.button(tr.ctx_copy_reg_path()).clicked() {
                                copy_reg = Some(reg.clone());
                                ui.close_menu();
                            }
                        });
                    });
                });
        });
    }

    // 5. Bottom Selected Program Inspector Strip (Revo-style details bar)
    if let Some(sel_idx) = app.selected_program_idx {
        if let Some(prog) = app.programs.get(sel_idx).cloned() {
            ui.add_space(6.0);
            Frame::new()
                .fill(palette::BG_SURFACE)
                .stroke(Stroke::new(1.0, palette::BORDER_WINE_GLOW))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    theme::aligned_row(ui, 42.0, |ui| {
                        if let Some(Some(tex)) = app.program_icons.get(&prog.registry_key_path) {
                            ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(32.0, 32.0)));
                        } else {
                            theme::paint_fallback_app_icon(ui, prog.display_name.chars().next().unwrap_or('A'), 32.0);
                        }
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&prog.display_name).strong().color(Color32::WHITE));
                                if !prog.version.is_empty() {
                                    ui.label(RichText::new(format!("v{}", prog.version)).color(palette::ACCENT_WINE_SOFT).size(12.0));
                                }
                                ui.label(
                                    RichText::new(format!("• {} • {}", prog.size_display(), prog.arch_display()))
                                        .color(palette::TEXT_MUTED)
                                        .size(12.0),
                                );
                            });
                            let sub = if !prog.install_location.is_empty() {
                                format!("{} {}", tr.path_prefix(), prog.install_location)
                            } else {
                                format!("{} {}", tr.reg_prefix(), prog.registry_key_path)
                            };
                            let sub_resp = ui.add(egui::Label::new(RichText::new(&sub).size(11.5).color(palette::TEXT_SECONDARY)).truncate());
                            if !sub.is_empty() {
                                sub_resp.on_hover_text(&sub);
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::violet_icon_button(ui, IconKind::ForcedScan, tr.scan_leftovers()).clicked() {
                                trigger_scan = Some(sel_idx);
                            }
                            if !prog.install_location.is_empty()
                                && theme::icon_button(ui, IconKind::Folder, tr.open_folder(), None).clicked()
                            {
                                open_folder = Some(prog.install_location.clone());
                            }
                            if !prog.registry_key_path.is_empty()
                                && theme::icon_button(ui, IconKind::Copy, tr.copy_reg(), None).clicked()
                            {
                                copy_reg = Some(prog.registry_key_path.clone());
                            }
                        });
                    });
                });
        }
    }

    // Keyboard shortcut: Delete key launches Uninstall Wizard for the selected program
    let no_modal_open = app.uninstall_wizard.is_none()
        && !app.leftover_modal.open
        && app.confirm_dialog.is_none()
        && !app.update_modal_open;
    if no_modal_open
        && !ui.ctx().wants_keyboard_input()
        && ui.ctx().input(|i| i.key_pressed(egui::Key::Delete))
    {
        if let Some(idx) = app.selected_program_idx {
            trigger_uninstall = Some((idx, false));
        }
    }

    if let Some(col) = clicked_sort {
        if app.program_sort_col == col {
            app.program_sort_asc = !app.program_sort_asc;
        } else {
            app.program_sort_col = col;
            app.program_sort_asc = !matches!(col, ProgramSortColumn::Size | ProgramSortColumn::InstallDate);
        }
    }

    if let Some((idx, silent)) = trigger_uninstall {
        if let Some(p) = app.programs.get(idx).cloned() {
            app.open_uninstall_wizard(p, silent, ui.ctx().input(|i| i.time));
        }
    }
    if let Some(idx) = trigger_scan {
        if let Some(p) = app.programs.get(idx).cloned() {
            let mode = app.settings.default_scan_mode;
            let now = ui.ctx().input(|i| i.time);
            app.spawn_scan_leftovers_full(
                p.display_name,
                p.publisher,
                p.install_location,
                p.registry_key_path,
                p.uninstall_string,
                mode,
                now,
            );
        }
    }
    if let Some(folder) = open_folder {
        system_tools::open_in_explorer(&folder, false);
    }
    if let Some(reg) = copy_reg {
        ui.ctx().copy_text(reg.clone());
        app.status_text = tr.copied_reg_path(&reg);
    }
}

fn export_report(app: &mut GhostApp, fmt: &str) {
    let tr = app.tr();
    let default_name = format!("GhostUninstaller_Programs.{fmt}");
    if let Some(path) = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter(fmt.to_uppercase(), &[fmt])
        .save_file()
    {
        match programs::export_programs(&app.programs, fmt)
            .and_then(|txt| std::fs::write(&path, txt).map_err(|e| e.to_string()))
        {
            Ok(()) => app.status_text = tr.exported_programs(app.programs.len(), &path.display().to_string()),
            Err(e) => app.status_text = tr.export_failed(&e),
        }
    }
}
