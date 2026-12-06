use egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui};

/// 100% vector Windows 11 Fluent icon identifiers for Ghost Uninstaller.
///
/// Every icon is drawn directly via [`egui::Painter`] geometry — zero Unicode emojis or
/// font-dependent symbol glyphs that could render as missing-glyph boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconKind {
    // Primary Navigation
    Programs,
    WinApps,
    Extensions,
    Tracer,
    Autorun,
    Junk,
    Tracks,
    Evidence,
    Shredder,
    Tools,
    Backups,
    Settings,
    Hunter,

    // Ribbon & Table Actions
    Uninstall,
    QuickBolt,
    ForcedScan,
    ExportHtml,
    ExportCsv,
    DetailsList,
    IconsGrid,
    Refresh,
    Search,

    // UI Controls & Indicators
    ChevronUp,
    ChevronDown,
    Check,
    Close,
    Folder,
    Copy,
    ExternalLink,
    Shield,
    Globe,
    Restore,
    Warning,
    Plus,

    // Windows Tools & Diagnostics
    Power,
    Terminal,
    Disk,
    Network,
    Clock,
    Cpu,
    Sliders,
}

/// Map a `WindowsToolItem::id` (all 18 native Windows tools) to its vector [`IconKind`].
pub fn tool_icon_kind(tool_id: &str) -> IconKind {
    match tool_id {
        "restore" => IconKind::Restore,
        "registry" => IconKind::Tools,
        "taskmgr" => IconKind::QuickBolt,
        "services" => IconKind::Settings,
        "events" => IconKind::DetailsList,
        "resmon" => IconKind::Cpu,
        "perfmon" => IconKind::Tracer,
        "diskclean" => IconKind::Junk,
        "diskmgmt" => IconKind::Disk,
        "device" => IconKind::Power,
        "sysinfo" => IconKind::Programs,
        "scheduler" => IconKind::Clock,
        "sysprops" => IconKind::Sliders,
        "network" => IconKind::Network,
        "firewall" => IconKind::Shield,
        "appwiz" => IconKind::WinApps,
        "powershell" => IconKind::Terminal,
        "security" => IconKind::Shield,
        _ => IconKind::Tools,
    }
}

/// Allocate a square `size x size` space in `ui` and paint a crisp vector Fluent icon.
pub fn paint_icon(ui: &mut Ui, kind: IconKind, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_icon_in_rect(ui.painter(), rect, kind, color);
    }
    resp
}

/// Paint a crisp Windows 11 Fluent vector icon centered within `rect`.
pub fn paint_icon_in_rect(painter: &Painter, rect: Rect, kind: IconKind, color: Color32) {
    let side = rect.width().min(rect.height()).max(4.0);
    let origin = pos2(rect.center().x - side * 0.5, rect.center().y - side * 0.5);
    let pt = |nx: f32, ny: f32| pos2(origin.x + nx * side, origin.y + ny * side);
    let sw = (side * 0.095).clamp(1.35, 2.2);
    let thin_sw = (sw * 0.82).clamp(1.15, 1.8);
    let stroke = Stroke::new(sw, color);
    let thin = Stroke::new(thin_sw, color);
    let soft = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 145);

    match kind {
        IconKind::Programs => {
            let win_rect = Rect::from_min_max(pt(0.12, 0.16), pt(0.88, 0.84));
            let r = (side * 0.11).clamp(1.5, 4.0);
            painter.rect_stroke(win_rect, CornerRadius::from(r), stroke, StrokeKind::Middle);
            painter.line_segment([pt(0.14, 0.35), pt(0.86, 0.35)], thin);
            painter.circle_filled(pt(0.24, 0.255), (side * 0.042).max(1.0), color);
            painter.circle_filled(pt(0.35, 0.255), (side * 0.042).max(1.0), soft);
            painter.line_segment([pt(0.24, 0.52), pt(0.74, 0.52)], thin);
            painter.line_segment([pt(0.24, 0.68), pt(0.56, 0.68)], thin);
        }

        IconKind::WinApps => {
            let r = CornerRadius::from((side * 0.08).clamp(1.0, 3.0));
            let boxes = [
                Rect::from_min_max(pt(0.13, 0.13), pt(0.45, 0.45)),
                Rect::from_min_max(pt(0.55, 0.13), pt(0.87, 0.45)),
                Rect::from_min_max(pt(0.13, 0.55), pt(0.45, 0.87)),
                Rect::from_min_max(pt(0.55, 0.55), pt(0.87, 0.87)),
            ];
            for b in boxes {
                painter.rect_stroke(b, r, stroke, StrokeKind::Middle);
            }
        }

        IconKind::Extensions => {
            // Interlocking puzzle / module outline with top and right tabs
            let pts = vec![
                pt(0.16, 0.30),
                pt(0.36, 0.30),
                pt(0.36, 0.19),
                pt(0.42, 0.13),
                pt(0.52, 0.13),
                pt(0.58, 0.19),
                pt(0.58, 0.30),
                pt(0.72, 0.30),
                pt(0.72, 0.46),
                pt(0.82, 0.46),
                pt(0.88, 0.52),
                pt(0.88, 0.62),
                pt(0.82, 0.68),
                pt(0.72, 0.68),
                pt(0.72, 0.84),
                pt(0.16, 0.84),
            ];
            painter.add(Shape::closed_line(pts, stroke));
        }

        IconKind::Tracer => {
            let c = pt(0.50, 0.50);
            painter.circle_stroke(c, side * 0.38, stroke);
            painter.circle_stroke(c, side * 0.21, Stroke::new(thin_sw, soft));
            painter.line_segment([c, pt(0.77, 0.23)], stroke);
            painter.circle_filled(c, (side * 0.075).max(1.3), color);
        }

        IconKind::Autorun => {
            // Fluent startup speedometer arc + launch needle
            let c = pt(0.50, 0.56);
            let pts = arc_points(c, side * 0.36, 145.0, 395.0, 20);
            painter.line(pts, stroke);
            painter.line_segment([c, pt(0.71, 0.32)], stroke);
            painter.circle_filled(c, (side * 0.075).max(1.3), color);
            // Subtle tick marks
            painter.line_segment([pt(0.24, 0.44), pt(0.30, 0.47)], thin);
            painter.line_segment([pt(0.50, 0.24), pt(0.50, 0.30)], thin);
        }

        IconKind::Junk => {
            // Crisp 4-point Fluent clean sparkle cluster
            paint_sparkle_star(painter, pt(0.43, 0.53), side * 0.34, side * 0.10, stroke);
            paint_sparkle_star(painter, pt(0.77, 0.24), side * 0.15, side * 0.045, thin);
            painter.circle_filled(pt(0.78, 0.74), (side * 0.055).max(1.1), soft);
        }

        IconKind::Tracks => {
            // Privacy eye with diagonal slash
            let upper = vec![
                pt(0.11, 0.50),
                pt(0.27, 0.32),
                pt(0.50, 0.25),
                pt(0.73, 0.32),
                pt(0.89, 0.50),
            ];
            let lower = vec![
                pt(0.11, 0.50),
                pt(0.27, 0.68),
                pt(0.50, 0.75),
                pt(0.73, 0.68),
                pt(0.89, 0.50),
            ];
            painter.line(upper, thin);
            painter.line(lower, thin);
            painter.circle_stroke(pt(0.50, 0.50), side * 0.125, thin);
            painter.line_segment([pt(0.18, 0.82), pt(0.82, 0.18)], stroke);
        }

        IconKind::Evidence => {
            // Tilted eraser block sweeping a clean baseline
            let body = vec![
                pt(0.49, 0.16),
                pt(0.84, 0.51),
                pt(0.52, 0.83),
                pt(0.32, 0.83),
                pt(0.15, 0.66),
                pt(0.15, 0.50),
            ];
            painter.add(Shape::closed_line(body, stroke));
            painter.line_segment([pt(0.34, 0.31), pt(0.69, 0.66)], thin);
            painter.line_segment([pt(0.22, 0.85), pt(0.88, 0.85)], stroke);
        }

        IconKind::Shredder => {
            // Top sheet + horizontal cutter bar + vertical shredded strips
            painter.line(
                vec![pt(0.24, 0.50), pt(0.24, 0.15), pt(0.76, 0.15), pt(0.76, 0.50)],
                stroke,
            );
            painter.line_segment([pt(0.11, 0.50), pt(0.89, 0.50)], stroke);
            painter.line_segment([pt(0.27, 0.60), pt(0.27, 0.86)], thin);
            painter.line_segment([pt(0.42, 0.60), pt(0.42, 0.81)], thin);
            painter.line_segment([pt(0.58, 0.60), pt(0.58, 0.87)], thin);
            painter.line_segment([pt(0.73, 0.60), pt(0.73, 0.79)], thin);
        }

        IconKind::Tools => {
            // Crisp angled Fluent wrench
            let pts = vec![
                pt(0.62, 0.15),
                pt(0.53, 0.24),
                pt(0.62, 0.36),
                pt(0.76, 0.45),
                pt(0.85, 0.36),
                pt(0.83, 0.50),
                pt(0.72, 0.58),
                pt(0.59, 0.55),
                pt(0.29, 0.85),
                pt(0.17, 0.83),
                pt(0.15, 0.71),
                pt(0.45, 0.41),
                pt(0.42, 0.28),
                pt(0.50, 0.17),
            ];
            painter.add(Shape::closed_line(pts, thin));
        }

        IconKind::Backups => {
            // Counter-clockwise history loop + inner clock hands
            let c = pt(0.52, 0.51);
            let r = side * 0.34;
            let pts = arc_points(c, r, 215.0, 505.0, 22);
            painter.line(pts, stroke);
            // Arrowhead at top-left (215 deg) pointing CCW
            let tip = pos2(c.x + r * 215.0_f32.to_radians().cos(), c.y + r * 215.0_f32.to_radians().sin());
            painter.line(
                vec![
                    pos2(tip.x - side * 0.04, tip.y - side * 0.16),
                    tip,
                    pos2(tip.x + side * 0.15, tip.y - side * 0.02),
                ],
                stroke,
            );
            // Clock hands inside
            painter.line(vec![pt(0.52, 0.34), c, pt(0.65, 0.59)], thin);
        }

        IconKind::Settings => {
            // 8-tooth precision Fluent gear
            let c = pt(0.50, 0.50);
            painter.circle_stroke(c, side * 0.13, thin);
            painter.circle_stroke(c, side * 0.28, stroke);
            let r_in = side * 0.29;
            let r_out = side * 0.41;
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p0 = pos2(c.x + r_in * ang.cos(), c.y + r_in * ang.sin());
                let p1 = pos2(c.x + r_out * ang.cos(), c.y + r_out * ang.sin());
                painter.line_segment([p0, p1], stroke);
            }
        }

        IconKind::Hunter => {
            // Tactical crosshair reticle
            let c = pt(0.50, 0.50);
            painter.circle_stroke(c, side * 0.32, stroke);
            painter.line_segment([pt(0.50, 0.08), pt(0.50, 0.27)], stroke);
            painter.line_segment([pt(0.50, 0.73), pt(0.50, 0.92)], stroke);
            painter.line_segment([pt(0.08, 0.50), pt(0.27, 0.50)], stroke);
            painter.line_segment([pt(0.73, 0.50), pt(0.92, 0.50)], stroke);
            painter.circle_filled(c, (side * 0.075).max(1.4), color);
        }

        IconKind::Uninstall => {
            // Clean Fluent trash bin
            painter.line_segment([pt(0.16, 0.27), pt(0.84, 0.27)], stroke);
            painter.line(
                vec![pt(0.36, 0.27), pt(0.39, 0.15), pt(0.61, 0.15), pt(0.64, 0.27)],
                stroke,
            );
            painter.line(
                vec![pt(0.24, 0.27), pt(0.29, 0.85), pt(0.71, 0.85), pt(0.76, 0.27)],
                stroke,
            );
            painter.line_segment([pt(0.42, 0.41), pt(0.43, 0.72)], thin);
            painter.line_segment([pt(0.58, 0.41), pt(0.57, 0.72)], thin);
        }

        IconKind::QuickBolt => {
            let pts = vec![
                pt(0.56, 0.11),
                pt(0.23, 0.53),
                pt(0.48, 0.53),
                pt(0.43, 0.89),
                pt(0.77, 0.45),
                pt(0.52, 0.45),
            ];
            painter.add(Shape::closed_line(pts, stroke));
        }

        IconKind::ForcedScan => {
            // Magnifying glass with inner target reticle
            let c = pt(0.43, 0.43);
            painter.circle_stroke(c, side * 0.28, stroke);
            painter.line_segment([pt(0.64, 0.64), pt(0.86, 0.86)], stroke);
            painter.line_segment([pt(0.32, 0.43), pt(0.54, 0.43)], thin);
            painter.line_segment([pt(0.43, 0.32), pt(0.43, 0.54)], thin);
        }

        IconKind::ExportHtml => {
            paint_doc_outline(painter, &pt, stroke, thin);
            // <> angle brackets inside document
            painter.line(vec![pt(0.42, 0.50), pt(0.30, 0.62), pt(0.42, 0.74)], thin);
            painter.line(vec![pt(0.58, 0.50), pt(0.70, 0.62), pt(0.58, 0.74)], thin);
        }

        IconKind::ExportCsv => {
            paint_doc_outline(painter, &pt, stroke, thin);
            // Mini 2x2 table grid inside document
            let grid = Rect::from_min_max(pt(0.28, 0.48), pt(0.72, 0.76));
            painter.rect_stroke(grid, CornerRadius::from(1.0), thin, StrokeKind::Middle);
            painter.line_segment([pt(0.28, 0.62), pt(0.72, 0.62)], thin);
            painter.line_segment([pt(0.50, 0.48), pt(0.50, 0.76)], thin);
        }

        IconKind::DetailsList => {
            let dot_r = (side * 0.055).max(1.2);
            for y in [0.25, 0.50, 0.75] {
                painter.circle_filled(pt(0.19, y), dot_r, color);
                painter.line_segment([pt(0.33, y), pt(0.86, y)], stroke);
            }
        }

        IconKind::IconsGrid => {
            let r = CornerRadius::from((side * 0.05).clamp(1.0, 2.0));
            let coords = [0.14, 0.42, 0.70];
            let sz = 0.16;
            for &y in &coords {
                for &x in &coords {
                    let cell = Rect::from_min_max(pt(x, y), pt(x + sz, y + sz));
                    painter.rect_stroke(cell, r, thin, StrokeKind::Middle);
                }
            }
        }

        IconKind::Refresh => {
            let c = pt(0.50, 0.50);
            let r = side * 0.34;
            let pts = arc_points(c, r, 35.0, 320.0, 24);
            painter.line(pts, stroke);
            // Clockwise arrowhead at 320 deg (upper-right)
            let tip = pos2(c.x + r * 320.0_f32.to_radians().cos(), c.y + r * 320.0_f32.to_radians().sin());
            painter.line(
                vec![
                    pos2(tip.x - side * 0.16, tip.y - side * 0.02),
                    tip,
                    pos2(tip.x + side * 0.03, tip.y - side * 0.16),
                ],
                stroke,
            );
        }

        IconKind::Search => {
            let c = pt(0.43, 0.43);
            painter.circle_stroke(c, side * 0.27, stroke);
            painter.line_segment([pt(0.63, 0.63), pt(0.86, 0.86)], stroke);
        }

        IconKind::ChevronUp => {
            painter.line(vec![pt(0.18, 0.65), pt(0.50, 0.33), pt(0.82, 0.65)], stroke);
        }

        IconKind::ChevronDown => {
            painter.line(vec![pt(0.18, 0.35), pt(0.50, 0.67), pt(0.82, 0.35)], stroke);
        }

        IconKind::Check => {
            painter.line(vec![pt(0.18, 0.53), pt(0.41, 0.76), pt(0.83, 0.26)], stroke);
        }

        IconKind::Close => {
            painter.line_segment([pt(0.22, 0.22), pt(0.78, 0.78)], stroke);
            painter.line_segment([pt(0.78, 0.22), pt(0.22, 0.78)], stroke);
        }

        IconKind::Folder => {
            let pts = vec![
                pt(0.12, 0.23),
                pt(0.39, 0.23),
                pt(0.48, 0.33),
                pt(0.88, 0.33),
                pt(0.88, 0.80),
                pt(0.12, 0.80),
            ];
            painter.add(Shape::closed_line(pts, stroke));
        }

        IconKind::Copy => {
            let r = CornerRadius::from((side * 0.08).clamp(1.0, 3.0));
            // Back sheet (exposed top & left edges)
            painter.line(
                vec![pt(0.34, 0.66), pt(0.16, 0.66), pt(0.16, 0.16), pt(0.64, 0.16), pt(0.64, 0.32)],
                thin,
            );
            // Front sheet
            let front = Rect::from_min_max(pt(0.35, 0.33), pt(0.84, 0.84));
            painter.rect_stroke(front, r, stroke, StrokeKind::Middle);
        }

        IconKind::ExternalLink => {
            painter.line(
                vec![pt(0.52, 0.20), pt(0.17, 0.20), pt(0.17, 0.83), pt(0.80, 0.83), pt(0.80, 0.48)],
                stroke,
            );
            painter.line_segment([pt(0.44, 0.56), pt(0.83, 0.17)], stroke);
            painter.line(vec![pt(0.58, 0.17), pt(0.83, 0.17), pt(0.83, 0.42)], stroke);
        }

        IconKind::Shield => {
            let pts = vec![
                pt(0.50, 0.12),
                pt(0.83, 0.24),
                pt(0.81, 0.54),
                pt(0.69, 0.75),
                pt(0.50, 0.89),
                pt(0.31, 0.75),
                pt(0.19, 0.54),
                pt(0.17, 0.24),
            ];
            painter.add(Shape::closed_line(pts, stroke));
            painter.line(vec![pt(0.36, 0.51), pt(0.46, 0.62), pt(0.66, 0.39)], thin);
        }

        IconKind::Globe => {
            let c = pt(0.50, 0.50);
            let r = side * 0.37;
            painter.circle_stroke(c, r, stroke);
            painter.line_segment([pt(0.13, 0.50), pt(0.87, 0.50)], thin);
            // Left and right meridian ellipses
            let mut left_mer = Vec::with_capacity(13);
            let mut right_mer = Vec::with_capacity(13);
            for i in 0..=12 {
                let t = (i as f32 / 12.0) * std::f32::consts::PI;
                let dy = -r * t.cos();
                let dx = r * 0.48 * t.sin();
                left_mer.push(pos2(c.x - dx, c.y + dy));
                right_mer.push(pos2(c.x + dx, c.y + dy));
            }
            painter.line(left_mer, thin);
            painter.line(right_mer, thin);
        }

        IconKind::Restore => {
            let c = pt(0.50, 0.50);
            let r = side * 0.34;
            let pts = arc_points(c, r, 215.0, 505.0, 24);
            painter.line(pts, stroke);
            let tip = pos2(c.x + r * 215.0_f32.to_radians().cos(), c.y + r * 215.0_f32.to_radians().sin());
            painter.line(
                vec![
                    pos2(tip.x - side * 0.03, tip.y - side * 0.16),
                    tip,
                    pos2(tip.x + side * 0.16, tip.y - side * 0.02),
                ],
                stroke,
            );
            painter.circle_filled(c, (side * 0.065).max(1.2), soft);
        }

        IconKind::Warning => {
            let pts = vec![pt(0.50, 0.14), pt(0.87, 0.82), pt(0.13, 0.82)];
            painter.add(Shape::closed_line(pts, stroke));
            painter.line_segment([pt(0.50, 0.38), pt(0.50, 0.58)], stroke);
            painter.circle_filled(pt(0.50, 0.71), (side * 0.055).max(1.2), color);
        }

        IconKind::Plus => {
            painter.line_segment([pt(0.50, 0.18), pt(0.50, 0.82)], stroke);
            painter.line_segment([pt(0.18, 0.50), pt(0.82, 0.50)], stroke);
        }

        IconKind::Power => {
            let c = pt(0.50, 0.54);
            let pts = arc_points(c, side * 0.32, -45.0, 225.0, 22);
            painter.line(pts, stroke);
            painter.line_segment([pt(0.50, 0.14), pt(0.50, 0.48)], stroke);
        }

        IconKind::Terminal => {
            let frame = Rect::from_min_max(pt(0.12, 0.18), pt(0.88, 0.82));
            let r = CornerRadius::from((side * 0.11).clamp(1.5, 4.0));
            painter.rect_stroke(frame, r, stroke, StrokeKind::Middle);
            painter.line(vec![pt(0.27, 0.38), pt(0.43, 0.51), pt(0.27, 0.64)], stroke);
            painter.line_segment([pt(0.50, 0.64), pt(0.73, 0.64)], stroke);
        }

        IconKind::Disk => {
            let drive = Rect::from_min_max(pt(0.14, 0.19), pt(0.86, 0.81));
            let r = CornerRadius::from((side * 0.12).clamp(1.5, 4.0));
            painter.rect_stroke(drive, r, stroke, StrokeKind::Middle);
            painter.line_segment([pt(0.15, 0.57), pt(0.85, 0.57)], thin);
            painter.line_segment([pt(0.26, 0.69), pt(0.46, 0.69)], thin);
            painter.circle_filled(pt(0.71, 0.69), (side * 0.055).max(1.2), color);
        }

        IconKind::Network => {
            let r = CornerRadius::from((side * 0.06).clamp(1.0, 2.5));
            let top = Rect::from_min_max(pt(0.39, 0.14), pt(0.61, 0.34));
            let bl = Rect::from_min_max(pt(0.14, 0.64), pt(0.36, 0.84));
            let br = Rect::from_min_max(pt(0.64, 0.64), pt(0.86, 0.84));
            painter.rect_stroke(top, r, stroke, StrokeKind::Middle);
            painter.rect_stroke(bl, r, stroke, StrokeKind::Middle);
            painter.rect_stroke(br, r, stroke, StrokeKind::Middle);
            painter.line_segment([pt(0.50, 0.35), pt(0.50, 0.50)], thin);
            painter.line_segment([pt(0.25, 0.50), pt(0.75, 0.50)], thin);
            painter.line_segment([pt(0.25, 0.50), pt(0.25, 0.64)], thin);
            painter.line_segment([pt(0.75, 0.50), pt(0.75, 0.64)], thin);
        }

        IconKind::Clock => {
            let c = pt(0.50, 0.50);
            painter.circle_stroke(c, side * 0.37, stroke);
            painter.line(vec![pt(0.50, 0.27), c, pt(0.68, 0.60)], stroke);
            painter.circle_filled(c, (side * 0.05).max(1.0), color);
        }

        IconKind::Cpu => {
            let r = CornerRadius::from((side * 0.08).clamp(1.0, 3.0));
            let body = Rect::from_min_max(pt(0.27, 0.27), pt(0.73, 0.73));
            let core = Rect::from_min_max(pt(0.41, 0.41), pt(0.59, 0.59));
            painter.rect_stroke(body, r, stroke, StrokeKind::Middle);
            painter.rect_stroke(core, CornerRadius::from(1.0), thin, StrokeKind::Middle);
            for p in [0.40, 0.60] {
                painter.line_segment([pt(p, 0.13), pt(p, 0.26)], thin);
                painter.line_segment([pt(p, 0.74), pt(p, 0.87)], thin);
                painter.line_segment([pt(0.13, p), pt(0.26, p)], thin);
                painter.line_segment([pt(0.74, p), pt(0.87, p)], thin);
            }
        }

        IconKind::Sliders => {
            let knob_r = side * 0.085;
            let rows = [(0.26_f32, 0.35_f32), (0.50, 0.66), (0.74, 0.42)];
            for (ny, kx) in rows {
                let left_end = (kx - 0.10).max(0.14);
                let right_start = (kx + 0.10).min(0.86);
                if left_end > 0.14 {
                    painter.line_segment([pt(0.14, ny), pt(left_end, ny)], thin);
                }
                if right_start < 0.86 {
                    painter.line_segment([pt(right_start, ny), pt(0.86, ny)], thin);
                }
                painter.circle_stroke(pt(kx, ny), knob_r, stroke);
            }
        }
    }
}

fn arc_points(center: Pos2, radius: f32, start_deg: f32, end_deg: f32, steps: usize) -> Vec<Pos2> {
    let steps = steps.max(4);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let rad = (start_deg + (end_deg - start_deg) * t).to_radians();
        pts.push(pos2(center.x + radius * rad.cos(), center.y + radius * rad.sin()));
    }
    pts
}

fn paint_sparkle_star(painter: &Painter, center: Pos2, outer_r: f32, inner_r: f32, stroke: Stroke) {
    let mut pts = Vec::with_capacity(8);
    for i in 0..8 {
        let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
        let r = if i % 2 == 0 { outer_r } else { inner_r };
        pts.push(pos2(center.x + r * ang.cos(), center.y + r * ang.sin()));
    }
    painter.add(Shape::closed_line(pts, stroke));
}

fn paint_doc_outline(
    painter: &Painter,
    pt: &impl Fn(f32, f32) -> Pos2,
    stroke: Stroke,
    thin: Stroke,
) {
    let pts = vec![
        pt(0.19, 0.11),
        pt(0.58, 0.11),
        pt(0.81, 0.34),
        pt(0.81, 0.89),
        pt(0.19, 0.89),
    ];
    painter.add(Shape::closed_line(pts, stroke));
    painter.line(vec![pt(0.58, 0.11), pt(0.58, 0.34), pt(0.81, 0.34)], thin);
}
