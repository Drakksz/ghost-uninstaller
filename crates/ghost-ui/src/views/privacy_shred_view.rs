use crate::app::{ConfirmAction, GhostApp};
use crate::icons::IconKind;
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{self, Align, Layout, RichText, Ui};
use ghost_core::models::{format_bytes, ShredAlgorithm};
use std::sync::atomic::Ordering;

pub fn show_evidence(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    egui::ScrollArea::vertical().show(ui, |ui| {
        theme::card_frame().show(ui, |ui| {
            ui.set_max_width(740.0);
            ui.label(RichText::new(tr.evidence_card_title()).size(17.0).strong().color(palette::ACCENT_WINE_SOFT));
            ui.add_space(4.0);
            ui.label(RichText::new(tr.evidence_card_desc()).color(palette::TEXT_SECONDARY));
            ui.add_space(14.0);

            egui::Grid::new("evidence_grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
                ui.label(RichText::new(tr.target_drive()).color(palette::TEXT_SECONDARY));
                let cur_label = app
                    .drives
                    .get(app.selected_drive_idx)
                    .map(|(r, free, total)| tr.drive_label(r, &format_bytes(*free), &format_bytes(*total)))
                    .unwrap_or_else(|| tr.no_drives().into());

                egui::ComboBox::from_id_salt("drive_pick")
                    .selected_text(cur_label)
                    .width(350.0)
                    .show_ui(ui, |ui| {
                        for (i, (r, free, total)) in app.drives.iter().enumerate() {
                            let lbl = tr.drive_label(r, &format_bytes(*free), &format_bytes(*total));
                            ui.selectable_value(&mut app.selected_drive_idx, i, lbl);
                        }
                    });
                ui.end_row();

                ui.label(RichText::new(tr.max_wipe_mb()).color(palette::TEXT_SECONDARY));
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.evidence_max_mb)
                            .desired_width(110.0)
                            .min_size(egui::vec2(110.0, CONTROL_HEIGHT))
                            .vertical_align(Align::Center),
                    );
                    ui.label(RichText::new(tr.max_wipe_hint()).size(11.5).color(palette::TEXT_MUTED));
                });
                ui.end_row();
            });

            ui.add_space(8.0);
            theme::fluent_checkbox(ui, &mut app.evidence_use_random, tr.chk_csprng());
            ui.add_space(12.0);

            ui.add(egui::ProgressBar::new((app.evidence_progress / 100.0).clamp(0.0, 1.0)).show_percentage());
            ui.add_space(4.0);
            ui.label(RichText::new(&app.evidence_status).color(palette::TEXT_SECONDARY).size(12.0));
            ui.add_space(14.0);

            ui.horizontal(|ui| {
                ui.add_enabled_ui(!app.evidence_running && !app.drives.is_empty(), |ui| {
                    if theme::danger_icon_button(ui, IconKind::Evidence, tr.btn_start_wipe()).clicked() {
                        app.confirm_dialog = Some(ConfirmAction::StartEvidenceWipe);
                    }
                });
                ui.add_enabled_ui(app.evidence_running, |ui| {
                    if theme::secondary_button(ui, tr.btn_cancel_wipe()).clicked() {
                        app.evidence_cancel.store(true, Ordering::Relaxed);
                        app.evidence_status = tr.evidence_canceling().into();
                    }
                });
            });
        });
    });
}

pub fn show_shredder(app: &mut GhostApp, ui: &mut Ui) {
    let tr = app.tr();

    theme::card_frame().show(ui, |ui| {
        theme::aligned_row(ui, 46.0, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(tr.shredder_card_title()).size(15.5).strong().color(palette::ACCENT_WINE_SOFT));
                ui.label(RichText::new(tr.shredder_card_desc()).color(palette::TEXT_SECONDARY).size(12.0));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(!app.shred_running, |ui| {
                    if theme::secondary_button(ui, tr.btn_clear_queue()).clicked() {
                        app.shred_queue.clear();
                    }
                    if theme::icon_button(ui, IconKind::Folder, tr.btn_add_folder(), None).clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            if !app.shred_queue.contains(&dir) {
                                app.shred_queue.push(dir);
                            }
                        }
                    }
                    if theme::icon_button(ui, IconKind::Plus, tr.btn_add_files(), Some(palette::ACCENT_WINE_SOFT)).clicked() {
                        if let Some(files) = rfd::FileDialog::new().pick_files() {
                            for f in files {
                                if !app.shred_queue.contains(&f) {
                                    app.shred_queue.push(f);
                                }
                            }
                        }
                    }
                });
            });
        });
    });

    ui.add_space(10.0);

    let avail_h = (ui.available_height() - 72.0).max(160.0);
    theme::card_frame().show(ui, |ui| {
        ui.set_min_height(avail_h);
        if app.shred_queue.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new(tr.shred_dropzone_hint()).color(palette::TEXT_MUTED).size(14.0));
            });
        } else {
            let mut remove_idx: Option<usize> = None;
            egui::ScrollArea::vertical().max_height(avail_h).show(ui, |ui| {
                for (i, path) in app.shred_queue.iter().enumerate() {
                    theme::aligned_row(ui, 26.0, |ui| {
                        let tag = if path.is_dir() { tr.tag_folder() } else { tr.tag_file() };
                        ui.label(RichText::new(tag).color(palette::ACCENT_VIOLET_SOFT).monospace());
                        ui.label(path.to_string_lossy().as_ref());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_enabled_ui(!app.shred_running, |ui| {
                                if theme::small_icon_button(ui, IconKind::Close, palette::TEXT_MUTED).clicked() {
                                    remove_idx = Some(i);
                                }
                            });
                        });
                    });
                }
            });
            if let Some(i) = remove_idx {
                app.shred_queue.remove(i);
            }
        }
    });

    ui.add_space(10.0);

    theme::win11_toolbar_frame().show(ui, |ui| {
        theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
            ui.label(RichText::new(tr.overwrite_algorithm()).color(palette::TEXT_SECONDARY));
            ui.add_enabled_ui(!app.shred_running, |ui| {
                egui::ComboBox::from_id_salt("shred_algo")
                    .selected_text(tr.shred_algo_label(app.shred_algo))
                    .width(250.0)
                    .show_ui(ui, |ui| {
                        for algo in [ShredAlgorithm::SingleZero, ShredAlgorithm::DoD3Pass, ShredAlgorithm::DoD7Pass] {
                            ui.selectable_value(&mut app.shred_algo, algo, tr.shred_algo_label(algo));
                        }
                    });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(!app.shred_queue.is_empty() && !app.busy && !app.shred_running, |ui| {
                    if theme::danger_icon_button(ui, IconKind::Shredder, tr.btn_shred_permanently()).clicked() {
                        app.confirm_dialog = Some(ConfirmAction::ExecuteShred);
                    }
                });
                ui.add_enabled_ui(app.shred_running, |ui| {
                    if theme::secondary_button(ui, tr.btn_cancel_shred()).clicked() {
                        app.shred_cancel.store(true, Ordering::Relaxed);
                    }
                });
                if app.shred_running {
                    ui.add(egui::Spinner::new().size(14.0).color(palette::ACCENT_WINE_BRIGHT));
                }
            });
        });
    });
}
