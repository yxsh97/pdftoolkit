use super::Palette;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2};

/// React Bits-inspired SpotlightCard: renders a spacious bento card with a smooth
/// cursor-tracking radial spotlight glow, category accent pill, and hover arrow.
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
            if dark_mode { 24 } else { 14 },
        )
    } else {
        pal.card
    };

    // Card base
    painter.rect_filled(rect, CornerRadius::same(rounding), base_fill);

    // React Bits cursor-following radial spotlight glow when hovered
    if hovered {
        if let Some(pos) = pointer_pos {
            if rect.contains(pos) {
                paint_radial_spotlight(&painter, pos, accent, if dark_mode { 46 } else { 26 }, 135.0);
                // Request smooth repaint while cursor moves across the card
                ui.ctx().request_repaint();
            }
        }
    } else if featured {
        // Subtle resting ambient corner glow on featured primary card
        let corner = Pos2::new(rect.left() + 36.0, rect.top() + 28.0);
        paint_radial_spotlight(&painter, corner, accent, if dark_mode { 28 } else { 14 }, 110.0);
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

    // Subtle top specular highlight edge (glass/react-bits polish)
    if dark_mode {
        painter.line_segment(
            [
                Pos2::new(rect.left() + 14.0, rect.top() + 1.0),
                Pos2::new(rect.right() - 14.0, rect.top() + 1.0),
            ],
            Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, if hovered { 55 } else { 22 }),
            ),
        );
    }

    // Inner layout with generous breathing room
    let inner = rect.shrink2(Vec2::new(18.0, 15.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.horizontal(|ui| {
            pill_badge(ui, badge, accent, dark_mode);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if hovered || featured {
                    ui.label(
                        RichText::new("→")
                            .strong()
                            .size(15.0)
                            .color(accent),
                    );
                }
            });
        });

        ui.add_space(10.0);

        ui.label(
            RichText::new(title)
                .strong()
                .size(15.5)
                .color(if hovered || featured {
                    if dark_mode { Color32::WHITE } else { accent }
                } else {
                    pal.text
                }),
        );

        ui.add_space(4.0);

        ui.label(
            RichText::new(description)
                .size(12.2)
                .color(pal.muted),
        );
    });

    let _ = id_salt;
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// React Bits-inspired Shiny / Specular primary button with subtle top highlight & hover glow.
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

    // Cursor-tracking shimmer on hover
    if hovered {
        if let Some(pos) = ui.ctx().input(|i| i.pointer.hover_pos()) {
            if rect.contains(pos) {
                paint_radial_spotlight(&painter, pos, Color32::WHITE, 48, 72.0);
                ui.ctx().request_repaint();
            }
        }
    }

    // Crisp top specular highlight line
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
        egui::FontId::proportional(14.0),
        if enabled { Color32::WHITE } else { pal.muted },
    );

    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}

/// Clean translucent category pill badge (React Bits style).
pub fn pill_badge(ui: &mut egui::Ui, text: &str, accent: Color32, dark_mode: bool) {
    let fill = Color32::from_rgba_unmultiplied(
        accent.r(),
        accent.g(),
        accent.b(),
        if dark_mode { 38 } else { 24 },
    );
    let border = Color32::from_rgba_unmultiplied(
        accent.r(),
        accent.g(),
        accent.b(),
        if dark_mode { 95 } else { 75 },
    );
    egui::Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .strong()
                    .size(10.5)
                    .color(accent),
            );
        });
}

/// Paints a smooth multi-ring radial spotlight glow (clipped to painter's clip rect).
pub fn paint_radial_spotlight(
    painter: &egui::Painter,
    center: Pos2,
    color: Color32,
    max_alpha: u8,
    radius: f32,
) {
    let steps = 6;
    for i in (1..=steps).rev() {
        let frac = i as f32 / steps as f32;
        let alpha = (max_alpha as f32 * (1.0 - frac * 0.82) * 0.42) as u8;
        if alpha > 0 {
            painter.circle_filled(
                center,
                radius * frac,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
            );
        }
    }
}

/// Draws a React Bits-style spotlight hero container (used for the Home Open PDF dropzone).
pub fn spotlight_hero_box(
    ui: &mut egui::Ui,
    pal: &Palette,
    dark_mode: bool,
    width: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let frame = egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.3_f32, pal.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(36, 36));

    let resp = frame.show(ui, |ui| {
        ui.set_width((width - 72.0).max(260.0));
        add_contents(ui);
    });

    let rect: Rect = resp.response.rect;
    let painter = ui.painter_at(rect);

    if let Some(pos) = ui.ctx().input(|i| i.pointer.hover_pos()) {
        if rect.contains(pos) {
            paint_radial_spotlight(
                &painter,
                pos,
                pal.accent,
                if dark_mode { 36 } else { 20 },
                180.0,
            );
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
