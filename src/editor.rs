use crate::{
    config::{Appearance, Config, Kind, LauncherItem},
    icon, native,
    theme::{self, PRESETS, Theme},
};
use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, Frame, Layout, Margin, Panel, RichText, ScrollArea,
    Slider, SliderClamping, Stroke, TextEdit, TextureHandle, Ui, ViewportBuilder, ViewportId, vec2,
};
use std::collections::HashMap;

pub struct Editor {
    pub draft: Config,
    original: Config,
    selected: usize,
    pub error: String,
    pub deleting: bool,
    tab: Tab,
    icons: HashMap<icon::Key, Preview>,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Items,
    Appearance,
}

/// Icon of an item, reloaded only when its settings change.
struct Preview {
    texture: Option<TextureHandle>,
    error: Option<String>,
}

impl Preview {
    fn new(ctx: &egui::Context, key: &icon::Key) -> Self {
        let (image, error) = match key.custom() {
            Some(Ok(image)) => (Some(image), None),
            Some(Err(e)) => (key.default_icon(), Some(e)),
            None => (key.default_icon(), None),
        };
        Self {
            texture: image.map(|i| ctx.load_texture("preview", i, Default::default())),
            error,
        }
    }
}

#[derive(PartialEq)]
pub enum Action {
    Open,
    Save,
    Cancel,
}

fn text_field(ui: &mut Ui, text: &mut String) -> bool {
    ui.add(
        TextEdit::singleline(text)
            .margin(Margin::symmetric(10, 8))
            .desired_width(f32::INFINITY),
    )
    .changed()
}

/// One row that is filled from right to left, so its text field takes the rest.
fn row<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), 34.);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), contents)
        .inner
}

fn item_icon(ui: &mut Ui, texture: Option<&TextureHandle>, name: &str, size: f32) {
    if let Some(texture) = texture {
        ui.image((texture.id(), vec2(size, size)));
    } else {
        let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            name.chars().next().unwrap_or('?'),
            egui::FontId::proportional(size * 0.7),
            ui.visuals().text_color(),
        );
    }
}

fn color_field(ui: &mut Ui, label: &str, hex: &mut String, fallback: Color32) {
    let color = Color32::from_hex(hex).unwrap_or(fallback);
    let mut rgb = [color.r(), color.g(), color.b()];
    ui.horizontal(|ui| {
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            *hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
        }
        ui.label(label);
        ui.weak(hex.as_str());
    });
}

/// Cards painted with the colors of each theme.
fn theme_cards(ui: &mut Ui, a: &mut Appearance) {
    const GAP: f32 = 10.;
    let available = ui.available_width();
    // Nine themes: 5 + 4 in the usual size, or three rows of 3.
    let columns = match (available + GAP) / (130. + GAP) {
        5.0.. => 5.,
        3.0.. => 3.,
        _ => 2.,
    };
    let width = ((available - GAP * (columns - 1.)) / columns).floor();
    for presets in PRESETS.chunks(columns as usize) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for preset in presets {
                let mut colors = a.clone();
                preset.apply(&mut colors);
                let card = Theme::new(&colors);
                let active = preset.is_active(a);
                let stroke = if active {
                    Stroke::new(3., card.accent)
                } else {
                    Stroke::new(1., card.border)
                };
                let background = ui.painter().add(egui::Shape::Noop);
                let response = ui.add(
                    Button::new(RichText::new(preset.name).color(card.fg).size(15.))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(vec2(width, 56.)),
                );
                let radius = f32::from(theme::RADIUS);
                ui.painter()
                    .set(background, card.panel(response.rect, radius, 1., stroke));
                let line = response.rect.center_bottom() - vec2(0., 12.);
                ui.painter().line_segment(
                    [line - vec2(16., 0.), line + vec2(16., 0.)],
                    (3., card.accent),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, active, preset.name)
                });
                if response.clicked() {
                    preset.apply(a);
                }
            }
        });
    }
}

fn appearance_fields(ui: &mut Ui, a: &mut Appearance) {
    let custom = !PRESETS.iter().any(|p| p.is_active(a));
    ui.weak(if custom {
        "Tema (ahora usas colores propios)"
    } else {
        "Tema"
    });
    theme_cards(ui, a);
    ui.add_space(12.);
    ui.columns(2, |columns| {
        let ui = &mut columns[0];
        color_field(ui, "Fondo", &mut a.background_hex, Color32::BLACK);
        color_field(ui, "Texto", &mut a.text_hex, Color32::WHITE);
        color_field(ui, "Acento", &mut a.accent_hex, Color32::LIGHT_BLUE);
        ui.checkbox(&mut a.glossy, "Brillo de cristal");
        let ui = &mut columns[1];
        ui.spacing_mut().slider_width = (ui.available_width() - 80.).max(60.);
        // The ranges match the limits that the bar applies when drawing.
        ui.label("Opacidad");
        ui.add(
            Slider::new(&mut a.opacity, 0.15..=1.)
                .clamping(SliderClamping::Edits)
                .custom_formatter(|value, _| format!("{:.0} %", value * 100.))
                .custom_parser(|text| {
                    let percent: f64 = text.trim_end_matches('%').trim().parse().ok()?;
                    Some(percent / 100.)
                }),
        );
        ui.label("Tamaño de letra");
        ui.add(
            Slider::new(&mut a.font_size, 10. ..=20.)
                .clamping(SliderClamping::Edits)
                .fixed_decimals(0),
        );
    });
}

impl Editor {
    pub fn new(config: &Config, selected: usize) -> Self {
        Self {
            draft: config.clone(),
            original: config.clone(),
            selected,
            error: String::new(),
            deleting: false,
            tab: Tab::Items,
            icons: HashMap::new(),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Action {
        let mut action = Action::Open;
        let builder = ViewportBuilder::default()
            .with_icon(native::icon5())
            .with_title("SOBar · Configuración")
            .with_inner_size([820., 640.])
            .with_min_inner_size([640., 460.])
            .with_always_on_top();
        ctx.show_viewport_immediate(ViewportId::from_hash_of("settings"), builder, |ui, _| {
            if ui
                .ctx()
                .input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape))
            {
                action = Action::Cancel;
            }
            self.contents(ui, &mut action);
        });
        action
    }

    /// The window is painted with the draft, so a theme can be judged before
    /// saving it.
    fn contents(&mut self, ui: &mut Ui, action: &mut Action) {
        let theme = Theme::new(&self.draft.appearance);
        theme.style(ui.style_mut());
        let spacing = ui.spacing_mut();
        spacing.button_padding = vec2(14., 8.);
        spacing.item_spacing = vec2(8., 8.);
        spacing.icon_width = 18.;
        spacing.icon_width_inner = 10.;
        for style in [egui::TextStyle::Body, egui::TextStyle::Button] {
            ui.style_mut()
                .text_styles
                .insert(style, egui::FontId::proportional(14.));
        }
        self.load_icons(ui.ctx());

        let frame = |fill, x, y| {
            Frame::new()
                .fill(fill)
                .inner_margin(Margin::symmetric(x, y))
        };
        Panel::top("tabs")
            .frame(frame(theme.bg, 24, 0))
            .show(ui, |ui| self.tabs(ui, &theme));
        Panel::bottom("actions")
            .frame(frame(theme.side, 24, 14))
            .show(ui, |ui| self.actions(ui, &theme, action));
        if self.tab == Tab::Items {
            Panel::left("items")
                .resizable(false)
                .exact_size(250.)
                .frame(frame(theme.side, 12, 16))
                .show(ui, |ui| self.list(ui, &theme));
        }
        CentralPanel::default()
            .frame(frame(theme.bg, 24, 20))
            .show(ui, |ui| {
                let (id, items) = match self.tab {
                    Tab::Items => ("fields", true),
                    Tab::Appearance => ("appearance", false),
                };
                ScrollArea::vertical()
                    .id_salt(id)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if items {
                            self.fields(ui, &theme);
                        } else {
                            self.bar_preview(ui, &theme);
                            ui.add_space(12.);
                            appearance_fields(ui, &mut self.draft.appearance);
                        }
                    });
            });
    }

    fn load_icons(&mut self, ctx: &egui::Context) {
        let keys: Vec<_> = self.draft.items.iter().map(icon::Key::new).collect();
        self.icons.retain(|key, _| keys.contains(key));
        for key in keys {
            self.icons
                .entry(key)
                .or_insert_with_key(|key| Preview::new(ctx, key));
        }
    }

    fn tabs(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 24.;
            ui.spacing_mut().button_padding.x = 0.;
            for (tab, name) in [(Tab::Items, "Accesos"), (Tab::Appearance, "Apariencia")] {
                let active = self.tab == tab;
                let color = if active { theme.fg } else { theme.muted };
                let response = ui.add(
                    Button::new(RichText::new(name).color(color).size(16.))
                        .frame(false)
                        .min_size(vec2(0., 46.)),
                );
                if active || response.hovered() || response.has_focus() {
                    let r = response.rect;
                    ui.painter().line_segment(
                        [
                            r.left_bottom() - vec2(0., 1.),
                            r.right_bottom() - vec2(0., 1.),
                        ],
                        (if active { 3. } else { 1. }, theme.accent),
                    );
                }
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, active, name)
                });
                if response.clicked() {
                    self.tab = tab;
                }
            }
        });
    }

    fn actions(&mut self, ui: &mut Ui, theme: &Theme, action: &mut Action) {
        row(ui, |ui| {
            if theme.primary_button(ui, "Guardar cambios").clicked() {
                let incomplete =
                    |i: &LauncherItem| i.name.trim().is_empty() || i.path.trim().is_empty();
                if let Some(n) = self.draft.items.iter().position(incomplete) {
                    self.selected = n;
                    self.tab = Tab::Items;
                    self.error = "Completa el nombre y la ruta del acceso.".into();
                } else {
                    *action = Action::Save;
                }
            }
            if ui.button("Cancelar").clicked() {
                *action = Action::Cancel;
            }
            let status = if !self.error.is_empty() {
                RichText::new(&self.error).color(theme.danger)
            } else if self.draft != self.original {
                RichText::new("Cambios sin guardar").color(theme.muted)
            } else {
                return;
            };
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(status).truncate());
            });
        });
    }

    fn list(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            let add = Button::new("+  Añadir acceso").min_size(vec2(ui.available_width(), 40.));
            if ui.add(add).clicked() {
                self.selected = self.draft.items.len();
                self.draft.items.push(self.draft.new_item());
                self.deleting = false;
            }
            ui.add_space(4.);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical()
                    .id_salt("items")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.rows(ui, theme));
            });
        });
    }

    fn rows(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.spacing_mut().item_spacing.y = 4.;
        for (idx, item) in self.draft.items.iter_mut().enumerate() {
            let name = if item.name.is_empty() {
                "Nuevo acceso"
            } else {
                &item.name
            };
            let color = if item.enabled { theme.fg } else { theme.muted };
            let texture = self
                .icons
                .get(&icon::Key::new(item))
                .and_then(|p| p.texture.as_ref());
            let size = vec2(ui.available_width(), 42.);
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
            let selected = idx == self.selected;
            if selected || response.hovered() || response.has_focus() {
                let fill = if selected { theme.surface } else { theme.bg };
                ui.painter().rect_filled(rect, theme::RADIUS, fill);
            }
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, true, selected, name)
            });
            let inside = egui::UiBuilder::new()
                .max_rect(rect.shrink2(vec2(10., 0.)))
                .layout(Layout::left_to_right(Align::Center));
            ui.scope_builder(inside, |ui| {
                item_icon(ui, texture, name, 22.);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().icon_spacing = 0.;
                    ui.checkbox(&mut item.enabled, "")
                        .on_hover_text("Mostrar en la barra");
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let label = RichText::new(name).color(color);
                        ui.add(egui::Label::new(label).truncate().selectable(false));
                    });
                });
            });
            if response.clicked() {
                self.selected = idx;
                self.deleting = false;
            }
        }
    }

    fn fields(&mut self, ui: &mut Ui, theme: &Theme) {
        let idx = self.selected;
        let count = self.draft.items.len();
        let Some(item) = self.draft.items.get_mut(idx) else {
            ui.weak("Pulsa Añadir acceso para crear el primero.");
            return;
        };
        let preview = self.icons.get(&icon::Key::new(item));
        let mut move_to = None;

        ui.horizontal(|ui| {
            Frame::new()
                .fill(theme.field)
                .stroke(Stroke::new(1., theme.border))
                .corner_radius(12)
                .inner_margin(10)
                .show(ui, |ui| {
                    let texture = preview.and_then(|p| p.texture.as_ref());
                    item_icon(ui, texture, &item.name, 40.);
                });
            ui.vertical(|ui| {
                ui.weak("Nombre");
                row(ui, |ui| {
                    ui.spacing_mut().button_padding = vec2(4., 4.);
                    let down = theme.glyph_button(ui, "Bajar", 34., idx + 1 < count, &theme::DOWN);
                    if down.clicked() {
                        move_to = Some(idx + 1);
                    }
                    let up = theme.glyph_button(ui, "Subir", 34., idx > 0, &theme::UP);
                    if up.clicked() {
                        move_to = Some(idx - 1);
                    }
                    text_field(ui, &mut item.name);
                });
            });
        });
        ui.add_space(6.);

        ui.weak("Ruta");
        let browse = row(ui, |ui| {
            let browse = ui.button("Examinar…").clicked();
            text_field(ui, &mut item.path);
            browse
        });
        if browse && let Some(path) = native::browse("Programas y scripts", "*.exe;*.bat;*.cmd") {
            self.error = item.set_file(&path).err().unwrap_or_default();
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut item.kind, Kind::Program, "Programa");
            ui.selectable_value(&mut item.kind, Kind::Bat, "Script .bat / .cmd");
            ui.add_space(8.);
            ui.checkbox(&mut item.show_console, "Mostrar consola");
        });
        ui.add_space(6.);

        ui.weak("Icono");
        ui.horizontal(|ui| {
            if ui.button("Elegir PNG o ICO…").clicked()
                && let Some(path) = native::browse("Imágenes PNG e ICO", "*.png;*.ico")
            {
                item.icon = Some(path.to_string_lossy().into_owned());
            }
            if item.icon.is_some() {
                if ui.button("Usar el predeterminado").clicked() {
                    item.icon = None;
                }
            } else {
                ui.weak(match item.kind {
                    Kind::Program => "Ahora usa el del programa",
                    Kind::Bat => "Ahora usa la imagen de consola",
                });
            }
        });
        if let Some(e) = preview.and_then(|p| p.error.as_ref()) {
            ui.colored_label(
                theme.danger,
                format!("{e}. Se usará el icono predeterminado."),
            );
        }
        ui.add_space(6.);

        ui.weak("Directorio de trabajo (opcional)");
        let mut dir = item.working_dir.clone().unwrap_or_default();
        if text_field(ui, &mut dir) {
            item.working_dir = (!dir.is_empty()).then_some(dir);
        }
        ui.add_space(6.);

        ui.weak("Argumentos");
        let mut remove = None;
        for (n, arg) in item.args.iter_mut().enumerate() {
            row(ui, |ui| {
                if theme.close_button(ui, "Quitar argumento").clicked() {
                    remove = Some(n);
                }
                text_field(ui, arg);
            });
        }
        if let Some(n) = remove {
            item.args.remove(n);
        }
        if ui.button("Añadir argumento").clicked() {
            item.args.push(String::new());
        }
        ui.add_space(6.);

        if let Some(to) = move_to {
            self.draft.items.swap(idx, to);
            self.selected = to;
        }
        self.delete_buttons(ui, theme);
    }

    fn delete_buttons(&mut self, ui: &mut Ui, theme: &Theme) {
        ui.horizontal(|ui| {
            let button = |text| Button::new(RichText::new(text).color(theme.danger));
            if !self.deleting {
                self.deleting = ui.add(button("Eliminar acceso")).clicked();
                return;
            }
            if ui.add(button("Confirmar eliminación")).clicked() {
                self.draft.items.remove(self.selected);
                let last = self.draft.items.len().saturating_sub(1);
                self.selected = self.selected.min(last);
                self.deleting = false;
            }
            if ui.button("Conservar").clicked() {
                self.deleting = false;
            }
        });
    }

    /// The bar as it will look, over a color that could be a desktop.
    fn bar_preview(&self, ui: &mut Ui, theme: &Theme) {
        let a = &self.draft.appearance;
        Frame::new()
            .fill(Color32::from_rgb(91, 107, 140))
            .corner_radius(12)
            .inner_margin(Margin::symmetric(20, 28))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ScrollArea::horizontal().id_salt("preview").show(ui, |ui| {
                    let background = ui.painter().add(egui::Shape::Noop);
                    let bar = Frame::new()
                        .inner_margin(Margin::symmetric(8, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.;
                                ui.set_min_height(theme::BUTTON);
                                ui.add(theme::logo(ui.ctx()));
                                for item in self.draft.items.iter().filter(|i| i.enabled).take(6) {
                                    let icon = self
                                        .icons
                                        .get(&icon::Key::new(item))
                                        .and_then(|p| p.texture.as_ref());
                                    theme.item_button(ui, &item.name, icon, a.font_size, false);
                                }
                            });
                        });
                    let border = Stroke::new(1., theme.border);
                    let rect = bar.response.rect;
                    ui.painter().set(
                        background,
                        theme.panel(rect, theme::BAR_RADIUS, a.opacity, border),
                    );
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn showing_appearance_does_not_change_the_draft() {
        let config: Config = serde_json::from_str(include_str!("default.json")).unwrap();
        let mut appearance = config.appearance.clone();
        // Out of range and invalid values are kept until the user edits them.
        appearance.font_size = 30.;
        appearance.text_hex = "rojo".into();
        let before = appearance.clone();
        let mut texts = Vec::new();
        let mut output = egui::Context::default().run_ui(Default::default(), |ui| {
            appearance_fields(ui, &mut appearance);
        });
        output.textures_delta.clear();
        for s in &output.shapes {
            if let egui::Shape::Text(t) = &s.shape {
                texts.push(t.galley.text().to_owned());
            }
        }
        assert_eq!(appearance, before);
        for label in ["Fondo", "Texto", "Acento", "Opacidad", "Tamaño de letra"] {
            assert!(texts.iter().any(|t| t == label), "{label}: {texts:?}");
        }
    }

    fn texts(editor: &mut Editor, size: egui::Vec2) -> Vec<String> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let mut texts = Vec::new();
        for _ in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                editor.contents(ui, &mut Action::Open);
            });
            output.textures_delta.clear();
            texts = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        texts
    }

    #[test]
    fn window_shows_both_tabs_without_changing_the_draft() {
        let config: Config = serde_json::from_str(include_str!("default.json")).unwrap();
        for size in [vec2(820., 640.), vec2(640., 460.)] {
            let mut editor = Editor::new(&config, 2);
            let items = texts(&mut editor, size);
            for label in ["Accesos", "Respaldo Diario", "Ruta", "Guardar cambios"] {
                assert!(items.iter().any(|t| t == label), "{label}: {items:?}");
            }
            assert!(!items.iter().any(|t| t == "Cambios sin guardar"));
            editor.tab = Tab::Appearance;
            let look = texts(&mut editor, size);
            for label in ["Tema", "Noche", "Cielo"] {
                assert!(look.iter().any(|t| t == label), "{label}: {look:?}");
            }
            assert!(editor.draft == config);
            PRESETS[5].apply(&mut editor.draft.appearance);
            let look = texts(&mut editor, size);
            assert!(look.iter().any(|t| t == "Cambios sin guardar"));
        }
        // Without items the form explains how to start.
        let mut empty = config;
        empty.items.clear();
        let items = texts(&mut Editor::new(&empty, 0), vec2(820., 640.));
        assert!(items.iter().any(|t| t.starts_with("Pulsa Añadir")));
    }
}
