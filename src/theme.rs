use crate::{config::Appearance, native};
use eframe::egui::epaint::RectShape;
use eframe::egui::{
    self, Button, Color32, ColorImage, Mesh, Pos2, Rect, Response, RichText, Role, Sense, Shape,
    Stroke, StrokeKind, TextureHandle, Ui, WidgetInfo, pos2, vec2,
};
use std::f32::consts::PI;

/// Corners of the bar.
pub const BAR_RADIUS: f32 = 12.;
pub const RADIUS: u8 = 8;
const ICON: f32 = 22.;
/// Height of the buttons on the bar, and width of the ones without text.
pub const BUTTON: f32 = 36.;

/// The three colors that define a theme. The rest are derived from them.
pub struct Preset {
    pub name: &'static str,
    background: &'static str,
    text: &'static str,
    accent: &'static str,
    glossy: bool,
}

const fn preset(
    name: &'static str,
    background: &'static str,
    text: &'static str,
    accent: &'static str,
) -> Preset {
    Preset {
        name,
        background,
        text,
        accent,
        glossy: false,
    }
}

pub const PRESETS: [Preset; 9] = [
    preset("Noche", "#1E1E2E", "#CDD6F4", "#89B4FA"),
    preset("SOBar", "#0B1437", "#E3ECFF", "#00E5FF"),
    preset("Grafito", "#1D1D1F", "#E8E8EA", "#FF9F45"),
    preset("Bosque", "#14231C", "#DCEBDD", "#7FD69B"),
    preset("Ciruela", "#2A1730", "#F3DFF5", "#F08CC8"),
    preset("Cielo", "#F3F6FB", "#1F2A3D", "#1F5FD0"),
    preset("Menta", "#E6F4EE", "#17352B", "#0B7A5A"),
    preset("Contraste", "#000000", "#FFFFFF", "#FFD400"),
    Preset {
        glossy: true,
        ..preset("Frutiger Aero", "#B5E3FA", "#06293F", "#1F7F12")
    },
];

impl Preset {
    pub fn is_active(&self, a: &Appearance) -> bool {
        self.background.eq_ignore_ascii_case(&a.background_hex)
            && self.text.eq_ignore_ascii_case(&a.text_hex)
            && self.accent.eq_ignore_ascii_case(&a.accent_hex)
            && self.glossy == a.glossy
    }

    /// Keeps the opacity and the font size chosen by the user.
    pub fn apply(&self, a: &mut Appearance) {
        a.background_hex = self.background.into();
        a.text_hex = self.text.into();
        a.accent_hex = self.accent.into();
        a.glossy = self.glossy;
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    dark: bool,
    glossy: bool,
    pub bg: Color32,
    pub fg: Color32,
    pub accent: Color32,
    on_accent: Color32,
    /// Secondary text.
    pub muted: Color32,
    /// Buttons and the item under the pointer.
    pub surface: Color32,
    /// Side list and action bar of the settings window.
    pub side: Color32,
    /// Text fields.
    pub field: Color32,
    pub border: Color32,
    pub danger: Color32,
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

/// WCAG relative luminance.
fn luminance(c: Color32) -> f32 {
    let linear = |v: u8| {
        let v = f32::from(v) / 255.;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn most_readable(x: Color32, y: Color32, over: Color32) -> Color32 {
    if contrast(x, over) >= contrast(y, over) {
        x
    } else {
        y
    }
}

impl Theme {
    pub fn new(a: &Appearance) -> Self {
        let bg = Color32::from_hex(&a.background_hex).unwrap_or(Color32::BLACK);
        let fg = Color32::from_hex(&a.text_hex).unwrap_or(Color32::WHITE);
        let accent = Color32::from_hex(&a.accent_hex).unwrap_or(Color32::LIGHT_BLUE);
        let dark = luminance(bg) < 0.18;
        let ink = Color32::from_rgb(17, 17, 27);
        let (light_red, dark_red) = (
            Color32::from_rgb(243, 139, 168),
            Color32::from_rgb(168, 16, 58),
        );
        Self {
            dark,
            glossy: a.glossy,
            bg,
            fg,
            accent,
            on_accent: most_readable(ink, Color32::WHITE, accent),
            muted: mix(fg, bg, 0.25),
            surface: mix(bg, fg, 0.12),
            side: mix(bg, Color32::BLACK, if dark { 0.2 } else { 0.04 }),
            field: if dark {
                mix(bg, Color32::BLACK, 0.4)
            } else {
                mix(bg, Color32::WHITE, 0.8)
            },
            border: mix(bg, fg, 0.3),
            danger: most_readable(light_red, dark_red, bg),
        }
    }

    pub fn style(&self, style: &mut egui::Style) {
        let mut v = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.panel_fill = self.bg;
        v.window_fill = self.bg;
        v.window_stroke = Stroke::new(1., self.border);
        v.extreme_bg_color = self.field;
        v.text_edit_bg_color = Some(self.field);
        v.faint_bg_color = self.side;
        v.weak_text_color = Some(self.muted);
        v.error_fg_color = self.danger;
        v.hyperlink_color = self.accent;
        v.selection.bg_fill = mix(self.bg, self.accent, 0.35);
        v.selection.stroke = Stroke::new(1., self.fg);
        v.slider_trailing_fill = true;
        let hovered = mix(self.surface, self.fg, 0.1);
        let pressed = mix(self.surface, self.fg, 0.2);
        let widgets = &mut v.widgets;
        for (w, fill, stroke) in [
            (&mut widgets.noninteractive, self.bg, self.border),
            (&mut widgets.inactive, self.surface, self.border),
            (&mut widgets.hovered, hovered, self.accent),
            (&mut widgets.active, pressed, self.accent),
            (&mut widgets.open, self.surface, self.accent),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1., stroke);
            w.fg_stroke = Stroke::new(1.5, self.fg);
            w.corner_radius = RADIUS.into();
            w.expansion = 0.;
        }
        style.visuals = v;
    }

    /// Background colors from one side to the other, as (position, color). The
    /// shine ends sharply at the middle, like a reflection on glass, and the
    /// far side takes a glow of the accent color.
    fn gloss(&self) -> [(f32, Color32); 4] {
        let white = |t| mix(self.bg, Color32::WHITE, t);
        let (edge, middle, glow) = if self.dark {
            (0.24, 0.1, 0.15)
        } else {
            (0.9, 0.45, 0.22)
        };
        [
            (0., white(edge)),
            (0.48, white(middle)),
            (0.52, self.bg),
            (1., mix(self.bg, self.accent, glow)),
        ]
    }

    /// Background of the bar, of its preview and of the theme cards.
    pub fn panel(&self, rect: Rect, radius: f32, opacity: f32, stroke: Stroke) -> Shape {
        let opacity = opacity.clamp(0.15, 1.);
        if !self.glossy {
            let fill = self.bg.gamma_multiply(opacity);
            return RectShape::new(rect, radius, fill, stroke, StrokeKind::Inside).into();
        }
        // The shine runs along the long side.
        let vertical = rect.height() > rect.width();
        let (length, depth) = if vertical {
            (rect.height(), rect.width())
        } else {
            (rect.width(), rect.height())
        };
        let radius = radius.min(depth / 2.).min(length / 2.);
        let stops = self.gloss();
        let mut cuts: Vec<f32> = stops.iter().map(|(t, _)| t * depth).collect();
        for n in 0..=8 {
            let corner = radius * (1. - (n as f32 * PI / 16.).cos());
            cuts.extend([corner, depth - corner]);
        }
        cuts.sort_by(f32::total_cmp);

        let mut mesh = Mesh::default();
        for (n, cut) in cuts.iter().enumerate() {
            let t = cut / depth;
            let next = stops.iter().position(|s| s.0 >= t).unwrap_or(3).max(1);
            let ((from, a), (to, b)) = (stops[next - 1], stops[next]);
            let color = mix(a, b, ((t - from) / (to - from)).clamp(0., 1.));
            // How much the rounded corners shorten this line.
            let inside = (radius - cut.min(depth - cut)).max(0.);
            let inset = radius - (radius * radius - inside * inside).max(0.).sqrt();
            for along in [inset, length - inset] {
                let offset = if vertical {
                    vec2(*cut, along)
                } else {
                    vec2(along, *cut)
                };
                mesh.colored_vertex(rect.min + offset, color.gamma_multiply(opacity));
            }
            if n > 0 {
                let i = 2 * n as u32;
                mesh.add_triangle(i - 2, i - 1, i);
                mesh.add_triangle(i - 1, i, i + 1);
            }
        }
        // The border also smooths the corners of the mesh.
        let border = RectShape::stroke(rect, radius, stroke, StrokeKind::Inside);
        Shape::Vec(vec![mesh.into(), border.into()])
    }

    /// Background of a notice on the bar.
    pub fn danger_fill(&self) -> Color32 {
        mix(self.bg, self.danger, 0.18)
    }

    /// Buttons that only show their background under the pointer.
    fn quiet(&self, ui: &mut Ui) {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        widgets.hovered.weak_bg_fill = self.surface;
        widgets.inactive.bg_stroke = Stroke::NONE;
        widgets.hovered.bg_stroke = Stroke::NONE;
        widgets.active.bg_stroke = Stroke::NONE;
    }

    /// Shortcut of the bar, also used in the preview of the settings window.
    pub fn item_button(
        &self,
        ui: &mut Ui,
        name: &str,
        icon: Option<&TextureHandle>,
        font_size: f32,
        compact: bool,
    ) -> Response {
        let image = icon.map(|tex| egui::Image::new((tex.id(), vec2(ICON, ICON))));
        let label = RichText::new(name)
            .color(self.fg)
            .size(font_size.clamp(10., 20.));
        let initial = name.chars().next().unwrap_or('?').to_string();
        let button = match (image, compact) {
            (Some(image), true) => Button::image(image),
            (Some(image), false) => Button::image_and_text(image, label),
            (None, true) => Button::new(RichText::new(initial).color(self.fg).size(15.)),
            (None, false) => Button::new(label),
        };
        let response = ui
            .scope(|ui| {
                self.quiet(ui);
                let side = if compact { 6. } else { 9. };
                ui.spacing_mut().button_padding = vec2(side, 4.);
                ui.spacing_mut().icon_spacing = 8.;
                ui.add(
                    button
                        .min_size(vec2(BUTTON, BUTTON))
                        .corner_radius(RADIUS)
                        .sense(Sense::click_and_drag()),
                )
            })
            .inner;
        if response.hovered() || response.has_focus() {
            let r = response.rect;
            let y = r.bottom() - 1.;
            let inset = f32::from(RADIUS);
            ui.painter().line_segment(
                [pos2(r.left() + inset, y), pos2(r.right() - inset, y)],
                (2., self.accent),
            );
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        response
    }

    /// Button with a drawing made of lines, in points from its center.
    pub fn glyph_button(
        &self,
        ui: &mut Ui,
        label: &str,
        size: f32,
        enabled: bool,
        glyph: &[[Pos2; 2]],
    ) -> Response {
        let response = ui
            .add_enabled(enabled, Button::new("").min_size(vec2(size, size)))
            .on_hover_text(label);
        let color = if enabled { self.fg } else { self.border };
        let center = response.rect.center().to_vec2();
        for [a, b] in glyph {
            ui.painter()
                .line_segment([*a + center, *b + center], (1.6, color));
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
        response
    }

    pub fn close_button(&self, ui: &mut Ui, label: &str) -> Response {
        ui.scope(|ui| {
            self.quiet(ui);
            ui.spacing_mut().button_padding = vec2(4., 4.);
            self.glyph_button(ui, label, 26., true, &CROSS)
        })
        .inner
    }

    pub fn primary_button(&self, ui: &mut Ui, text: &str) -> Response {
        ui.add(Button::new(RichText::new(text).color(self.on_accent)).fill(self.accent))
    }
}

const CROSS: [[Pos2; 2]; 2] = [
    [pos2(-4., -4.), pos2(4., 4.)],
    [pos2(4., -4.), pos2(-4., 4.)],
];
pub const UP: [[Pos2; 2]; 3] = [
    [pos2(0., 5.), pos2(0., -5.)],
    [pos2(-4., -1.), pos2(0., -5.)],
    [pos2(4., -1.), pos2(0., -5.)],
];
pub const DOWN: [[Pos2; 2]; 3] = [
    [pos2(0., -5.), pos2(0., 5.)],
    [pos2(-4., 1.), pos2(0., 5.)],
    [pos2(4., 1.), pos2(0., 5.)],
];

/// The program logo, loaded once per context.
pub fn logo(ctx: &egui::Context) -> egui::Image<'static> {
    let id = egui::Id::unique("sobar_logo");
    let cached = ctx.data(|d| d.get_temp::<TextureHandle>(id));
    let texture = cached.unwrap_or_else(|| {
        let icon = native::icon5();
        let size = [icon.width as usize, icon.height as usize];
        let image = ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
        let texture = ctx.load_texture("logo", image, Default::default());
        ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    egui::Image::new((texture.id(), vec2(30., 30.)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn appearance() -> Appearance {
        let config: crate::config::Config =
            serde_json::from_str(include_str!("default.json")).unwrap();
        config.appearance
    }

    #[test]
    fn every_theme_is_readable() {
        let mut a = appearance();
        for preset in &PRESETS {
            preset.apply(&mut a);
            let t = Theme::new(&a);
            for (what, over, under, minimum) in [
                ("text", t.fg, t.bg, 7.),
                ("field", t.fg, t.field, 7.),
                ("button", t.fg, t.surface, 4.5),
                ("muted", t.muted, t.bg, 4.5),
                ("muted on side", t.muted, t.side, 4.5),
                ("accent", t.accent, t.bg, 3.),
                ("on accent", t.on_accent, t.accent, 4.5),
                ("danger", t.danger, t.side, 4.5),
                ("notice", t.fg, t.danger_fill(), 4.5),
                ("shine", t.fg, t.gloss()[0].1, 4.5),
                ("shine middle", t.fg, t.gloss()[1].1, 4.5),
                ("shine glow", t.fg, t.gloss()[3].1, 4.5),
            ] {
                let ratio = contrast(over, under);
                assert!(ratio >= minimum, "{} {what}: {ratio}", preset.name);
            }
        }
    }

    #[test]
    fn glass_fills_the_bar_without_leaving_it() {
        let mut a = appearance();
        PRESETS[8].apply(&mut a);
        let theme = Theme::new(&a);
        for size in [vec2(640., 52.), vec2(52., 400.), vec2(30., 30.)] {
            let rect = Rect::from_min_size(pos2(10., 20.), size);
            let Shape::Vec(shapes) = theme.panel(rect, 12., 1., Stroke::NONE) else {
                panic!("no glass");
            };
            let Shape::Mesh(mesh) = &shapes[0] else {
                panic!("no mesh");
            };
            assert!(mesh.is_valid());
            assert_eq!(mesh.calc_bounds(), rect);
            assert!(mesh.vertices.iter().all(|v| v.color.a() == 255));
        }
    }

    #[test]
    fn applying_a_theme_only_changes_the_look() {
        let mut a = appearance();
        assert!(PRESETS[0].is_active(&a), "the default colors are a theme");
        a.opacity = 0.5;
        a.font_size = 18.;
        for preset in &PRESETS {
            preset.apply(&mut a);
            let active: Vec<_> = PRESETS.iter().filter(|p| p.is_active(&a)).collect();
            assert_eq!(active.len(), 1);
            assert_eq!(active[0].name, preset.name);
            assert_eq!((a.opacity, a.font_size), (0.5, 18.));
        }
        a.accent_hex = "#123456".into();
        assert!(!PRESETS.iter().any(|p| p.is_active(&a)));
    }
}
