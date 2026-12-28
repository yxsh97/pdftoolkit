use super::Palette;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2,
};

/// React Bits-inspired SpotlightCard: renders a spacious bento card with a silky
/// cursor-tracking radial spotlight glow, compact category pill, vertical layout,
/// and crisp vector arrow on hover.
#[allow(clippy::too_many_arguments)]
pub fn spotlight_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    dark_mode: bool,
    id_salt: impl std::hash::Hash,
    size: Vec2,
    accent: Color32,
    badge: &str,
    title: &str,
    description: &str,
    featured: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = resp.hovered();
    let pointer_pos = ui.ctx().input(|i| i.pointer.hover_pos());
    let painter = ui.painter_at(rect);

    let rounding = 14u8;
    let base_fill = if featured {
        Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            if dark_mode { 22 } else { 14 },
        )
    } else {
        pal.card
    };

    painter.rect_filled(rect, CornerRadius::same(rounding), base_fill);

    // Smooth cursor-following radial spotlight glow (clipped to card rect)
    if hovered {
        if let Some(pos) = pointer_pos {
            if rect.contains(pos) {
                paint_smooth_spotlight(&painter, pos, accent, if dark_mode { 40 } else { 22 }, 150.0);
                ui.ctx().request_repaint();
            }
        }
    } else if featured {
        let corner = Pos2::new(rect.left() + 48.0, rect.top() + 30.0);
        paint_smooth_spotlight(&painter, corner, accent, if dark_mode { 24 } else { 14 }, 130.0);
    }

    // Crisp border that illuminates on hover
    let border_col = if hovered {
        accent
    } else if featured {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 140)
    } else {
        pal.border
    };
    painter.rect_stroke(
        rect,
        CornerRadius::same(rounding),
        Stroke::new(if hovered || featured { 1.4_f32 } else { 1.0_f32 }, border_col),
        StrokeKind::Inside,
    );

    // Subtle top specular highlight edge
    if dark_mode {
        painter.line_segment(
            [
                Pos2::new(rect.left() + 14.0, rect.top() + 1.0),
                Pos2::new(rect.right() - 14.0, rect.top() + 1.0),
            ],
            Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, if hovered { 55 } else { 20 }),
            ),
        );
    }

    // Explicit top-down vertical child UI strictly bounded to `inner` so text NEVER overflows
    let inner = rect.shrink2(Vec2::new(18.0, 14.0));
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_clip_rect(inner);
            ui.set_max_width(inner.width());

            // Top row: compact pill badge on left + crisp vector chevron on right
            ui.horizontal(|ui| {
                pill_badge(ui, badge, accent, dark_mode);
            });

            if hovered || featured {
                let arrow_center = Pos2::new(inner.right() - 8.0, inner.top() + 10.0);
                let stroke = Stroke::new(1.8_f32, accent);
                painter.line_segment(
                    [
                        Pos2::new(arrow_center.x - 4.0, arrow_center.y - 4.5),
                        Pos2::new(arrow_center.x + 1.5, arrow_center.y),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(arrow_center.x + 1.5, arrow_center.y),
                        Pos2::new(arrow_center.x - 4.0, arrow_center.y + 4.5),
                    ],
                    stroke,
                );
            }

            ui.add_space(10.0);

            ui.add(
                egui::Label::new(
                    RichText::new(title)
                        .strong()
                        .size(15.0)
                        .color(if hovered || featured {
                            if dark_mode { Color32::WHITE } else { accent }
                        } else {
                            pal.text
                        }),
                )
                .selectable(false)
                .truncate(),
            );

            ui.add_space(4.0);

            ui.add(
                egui::Label::new(RichText::new(description).size(12.0).color(pal.muted))
                    .selectable(false)
                    .wrap(),
            );
        },
    );

    let _ = id_salt;
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// React Bits-inspired Shiny / Specular primary button with subtle top highlight & smooth hover shimmer.
pub fn shiny_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    enabled: bool,
    min_width: f32,
) -> bool {
    let desired = Vec2::new(min_width.max(175.0), 40.0);
    let (rect, resp) = ui.allocate_exact_size(
        desired,
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let hovered = enabled && resp.hovered();
    let painter = ui.painter_at(rect);

    let bg = if !enabled {
        pal.card
    } else if hovered {
        Color32::from_rgb(
            pal.accent.r().saturating_add(16),
            pal.accent.g().saturating_add(16),
            pal.accent.b().saturating_add(14),
        )
    } else {
        pal.accent
    };

    painter.rect_filled(rect, CornerRadius::same(10), bg);

    if hovered {
        if let Some(pos) = ui.ctx().input(|i| i.pointer.hover_pos()) {
            if rect.contains(pos) {
                paint_smooth_spotlight(&painter, pos, Color32::WHITE, 42, 75.0);
                ui.ctx().request_repaint();
            }
        }
    }

    if enabled {
        painter.line_segment(
            [
                Pos2::new(rect.left() + 12.0, rect.top() + 1.0),
                Pos2::new(rect.right() - 12.0, rect.top() + 1.0),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 95)),
        );
    }

    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, if enabled { pal.accent } else { pal.border }),
        StrokeKind::Inside,
    );

    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(14.0),
        if enabled { Color32::WHITE } else { pal.muted },
    );

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}

/// Compact pill badge sized tightly to its text (never stretches full-width).
pub fn pill_badge(ui: &mut egui::Ui, text: &str, accent: Color32, dark_mode: bool) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), FontId::proportional(10.5), accent);
    let pad = Vec2::new(9.0, 3.5);
    let size = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    let fill = Color32::from_rgba_unmultiplied(
        accent.r(),
        accent.g(),
        accent.b(),
        if dark_mode { 36 } else { 22 },
    );
    let border = Color32::from_rgba_unmultiplied(
        accent.r(),
        accent.g(),
        accent.b(),
        if dark_mode { 95 } else { 75 },
    );
    painter.rect_filled(rect, CornerRadius::same(6), fill);
    painter.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    painter.galley(rect.min + pad, galley, accent);
}

/// Paints a smooth, band-free radial spotlight glow using 20 subtle overlapping layers.
pub fn paint_smooth_spotlight(
    painter: &egui::Painter,
    center: Pos2,
    color: Color32,
    peak_alpha: u8,
    radius: f32,
) {
    let steps = 20;
    let per_step = ((peak_alpha as f32) / (steps as f32 * 0.55)).clamp(1.0, 5.0) as u8;
    for i in (1..=steps).rev() {
        let frac = i as f32 / steps as f32;
        let r = radius * frac;
        painter.circle_filled(
            center,
            r,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), per_step),
        );
    }
}

/// Draws a React Bits-style spotlight hero container where the radial glow renders
/// cleanly BEHIND the text and button (never washing over foreground content).
pub fn spotlight_hero_box(
    ui: &mut egui::Ui,
    pal: &Palette,
    dark_mode: bool,
    width: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let mut prepared = egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.3_f32, pal.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(36, 36))
        .begin(ui);

    prepared.content_ui.set_width((width - 72.0).max(260.0));
    add_contents(&mut prepared.content_ui);

    // Paint subtle spotlight on background layer BEFORE ending frame (behind content)
    let resp = prepared.end(ui);
    let rect: Rect = resp.rect;
    let painter = ui.painter_at(rect);

    if let Some(pos) = ui.ctx().input(|i| i.pointer.hover_pos()) {
        if rect.contains(pos) {
            painter.rect_stroke(
                rect,
                CornerRadius::same(16),
                Stroke::new(1.4_f32, pal.accent),
                StrokeKind::Inside,
            );
            ui.ctx().request_repaint();
        }
    }

    if dark_mode {
        painter.line_segment(
            [
                Pos2::new(rect.left() + 18.0, rect.top() + 1.0),
                Pos2::new(rect.right() - 18.0, rect.top() + 1.0),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42)),
        );
    }
}
