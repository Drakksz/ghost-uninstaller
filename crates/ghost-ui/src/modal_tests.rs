use crate::app::{ConfirmAction, GhostApp, UninstallWizardState, WizardPhase};
use crate::i18n::Tr;
use crate::theme::{self, palette, MODAL_SCRIM_MAX_ALPHA};
use eframe::egui::{
    self, pos2, vec2, Color32, DroppedFile, Event, Key, Modifiers, PointerButton, Pos2, RawInput,
    Rect, Shape,
};
use ghost_core::models::{
    ConfidenceLevel, InstalledProgram, Language, LeftoverItem, LeftoverKind, ScanMode,
};
use std::path::PathBuf;
use tempfile::TempDir;

struct HeadlessHarness {
    _tmp: TempDir,
    ctx: egui::Context,
    app: GhostApp,
    screen: Rect,
    time: f64,
}

impl HeadlessHarness {
    fn new(width: f32, height: f32) -> Self {
        let tmp = TempDir::new().expect("create temp store dir");
        let ctx = egui::Context::default();
        theme::install_windows_fonts(&ctx);
        theme::apply_obsidian_theme(&ctx);
        let app = GhostApp::new_for_headless_test(tmp.path().to_path_buf());
        Self {
            _tmp: tmp,
            ctx,
            app,
            screen: Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height)),
            time: 0.0,
        }
    }

    fn step(&mut self, events: Vec<Event>, dropped_files: Vec<DroppedFile>) -> egui::FullOutput {
        self.time += 0.016;
        let raw = RawInput {
            screen_rect: Some(self.screen),
            time: Some(self.time),
            predicted_dt: 1.0 / 60.0,
            events,
            dropped_files,
            ..Default::default()
        };
        let app = &mut self.app;
        self.ctx.run(raw, |ctx| {
            app.update_headless(ctx);
        })
    }

    fn settle(&mut self, frames: usize) -> egui::FullOutput {
        let mut out = self.step(Vec::new(), Vec::new());
        for _ in 1..frames {
            out = self.step(Vec::new(), Vec::new());
        }
        out
    }

    fn click(&mut self, pos: Pos2) -> egui::FullOutput {
        let _ = self.step(vec![Event::PointerMoved(pos)], Vec::new());
        let _ = self.step(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }],
            Vec::new(),
        );
        self.step(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            Vec::new(),
        )
    }

    fn press_escape(&mut self) -> egui::FullOutput {
        let _ = self.step(
            vec![Event::Key {
                key: Key::Escape,
                physical_key: Some(Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            Vec::new(),
        );
        self.step(
            vec![Event::Key {
                key: Key::Escape,
                physical_key: Some(Key::Escape),
                pressed: false,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            Vec::new(),
        )
    }
}

#[derive(Clone)]
enum FlatShape {
    Rect { rect: Rect, fill: Color32 },
    Text { text: String, rect: Rect },
}

fn flatten_shapes(shapes: &[egui::epaint::ClippedShape]) -> Vec<FlatShape> {
    fn visit(shape: &Shape, clip: Rect, out: &mut Vec<FlatShape>) {
        match shape {
            Shape::Vec(children) => {
                for child in children {
                    visit(child, clip, out);
                }
            }
            Shape::Rect(rs) => {
                out.push(FlatShape::Rect {
                    rect: rs.rect,
                    fill: rs.fill,
                });
            }
            Shape::Text(ts) => {
                let raw = Rect::from_min_size(ts.pos, ts.galley.size());
                let rect = raw.intersect(clip);
                out.push(FlatShape::Text {
                    text: ts.galley.text().to_owned(),
                    rect: if rect.is_positive() { rect } else { raw },
                });
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    for cs in shapes {
        visit(&cs.shape, cs.clip_rect, &mut out);
    }
    out
}

fn is_scrim_rect(flat: &FlatShape, screen: Rect) -> Option<u8> {
    let FlatShape::Rect { rect, fill } = flat else {
        return None;
    };
    let covers_screen = (rect.left() - screen.left()).abs() <= 1.0
        && (rect.top() - screen.top()).abs() <= 1.0
        && (rect.width() - screen.width()).abs() <= 1.0
        && (rect.height() - screen.height()).abs() <= 1.0;
    let is_scrim_rgb = fill.a() > 0
        && fill.r() <= 12
        && fill.g() <= 12
        && fill.b() <= 18
        && fill.a() < 250;
    (covers_screen && is_scrim_rgb).then_some(fill.a())
}

fn is_modal_surface_rect(flat: &FlatShape, card_rect: Rect) -> bool {
    let FlatShape::Rect { rect, fill } = flat else {
        return false;
    };
    let matches_rect = (rect.left() - card_rect.left()).abs() <= 1.5
        && (rect.top() - card_rect.top()).abs() <= 1.5
        && (rect.width() - card_rect.width()).abs() <= 1.5
        && (rect.height() - card_rect.height()).abs() <= 1.5;
    matches_rect && *fill == palette::BG_SURFACE
}

fn find_last_text(flat: &[FlatShape], needle: &str) -> (usize, Rect) {
    flat.iter()
        .enumerate()
        .rev()
        .find_map(|(i, s)| match s {
            FlatShape::Text { text, rect } if text == needle => Some((i, *rect)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("painted text '{needle}' not found in full_output.shapes"))
}

fn dummy_program(idx: usize) -> InstalledProgram {
    InstalledProgram {
        id: format!("dummy-{idx}"),
        display_name: format!("Dummy App {idx}"),
        publisher: "Synthetic Corp".into(),
        version: format!("{idx}.0.0"),
        install_date: Some("2026-01-15".into()),
        install_location: format!(r"C:\Synthetic\DummyApp{idx}"),
        uninstall_string: format!(r"C:\Synthetic\DummyApp{idx}\uninstall.exe"),
        quiet_uninstall_string: String::new(),
        display_icon: String::new(),
        modify_path: String::new(),
        url_info_about: format!("https://example.invalid/app-{idx}"),
        help_link: String::new(),
        comments: String::new(),
        is_broken_entry: false,
        estimated_size_kb: 1024 * (idx as u64 + 1),
        registry_key_path: format!(r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\DummyApp{idx}"),
        registry_hive: "HKCU".into(),
        is_64bit: true,
        is_system_component: false,
        is_update: false,
        category: "Utilities".into(),
        is_traced: false,
        selected: false,
    }
}

fn dummy_leftovers_28() -> Vec<LeftoverItem> {
    (0..28)
        .map(|i| {
            let (kind, path, size_bytes) = match i % 3 {
                0 => (
                    LeftoverKind::RegistryKey,
                    format!(r"HKCU\SOFTWARE\SyntheticVendor\DummyApp_{i}"),
                    0,
                ),
                1 => (
                    LeftoverKind::File,
                    format!(r"C:\Users\Dummy\AppData\Roaming\SyntheticVendor\file_{i}.dat"),
                    1024 * (i as u64 + 1) * 512,
                ),
                _ => (
                    LeftoverKind::Folder,
                    format!(r"C:\Users\Dummy\AppData\Local\SyntheticVendor\cache_{i}"),
                    1024 * 1024 * (i as u64 + 1) * 20,
                ),
            };
            LeftoverItem {
                kind,
                path,
                detail: "Synthetic test artifact".into(),
                size_bytes,
                confidence: ConfidenceLevel::High,
                discovered_in_mode: ScanMode::Moderate,
                is_locked: false,
                locking_processes: Vec::new(),
                selected: i < 24,
            }
        })
        .collect()
}

fn assert_rect_inside(inner: Rect, outer: Rect, min_right: f32, min_bottom: f32, label: &str) {
    assert!(
        inner.left() >= outer.left() - 0.5,
        "{label} left edge {:?} outside card left {:?}",
        inner,
        outer
    );
    assert!(
        inner.top() >= outer.top() - 0.5,
        "{label} top edge {:?} outside card top {:?}",
        inner,
        outer
    );
    assert!(
        inner.right() <= outer.right() - min_right + 0.5,
        "{label} right edge {:?} violates min_right={min_right} against card {:?}",
        inner,
        outer
    );
    assert!(
        inner.bottom() <= outer.bottom() - min_bottom + 0.5,
        "{label} bottom edge {:?} violates min_bottom={min_bottom} against card {:?}",
        inner,
        outer
    );
}

#[test]
fn test_headless_confirm_modal_workspace_centering_and_backdrop_clicks() {
    for (vw, vh) in [(1040.0, 660.0), (1360.0, 840.0), (1920.0, 1080.0)] {
        let mut h = HeadlessHarness::new(vw, vh);
        let programs: Vec<_> = (0..7).map(dummy_program).collect();
        h.app.confirm_dialog = Some(ConfirmAction::BatchUninstall { programs });

        // Warm up workspace_rect & settle modal sizing pass + 210ms entrance animation.
        let mut out = h.settle(22);
        let card = theme::modal_final_card_rect(&h.ctx, "ghost_confirm_modal")
            .expect("confirm card rect cached");
        let ws = h.app.workspace_rect;
        let safe = h.screen.shrink(16.0);

        println!(
            "[confirm {vw}x{vh}] ws={ws:?} ws_center={:?} card={card:?} card_center={:?}",
            ws.center(),
            card.center()
        );

        assert!(
            (card.center().x - ws.center().x).abs() <= 1.0,
            "confirm x off-center at {vw}x{vh}: card={:?} ws={:?}",
            card.center(),
            ws.center()
        );
        assert!(
            (card.center().y - ws.center().y).abs() <= 1.0,
            "confirm y off-center at {vw}x{vh}: card={:?} ws={:?}",
            card.center(),
            ws.center()
        );
        assert!(
            safe.contains_rect(card),
            "confirm card {card:?} escaped safe_rect {safe:?}"
        );

        // 20 synthetic pointer clicks outside the card (sidebar, top-right, bottom-right).
        let targets = [
            pos2(60.0, vh * 0.5),
            pos2(120.0, 120.0),
            pos2(vw - 24.0, 24.0),
            pos2(vw - 24.0, vh - 24.0),
            pos2(ws.center().x, 30.0),
        ];
        for i in 0..20 {
            let p = targets[i % targets.len()];
            assert!(!card.contains(p), "backdrop click point {p:?} hit inside card");
            out = h.click(p);
            assert!(
                h.app.confirm_dialog.is_some(),
                "backdrop click {i} dismissed confirm modal"
            );
        }

        let flat = flatten_shapes(&out.shapes);
        let scrim_idx = flat
            .iter()
            .position(|s| is_scrim_rect(s, h.screen).is_some())
            .expect("confirm scrim rect present");
        let card_idx = flat
            .iter()
            .position(|s| is_modal_surface_rect(s, card))
            .expect("confirm card fill rect present");
        let (cancel_idx, cancel_rect) = find_last_text(&flat, h.app.tr().btn_cancel());
        let (confirm_idx, _) = find_last_text(&flat, h.app.tr().btn_confirm());
        assert!(
            scrim_idx < card_idx && card_idx < cancel_idx && card_idx < confirm_idx,
            "scrim must paint before confirm card & buttons: scrim={scrim_idx} card={card_idx} cancel={cancel_idx} confirm={confirm_idx}"
        );
        assert!(
            !flat[card_idx + 1..]
                .iter()
                .any(|s| is_scrim_rect(s, h.screen).is_some()),
            "no scrim shape may appear after confirm card"
        );

        // Real pointer click on Cancel must dismiss immediately.
        let _ = h.click(cancel_rect.center());
        assert!(
            h.app.confirm_dialog.is_none(),
            "Cancel click failed to dismiss confirm modal at {vw}x{vh}"
        );
    }
}

#[test]
fn test_headless_leftover_scanner_footer_inside_card_all_viewports_and_languages() {
    let viewports = [(1040.0, 660.0), (1360.0, 840.0), (1920.0, 1080.0)];
    let langs = [Language::En, Language::PtBr];
    let banners: [Option<String>; 2] = [
        None,
        Some("Removed 20 item(s), freed 1.20 GB, 1 failed — Details: Access denied on HKLM\\SOFTWARE\\Example".into()),
    ];

    for (vw, vh) in viewports {
        for lang in langs {
            for preloaded in [false, true] {
                for banner in &banners {
                    let mut h = HeadlessHarness::new(vw, vh);
                    h.app.settings.language = lang;
                    h.app.leftover_modal.open = true;
                    h.app.leftover_modal.opened_at = h.time;
                    h.app.leftover_modal.program_name = "Batch (7)".into();
                    h.app.leftover_modal.preloaded_trace = preloaded;
                    h.app.leftover_modal.scanning = false;
                    h.app.leftover_modal.deleting = false;
                    h.app.leftover_modal.error_banner = banner.clone();
                    h.app.leftover_modal.items = dummy_leftovers_28();

                    let out = h.settle(22);
                    let tr = Tr::new(lang);
                    let ws = h.app.workspace_rect;
                    let safe = h.screen.shrink(16.0);
                    let card = theme::modal_final_card_rect(&h.ctx, "ghost_leftover_scanner_modal")
                        .expect("leftover card rect cached");
                    let flat = flatten_shapes(&out.shapes);

                    let (_, close_rect) = find_last_text(&flat, tr.btn_close());
                    let (_, delete_rect) =
                        find_last_text(&flat, tr.btn_delete_selected_leftovers());
                    let (_, hint_rect) = find_last_text(&flat, tr.hover_paths_hint());

                    println!(
                        "[leftover {vw}x{vh} {lang:?} trace={preloaded} err={}] card={card:?} close={close_rect:?} del={delete_rect:?} hint={hint_rect:?} margin_bot={:.1}",
                        banner.is_some(),
                        card.bottom() - close_rect.bottom().max(delete_rect.bottom())
                    );

                    assert!(
                        (card.center().x - ws.center().x).abs() <= 1.0
                            && (card.center().y - ws.center().y).abs() <= 1.0,
                        "leftover modal off-center ({vw}x{vh} {lang:?} trace={preloaded} err={}): card={:?} ws={:?}",
                        banner.is_some(),
                        card.center(),
                        ws.center()
                    );
                    assert!(
                        safe.contains_rect(card),
                        "leftover card {card:?} escaped safe_rect {safe:?}"
                    );

                    // Button outer rects extend ~12px right & ~6.75px below text galleys, so requiring
                    // >=14px right and >=18px bottom on button text proves the outer button frames stay inside.
                    assert_rect_inside(close_rect, card, 14.0, 18.0, "Close");
                    assert_rect_inside(delete_rect, card, 14.0, 18.0, "Delete Selected Leftovers");
                    assert_rect_inside(hint_rect, card, 14.0, 18.0, "Hover long paths hint");

                    assert!(
                        close_rect.max.x < delete_rect.min.x,
                        "Close {close_rect:?} overlaps Delete {delete_rect:?} ({vw}x{vh} {lang:?} trace={preloaded})"
                    );
                    assert!(
                        hint_rect.max.x < close_rect.min.x,
                        "Hint {hint_rect:?} collides with Close {close_rect:?} ({vw}x{vh} {lang:?} trace={preloaded})"
                    );
                }
            }
        }
    }
}

#[test]
fn test_headless_stacked_delete_leftovers_50_backdrop_clicks_and_cancel() {
    let mut h = HeadlessHarness::new(1360.0, 840.0);
    h.app.leftover_modal.open = true;
    h.app.leftover_modal.opened_at = h.time;
    h.app.leftover_modal.program_name = "Batch (7)".into();
    h.app.leftover_modal.preloaded_trace = false;
    h.app.leftover_modal.items = dummy_leftovers_28();
    let base_out = h.settle(20);
    let base_flat = flatten_shapes(&base_out.shapes);
    let leftover_card = theme::modal_final_card_rect(&h.ctx, "ghost_leftover_scanner_modal")
        .expect("leftover card rect");
    let (_, underlying_close_rect) = find_last_text(&base_flat, h.app.tr().btn_close());
    let first_checkbox_pos = pos2(leftover_card.left() + 34.0, leftover_card.top() + 175.0);

    // Now stack ConfirmAction::DeleteLeftovers on top.
    h.app.confirm_dialog = Some(ConfirmAction::DeleteLeftovers);
    let mut out = h.settle(22);
    let confirm_card =
        theme::modal_final_card_rect(&h.ctx, "ghost_confirm_modal").expect("confirm card rect");

    println!(
        "[stacked] leftover_center={:?} confirm_center={:?}",
        leftover_card.center(),
        confirm_card.center()
    );
    assert!(
        (confirm_card.center().x - leftover_card.center().x).abs() <= 1.0
            && (confirm_card.center().y - leftover_card.center().y).abs() <= 1.0,
        "confirm modal {:?} not centered on leftover modal {:?}",
        confirm_card.center(),
        leftover_card.center()
    );

    // 50 synthetic pointer clicks across dark backdrop, underlying Close button, and checkbox.
    let click_spots = [
        pos2(80.0, 300.0),
        pos2(1300.0, 80.0),
        pos2(1300.0, 780.0),
        underlying_close_rect.center(),
        first_checkbox_pos,
    ];
    for i in 0..50 {
        let p = click_spots[i % click_spots.len()];
        assert!(!confirm_card.contains(p), "spot {p:?} landed inside confirm card");
        out = h.click(p);
        assert!(
            h.app.confirm_dialog.is_some(),
            "click {i} at {p:?} dismissed Delete Leftovers confirm dialog"
        );
        assert!(
            h.app.leftover_modal.open,
            "click {i} at {p:?} leaked through to Leftover Scanner Close"
        );
        assert!(
            h.app.leftover_modal.items[0].selected,
            "click {i} at {p:?} leaked through to Leftover Scanner checkbox"
        );
    }

    // Verify z-order & exact combined backdrop alpha = MODAL_SCRIM_MAX_ALPHA (148).
    let flat = flatten_shapes(&out.shapes);
    let scrims: Vec<(usize, u8)> = flat
        .iter()
        .enumerate()
        .filter_map(|(i, s)| is_scrim_rect(s, h.screen).map(|a| (i, a)))
        .collect();
    let confirm_card_idx = flat
        .iter()
        .position(|s| is_modal_surface_rect(s, confirm_card))
        .expect("Delete Leftovers card fill shape");
    let (cancel_idx, cancel_rect) = find_last_text(&flat, h.app.tr().btn_cancel());
    let (confirm_idx, _) = find_last_text(&flat, h.app.tr().btn_confirm());

    assert_eq!(
        theme::modal_backdrop_alpha(1.0, 1.0),
        0,
        "underlying base modal backdrop must drop to 0 when Foreground confirm is fully settled"
    );
    assert_eq!(scrims.len(), 1, "expected exactly 1 active full-screen scrim, got {scrims:?}");
    let (scrim_idx, scrim_alpha) = scrims[0];
    assert_eq!(
        scrim_alpha,
        MODAL_SCRIM_MAX_ALPHA.round() as u8,
        "combined scrim alpha must equal MODAL_SCRIM_MAX_ALPHA (148)"
    );
    assert!(
        scrim_idx < confirm_card_idx && confirm_card_idx < cancel_idx && confirm_card_idx < confirm_idx,
        "confirm backdrop must paint before Delete Leftovers card/buttons: scrim={scrim_idx} card={confirm_card_idx} cancel={cancel_idx} confirm={confirm_idx}"
    );
    assert!(
        !flat[confirm_card_idx + 1..]
            .iter()
            .any(|s| is_scrim_rect(s, h.screen).is_some()),
        "no scrim shape may appear after Delete Leftovers card"
    );

    // Click Cancel on Delete Leftovers -> closes ONLY confirm modal, keeps Leftover Scanner open.
    let _ = h.click(cancel_rect.center());
    assert!(h.app.confirm_dialog.is_none(), "Cancel failed to close Delete Leftovers");
    assert!(h.app.leftover_modal.open, "Cancel wrongly closed Leftover Scanner");
}

#[test]
fn test_headless_leftover_combobox_layer_and_escape_guard() {
    let mut h = HeadlessHarness::new(1360.0, 840.0);
    h.app.leftover_modal.open = true;
    h.app.leftover_modal.opened_at = h.time;
    h.app.leftover_modal.program_name = "ComboTest".into();
    h.app.leftover_modal.preloaded_trace = false;
    h.app.leftover_modal.items = dummy_leftovers_28();
    let out = h.settle(22);
    let leftover_card = theme::modal_final_card_rect(&h.ctx, "ghost_leftover_scanner_modal")
        .expect("leftover card rect");
    let flat = flatten_shapes(&out.shapes);
    let (_, combo_rect) = find_last_text(&flat, "Moderate");

    // Click Scan Mode ComboBox -> popup opens strictly above Leftover Scanner.
    let _ = h.click(combo_rect.center());
    let popup_out = h.settle(2);
    assert!(
        h.ctx.memory(|m| m.any_popup_open()),
        "ComboBox popup did not open after clicking Moderate"
    );
    let popup_flat = flatten_shapes(&popup_out.shapes);
    let card_idx = popup_flat
        .iter()
        .position(|s| is_modal_surface_rect(s, leftover_card))
        .expect("leftover card fill shape");
    let (safe_idx, _) = find_last_text(&popup_flat, "Safe");
    let (adv_idx, _) = find_last_text(&popup_flat, "Advanced");
    assert!(
        card_idx < safe_idx && card_idx < adv_idx,
        "ComboBox popup options must render AFTER leftover card: card={card_idx} safe={safe_idx} adv={adv_idx}"
    );

    // First Escape closes ONLY the popup, NOT Leftover Scanner.
    let _ = h.press_escape();
    assert!(
        h.app.leftover_modal.open,
        "first Escape closed Leftover Scanner while ComboBox popup was open"
    );
    assert!(
        !h.ctx.memory(|m| m.any_popup_open()),
        "first Escape failed to close ComboBox popup"
    );

    // Second Escape closes Leftover Scanner.
    let _ = h.press_escape();
    assert!(
        !h.app.leftover_modal.open,
        "second Escape failed to close Leftover Scanner"
    );
}

#[test]
fn test_headless_properties_modal_and_uninstall_wizard_pwa_no_overflow() {
    for lang in [Language::En, Language::PtBr] {
        let tr = Tr::new(lang);

        // 1. Properties modal with all 3 quick links populated at 1040x660.
        let mut h = HeadlessHarness::new(1040.0, 660.0);
        h.app.settings.language = lang;
        h.app.properties_program = Some(dummy_program(1));
        h.app.properties_opened_at = h.time;
        let out = h.settle(22);
        let card = theme::modal_final_card_rect(&h.ctx, "ghost_program_properties_modal")
            .expect("properties card rect");
        let flat = flatten_shapes(&out.shapes);

        let (_, reg_r) = find_last_text(&flat, tr.ctx_open_in_regedit());
        let (_, dir_r) = find_last_text(&flat, tr.open_folder());
        let (_, web_r) = find_last_text(&flat, tr.ctx_open_website());
        let (_, search_r) = find_last_text(&flat, tr.ctx_search_online());
        let (_, close_r) = find_last_text(&flat, tr.btn_close());

        println!(
            "[properties 1040x660 {lang:?}] card={card:?} reg={reg_r:?} dir={dir_r:?} web={web_r:?} search={search_r:?} close={close_r:?}"
        );

        for (lbl, r) in [
            ("RegEdit", reg_r),
            ("Open Folder", dir_r),
            ("Website", web_r),
            ("Search Online", search_r),
            ("Close", close_r),
        ] {
            assert_rect_inside(r, card, 12.0, 16.0, lbl);
        }
        assert!(reg_r.max.x < dir_r.min.x, "RegEdit overlaps Open Folder ({lang:?})");
        assert!(dir_r.max.x < web_r.min.x, "Open Folder overlaps Website ({lang:?})");
        assert!(web_r.max.y < search_r.min.y, "Quick-links row overlaps footer row ({lang:?})");
        assert!(search_r.max.x < close_r.min.x, "Search Online overlaps Close ({lang:?})");

        // 2. Uninstall Wizard ChooseScanMode for a synthetic Chromium PWA at 1040x660.
        let mut h2 = HeadlessHarness::new(1040.0, 660.0);
        h2.app.settings.language = lang;
        let mut pwa = dummy_program(2);
        pwa.display_name = "Synthetic Web App".into();
        pwa.publisher = "Google\\Chrome".into();
        pwa.install_location = r"C:\Program Files\Google\Chrome\Application".into();
        pwa.uninstall_string =
            r#""C:\Program Files\Google\Chrome\Application\chrome_proxy.exe" --uninstall-app-id=abcdefghijkl"#.into();
        h2.app.uninstall_wizard = Some(UninstallWizardState {
            program: pwa,
            phase: WizardPhase::ChooseScanMode,
            silent: false,
            create_registry_backup: true,
            create_restore_point: false,
            scan_mode: ScanMode::Moderate,
            opened_at: h2.time,
            uninstaller_result_msg: "Finished (exit code 0).".into(),
        });
        let wiz_out = h2.settle(22);
        let wiz_card = theme::modal_final_card_rect(&h2.ctx, "ghost_uninstall_wizard_modal")
            .expect("wizard card rect");
        let wiz_flat = flatten_shapes(&wiz_out.shapes);
        let scrim_idx = wiz_flat
            .iter()
            .position(|s| is_scrim_rect(s, h2.screen).is_some())
            .expect("wizard scrim rect");
        println!(
            "[wizard-pwa 1040x660 {lang:?}] card={wiz_card:?} texts_checked={}",
            wiz_flat[scrim_idx + 1..]
                .iter()
                .filter(|s| matches!(s, FlatShape::Text { .. }))
                .count()
        );

        let mut saw_pwa_notice = false;
        for shape in &wiz_flat[scrim_idx + 1..] {
            if let FlatShape::Text { text, rect } = shape {
                if text.contains("PWA") {
                    saw_pwa_notice = true;
                }
                assert!(
                    rect.left() >= wiz_card.left() - 0.5
                        && rect.right() <= wiz_card.right() + 0.5
                        && rect.top() >= wiz_card.top() - 0.5
                        && rect.bottom() <= wiz_card.bottom() + 0.5,
                    "wizard text '{text}' rect {rect:?} overflowed card {wiz_card:?} ({lang:?})"
                );
            }
        }
        assert!(saw_pwa_notice, "expected PWA notice text inside wizard ({lang:?})");
    }
}

#[test]
fn test_headless_locked_modal_guards_prevent_overwrite() {
    let mut h = HeadlessHarness::new(1360.0, 840.0);
    h.app.leftover_modal.open = true;
    h.app.leftover_modal.deleting = true;
    h.app.leftover_modal.program_name = "ProtectedTest".into();

    h.app.spawn_scan_leftovers_full(
        "AttackerApp".into(),
        "EvilPub".into(),
        r"C:\Synthetic\Attacker".into(),
        String::new(),
        String::new(),
        ScanMode::Moderate,
        1.0,
    );
    h.app.open_uninstall_wizard(dummy_program(9), false, 1.0);
    h.app.open_groups_modal(1.0);
    h.app.open_update_modal(1.0);
    let dropped = vec![DroppedFile {
        path: Some(PathBuf::from(r"C:\Synthetic\dropped_setup.exe")),
        ..Default::default()
    }];
    let _ = h.step(Vec::new(), dropped);

    assert!(h.app.leftover_modal.deleting, "deleting flag was cleared");
    assert_eq!(
        h.app.leftover_modal.program_name, "ProtectedTest",
        "leftover_modal was overwritten while locked"
    );
    assert!(h.app.uninstall_wizard.is_none(), "uninstall_wizard opened while locked");
    assert!(!h.app.groups_modal_open, "groups_modal opened while locked");
    assert!(!h.app.update_modal_open, "update_modal opened while locked");
}
