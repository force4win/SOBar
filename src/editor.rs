use crate::{
    config::{Config, Kind},
    native,
};
use eframe::egui::{self, Button, Color32, ScrollArea, TextEdit, ViewportBuilder, ViewportId};

pub struct Editor {
    pub draft: Config,
    selected: usize,
    pub error: String,
    pub deleting: bool,
}
#[derive(PartialEq)]
pub enum Action {
    Open,
    Save,
    Cancel,
}

impl Editor {
    pub fn new(config: &Config, selected: usize) -> Self {
        Self {
            draft: config.clone(),
            selected,
            error: String::new(),
            deleting: false,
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
                                && let Some(path) = native::browse()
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
