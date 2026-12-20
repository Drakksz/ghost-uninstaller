use crate::app::{GhostApp, UninstallWizardState, WizardPhase};
use crate::icons::{self, IconKind};
use crate::theme::{self, palette, CONTROL_HEIGHT};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout,
    Margin, Rect, RichText, Sense, Stroke, StrokeKind,
};
use ghost_core::leftovers;
use ghost_core::models::ScanMode;

pub fn show(app: &mut GhostApp, ctx: &egui::Context) {
    let Some(ref wizard) = app.uninstall_wizard else {
        return;
    };

    let tr = app.tr();
    let eased = theme::modal_motion_progress(ctx, wizard.opened_at);
    let overlay_eased = app.confirm_overlay_eased(ctx);
    let backdrop_alpha = theme::modal_backdrop_alpha(eased, overlay_eased);
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() - 100.0).clamp(480.0, 550.0);
    let title = tr.wizard_title(&wizard.program.display_name);
    let prog_key = wizard.program.registry_key_path.clone();
    let icon_tex = app.program_icons.get(&prog_key).and_then(|o| o.as_ref()).cloned();
    let is_admin = app.is_admin;
    let live_status = app.status_text.clone();
    let confirm_open = app.confirm_dialog.is_some();

    let mut action_cancel = false;
    let mut action_continue = false;
    let mut action_skip_to_scan_choice = false;
    let mut action_start_scan = false;
    let mut action_finish = false;

    let modal_resp = theme::show_modal_dialog(
        ctx,
        theme::ModalConfig {
            id_salt: "ghost_uninstall_wizard_modal",
            title: &title,
            order: egui::Order::Middle,
            width: modal_w,
            fixed_height: None,
            anchor_rect: Some(app.workspace_rect),
            eased_t: eased,
            backdrop_alpha,
            closable: true,
            close_enabled: wizard.phase != WizardPhase::RunningUninstaller && !confirm_open,
            accent_stroke: None,
        },
        |ui| {
            let Some(ref mut w) = app.uninstall_wizard else {
                return;
            };

            ui.add_space(2.0);

            // 3-Step Revo Stepper Strip
            paint_stepper(ui, w.phase, tr);
            ui.add_space(10.0);

            // Target Program Identity Card
            paint_program_banner(ui, w, icon_tex.as_ref(), tr);
            ui.add_space(10.0);

            match w.phase {
                WizardPhase::Confirm => {
                    theme::card_frame().inner_margin(Margin::same(12)).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            RichText::new(tr.wizard_safety_heading())
                                .strong()
                                .size(12.5)
                                .color(Color32::WHITE),
                        );
                        ui.add_space(6.0);

                        theme::fluent_checkbox(ui, &mut w.create_registry_backup, tr.wizard_chk_reg_backup());
                        ui.add_enabled_ui(is_admin, |ui| {
                            let rp_lbl = if is_admin {
                                tr.wizard_chk_restore_point()
                            } else {
                                tr.wizard_chk_restore_point_uac()
                            };
                            theme::fluent_checkbox(ui, &mut w.create_restore_point, rp_lbl);
                        });
                        theme::fluent_checkbox(ui, &mut w.silent, tr.wizard_chk_silent());
                    });

                    ui.add_space(12.0);
                    theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                        if theme::secondary_button(ui, tr.btn_cancel()).clicked() {
                            action_cancel = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::primary_icon_button(ui, IconKind::Uninstall, tr.wizard_btn_continue()).clicked() {
                                action_continue = true;
                            }
                            if theme::violet_icon_button(ui, IconKind::ForcedScan, tr.wizard_btn_skip_to_scan()).clicked() {
                                action_skip_to_scan_choice = true;
                            }
                        });
                    });
                }

                WizardPhase::RunningUninstaller => {
                    theme::card_frame().inner_margin(Margin::same(14)).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        theme::aligned_row(ui, 26.0, |ui| {
                            ui.add(egui::Spinner::new().size(16.0).color(palette::ACCENT_WINE_BRIGHT));
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(tr.wizard_running_title())
                                    .strong()
                                    .size(13.5)
                                    .color(Color32::WHITE),
                            );
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(tr.wizard_running_hint())
                                .size(12.0)
                                .color(palette::TEXT_SECONDARY),
                        );
                        ui.add_space(8.0);
                        paint_indeterminate_bar(ui, ctx);
                        ui.add_space(6.0);
                        ui.label(RichText::new(&live_status).size(11.5).color(palette::ACCENT_WINE_SOFT));
                    });

                    ui.add_space(12.0);
                    theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                        ui.add_enabled_ui(false, |ui| {
                            let _ = theme::secondary_button(ui, tr.btn_cancel());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::violet_icon_button(ui, IconKind::ForcedScan, tr.wizard_btn_skip_to_scan()).clicked() {
                                action_skip_to_scan_choice = true;
                            }
                        });
                    });
                }

                WizardPhase::ChooseScanMode => {
                    if !w.uninstaller_result_msg.is_empty() {
                        Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(16, 185, 129, 20))
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(16, 185, 129, 80)))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                theme::aligned_row(ui, 20.0, |ui| {
                                    icons::paint_icon(ui, IconKind::Check, 13.0, palette::SUCCESS);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&w.uninstaller_result_msg)
                                                .size(11.5)
                                                .color(palette::TEXT_PRIMARY),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                        ui.add_space(8.0);
                    }

                    ui.label(
                        RichText::new(tr.wizard_choose_scan_heading())
                            .strong()
                            .size(12.5)
                            .color(Color32::WHITE),
                    );
                    ui.add_space(6.0);

                    let modes = [
                        (ScanMode::Safe, tr.scan_mode(ScanMode::Safe), tr.wizard_scan_safe_desc(), false),
                        (
                            ScanMode::Moderate,
                            tr.scan_mode(ScanMode::Moderate),
                            tr.wizard_scan_moderate_desc(),
                            true,
                        ),
                        (
                            ScanMode::Advanced,
                            tr.scan_mode(ScanMode::Advanced),
                            tr.wizard_scan_advanced_desc(),
                            false,
                        ),
                    ];

                    for (mode, title_lbl, desc, recommended) in modes {
                        if paint_scan_mode_card(
                            ui,
                            w.scan_mode == mode,
                            title_lbl,
                            desc,
                            recommended.then_some(tr.wizard_recommended_tag()),
                        ) {
                            w.scan_mode = mode;
                        }
                        ui.add_space(5.0);
                    }

                    ui.add_space(8.0);
                    theme::aligned_row(ui, CONTROL_HEIGHT, |ui| {
                        if theme::secondary_button(ui, tr.wizard_btn_finish()).clicked() {
                            action_finish = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::primary_icon_button(ui, IconKind::ForcedScan, tr.wizard_btn_scan()).clicked() {
                                action_start_scan = true;
                            }
                        });
                    });
                }
            }
        },
    );

    if modal_resp.close_clicked || action_cancel {
        app.uninstall_wizard = None;
        return;
    }

    if action_continue {
        if let Some(ref mut w) = app.uninstall_wizard {
            let program = w.program.clone();
            let silent = w.silent;
            let do_reg_backup = w.create_registry_backup;
            let do_restore = w.create_restore_point;
            w.phase = WizardPhase::RunningUninstaller;
            app.spawn_uninstall_program_with_options(program, silent, do_reg_backup, do_restore);
        }
    } else if action_skip_to_scan_choice {
        if let Some(ref mut w) = app.uninstall_wizard {
            w.phase = WizardPhase::ChooseScanMode;
        }
    } else if action_start_scan {
        if let Some(w) = app.uninstall_wizard.take() {
            let p = w.program;
            app.spawn_scan_leftovers_full(
                p.display_name,
                p.publisher,
                p.install_location,
                p.registry_key_path,
                p.uninstall_string,
                w.scan_mode,
                ctx.input(|i| i.time),
            );
            app.spawn_load_programs();
        }
    } else if action_finish {
        app.uninstall_wizard = None;
        app.spawn_load_programs();
    }
}

fn paint_stepper(ui: &mut egui::Ui, phase: WizardPhase, tr: crate::i18n::Tr) {
    let active_idx = match phase {
        WizardPhase::Confirm => 0,
        WizardPhase::RunningUninstaller | WizardPhase::ChooseScanMode => 1,
    };
    let steps = [
        tr.wizard_step_prepare(),
        tr.wizard_step_uninstall(),
        tr.wizard_step_leftovers(),
    ];

    theme::aligned_row(ui, 26.0, |ui| {
        let gap = 6.0;
        let step_w = ((ui.available_width() - gap * 2.0) / 3.0).max(90.0);
        ui.spacing_mut().item_spacing.x = gap;

        for (i, label) in steps.iter().enumerate() {
            let is_done = i < active_idx;
            let is_active = i == active_idx;
            let (rect, _) = ui.allocate_exact_size(vec2(step_w, 24.0), Sense::hover());
            let p = ui.painter();
            let fill = if is_active {
                palette::BG_SELECTED
            } else if is_done {
                Color32::from_rgba_unmultiplied(16, 185, 129, 26)
            } else {
                palette::BG_ELEVATED
            };
            let stroke = if is_active {
                palette::ACCENT_WINE_BRIGHT
            } else if is_done {
                Color32::from_rgba_unmultiplied(16, 185, 129, 105)
            } else {
                palette::BORDER_SUBTLE
            };
            let txt_col = if is_active {
                Color32::WHITE
            } else if is_done {
                palette::SUCCESS
            } else {
                palette::TEXT_MUTED
            };

            p.rect_filled(rect, CornerRadius::same(7), fill);
            p.rect_stroke(rect, CornerRadius::same(7), Stroke::new(1.0, stroke), StrokeKind::Inside);
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::proportional(11.5),
                txt_col,
            );
        }
    });
}

fn paint_program_banner(
    ui: &mut egui::Ui,
    w: &UninstallWizardState,
    icon_tex: Option<&egui::TextureHandle>,
    tr: crate::i18n::Tr,
) {
    let prog = &w.program;
    let is_pwa = leftovers::is_browser_web_app_for_program(
        &prog.display_name,
        Some(prog.uninstall_string.as_str()),
        Some(prog.install_location.as_str()),
    );

    Frame::new()
        .fill(palette::BG_ELEVATED)
        .stroke(Stroke::new(1.0, palette::BORDER_STRONG))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            theme::aligned_row(ui, 40.0, |ui| {
                if let Some(tex) = icon_tex {
                    ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(34.0, 34.0)));
                } else {
                    theme::paint_fallback_app_icon(ui, prog.display_name.chars().next().unwrap_or('A'), 34.0);
                }
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&prog.display_name)
                                .strong()
                                .size(14.0)
                                .color(Color32::WHITE),
                        )
                        .truncate(),
                    );
                    let mut meta_parts: Vec<String> = Vec::new();
                    if !prog.publisher.is_empty() {
                        meta_parts.push(prog.publisher.clone());
                    }
                    if !prog.version.is_empty() {
                        meta_parts.push(format!("v{}", prog.version));
                    }
                    meta_parts.push(prog.size_display());
                    meta_parts.push(prog.arch_display().to_string());
                    ui.add(
                        egui::Label::new(
                            RichText::new(meta_parts.join(" • "))
                                .size(11.5)
                                .color(palette::TEXT_SECONDARY),
                        )
                        .truncate(),
                    );
                });
            });

            if is_pwa {
                ui.add_space(6.0);
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(139, 92, 246, 24))
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(139, 92, 246, 95)))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            icons::paint_icon(ui, IconKind::Shield, 13.0, palette::ACCENT_VIOLET_SOFT);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tr.wizard_pwa_notice())
                                        .size(11.0)
                                        .color(palette::TEXT_PRIMARY),
                                )
                                .wrap(),
                            );
                        });
                    });
            }
        });
}

fn paint_scan_mode_card(
    ui: &mut egui::Ui,
    selected: bool,
    title: &str,
    description: &str,
    badge: Option<&str>,
) -> bool {
    let w = ui.available_width().max(260.0);
    let h = 54.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hovered = resp.hovered();
        let fill = if selected {
            palette::BG_SELECTED
        } else if hovered {
            palette::BG_HOVER
        } else {
            palette::BG_ELEVATED
        };
        let stroke = if selected {
            palette::ACCENT_WINE_BRIGHT
        } else if hovered {
            palette::BORDER_STRONG
        } else {
            palette::BORDER_SUBTLE
        };

        p.rect_filled(rect, CornerRadius::same(8), fill);
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, stroke), StrokeKind::Inside);

        // Fluent radio circle
        let radio_c = pos2(rect.left() + 18.0, rect.center().y);
        p.circle_stroke(
            radio_c,
            7.5,
            Stroke::new(
                1.5,
                if selected {
                    palette::ACCENT_WINE_BRIGHT
                } else {
                    palette::TEXT_MUTED
                },
            ),
        );
        if selected {
            p.circle_filled(radio_c, 4.0, palette::ACCENT_WINE_BRIGHT);
        }

        // Title + optional Recommended badge
        let tx = rect.left() + 36.0;
        let title_rect = p.text(
            pos2(tx, rect.top() + 15.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(13.0),
            Color32::WHITE,
        );

        if let Some(b_txt) = badge {
            let bx = title_rect.right() + 8.0;
            let galley = p.layout_no_wrap(b_txt.to_owned(), FontId::proportional(10.0), palette::ACCENT_WINE_SOFT);
            let pill_rect = Rect::from_min_size(
                pos2(bx, rect.top() + 7.0),
                vec2(galley.size().x + 12.0, 16.0),
            );
            p.rect_filled(
                pill_rect,
                CornerRadius::same(8),
                Color32::from_rgba_unmultiplied(164, 24, 58, 52),
            );
            p.rect_stroke(
                pill_rect,
                CornerRadius::same(8),
                Stroke::new(1.0, palette::ACCENT_WINE_BRIGHT),
                StrokeKind::Inside,
            );
            p.galley(
                pos2(pill_rect.left() + 6.0, pill_rect.center().y - galley.size().y * 0.5),
                galley,
                palette::ACCENT_WINE_SOFT,
            );
        }

        // Description clipped neatly inside card width
        let desc_clip = Rect::from_min_max(pos2(tx, rect.top() + 24.0), pos2(rect.right() - 10.0, rect.bottom() - 4.0));
        let desc_galley = p.layout(
            description.to_owned(),
            FontId::proportional(11.0),
            palette::TEXT_SECONDARY,
            (desc_clip.width()).max(80.0),
        );
        p.with_clip_rect(desc_clip).galley(
            pos2(tx, rect.top() + 25.0),
            desc_galley,
            palette::TEXT_SECONDARY,
        );
    }

    resp.clicked()
}

fn paint_indeterminate_bar(ui: &mut egui::Ui, ctx: &egui::Context) {
    ctx.request_repaint_after(std::time::Duration::from_millis(32));
    let w = ui.available_width().max(100.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 5.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(3), palette::BG_INPUT);
        let t = (ctx.input(|i| i.time) * 0.85).fract() as f32;
        let seg_w = rect.width() * 0.34;
        let x0 = (rect.left() - seg_w) + (rect.width() + seg_w) * t;
        let seg = Rect::from_min_max(
            pos2(x0.max(rect.left()), rect.top()),
            pos2((x0 + seg_w).min(rect.right()), rect.bottom()),
        );
        if seg.width() > 1.0 {
            p.rect_filled(seg, CornerRadius::same(3), palette::ACCENT_WINE_BRIGHT);
        }
    }
}
