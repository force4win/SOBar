use crate::{
    config::{Appearance, Config, Kind, LauncherItem},
    icon, native,
};
use eframe::egui::{
    self, Button, Color32, ScrollArea, Slider, SliderClamping, TextEdit, ViewportBuilder,
    ViewportId,
};

pub struct Editor {
    pub draft: Config,
    selected: usize,
    pub error: String,
    pub deleting: bool,
    preview: Option<Preview>,
}

/// Icon of the selected item, reloaded only when its settings change.
struct Preview {
    key: icon::Key,
    texture: Option<egui::TextureHandle>,
    error: Option<String>,
}

impl Preview {
    fn new(ctx: &egui::Context, key: icon::Key) -> Self {
        let (image, error) = match key.custom() {
            Some(Ok(image)) => (Some(image), None),
            Some(Err(e)) => (key.default_icon(), Some(e)),
            None => (key.default_icon(), None),
        };
        Self {
            texture: image.map(|i| ctx.load_texture("preview", i, Default::default())),
            key,
            error,
        }
    }
}

fn icon_fields(ui: &mut egui::Ui, item: &mut LauncherItem, preview: &mut Option<Preview>) {
    ui.horizontal(|ui| {
        ui.label("Icono (opcional)");
        if ui.button("Elegir imagen…").clicked()
            && let Some(path) = native::browse("Imágenes PNG e ICO", "*.png;*.ico")
        {
            item.icon = Some(path.to_string_lossy().into_owned());
        }
        if item.icon.is_some() && ui.button("Usar el predeterminado").clicked() {
            item.icon = None;
        }
        let key = icon::Key::new(item);
        if preview.as_ref().is_none_or(|p| p.key != key) {
            *preview = Some(Preview::new(ui.ctx(), key));
        }
        if let Some(texture) = preview.as_ref().and_then(|p| p.texture.as_ref()) {
            ui.image((texture.id(), egui::vec2(22., 22.)));
        }
    });
    let hint = match item.kind {
        Kind::Program => "Icono del programa",
        Kind::Bat => "Imagen de consola",
    };
    let mut path = item.icon.clone().unwrap_or_default();
    if ui
        .add(
            TextEdit::singleline(&mut path)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        )
        .changed()
    {
        item.icon = (!path.is_empty()).then_some(path);
    }
    if let Some(e) = preview.as_ref().and_then(|p| p.error.as_ref()) {
        ui.colored_label(
            Color32::LIGHT_RED,
            format!("{e}. Se usará el icono predeterminado."),
        );
    }
}
#[derive(PartialEq)]
pub enum Action {
    Open,
    Save,
    Cancel,
}

fn color_field(ui: &mut egui::Ui, label: &str, hex: &mut String, fallback: Color32) {
    let color = Color32::from_hex(hex).unwrap_or(fallback);
    let mut rgb = [color.r(), color.g(), color.b()];
    if ui.color_edit_button_srgb(&mut rgb).changed() {
        *hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
    }
    ui.label(label);
}

fn appearance_fields(ui: &mut egui::Ui, a: &mut Appearance) {
    ui.horizontal_wrapped(|ui| {
        color_field(ui, "Fondo", &mut a.background_hex, Color32::BLACK);
        color_field(ui, "Texto", &mut a.text_hex, Color32::WHITE);
        color_field(ui, "Acento", &mut a.accent_hex, Color32::LIGHT_BLUE);
    });
    // The ranges match the limits that the bar applies when drawing.
    ui.add(
        Slider::new(&mut a.opacity, 0.15..=1.)
            .clamping(SliderClamping::Edits)
            .text("Opacidad"),
    );
    ui.add(
        Slider::new(&mut a.font_size, 10. ..=20.)
            .clamping(SliderClamping::Edits)
            .text("Tamaño de letra"),
    );
}

impl Editor {
    pub fn new(config: &Config, selected: usize) -> Self {
        Self {
            draft: config.clone(),
            selected,
            error: String::new(),
            deleting: false,
            preview: None,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Action {
        let mut action = Action::Open;
        let builder = ViewportBuilder::default()
            .with_icon(native::icon5())
            .with_title("SOBar · Configuración")
            .with_inner_size([610., 620.])
            .with_min_inner_size([440., 400.])
            .with_always_on_top();
        ctx.show_viewport_immediate(ViewportId::from_hash_of("settings"), builder, |ui, _| {
            if ui
                .ctx()
                .input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape))
            {
                action = Action::Cancel;
            }
            egui::Frame::new()
                .fill(Color32::from_rgb(30, 30, 46))
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.horizontal(|ui| {
                        ui.heading("Accesos");
                        if ui.button("+ Añadir").clicked() {
                            self.selected = self.draft.items.len();
                            self.draft.items.push(self.draft.new_item());
                            self.deleting = false;
                        }
                        if ui.button("Guardar cambios").clicked() {
                            if let Some(n) =
                                self.draft.items.iter().position(|i| {
                                    i.name.trim().is_empty() || i.path.trim().is_empty()
                                })
                            {
                                self.selected = n;
                                self.error = "Completa el nombre y la ruta del acceso.".into();
                            } else {
                                action = Action::Save;
                            }
                        }
                        if ui.button("Cancelar").clicked() {
                            action = Action::Cancel;
                        }
                    });
                    if !self.error.is_empty() {
                        ui.colored_label(Color32::LIGHT_RED, &self.error);
                    }
                    ui.collapsing("Apariencia", |ui| {
                        appearance_fields(ui, &mut self.draft.appearance);
                    });
                    ui.separator();
                    ScrollArea::vertical()
                        .id_salt("items")
                        .max_height(125.)
                        .show(ui, |ui| {
                            for (idx, item) in self.draft.items.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut item.enabled, "")
                                        .on_hover_text("Mostrar en la barra");
                                    let name = if item.name.is_empty() {
                                        "Nuevo acceso"
                                    } else {
                                        &item.name
                                    };
                                    if ui.selectable_label(idx == self.selected, name).clicked() {
                                        self.selected = idx;
                                        self.deleting = false;
                                    }
                                });
                            }
                        });
                    ui.separator();
                    let idx = self.selected;
                    let items = &mut self.draft.items;
                    if idx >= items.len() {
                        ui.label("Pulsa Añadir para crear el primer acceso.");
                        return;
                    }
                    ui.horizontal(|ui| {
                        if ui.add_enabled(idx > 0, Button::new("Subir")).clicked() {
                            items.swap(idx, idx - 1);
                            self.selected -= 1;
                        }
                        if ui
                            .add_enabled(idx + 1 < items.len(), Button::new("Bajar"))
                            .clicked()
                        {
                            items.swap(idx, idx + 1);
                            self.selected += 1;
                        }
                        if self.deleting {
                            if ui.button("Confirmar eliminación").clicked() {
                                items.remove(idx);
                                self.selected = idx.min(items.len().saturating_sub(1));
                                self.deleting = false;
                            }
                            if ui.button("Conservar").clicked() {
                                self.deleting = false;
                            }
                        } else if ui.button("Eliminar").clicked() {
                            self.deleting = true;
                        }
                    });
                    let Some(item) = items.get_mut(self.selected) else {
                        return;
                    };
                    ScrollArea::vertical().id_salt("fields").show(ui, |ui| {
                        ui.label("Nombre");
                        ui.add(TextEdit::singleline(&mut item.name).desired_width(f32::INFINITY));
                        ui.horizontal(|ui| {
                            ui.label("Ruta");
                            if ui.button("Examinar…").clicked()
                                && let Some(path) =
                                    native::browse("Programas y scripts", "*.exe;*.bat;*.cmd")
                                && let Err(e) = item.set_file(&path)
                            {
                                self.error = e;
                            }
                        });
                        ui.add(TextEdit::singleline(&mut item.path).desired_width(f32::INFINITY));
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut item.kind, Kind::Program, "Programa");
                            ui.selectable_value(&mut item.kind, Kind::Bat, "Script .bat / .cmd");
                            ui.checkbox(&mut item.show_console, "Mostrar consola");
                        });
                        icon_fields(ui, item, &mut self.preview);
                        ui.label("Directorio de trabajo (opcional)");
                        let mut dir = item.working_dir.clone().unwrap_or_default();
                        if ui
                            .add(TextEdit::singleline(&mut dir).desired_width(f32::INFINITY))
                            .changed()
                        {
                            item.working_dir = (!dir.is_empty()).then_some(dir);
                        }
                        if ui.button("+ Argumento").clicked() {
                            item.args.push(String::new());
                        }
                        let mut remove = None;
                        for (n, arg) in item.args.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                if ui.small_button("Quitar").clicked() {
                                    remove = Some(n);
                                }
                                ui.add(TextEdit::singleline(arg).desired_width(f32::INFINITY));
                            });
                        }
                        if let Some(n) = remove {
                            item.args.remove(n);
                        }
                    });
                });
        });
        action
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
}
