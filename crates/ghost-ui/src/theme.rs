use crate::icons::{self, IconKind};
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions,
    FontFamily, FontId, Frame, Layout, Margin, Rect, Response, RichText, Sense, Shape, Stroke,
    StrokeKind, Style, TextStyle, Ui, UiBuilder, Visuals,
};
use ghost_core::models::Language;
use std::sync::Arc;

/// Uniform Windows 11 Fluent control height so Search, ComboBoxes, Checkboxes, and Buttons
/// sit cleanly on one centered horizontal axis.
pub const CONTROL_HEIGHT: f32 = 30.0;

/// Windows 11 Fluent Obsidian Dark + Wine Red (Bordeaux) + Spectral Violet palette.
#[allow(dead_code)]
pub mod palette {
    use egui::Color32;

    // Deep Obsidian surfaces (Win11 Mica / Acrylic-inspired layered depth)
    pub const BG_VOID: Color32 = Color32::from_rgb(9, 9, 14);          // #09090E
    pub const BG_SIDEBAR: Color32 = Color32::from_rgb(15, 15, 22);     // #0F0F16 (Mica sidebar)
    pub const BG_SURFACE: Color32 = Color32::from_rgb(21, 21, 32);     // #151520 (Card surface)
    pub const BG_ELEVATED: Color32 = Color32::from_rgb(29, 28, 43);    // #1D1C2B (Elevated controls)
    pub const BG_INPUT: Color32 = Color32::from_rgb(17, 17, 26);       // #11111A (Input well)
    pub const BG_HOVER: Color32 = Color32::from_rgb(43, 27, 46);       // #2B1B2E (Wine-violet hover)
    pub const BG_SELECTED: Color32 = Color32::from_rgb(56, 20, 36);    // #381424 (Deep wine selection)

    // Fluent 2 elevation borders & top-edge specular reflection
    pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(43, 37, 56);  // #2B2538
    pub const BORDER_STRONG: Color32 = Color32::from_rgb(62, 51, 80);  // #3E3350
    pub const BORDER_WINE_GLOW: Color32 = Color32::from_rgb(138, 30, 64);
    pub const BORDER_LIGHT_TOP: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);

    // Crisp Win11 Typography Hierarchy
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(243, 241, 248);   // #F3F1F8
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(168, 162, 188); // #A8A2BC
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(116, 110, 136);     // #746E88

    // Dual Signature Accents: Wine Red (#A4183A / #CD224C) + Spectral Violet (#8B5CF6)
    pub const ACCENT_WINE: Color32 = Color32::from_rgb(164, 24, 58);        // #A4183A
    pub const ACCENT_WINE_BRIGHT: Color32 = Color32::from_rgb(205, 34, 76); // #CD224C
    pub const ACCENT_WINE_DEEP: Color32 = Color32::from_rgb(126, 17, 45);   // #7E112D
    pub const ACCENT_WINE_SOFT: Color32 = Color32::from_rgb(244, 114, 148); // #F47294
    pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(139, 92, 246);     // #8B5CF6
    pub const ACCENT_VIOLET_DEEP: Color32 = Color32::from_rgb(97, 56, 189); // #6138BD
    pub const ACCENT_VIOLET_SOFT: Color32 = Color32::from_rgb(167, 139, 250); // #A78BFA
    pub const ACCENT_CYAN: Color32 = Color32::from_rgb(244, 114, 148);      // Cohesive rose-wine alias
    pub const SUCCESS: Color32 = Color32::from_rgb(16, 185, 129);           // #10B981
    pub const WARNING: Color32 = Color32::from_rgb(245, 158, 11);           // #F59E0B
    pub const DANGER: Color32 = Color32::from_rgb(190, 18, 60);             // #BE123C
    pub const DANGER_BRIGHT: Color32 = Color32::from_rgb(220, 30, 75);      // #DC1E4B
}

/// Load native Windows 11 `Segoe UI` (and `Consolas` monospace) into `egui::FontDefinitions`,
/// keeping egui's built-in fonts behind them as safe fallbacks.
pub fn install_windows_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let primary_bytes = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf")
        .ok()
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf").ok());

    if let Some(bytes) = primary_bytes {
        fonts
            .font_data
            .insert("segoe_ui".to_owned(), Arc::new(FontData::from_owned(bytes)));
        if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
            prop.insert(0, "segoe_ui".to_owned());
        }
    }

    let bold_bytes = std::fs::read(r"C:\Windows\Fonts\seguisb.ttf")
        .ok()
        .or_else(|| std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf").ok());

    if let Some(bytes) = bold_bytes {
        fonts
            .font_data
            .insert("segoe_ui_bold".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .insert(FontFamily::Name("SegoeBold".into()), vec!["segoe_ui_bold".to_owned()]);
    }

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts
            .font_data
            .insert("consolas".to_owned(), Arc::new(FontData::from_owned(bytes)));
        if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
            mono.insert(0, "consolas".to_owned());
        }
    }

    ctx.set_fonts(fonts);
}

/// Apply authentic Windows 11 Fluent Design 2 Obsidian Dark styling.
pub fn apply_obsidian_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();

    visuals.override_text_color = Some(palette::TEXT_PRIMARY);
    visuals.panel_fill = palette::BG_VOID;
    visuals.window_fill = palette::BG_SURFACE;
    visuals.faint_bg_color = Color32::from_rgb(17, 17, 26);
    visuals.extreme_bg_color = palette::BG_INPUT;
    visuals.code_bg_color = palette::BG_ELEVATED;

    visuals.window_stroke = Stroke::new(1.0, Color32::from_rgb(92, 34, 60));
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(145),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(125),
    };

    visuals.selection.bg_fill = palette::BG_SELECTED;
    visuals.selection.stroke = Stroke::new(1.0, palette::ACCENT_WINE_BRIGHT);

    visuals.widgets.noninteractive.bg_fill = palette::BG_SURFACE;
    visuals.widgets.noninteractive.weak_bg_fill = palette::BG_SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette::BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette::TEXT_SECONDARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
    visuals.widgets.noninteractive.expansion = 0.0;

    visuals.widgets.inactive.bg_fill = palette::BG_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = palette::BG_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette::BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette::TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.inactive.expansion = 0.0;

    visuals.widgets.hovered.bg_fill = palette::BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = palette::BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette::ACCENT_WINE_BRIGHT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = palette::ACCENT_WINE;
    visuals.widgets.active.weak_bg_fill = palette::ACCENT_WINE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette::ACCENT_WINE_BRIGHT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = palette::BG_SELECTED;
    visuals.widgets.open.weak_bg_fill = palette::BG_SELECTED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, palette::ACCENT_WINE_BRIGHT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.open.corner_radius = CornerRadius::same(8);
    visuals.widgets.open.expansion = 0.0;

    visuals.striped = true;
    visuals.hyperlink_color = palette::ACCENT_WINE_SOFT;

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(12.0, 6.0);
    style.spacing.interact_size = vec2(40.0, CONTROL_HEIGHT);
    style.spacing.combo_height = 240.0;
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.floating = true;

    style.text_styles.insert(TextStyle::Heading, FontId::proportional(19.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.5));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(12.5));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.5));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));

    ctx.set_style(style);
}

// -----------------------------------------------------------------------------
// Win11 Fluent Container Frames
// -----------------------------------------------------------------------------

pub fn card_frame() -> Frame {
    Frame::new()
        .fill(palette::BG_SURFACE)
        .stroke(Stroke::new(1.0, palette::BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
}

/// Compact Windows 11 command bar / filter toolbar surface.
pub fn win11_toolbar_frame() -> Frame {
    Frame::new()
        .fill(palette::BG_SURFACE)
        .stroke(Stroke::new(1.0, palette::BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(10, 7))
}

/// Fixed-height, vertically-centered horizontal row.
///
/// Unlike bare `ui.with_layout(Layout::left_to_right(Align::Center), ...)`, this strictly bounds
/// vertical height so the row NEVER expands to consume the remaining panel height.
pub fn aligned_row<R>(ui: &mut Ui, height: f32, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width().max(1.0), height),
        Layout::left_to_right(Align::Center),
        add_contents,
    )
    .inner
}

// -----------------------------------------------------------------------------
// Full-Cell Clickable Sortable Table Header (Zero Unicode Arrows)
// -----------------------------------------------------------------------------

/// Renders a full-cell clickable table column header.
///
/// Allocates the ENTIRE available cell width & height with `Sense::click()` so clicking
/// anywhere inside the header cell (including empty space) toggles sort immediately,
/// and paints a crisp vector `ChevronUp` / `ChevronDown` when active.
pub fn sortable_header_cell(
    ui: &mut Ui,
    label: &str,
    active: bool,
    ascending: bool,
) -> Response {
    let size = vec2(ui.available_width().max(28.0), ui.available_height().max(26.0));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg_rect = rect.shrink2(vec2(1.0, 1.5));
        let hovered = resp.hovered();
        let pressed = resp.is_pointer_button_down_on();

        let bg = if pressed {
            palette::BG_SELECTED
        } else if hovered {
            palette::BG_HOVER
        } else if active {
            Color32::from_rgba_unmultiplied(164, 24, 58, 30)
        } else {
            Color32::TRANSPARENT
        };

        if bg != Color32::TRANSPARENT {
            p.rect_filled(bg_rect, CornerRadius::same(6), bg);
        }

        if active {
            let line_y = bg_rect.bottom() - 1.0;
            p.line_segment(
                [pos2(bg_rect.left() + 6.0, line_y), pos2(bg_rect.right() - 6.0, line_y)],
                Stroke::new(1.8, palette::ACCENT_WINE_BRIGHT),
            );
        }

        let text_col = if active {
            palette::ACCENT_WINE_SOFT
        } else if hovered {
            Color32::WHITE
        } else {
            palette::TEXT_SECONDARY
        };

        let chevron_reserve = if active || hovered { 18.0 } else { 6.0 };
        let clip = Rect::from_min_max(
            pos2(rect.left() + 4.0, rect.top()),
            pos2((rect.right() - chevron_reserve).max(rect.left() + 8.0), rect.bottom()),
        );
        let text_rect = p.with_clip_rect(clip).text(
            pos2(rect.left() + 6.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.0),
            text_col,
        );

        if active || hovered {
            let icon_size = 11.0;
            let icon_x = (text_rect.right() + 5.0).min(rect.right() - icon_size - 4.0);
            if icon_x >= rect.left() + 4.0 {
                let icon_rect = Rect::from_min_size(
                    pos2(icon_x, rect.center().y - icon_size * 0.5),
                    vec2(icon_size, icon_size),
                );
                let kind = if active {
                    if ascending { IconKind::ChevronUp } else { IconKind::ChevronDown }
                } else {
                    IconKind::ChevronDown
                };
                let icon_col = if active {
                    palette::ACCENT_WINE_BRIGHT
                } else {
                    Color32::from_rgba_unmultiplied(168, 162, 188, 110)
                };
                icons::paint_icon_in_rect(p, icon_rect, kind, icon_col);
            }
        }
    }

    resp
}

// -----------------------------------------------------------------------------
// Uniform 30px Win11 Fluent Controls (Checkbox, Search Input, Language Switcher)
// -----------------------------------------------------------------------------

/// Custom-painted Windows 11 Fluent checkbox with Wine-Red active fill and crisp vector checkmark.
///
/// Uses `CONTROL_HEIGHT` (30px) when labeled for razor-aligned filter bars, or a compact
/// 22px height when `label` is empty (ideal for table selection columns).
pub fn fluent_checkbox(ui: &mut Ui, checked: &mut bool, label: &str) -> Response {
    let enabled = ui.is_enabled();
    let has_label = !label.is_empty();
    let box_sz = 17.0;
    let height = if has_label { CONTROL_HEIGHT } else { 22.0 };

    let text_galley = if has_label {
        Some(ui.painter().layout_no_wrap(
            label.to_owned(),
            FontId::proportional(12.5),
            Color32::PLACEHOLDER,
        ))
    } else {
        None
    };

    let width = if let Some(ref g) = text_galley {
        box_sz + 8.0 + g.size().x + 4.0
    } else {
        box_sz + 4.0
    };

    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if enabled {
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    }

    if enabled && resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hovered = enabled && resp.hovered();
        let box_rect = Rect::from_min_size(
            pos2(rect.left() + 2.0, rect.center().y - box_sz * 0.5),
            vec2(box_sz, box_sz),
        );

        let (fill, border) = if !enabled {
            (palette::BG_INPUT, palette::BORDER_SUBTLE)
        } else if *checked {
            let f = if hovered { palette::ACCENT_WINE_BRIGHT } else { palette::ACCENT_WINE };
            (f, palette::ACCENT_WINE_BRIGHT)
        } else if hovered {
            (palette::BG_HOVER, palette::ACCENT_WINE_SOFT)
        } else {
            (palette::BG_INPUT, palette::BORDER_STRONG)
        };

        p.rect_filled(box_rect, CornerRadius::same(5), fill);
        p.rect_stroke(box_rect, CornerRadius::same(5), Stroke::new(1.0, border), StrokeKind::Inside);

        if *checked {
            paint_top_specular(p, box_rect, 4.0);
            let check_rect = box_rect.shrink(3.2);
            let check_col = if enabled { Color32::WHITE } else { palette::TEXT_MUTED };
            icons::paint_icon_in_rect(p, check_rect, IconKind::Check, check_col);
        }

        if let Some(galley) = text_galley {
            let text_col = if !enabled {
                palette::TEXT_MUTED
            } else if hovered || *checked {
                Color32::WHITE
            } else {
                palette::TEXT_PRIMARY
            };
            let pos = pos2(box_rect.right() + 7.0, rect.center().y - galley.size().y * 0.5);
            p.galley_with_override_text_color(pos, galley, text_col);
        }
    }

    resp
}

/// Uniform 30px-height Windows 11 Fluent search box with vector magnifying glass icon,
/// vertically centered text, bottom Wine-Red focus underline, and inline clear button.
pub fn fluent_search_box(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let (box_id, rect) = ui.allocate_space(vec2(width.max(110.0), CONTROL_HEIGHT));
    let bg_idx = ui.painter().add(Shape::Noop);

    let has_text = !text.is_empty();
    let right_pad = if has_text { 26.0 } else { 8.0 };
    let inner_rect = Rect::from_min_max(
        pos2(rect.left() + 28.0, rect.top() + 2.0),
        pos2((rect.right() - right_pad).max(rect.left() + 36.0), rect.bottom() - 2.0),
    );

    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(inner_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let mut resp = child.add(
        egui::TextEdit::singleline(text)
            .id(box_id.with("input"))
            .frame(false)
            .hint_text(RichText::new(hint).color(palette::TEXT_MUTED).size(12.5))
            .font(FontId::proportional(12.5))
            .text_color(palette::TEXT_PRIMARY)
            .vertical_align(Align::Center)
            .desired_width(inner_rect.width())
            .min_size(vec2(inner_rect.width(), inner_rect.height())),
    );

    // Clickable left magnifying-glass icon focuses input
    let icon_hit_rect = Rect::from_min_size(rect.min, vec2(28.0, CONTROL_HEIGHT));
    if ui.interact(icon_hit_rect, box_id.with("icon"), Sense::click()).clicked() {
        resp.request_focus();
    }

    // Inline clear button when non-empty
    let mut cleared = false;
    if has_text {
        let clear_rect = Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(18.0, 18.0));
        let clear_resp = ui
            .interact(clear_rect, box_id.with("clear"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if ui.is_rect_visible(clear_rect) {
            if clear_resp.hovered() {
                ui.painter().rect_filled(clear_rect, CornerRadius::same(5), palette::BG_HOVER);
            }
            let x_col = if clear_resp.hovered() { Color32::WHITE } else { palette::TEXT_MUTED };
            icons::paint_icon_in_rect(ui.painter(), clear_rect.shrink(4.0), IconKind::Close, x_col);
        }
        if clear_resp.clicked() {
            text.clear();
            cleared = true;
            resp.mark_changed();
        }
    }

    if ui.is_rect_visible(rect) {
        let focused = resp.has_focus();
        let hovered = ui.rect_contains_pointer(rect);
        let border_col = if focused {
            palette::ACCENT_WINE_BRIGHT
        } else if hovered {
            palette::BORDER_STRONG
        } else {
            palette::BORDER_SUBTLE
        };

        let mut bg_shapes = Vec::with_capacity(3);
        bg_shapes.push(Shape::rect_filled(rect, CornerRadius::same(8), palette::BG_INPUT));
        bg_shapes.push(Shape::rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.0, border_col),
            StrokeKind::Inside,
        ));
        if focused {
            let y = rect.bottom() - 1.0;
            bg_shapes.push(Shape::line_segment(
                [pos2(rect.left() + 7.0, y), pos2(rect.right() - 7.0, y)],
                Stroke::new(2.0, palette::ACCENT_WINE_BRIGHT),
            ));
        }
        ui.painter().set(bg_idx, Shape::Vec(bg_shapes));

        let search_icon_rect = Rect::from_center_size(pos2(rect.left() + 14.5, rect.center().y), vec2(13.5, 13.5));
        let icon_col = if focused {
            palette::ACCENT_WINE_SOFT
        } else if hovered {
            palette::TEXT_SECONDARY
        } else {
            palette::TEXT_MUTED
        };
        icons::paint_icon_in_rect(ui.painter(), search_icon_rect, IconKind::Search, icon_col);
    }

    if cleared {
        resp.request_focus();
    }
    resp
}

/// Sleek Windows 11 segmented `EN | PT-BR` language switcher pill with vector Globe icon.
///
/// Returns `true` if the user switched language on this frame.
pub fn language_switcher(ui: &mut Ui, lang: &mut Language) -> bool {
    let total_size = vec2(122.0, CONTROL_HEIGHT);
    let (id, rect) = ui.allocate_space(total_size);
    let mut changed = false;

    let en_rect = Rect::from_min_max(
        pos2(rect.left() + 27.0, rect.top() + 3.0),
        pos2(rect.left() + 61.0, rect.bottom() - 3.0),
    );
    let pt_rect = Rect::from_min_max(
        pos2(rect.left() + 63.0, rect.top() + 3.0),
        pos2(rect.right() - 3.0, rect.bottom() - 3.0),
    );

    let en_resp = ui
        .interact(en_rect, id.with("en"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let pt_resp = ui
        .interact(pt_rect, id.with("pt"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);

    if en_resp.clicked() && !matches!(*lang, Language::En) {
        *lang = Language::En;
        changed = true;
    }
    if pt_resp.clicked() && !matches!(*lang, Language::PtBr) {
        *lang = Language::PtBr;
        changed = true;
    }

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(8), palette::BG_INPUT);
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, palette::BORDER_SUBTLE), StrokeKind::Inside);

        let globe_rect = Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(14.0, 14.0));
        icons::paint_icon_in_rect(p, globe_rect, IconKind::Globe, palette::ACCENT_VIOLET_SOFT);

        let is_en = matches!(*lang, Language::En);
        paint_lang_segment(p, en_rect, "EN", is_en, en_resp.hovered());
        paint_lang_segment(p, pt_rect, "PT-BR", !is_en, pt_resp.hovered());
    }

    changed
}

fn paint_lang_segment(p: &egui::Painter, rect: Rect, text: &str, active: bool, hovered: bool) {
    if active {
        p.rect_filled(rect, CornerRadius::same(6), palette::ACCENT_WINE);
        p.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0, palette::ACCENT_WINE_BRIGHT),
            StrokeKind::Inside,
        );
        paint_top_specular(p, rect, 5.0);
    } else if hovered {
        p.rect_filled(rect, CornerRadius::same(6), palette::BG_HOVER);
    }

    let col = if active || hovered {
        Color32::WHITE
    } else {
        palette::TEXT_SECONDARY
    };
    p.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(11.5), col);
}

// -----------------------------------------------------------------------------
// Win11 Fluent Command Ribbon Tile & Buttons (100% Vector Icons, 30px Height)
// -----------------------------------------------------------------------------

/// Modern Windows 11 Command Ribbon Tile with crisp vector [`IconKind`] and caption.
pub fn ribbon_tile(
    ui: &mut Ui,
    icon: IconKind,
    label: &str,
    accent: Color32,
    primary: bool,
) -> Response {
    let enabled = ui.is_enabled();
    let label_galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(11.5),
        Color32::PLACEHOLDER,
    );
    let tile_w = (label_galley.size().x + 22.0).max(96.0);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(tile_w, 56.0), Sense::click());
    if enabled {
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let hovered = enabled && resp.hovered();
        let pressed = enabled && resp.is_pointer_button_down_on();

        let bg = if !enabled {
            palette::BG_INPUT
        } else if pressed {
            if primary { palette::ACCENT_WINE_DEEP } else { palette::BG_SELECTED }
        } else if hovered {
            if primary { palette::ACCENT_WINE_BRIGHT } else { palette::BG_HOVER }
        } else if primary {
            Color32::from_rgb(148, 22, 54)
        } else {
            palette::BG_ELEVATED
        };

        let border = if !enabled {
            palette::BORDER_SUBTLE
        } else if hovered || pressed {
            if primary { palette::ACCENT_WINE_SOFT } else { accent }
        } else if primary {
            palette::ACCENT_WINE_BRIGHT
        } else {
            palette::BORDER_SUBTLE
        };

        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(9), bg);
        p.rect_stroke(rect, CornerRadius::same(9), Stroke::new(1.0, border), StrokeKind::Inside);
        if enabled {
            paint_top_specular(p, rect, 8.0);
        }

        let icon_col = if !enabled {
            palette::TEXT_MUTED
        } else if primary || hovered {
            Color32::WHITE
        } else {
            accent
        };
        let icon_rect = Rect::from_center_size(pos2(rect.center().x, rect.top() + 20.0), vec2(18.5, 18.5));
        icons::paint_icon_in_rect(p, icon_rect, icon, icon_col);

        let text_col = if !enabled {
            palette::TEXT_MUTED
        } else if primary || hovered {
            Color32::WHITE
        } else {
            palette::TEXT_PRIMARY
        };
        let text_pos = pos2(rect.center().x - label_galley.size().x * 0.5, rect.bottom() - 19.0);
        p.galley_with_override_text_color(text_pos, label_galley, text_col);
    }

    resp
}

/// Primary Wine-Red Windows 11 Fluent Accent Button (uniform 30px height).
pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    fluent_button_impl(
        ui,
        None,
        label,
        palette::ACCENT_WINE,
        palette::ACCENT_WINE_BRIGHT,
        palette::ACCENT_WINE_DEEP,
        palette::ACCENT_WINE_BRIGHT,
        Color32::WHITE,
        Color32::WHITE,
    )
}

/// Secondary Spectral Violet Accent Button (uniform 30px height).
pub fn violet_button(ui: &mut Ui, label: &str) -> Response {
    fluent_button_impl(
        ui,
        None,
        label,
        palette::ACCENT_VIOLET_DEEP,
        palette::ACCENT_VIOLET,
        Color32::from_rgb(76, 42, 152),
        palette::ACCENT_VIOLET,
        Color32::WHITE,
        Color32::WHITE,
    )
}

/// Destructive Crimson-Wine Button (uniform 30px height).
pub fn danger_button(ui: &mut Ui, label: &str) -> Response {
    fluent_button_impl(
        ui,
        None,
        label,
        palette::DANGER,
        palette::DANGER_BRIGHT,
        palette::ACCENT_WINE_DEEP,
        palette::ACCENT_WINE_SOFT,
        Color32::WHITE,
        Color32::WHITE,
    )
}

/// Subtle Obsidian Elevated Secondary Button (uniform 30px height).
pub fn secondary_button(ui: &mut Ui, label: &str) -> Response {
    fluent_button_impl(
        ui,
        None,
        label,
        palette::BG_ELEVATED,
        palette::BG_HOVER,
        palette::BG_SELECTED,
        palette::BORDER_SUBTLE,
        palette::TEXT_PRIMARY,
        palette::TEXT_PRIMARY,
    )
}

/// Uniform 30px-height Obsidian Fluent button with leading vector [`IconKind`] and optional label.
///
/// Pass `label = ""` for a clean 30x30 square icon-only button.
pub fn icon_button(
    ui: &mut Ui,
    icon: IconKind,
    label: &str,
    accent: Option<Color32>,
) -> Response {
    let icon_col = accent.unwrap_or(palette::TEXT_PRIMARY);
    let border = accent
        .map(|c| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 120))
        .unwrap_or(palette::BORDER_SUBTLE);
    fluent_button_impl(
        ui,
        Some(icon),
        label,
        palette::BG_ELEVATED,
        palette::BG_HOVER,
        palette::BG_SELECTED,
        border,
        palette::TEXT_PRIMARY,
        icon_col,
    )
}

/// Primary Wine-Red Accent Button with leading vector [`IconKind`] (uniform 30px height).
#[allow(dead_code)]
pub fn primary_icon_button(ui: &mut Ui, icon: IconKind, label: &str) -> Response {
    fluent_button_impl(
        ui,
        Some(icon),
        label,
        palette::ACCENT_WINE,
        palette::ACCENT_WINE_BRIGHT,
        palette::ACCENT_WINE_DEEP,
        palette::ACCENT_WINE_BRIGHT,
        Color32::WHITE,
        Color32::WHITE,
    )
}

/// Spectral Violet Accent Button with leading vector [`IconKind`] (uniform 30px height).
#[allow(dead_code)]
pub fn violet_icon_button(ui: &mut Ui, icon: IconKind, label: &str) -> Response {
    fluent_button_impl(
        ui,
        Some(icon),
        label,
        palette::ACCENT_VIOLET_DEEP,
        palette::ACCENT_VIOLET,
        Color32::from_rgb(76, 42, 152),
        palette::ACCENT_VIOLET,
        Color32::WHITE,
        Color32::WHITE,
    )
}

/// Destructive Crimson-Wine Button with leading vector [`IconKind`] (uniform 30px height).
#[allow(dead_code)]
pub fn danger_icon_button(ui: &mut Ui, icon: IconKind, label: &str) -> Response {
    fluent_button_impl(
        ui,
        Some(icon),
        label,
        palette::DANGER,
        palette::DANGER_BRIGHT,
        palette::ACCENT_WINE_DEEP,
        palette::ACCENT_WINE_SOFT,
        Color32::WHITE,
        Color32::WHITE,
    )
}

/// Compact 24x24 vector icon button for inline row remove / HUD close controls.
#[allow(dead_code)]
pub fn small_icon_button(ui: &mut Ui, icon: IconKind, color: Color32) -> Response {
    let enabled = ui.is_enabled();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    if enabled {
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hovered = enabled && resp.hovered();
        if hovered {
            p.rect_filled(rect, CornerRadius::same(6), palette::BG_HOVER);
            p.rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0, palette::ACCENT_WINE_BRIGHT),
                StrokeKind::Inside,
            );
        }
        let col = if !enabled {
            palette::TEXT_MUTED
        } else if hovered {
            Color32::WHITE
        } else {
            color
        };
        icons::paint_icon_in_rect(p, rect.shrink(5.5), icon, col);
    }
    resp
}

#[allow(clippy::too_many_arguments)]
fn fluent_button_impl(
    ui: &mut Ui,
    icon: Option<IconKind>,
    label: &str,
    fill: Color32,
    hover_fill: Color32,
    active_fill: Color32,
    border: Color32,
    text_color: Color32,
    icon_color: Color32,
) -> Response {
    let enabled = ui.is_enabled();
    let has_label = !label.is_empty();
    let icon_sz = 14.0;
    let pad_x = if has_label { 12.0 } else { 8.0 };

    let galley = if has_label {
        Some(ui.painter().layout_no_wrap(
            label.to_owned(),
            FontId::proportional(12.5),
            Color32::PLACEHOLDER,
        ))
    } else {
        None
    };

    let content_w = match (&icon, &galley) {
        (Some(_), Some(g)) => icon_sz + 7.0 + g.size().x,
        (Some(_), None) => icon_sz,
        (None, Some(g)) => g.size().x,
        (None, None) => 12.0,
    };
    let width = (content_w + pad_x * 2.0).max(CONTROL_HEIGHT);

    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::click());
    if enabled {
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hovered = enabled && resp.hovered();
        let pressed = enabled && resp.is_pointer_button_down_on();

        let bg = if !enabled {
            palette::BG_INPUT
        } else if pressed {
            active_fill
        } else if hovered {
            hover_fill
        } else {
            fill
        };

        let stroke_col = if !enabled {
            palette::BORDER_SUBTLE
        } else if hovered || pressed {
            if border == palette::BORDER_SUBTLE { palette::ACCENT_WINE_BRIGHT } else { border }
        } else {
            border
        };

        p.rect_filled(rect, CornerRadius::same(8), bg);
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, stroke_col), StrokeKind::Inside);
        if enabled {
            paint_top_specular(p, rect, 7.0);
        }

        let mut cursor_x = rect.center().x - content_w * 0.5;
        if let Some(kind) = icon {
            let ic_rect = Rect::from_min_size(
                pos2(cursor_x, rect.center().y - icon_sz * 0.5),
                vec2(icon_sz, icon_sz),
            );
            let ic_col = if !enabled {
                palette::TEXT_MUTED
            } else if hovered {
                Color32::WHITE
            } else {
                icon_color
            };
            icons::paint_icon_in_rect(p, ic_rect, kind, ic_col);
            cursor_x += icon_sz + 7.0;
        }
        if let Some(g) = galley {
            let tc = if !enabled {
                palette::TEXT_MUTED
            } else if hovered {
                Color32::WHITE
            } else {
                text_color
            };
            p.galley_with_override_text_color(
                pos2(cursor_x, rect.center().y - g.size().y * 0.5),
                g,
                tc,
            );
        }
    }

    resp
}

// -----------------------------------------------------------------------------
// Badges & Fallback App Icon
// -----------------------------------------------------------------------------

pub fn pill_badge(ui: &mut Ui, text: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26);
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 95)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).size(11.5).strong());
        });
}

/// Pill badge with a crisp leading vector [`IconKind`] (e.g. Administrator Active shield/check).
#[allow(dead_code)]
pub fn pill_badge_with_icon(ui: &mut Ui, icon: IconKind, text: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26);
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 95)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                icons::paint_icon(ui, icon, 12.5, color);
                ui.label(RichText::new(text).color(color).size(11.5).strong());
            });
        });
}

/// Clean Obsidian/Wine fallback tile when an installed program has no extractable Windows icon.
pub fn paint_fallback_app_icon(ui: &mut Ui, letter: char, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let r = CornerRadius::same(if size >= 30.0 { 7 } else { 5 });
        p.rect_filled(rect, r, Color32::from_rgb(38, 22, 42));
        p.rect_stroke(rect, r, Stroke::new(1.0, Color32::from_rgb(108, 38, 68)), StrokeKind::Inside);
        paint_top_specular(p, rect, 4.0);
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            letter.to_ascii_uppercase(),
            FontId::proportional(size * 0.52),
            palette::ACCENT_WINE_SOFT,
        );
    }
}

/// Subtle 1px top-edge Fluent 2 specular highlight line inside rounded surfaces.
fn paint_top_specular(p: &egui::Painter, rect: Rect, inset_x: f32) {
    let x0 = rect.left() + inset_x;
    let x1 = rect.right() - inset_x;
    if x1 > x0 {
        p.line_segment(
            [pos2(x0, rect.top() + 1.0), pos2(x1, rect.top() + 1.0)],
            Stroke::new(1.0, palette::BORDER_LIGHT_TOP),
        );
    }
}

// -----------------------------------------------------------------------------
// Windows 11 Fluent Motion Helpers (Smooth Ease-Out Modal Entrance & Scrim)
// -----------------------------------------------------------------------------

/// Compute Windows 11 Fluent cubic ease-out entrance progress in `[0.0, 1.0]` over `210ms`.
/// Requests smooth repaints only while animating, then settles to zero idle CPU.
pub fn modal_motion_progress(ctx: &egui::Context, opened_at: f64) -> f32 {
    const DURATION_SECS: f64 = 0.21;
    let now = ctx.input(|i| i.time);
    let raw = ((now - opened_at) / DURATION_SECS).clamp(0.0, 1.0) as f32;
    if raw < 1.0 {
        ctx.request_repaint();
    }
    1.0 - (1.0 - raw).powi(3)
}

/// Vertical slide-up entrance offset in points for a modal animating from `22px` down to `0px`.
#[inline]
pub fn modal_glide_offset(eased_t: f32) -> f32 {
    (1.0 - eased_t) * 22.0
}

/// Paint an animated dark obsidian backdrop scrim behind an open modal window.
pub fn paint_modal_scrim(ctx: &egui::Context, id_salt: &str, order: egui::Order, eased_t: f32) {
    let screen = ctx.screen_rect();
    let alpha = (148.0 * eased_t.clamp(0.0, 1.0)).round() as u8;
    egui::Area::new(egui::Id::new(id_salt))
        .order(order)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(6, 5, 11, alpha));
        });
}

/// Paint an animated Wine-Red Fluent accent reveal bar across the top edge of a modal.
pub fn paint_modal_accent_bar(ui: &mut Ui, eased_t: f32) {
    let w = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 3.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(2), Color32::from_rgba_unmultiplied(164, 24, 58, 36));
        let bar_w = rect.width() * eased_t.clamp(0.0, 1.0);
        let cx = rect.center().x;
        let fill_rect = Rect::from_min_max(
            pos2(cx - bar_w * 0.5, rect.top()),
            pos2(cx + bar_w * 0.5, rect.bottom()),
        );
        p.rect_filled(fill_rect, CornerRadius::same(2), palette::ACCENT_WINE_BRIGHT);
    }
}
