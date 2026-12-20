use crate::app::{ActiveTab, ConfirmAction, GhostApp, ProgramSortColumn, SizeFilter};
use crate::icons::{self, IconKind};
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui};
use egui_extras::{Column, TableBuilder};
use ghost_core::models::format_bytes;
use ghost_core::programs;
use ghost_core::system_tools;

const CATEGORIES: &[&str] = &[
    "All Categories",
    "Recently Installed",
    "Broken Entries",
    "Hidden Programs",
    "Games",
    "Internet",
    "Multimedia",
    "Development",
    "Utilities",
    "Other",
];

const ASSIGNABLE_CATEGORIES: &[&str] = &[
    "Games",
    "Internet",
    "Multimedia",
    "Development",
    "Utilities",
    "Other",
];

enum ProgramCtxAction {
    Uninstall { idx: usize, silent: bool },
    BatchUninstallChecked,
    ModifyRepair(usize),
    ScanLeftovers(usize),
    RemoveBroken(usize),
    Properties(usize),
    AssignGroup { name: String, group: Option<String> },
    SetHidden { name: String, hidden: bool },
    OpenRegEdit(String),
    OpenFolder(String),
    OpenWebsite(String),
    SearchOnline(String),
    CopyReg(String),
}

fn category_display_label(tr: crate::i18n::Tr, key: &str) -> &str {
    if CATEGORIES.contains(&key) {
        tr.program_category(key)
    } else {
        key
    }
}

pub fn show(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    let checked_count_initial = app.programs.iter().filter(|p| p.selected).count();

    // 1. Revo-Style Modern Windows 11 Command Ribbon (100% Vector Icons)
    theme::win11_toolbar_frame().show(ui, |ui| {
        let uninstall_lbl = if checked_count_initial > 0 {
            tr.ribbon_uninstall_count(checked_count_initial)
        } else {
            tr.ribbon_uninstall().to_string()
        };

        let mut paint_ribbon = |ui: &mut Ui, right_align_view: bool| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if theme::ribbon_tile(ui, IconKind::Uninstall, &uninstall_lbl, palette::ACCENT_WINE_BRIGHT, true).clicked() {
                let checked: Vec<_> = app.programs.iter().filter(|p| p.selected).cloned().collect();
                if checked.len() >= 2 {
                    app.confirm_dialog = Some(ConfirmAction::BatchUninstall { programs: checked });
                } else if checked.len() == 1 {
                    app.open_uninstall_wizard(checked[0].clone(), false, ui.ctx().input(|i| i.time));
                } else if let Some(idx) = app.selected_program_idx {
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

            if theme::ribbon_tile(ui, IconKind::Junk, tr.ribbon_clean_temp(), palette::ACCENT_WINE_SOFT, false).clicked() {
                app.tab = ActiveTab::Junk;
                if !app.junk_loaded {
                    app.spawn_scan_junk();
                }
            }

            if theme::ribbon_tile(ui, IconKind::Sliders, tr.ribbon_manage_groups(), palette::ACCENT_VIOLET_SOFT, false).clicked() {
                app.groups_modal_open = true;
                app.groups_modal_opened_at = ui.ctx().input(|i| i.time);
            }

            if theme::ribbon_tile(ui, IconKind::ExportHtml, tr.ribbon_export_html(), palette::ACCENT_VIOLET_SOFT, false).clicked() {
                export_report(app, "html");
            }

            if theme::ribbon_tile(ui, IconKind::ExportCsv, tr.ribbon_export_csv(), palette::ACCENT_VIOLET_SOFT, false).clicked() {
                export_report(app, "csv");
            }

            if theme::ribbon_tile(ui, IconKind::Terminal, tr.ribbon_export_json(), palette::ACCENT_VIOLET_SOFT, false).clicked() {
                export_report(app, "json");
            }

            let (view_icon, view_lbl) = if app.program_grid_mode {
                (IconKind::DetailsList, tr.ribbon_details())
            } else {
                (IconKind::IconsGrid, tr.ribbon_icons())
            };
            if right_align_view {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::ribbon_tile(ui, view_icon, view_lbl, palette::TEXT_PRIMARY, false).clicked() {
                        app.program_grid_mode = !app.program_grid_mode;
                    }
                });
            } else if theme::ribbon_tile(ui, view_icon, view_lbl, palette::TEXT_PRIMARY, false).clicked() {
                app.program_grid_mode = !app.program_grid_mode;
            }
        };

        if ui.available_width() >= 1050.0 {
            theme::aligned_row(ui, 56.0, |ui| paint_ribbon(ui, true));
        } else {
            ui.horizontal_wrapped(|ui| paint_ribbon(ui, false));
        }
    });

    ui.add_space(8.0);

    // 2. Pixel-Aligned Windows 11 Filter Bar (all controls locked to one 30px center axis!)
    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            theme::fluent_search_box(ui, &mut app.program_search, tr.search_programs_hint(), 240.0);

            egui::ComboBox::from_id_salt("prog_cat")
                .selected_text(category_display_label(tr, &app.program_category))
                .width(148.0)
                .show_ui(ui, |ui| {
                    for &cat in CATEGORIES {
                        ui.selectable_value(&mut app.program_category, cat.to_string(), tr.program_category(cat));
                    }
                    if !app.settings.custom_group_names.is_empty() {
                        ui.separator();
                        for grp in &app.settings.custom_group_names {
                            ui.selectable_value(&mut app.program_category, grp.clone(), grp);
                        }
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

    // 2b. Broken / Orphaned Entries 1-Click Cleanup Banner
    let broken_count = app
        .programs
        .iter()
        .filter(|p| p.is_broken_entry && !app.is_program_hidden(&p.display_name))
        .count();
    if broken_count > 0 {
        ui.add_space(6.0);
        Frame::new()
            .fill(Color32::from_rgba_unmultiplied(245, 158, 11, 22))
            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(245, 158, 11, 130)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 6))
            .show(ui, |ui| {
                theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                    icons::paint_icon(ui, IconKind::Warning, 16.0, palette::WARNING);
                    ui.label(
                        RichText::new(tr.broken_banner_text(broken_count))
                            .color(palette::TEXT_PRIMARY)
                            .size(12.5),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(!app.busy, |ui| {
                            if theme::danger_icon_button(
                                ui,
                                IconKind::Uninstall,
                                &tr.btn_clean_all_broken(broken_count),
                            )
                            .clicked()
                            {
                                let broken_progs: Vec<_> = app
                                    .programs
                                    .iter()
                                    .filter(|p| p.is_broken_entry && !app.is_program_hidden(&p.display_name))
                                    .cloned()
                                    .collect();
                                if !broken_progs.is_empty() {
                                    app.confirm_dialog = Some(ConfirmAction::CleanAllBrokenEntries {
                                        programs: broken_progs,
                                    });
                                }
                            }
                        });
                        if theme::secondary_button(ui, tr.btn_view_broken()).clicked() {
                            app.program_category = "Broken Entries".into();
                        }
                    });
                });
            });
    }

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
            let is_hidden = app.is_program_hidden(&p.display_name);
            if cat == "Hidden Programs" {
                if !is_hidden {
                    return false;
                }
            } else if is_hidden {
                return false;
            }
            let cat_ok = if cat == "All Categories" || cat == "Hidden Programs" {
                true
            } else if cat == "Recently Installed" {
                p.is_recently_installed()
            } else if cat == "Broken Entries" {
                p.is_broken_entry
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
            let note_hit = app
                .settings
                .program_notes
                .get(&p.display_name)
                .is_some_and(|n| n.to_lowercase().contains(&q));
            p.display_name.to_lowercase().contains(&q)
                || p.publisher.to_lowercase().contains(&q)
                || p.install_location.to_lowercase().contains(&q)
                || note_hit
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

    let mut ctx_action: Option<ProgramCtxAction> = None;
    let mut clicked_sort: Option<ProgramSortColumn> = None;

    // 4b. Multi-Selection Batch Action Bar (appears whenever >= 1 program is checked)
    let checked_count = app.programs.iter().filter(|p| p.selected).count();
    if checked_count > 0 {
        let checked_bytes: u64 = app
            .programs
            .iter()
            .filter(|p| p.selected)
            .map(|p| p.estimated_size_kb.saturating_mul(1024))
            .sum();
        Frame::new()
            .fill(Color32::from_rgb(38, 15, 29))
            .stroke(Stroke::new(1.0, palette::ACCENT_WINE_BRIGHT))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 6))
            .show(ui, |ui| {
                theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                    icons::paint_icon(ui, IconKind::Check, 15.0, palette::ACCENT_WINE_SOFT);
                    ui.label(
                        RichText::new(tr.multi_sel_summary(checked_count, &format_bytes(checked_bytes)))
                            .strong()
                            .color(Color32::WHITE)
                            .size(12.5),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::primary_icon_button(
                            ui,
                            IconKind::Uninstall,
                            &tr.btn_uninstall_checked(checked_count),
                        )
                        .clicked()
                        {
                            ctx_action = Some(ProgramCtxAction::BatchUninstallChecked);
                        }
                        if theme::secondary_button(ui, tr.btn_clear_selection()).clicked() {
                            for p in &mut app.programs {
                                p.selected = false;
                            }
                        }
                        if theme::secondary_button(ui, tr.btn_select_visible()).clicked() {
                            for &i in &visible_indices {
                                app.programs[i].selected = true;
                            }
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }

    let mods = ui.ctx().input(|i| i.modifiers);
    let busy = app.busy;
    let inspector_h = if app.selected_program_idx.is_some() { 66.0 } else { 0.0 };
    let grid_scroll_h = (ui.available_height() - inspector_h - 24.0).max(110.0);
    let table_body_h = (ui.available_height() - inspector_h - 50.0).max(110.0);

    if app.program_grid_mode {
        // Large Icon Grid Mode (Revo-style Icons view with multi-select checkboxes)
        theme::card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(grid_scroll_h).show(ui, |ui| {
                let avail_w = ui.available_width().max(260.0);
                let spacing = 10.0;
                let cols = ((avail_w + spacing) / 185.0).floor().clamp(2.0, 6.0) as usize;
                let tile_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).floor().max(150.0);

                for (chunk_idx, chunk) in visible_indices.chunks(cols).enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for (col_idx, &idx) in chunk.iter().enumerate() {
                            let vis_pos = chunk_idx * cols + col_idx;
                            let is_sel = app.selected_program_idx == Some(idx);
                            let is_checked = app.programs[idx].selected;
                            let icon_tex = app
                                .program_icons
                                .get(&app.programs[idx].registry_key_path)
                                .and_then(|o| o.as_ref())
                                .cloned();

                            let (tile_id, tile_rect) = ui.allocate_space(egui::vec2(tile_w, 122.0));
                            // Register tile click target BEFORE child checkbox so checkbox always stays on top!
                            let click = ui.interact(tile_rect, tile_id.with(idx), egui::Sense::click());

                            let bg = if is_sel || is_checked {
                                palette::BG_SELECTED
                            } else if click.hovered() {
                                palette::BG_HOVER
                            } else {
                                palette::BG_ELEVATED
                            };
                            let border = if is_sel || is_checked {
                                palette::ACCENT_WINE_BRIGHT
                            } else if click.hovered() {
                                palette::ACCENT_WINE_SOFT
                            } else {
                                palette::BORDER_SUBTLE
                            };

                            let mut cb_changed = false;
                            let mut tile_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(tile_rect)
                                    .layout(Layout::top_down(Align::Center)),
                            );
                            Frame::new()
                                .fill(bg)
                                .stroke(Stroke::new(1.0, border))
                                .corner_radius(CornerRadius::same(9))
                                .inner_margin(Margin::symmetric(9, 7))
                                .show(&mut tile_ui, |ui| {
                                    ui.set_min_size(egui::vec2(tile_w - 18.0, 108.0));
                                    ui.set_max_size(egui::vec2(tile_w - 18.0, 108.0));
                                    ui.horizontal(|ui| {
                                        if theme::fluent_checkbox(ui, &mut app.programs[idx].selected, "").changed() {
                                            cb_changed = true;
                                        }
                                        if app.programs[idx].is_broken_entry {
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                paint_broken_chip(ui, tr.badge_broken());
                                            });
                                        }
                                    });
                                    ui.vertical_centered(|ui| {
                                        let prog = &app.programs[idx];
                                        if let Some(ref tex) = icon_tex {
                                            ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(34.0, 34.0)));
                                        } else {
                                            let ch = prog.display_name.chars().next().unwrap_or('A');
                                            theme::paint_fallback_app_icon(ui, ch, 34.0);
                                        }
                                        ui.add_space(4.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&prog.display_name)
                                                    .size(12.0)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(&prog.display_name);
                                        ui.label(
                                            RichText::new(format!("{} • {}", prog.size_display(), prog.arch_display()))
                                                .size(10.5)
                                                .color(palette::TEXT_MUTED),
                                        );
                                    });
                                });
                            if cb_changed {
                                app.program_last_click_vis = Some(vis_pos);
                            } else if click.clicked() {
                                if mods.shift {
                                    if let Some(anchor_vis) = app.program_last_click_vis {
                                        let (lo, hi) = if anchor_vis <= vis_pos {
                                            (anchor_vis, vis_pos)
                                        } else {
                                            (vis_pos, anchor_vis)
                                        };
                                        for &v_idx in &visible_indices[lo..=hi] {
                                            app.programs[v_idx].selected = true;
                                        }
                                    } else {
                                        app.programs[idx].selected = true;
                                        app.program_last_click_vis = Some(vis_pos);
                                    }
                                    app.selected_program_idx = Some(idx);
                                } else if mods.ctrl || mods.command {
                                    app.programs[idx].selected = !app.programs[idx].selected;
                                    app.selected_program_idx = Some(idx);
                                    app.program_last_click_vis = Some(vis_pos);
                                } else {
                                    app.selected_program_idx = Some(idx);
                                    app.program_last_click_vis = Some(vis_pos);
                                }
                            }
                            if click.double_clicked() && !cb_changed {
                                app.selected_program_idx = Some(idx);
                                ctx_action = Some(ProgramCtxAction::Uninstall { idx, silent: false });
                            }
                            let prog_snap = app.programs[idx].clone();
                            let custom_groups = app.settings.custom_group_names.clone();
                            let is_hidden = app.is_program_hidden(&prog_snap.display_name);
                            click.context_menu(|ui| {
                                show_program_context_menu(
                                    ui,
                                    tr,
                                    idx,
                                    &prog_snap,
                                    &custom_groups,
                                    is_hidden,
                                    checked_count,
                                    busy,
                                    &mut ctx_action,
                                );
                            });
                        }
                    });
                    ui.add_space(spacing);
                }
            });
        });
    } else {
        // Details Table with Real Windows Icons, Full-Cell Sort Headers & True Multi-Select
        theme::card_frame().inner_margin(Margin::same(6)).show(ui, |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .auto_shrink([false, false])
                .max_scroll_height(table_body_h)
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
                        let vis_pos = row.index();
                        let idx = visible_indices[vis_pos];
                        let is_sel = app.selected_program_idx == Some(idx);
                        let is_checked = app.programs[idx].selected;
                        row.set_selected(is_sel || is_checked);

                        let key_clone = app.programs[idx].registry_key_path.clone();
                        let icon_tex = app.program_icons.get(&key_clone).and_then(|o| o.as_ref()).cloned();
                        let mut cb_changed = false;

                        let prog_snap = {
                            let prog = &mut app.programs[idx];

                            row.col(|ui| {
                                if theme::fluent_checkbox(ui, &mut prog.selected, "").changed() {
                                    cb_changed = true;
                                }
                            });
                            row.col(|ui| {
                                if let Some(ref tex) = icon_tex {
                                    ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(20.0, 20.0)));
                                } else {
                                    let ch = prog.display_name.chars().next().unwrap_or('A');
                                    theme::paint_fallback_app_icon(ui, ch, 20.0);
                                }
                                ui.add_space(5.0);
                                if prog.is_broken_entry {
                                    paint_broken_chip(ui, tr.badge_broken());
                                    ui.add_space(4.0);
                                }
                                let col = if is_sel || prog.selected { Color32::WHITE } else { palette::TEXT_PRIMARY };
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
                                ui.label(
                                    RichText::new(category_display_label(tr, &prog.category))
                                        .color(palette::ACCENT_VIOLET_SOFT),
                                );
                            });
                            row.col(|ui| {
                                ui.label(RichText::new(prog.arch_display()).color(palette::TEXT_MUTED));
                            });

                            prog.clone()
                        };

                        let resp = row.response();
                        if cb_changed {
                            app.program_last_click_vis = Some(vis_pos);
                        } else if resp.clicked() {
                            if mods.shift {
                                if let Some(anchor_vis) = app.program_last_click_vis {
                                    let (lo, hi) = if anchor_vis <= vis_pos {
                                        (anchor_vis, vis_pos)
                                    } else {
                                        (vis_pos, anchor_vis)
                                    };
                                    for &v_idx in &visible_indices[lo..=hi] {
                                        app.programs[v_idx].selected = true;
                                    }
                                } else {
                                    app.programs[idx].selected = true;
                                    app.program_last_click_vis = Some(vis_pos);
                                }
                                app.selected_program_idx = Some(idx);
                            } else if mods.ctrl || mods.command {
                                app.programs[idx].selected = !app.programs[idx].selected;
                                app.selected_program_idx = Some(idx);
                                app.program_last_click_vis = Some(vis_pos);
                            } else {
                                app.selected_program_idx = Some(idx);
                                app.program_last_click_vis = Some(vis_pos);
                            }
                        }
                        if resp.double_clicked() && !cb_changed {
                            app.selected_program_idx = Some(idx);
                            ctx_action = Some(ProgramCtxAction::Uninstall { idx, silent: false });
                        }
                        let custom_groups = app.settings.custom_group_names.clone();
                        let is_hidden = app.is_program_hidden(&prog_snap.display_name);
                        resp.context_menu(|ui| {
                            show_program_context_menu(
                                ui,
                                tr,
                                idx,
                                &prog_snap,
                                &custom_groups,
                                is_hidden,
                                checked_count,
                                busy,
                                &mut ctx_action,
                            );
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
                                if prog.is_broken_entry {
                                    paint_broken_chip(ui, tr.badge_broken());
                                }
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
                                ctx_action = Some(ProgramCtxAction::ScanLeftovers(sel_idx));
                            }
                            if theme::icon_button(ui, IconKind::Sliders, tr.ctx_properties(), Some(palette::ACCENT_VIOLET_SOFT)).clicked() {
                                ctx_action = Some(ProgramCtxAction::Properties(sel_idx));
                            }
                            if !prog.install_location.is_empty()
                                && theme::icon_button(ui, IconKind::Folder, tr.open_folder(), None).clicked()
                            {
                                ctx_action = Some(ProgramCtxAction::OpenFolder(prog.install_location.clone()));
                            }
                            if !prog.registry_key_path.is_empty()
                                && theme::icon_button(ui, IconKind::Copy, tr.copy_reg(), None).clicked()
                            {
                                ctx_action = Some(ProgramCtxAction::CopyReg(prog.registry_key_path.clone()));
                            }
                        });
                    });
                });
        }
    }

    // Keyboard shortcut: Delete key launches Batch Uninstall or Uninstall Wizard
    let no_modal_open = app.uninstall_wizard.is_none()
        && !app.leftover_modal.open
        && app.confirm_dialog.is_none()
        && !app.update_modal_open
        && !app.groups_modal_open
        && !app.add_autorun_open
        && app.properties_program.is_none();
    if no_modal_open
        && !ui.ctx().wants_keyboard_input()
        && ui.ctx().input(|i| i.key_pressed(egui::Key::Delete))
    {
        let checked_indices: Vec<usize> = app
            .programs
            .iter()
            .enumerate()
            .filter(|(_, p)| p.selected)
            .map(|(i, _)| i)
            .collect();
        if checked_indices.len() >= 2 {
            ctx_action = Some(ProgramCtxAction::BatchUninstallChecked);
        } else if checked_indices.len() == 1 {
            ctx_action = Some(ProgramCtxAction::Uninstall {
                idx: checked_indices[0],
                silent: false,
            });
        } else if let Some(idx) = app.selected_program_idx {
            ctx_action = Some(ProgramCtxAction::Uninstall { idx, silent: false });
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

    if let Some(action) = ctx_action {
        match action {
            ProgramCtxAction::Uninstall { idx, silent } => {
                if let Some(p) = app.programs.get(idx).cloned() {
                    app.open_uninstall_wizard(p, silent, ui.ctx().input(|i| i.time));
                }
            }
            ProgramCtxAction::BatchUninstallChecked => {
                let checked: Vec<_> = app.programs.iter().filter(|p| p.selected).cloned().collect();
                if checked.len() >= 2 {
                    app.confirm_dialog = Some(ConfirmAction::BatchUninstall { programs: checked });
                } else if checked.len() == 1 {
                    app.open_uninstall_wizard(checked[0].clone(), false, ui.ctx().input(|i| i.time));
                }
            }
            ProgramCtxAction::ModifyRepair(idx) => {
                if let Some(p) = app.programs.get(idx) {
                    let (_, msg) = programs::run_modify_or_repair(p);
                    app.status_text = msg;
                }
            }
            ProgramCtxAction::ScanLeftovers(idx) => {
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
            ProgramCtxAction::RemoveBroken(idx) => {
                if let Some(p) = app.programs.get(idx).cloned() {
                    app.confirm_dialog = Some(ConfirmAction::RemoveBrokenEntry { program: p });
                }
            }
            ProgramCtxAction::Properties(idx) => {
                if let Some(p) = app.programs.get(idx).cloned() {
                    app.open_program_properties(p, ui.ctx().input(|i| i.time));
                }
            }
            ProgramCtxAction::AssignGroup { name, group } => {
                app.assign_program_group(name, group);
            }
            ProgramCtxAction::SetHidden { name, hidden } => {
                app.set_program_hidden(name, hidden);
            }
            ProgramCtxAction::OpenRegEdit(reg) => {
                let _ = system_tools::open_in_regedit(&reg);
            }
            ProgramCtxAction::OpenFolder(folder) => {
                system_tools::open_in_explorer(&folder, false);
            }
            ProgramCtxAction::OpenWebsite(url) => {
                let _ = system_tools::open_url(&url);
            }
            ProgramCtxAction::SearchOnline(query) => {
                let _ = system_tools::open_web_search(&query);
            }
            ProgramCtxAction::CopyReg(reg) => {
                ui.ctx().copy_text(reg.clone());
                app.status_text = tr.copied_reg_path(&reg);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn show_program_context_menu(
    ui: &mut Ui,
    tr: crate::i18n::Tr,
    idx: usize,
    prog: &ghost_core::models::InstalledProgram,
    custom_groups: &[String],
    is_hidden: bool,
    checked_count: usize,
    busy: bool,
    action: &mut Option<ProgramCtxAction>,
) {
    if checked_count >= 2 {
        if ui
            .button(
                RichText::new(tr.ctx_batch_uninstall_checked(checked_count))
                    .strong()
                    .color(palette::ACCENT_WINE_SOFT),
            )
            .clicked()
        {
            *action = Some(ProgramCtxAction::BatchUninstallChecked);
            ui.close_menu();
        }
        ui.separator();
    }
    if ui.button(tr.ctx_uninstall_deep()).clicked() {
        *action = Some(ProgramCtxAction::Uninstall { idx, silent: false });
        ui.close_menu();
    }
    if ui.button(tr.ctx_quick_uninstall()).clicked() {
        *action = Some(ProgramCtxAction::Uninstall { idx, silent: true });
        ui.close_menu();
    }
    if !prog.modify_path.is_empty() && ui.button(tr.ctx_modify_repair()).clicked() {
        *action = Some(ProgramCtxAction::ModifyRepair(idx));
        ui.close_menu();
    }
    if ui.button(tr.ctx_scan_leftovers_only()).clicked() {
        *action = Some(ProgramCtxAction::ScanLeftovers(idx));
        ui.close_menu();
    }
    if prog.is_broken_entry {
        ui.add_enabled_ui(!busy, |ui| {
            if ui.button(tr.ctx_remove_broken_entry()).clicked() {
                *action = Some(ProgramCtxAction::RemoveBroken(idx));
                ui.close_menu();
            }
        });
    }
    ui.separator();
    if ui.button(tr.ctx_properties()).clicked() {
        *action = Some(ProgramCtxAction::Properties(idx));
        ui.close_menu();
    }
    ui.menu_button(tr.ctx_assign_group(), |ui| {
        if ui.button(tr.ctx_group_auto()).clicked() {
            *action = Some(ProgramCtxAction::AssignGroup {
                name: prog.display_name.clone(),
                group: None,
            });
            ui.close_menu();
        }
        ui.separator();
        for &cat in ASSIGNABLE_CATEGORIES {
            if ui.button(tr.program_category(cat)).clicked() {
                *action = Some(ProgramCtxAction::AssignGroup {
                    name: prog.display_name.clone(),
                    group: Some(cat.to_string()),
                });
                ui.close_menu();
            }
        }
        if !custom_groups.is_empty() {
            ui.separator();
            for grp in custom_groups {
                if ui.button(grp).clicked() {
                    *action = Some(ProgramCtxAction::AssignGroup {
                        name: prog.display_name.clone(),
                        group: Some(grp.clone()),
                    });
                    ui.close_menu();
                }
            }
        }
    });
    let hide_lbl = if is_hidden {
        tr.ctx_unhide_program()
    } else {
        tr.ctx_hide_program()
    };
    if ui.button(hide_lbl).clicked() {
        *action = Some(ProgramCtxAction::SetHidden {
            name: prog.display_name.clone(),
            hidden: !is_hidden,
        });
        ui.close_menu();
    }
    ui.separator();
    if !prog.registry_key_path.is_empty() && ui.button(tr.ctx_open_in_regedit()).clicked() {
        *action = Some(ProgramCtxAction::OpenRegEdit(prog.registry_key_path.clone()));
        ui.close_menu();
    }
    if !prog.install_location.is_empty() && ui.button(tr.ctx_open_install_folder()).clicked() {
        *action = Some(ProgramCtxAction::OpenFolder(prog.install_location.clone()));
        ui.close_menu();
    }
    if !prog.url_info_about.is_empty() && ui.button(tr.ctx_open_website()).clicked() {
        *action = Some(ProgramCtxAction::OpenWebsite(prog.url_info_about.clone()));
        ui.close_menu();
    }
    if !prog.display_name.is_empty() && ui.button(tr.ctx_search_online()).clicked() {
        *action = Some(ProgramCtxAction::SearchOnline(prog.display_name.clone()));
        ui.close_menu();
    }
    if !prog.registry_key_path.is_empty() && ui.button(tr.ctx_copy_reg_path()).clicked() {
        *action = Some(ProgramCtxAction::CopyReg(prog.registry_key_path.clone()));
        ui.close_menu();
    }
}

fn paint_broken_chip(ui: &mut Ui, label: &str) {
    let col = palette::WARNING;
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 32))
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 125)))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(label).color(col).size(9.5).strong());
        });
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
