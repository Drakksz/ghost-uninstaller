use crate::app::GhostApp;
use crate::icons::{self, IconKind};
use crate::theme::{self, palette};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, ViewportBuilder, ViewportId};
use ghost_core::autorun;
use ghost_core::system_tools;
use ghost_core::win32;

pub fn show_hunter_viewport(app: &mut GhostApp, ctx: &egui::Context) {
    if !app.hunter.active {
        return;
    }

    let tr = app.tr();
    let id = ViewportId::from_hash_of("ghost_hunter_reticle");
    let builder = ViewportBuilder::default()
        .with_title(tr.hunter_window_title())
        .with_inner_size([360.0, 250.0])
        .with_decorations(false)
        .with_always_on_top()
        .with_transparent(true)
        .with_resizable(false);

    let mut close_hunter = false;
    let mut trigger_uninstall = None;
    let mut trigger_forced: Option<(String, String)> = None;
    let mut trigger_kill: Option<u32> = None;
    let mut trigger_open: Option<String> = None;
    let mut trigger_stop_autorun: Option<String> = None;
    let mut trigger_search: Option<String> = None;

    ctx.show_viewport_immediate(id, builder, |vctx, _class| {
        theme::apply_obsidian_theme(vctx);

        if app.hunter.aiming {
            let target = system_tools::inspect_hunter_target(&app.programs);
            let self_pid = std::process::id();
            if target.process_id != 0 && target.process_id != self_pid {
                app.hunter.locked_target = Some(target);
            }
            vctx.request_repaint_after(std::time::Duration::from_millis(50));
        }

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(14, 12, 20, 245))
                    .stroke(Stroke::new(1.5, palette::ACCENT_WINE_BRIGHT))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(12)),
            )
            .show(vctx, |ui| {
                let title_resp = ui
                    .allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 26.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            icons::paint_icon(ui, IconKind::Hunter, 14.0, palette::ACCENT_WINE_SOFT);
                            ui.label(RichText::new(tr.hunter_header()).strong().size(12.0).color(palette::ACCENT_WINE_SOFT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::small_icon_button(ui, IconKind::Close, palette::TEXT_MUTED).clicked() {
                                    close_hunter = true;
                                }
                            });
                        },
                    )
                    .response;

                if title_resp.interact(egui::Sense::drag()).drag_started() {
                    vctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(52.0, 52.0), egui::Sense::click_and_drag());
                    let p = ui.painter();
                    let c = rect.center();
                    let ring_col = if app.hunter.aiming { palette::ACCENT_WINE_BRIGHT } else { palette::ACCENT_WINE_SOFT };
                    p.circle_filled(c, 24.0, Color32::from_rgb(36, 16, 30));
                    p.circle_stroke(c, 24.0, Stroke::new(2.0, ring_col));
                    p.circle_stroke(c, 13.0, Stroke::new(1.5, palette::ACCENT_VIOLET));
                    p.line_segment([egui::pos2(c.x, c.y - 20.0), egui::pos2(c.x, c.y + 20.0)], Stroke::new(1.2, ring_col));
                    p.line_segment([egui::pos2(c.x - 20.0, c.y), egui::pos2(c.x + 20.0, c.y)], Stroke::new(1.2, ring_col));
                    p.circle_filled(c, 3.0, palette::ACCENT_WINE_BRIGHT);

                    if resp.drag_started() || resp.clicked() {
                        app.hunter.aiming = !app.hunter.aiming;
                    }
                    if resp.drag_stopped() {
                        app.hunter.aiming = false;
                    }

                    ui.vertical(|ui| {
                        if app.hunter.aiming {
                            ui.label(RichText::new(tr.hunter_aiming()).size(11.5).strong().color(palette::WARNING));
                        } else {
                            ui.label(RichText::new(tr.hunter_idle()).size(11.5).color(palette::TEXT_SECONDARY));
                        }

                        if let Some(ref t) = app.hunter.locked_target {
                            let label = t
                                .matched_program
                                .as_ref()
                                .map(|m| m.display_name.clone())
                                .unwrap_or_else(|| format!("{}.exe", t.process_name));
                            ui.label(RichText::new(format!("{label} (PID {})", t.process_id)).strong().color(Color32::WHITE));
                            ui.add(egui::Label::new(RichText::new(&t.window_title).size(11.0).color(palette::TEXT_MUTED)).truncate());
                        } else {
                            ui.label(RichText::new(tr.hunter_no_target()).size(11.0).color(palette::TEXT_MUTED));
                        }
                    });
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                if let Some(ref t) = app.hunter.locked_target {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(ref prog) = t.matched_program {
                            if theme::primary_button(ui, tr.ribbon_uninstall()).clicked() {
                                trigger_uninstall = Some(prog.clone());
                            }
                        }
                        if theme::violet_button(ui, tr.ribbon_forced_scan()).clicked() {
                            let name = t.matched_program.as_ref().map(|m| m.display_name.clone()).unwrap_or_else(|| t.process_name.clone());
                            let dir = std::path::Path::new(&t.executable_path)
                                .parent()
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_default();
                            trigger_forced = Some((name, dir));
                        }
                        if theme::danger_button(ui, tr.hunter_kill_pid()).clicked() {
                            trigger_kill = Some(t.process_id);
                        }
                        if !t.executable_path.is_empty() && theme::secondary_button(ui, tr.open_folder()).clicked() {
                            trigger_open = Some(t.executable_path.clone());
                        }
                        if !t.executable_path.is_empty()
                            && theme::icon_button(ui, IconKind::Autorun, tr.hunter_stop_autorun(), Some(palette::WARNING)).clicked()
                        {
                            trigger_stop_autorun = Some(t.executable_path.clone());
                        }
                        if theme::icon_button(ui, IconKind::Search, tr.ctx_search_online(), Some(palette::ACCENT_VIOLET_SOFT)).clicked() {
                            let q = t
                                .matched_program
                                .as_ref()
                                .map(|m| m.display_name.clone())
                                .unwrap_or_else(|| t.process_name.clone());
                            if !q.is_empty() {
                                trigger_search = Some(q);
                            }
                        }
                    });
                }
            });
    });

    if close_hunter {
        app.hunter.active = false;
        app.hunter.aiming = false;
    }
    if let Some(prog) = trigger_uninstall {
        app.hunter.active = false;
        app.open_uninstall_wizard(prog, false, ctx.input(|i| i.time));
    }
    if let Some((name, dir)) = trigger_forced {
        app.hunter.active = false;
        let mode = app.settings.default_scan_mode;
        app.spawn_scan_leftovers(name, String::new(), dir, String::new(), mode);
    }
    if let Some(pid) = trigger_kill {
        match win32::terminate_process(pid) {
            Ok(()) => app.status_text = tr.hunter_terminated(pid),
            Err(e) => app.status_text = e,
        }
    }
    if let Some(exe) = trigger_open {
        system_tools::open_in_explorer(&exe, true);
    }
    if let Some(exe) = trigger_stop_autorun {
        let (_, msg) = autorun::disable_by_executable(&exe);
        app.status_text = msg;
    }
    if let Some(query) = trigger_search {
        let _ = system_tools::open_web_search(&query);
    }
}
