use crate::config::{Config, Position};
use eframe::egui::{self, Color32, Rect, ViewportCommand, pos2, vec2};
use windows_sys::Win32::{
    Foundation::RECT,
    UI::{
        HiDpi::GetDpiForSystem,
        WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW},
    },
};

fn work_area() -> std::io::Result<Rect> {
    let mut rect = RECT::default();
    // SPI_GETWORKAREA writes a RECT. Query both values in the same DPI context.
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut rect).cast(), 0) };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: GetDpiForSystem has no preconditions.
    let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
    Ok(Rect::from_min_max(
        pos2(rect.left as f32 / scale, rect.top as f32 / scale),
        pos2(rect.right as f32 / scale, rect.bottom as f32 / scale),
    ))
}

fn bounds(p: &Position, area: Rect) -> Rect {
    let size = vec2(p.width.max(52) as f32, p.height.max(48) as f32).min(area.size());
    let min = pos2(p.x as f32, p.y as f32).clamp(area.min, area.max - size);
    Rect::from_min_size(min, size)
}
pub fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let rect = bounds(&config.position, work_area()?);
    let mut viewport = egui::ViewportBuilder::default()
        .with_icon(native::icon5())
        .with_decorations(false)
        .with_drag_and_drop(true)
        .with_resizable(!config.position.locked)
        .with_min_inner_size([52., 48.])
        .with_transparent(true)
        .with_position(rect.min)
        .with_inner_size(rect.size());
    if config.position.always_on_top {
        viewport = viewport.with_always_on_top();
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "SOBar",
        options,
        Box::new(move |cc| {
            let RawWindowHandle::Win32(handle) = cc.window_handle()?.as_raw() else {
                return Err("Se requiere Windows".into());
            };
            let hwnd = handle.hwnd.get();
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(Bar {
                config,
                hwnd,
                tray: native::install_tray(hwnd),
                editor: None,
                icons: Default::default(),
                notice: None,
                drag: None,

                errors: std::sync::mpsc::channel(),
            }))
        }),
    )?;
    Ok(())
}

use crate::{
    config::Kind,
    editor::{Action, Editor},
    launcher, native,
};
use egui::{Button, Context, RichText, Sense, WindowLevel};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

struct Bar {
    config: Config,
    hwnd: isize,
    tray: bool,
    editor: Option<Editor>,
    icons: HashMap<String, Option<egui::TextureHandle>>,
    notice: Option<(String, Instant)>,
    drag: Option<usize>,

    errors: (
        std::sync::mpsc::Sender<String>,
        std::sync::mpsc::Receiver<String>,
    ),
}

impl Bar {
    fn notify(&mut self, ctx: &Context, msg: String) {
        let duration = Duration::from_secs(5);
        self.notice = Some((msg, Instant::now() + duration));
        ctx.request_repaint();
        ctx.request_repaint_after(duration);
    }

    fn apply(&mut self, ctx: &Context, next: Config, save: bool) -> Result<(), String> {
        if save {
            next.save_changes("config.json", &self.config)
                .map_err(|e| format!("No se pudo guardar: {e}"))?;
        }
        if next.position != self.config.position || !save {
            let area = work_area().map_err(|e| e.to_string())?;
            let rect = bounds(&next.position, area);
            ctx.send_viewport_cmd(ViewportCommand::Resizable(!next.position.locked));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(
                if next.position.always_on_top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                },
            ));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(rect.size()));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(rect.min));
        }
        if !save {
            self.icons.clear();
        }
        self.icons
            .retain(|path, _| next.items.iter().any(|item| item.path == *path));
        self.config = next;
        ctx.request_repaint();
        Ok(())
    }
    fn commit(&mut self, ctx: &Context, next: Config) {
        if let Err(e) = self.apply(ctx, next, true) {
            self.notify(ctx, e);
        }
    }

    fn start(&mut self, ctx: &Context) {
        let mut next = self.config.clone();
        let pos = &mut next.position;
        let lock = if pos.locked {
            "Desbloquear posición y tamaño"
        } else {
            "Bloquear posición y tamaño"
        };
        let top = if pos.always_on_top {
            "Dejar de estar siempre encima"
        } else {
            "Siempre encima"
        };
        let choice = native::menu(
            self.hwnd,
            &[
                "Añadir acceso…",
                "Configuración…",
                "",
                "Restablecer tamaño y posición",
                lock,
                top,
                "",
                "Recargar config.json",
                "Abrir config.json",
                "",
                if self.tray {
                    "Ocultar en bandeja"
                } else {
                    "Bandeja no disponible"
                },
                "Salir",
            ],
        );
        match choice {
            1 => {
                let mut editor = Editor::new(&next, next.items.len());
                editor.draft.items.push(next.new_item());
                self.editor = Some(editor);
            }
            2 => self.editor = Some(Editor::new(&next, 0)),
            4 => {
                pos.width = 360;
                pos.height = 52;
                pos.x = 100;
                pos.y = 100;
                pos.locked = false;
                self.commit(ctx, next);
            }
            5 => {
                pos.locked = !pos.locked;
                self.commit(ctx, next);
            }
            6 => {
                pos.always_on_top = !pos.always_on_top;
                self.commit(ctx, next);
            }
            8 => {
                let result = Config::load_or_create_default("config.json")
                    .map_err(|e| e.to_string())
                    .and_then(|c| self.apply(ctx, c, false));
                if let Err(e) = result {
                    self.notify(ctx, e);
                }
            }
            9 => {
                if let Err(e) = native::open_config() {
                    self.notify(ctx, e);
                }
            }
            11 if self.tray => native::hide(self.hwnd),
            12 => ctx.send_viewport_cmd(ViewportCommand::Close),
            _ => {}
        }
        ctx.request_repaint();
    }

    fn items(&mut self, ui: &mut egui::Ui, vertical: bool, handled: &mut bool) {
        let ctx = ui.ctx().clone();
        let a = &self.config.appearance;
        let fg = Color32::from_hex(&a.text_hex).unwrap_or(Color32::WHITE);
        let accent = Color32::from_hex(&a.accent_hex).unwrap_or(Color32::LIGHT_BLUE);
        let compact = vertical || ui.available_width() < 460.;
        let mut target = None;
        let mut context = None;
        let mut launch = None;
        for (n, item) in self
            .config
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.enabled)
        {
            let icon = self.icons.entry(item.path.clone()).or_insert_with(|| {
                native::icon(&item.path)
                    .map(|image| ctx.load_texture(&item.path, image, Default::default()))
            });
            let label = RichText::new(&item.name)
                .color(fg)
                .size(a.font_size.clamp(10., 20.));
            let button = if let Some(tex) = icon {
                let image = egui::Image::new((tex.id(), vec2(22., 22.)));
                if compact {
                    Button::image(image)
                } else {
                    Button::image_and_text(image, label)
                }
            } else if compact {
                Button::new(
                    RichText::new(item.name.chars().next().unwrap_or('?').to_string()).color(fg),
                )
            } else {
                Button::new(label)
            };
            let kind = match item.kind {
                Kind::Program => "Programa",
                Kind::Bat => "Script .bat / .cmd",
            };
            let response = ui
                .add(
                    button
                        .min_size(vec2(32., 32.))
                        .sense(Sense::click_and_drag()),
                )
                .on_hover_text(format!("{} · {kind}\n{}", item.name, item.path));
            if response.clicked() {
                launch = Some(n);
            }
            if response.secondary_clicked() {
                context = Some(n);
                *handled = true;
            }
            if response.drag_started() {
                self.drag = Some(n);
            }
            if self.drag.is_some() && response.contains_pointer() {
                target = Some(n);
                ui.painter()
                    .rect_stroke(response.rect, 4., (2., accent), egui::StrokeKind::Inside);
            }
        }
        if ctx.input(|i| i.pointer.any_released())
            && let (Some(from), Some(to)) = (self.drag.take(), target)
            && from != to
            && from < self.config.items.len()
        {
            let mut next = self.config.clone();
            let item = next.items.remove(from);
            next.items.insert(to, item);
            self.commit(&ctx, next);
        }
        if let Some(n) = launch {
            let item = self.config.items[n].clone();
            let errors = self.errors.0.clone();
            let wake = ctx.clone();
            if let Err(e) = std::thread::Builder::new().spawn(move || {
                if let Err(message) = launcher::launch_item(&item) {
                    let _ = errors.send(message);
                    wake.request_repaint();
                }
            }) {
                self.notify(&ctx, e.to_string());
            }
        }
        if let Some(n) = context {
            match native::menu(
                self.hwnd,
                &["Editar…", "Desactivar", "Eliminar…", "Añadir acceso…"],
            ) {
                1 => self.editor = Some(Editor::new(&self.config, n)),
                2 => {
                    let mut next = self.config.clone();
                    next.items[n].enabled = false;
                    self.commit(&ctx, next);
                }
                3 => {
                    let mut editor = Editor::new(&self.config, n);
                    editor.deleting = true;
                    self.editor = Some(editor);
                }
                4 => {
                    let mut e = Editor::new(&self.config, self.config.items.len());
                    e.draft.items.push(self.config.new_item());
                    self.editor = Some(e);
                }
                _ => {}
            }
            ctx.request_repaint();
        }
    }
}

impl eframe::App for Bar {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        while let Ok(message) = self.errors.1.try_recv() {
            self.notify(&ctx, message);
        }
        let a = &self.config.appearance;
        let rect = ui.available_rect_before_wrap();
        let bg = Color32::from_hex(&a.background_hex).unwrap_or(Color32::BLACK);
        let accent = Color32::from_hex(&a.accent_hex).unwrap_or(Color32::LIGHT_BLUE);
        ui.painter()
            .rect_filled(rect, 0., bg.gamma_multiply(a.opacity.clamp(0.15, 1.)));
        let vertical = rect.width() < 160.;
        let editing = self.editor.is_some();
        let unlocked = !self.config.position.locked;
        native::allow_resize(unlocked && !editing);
        if native::geometry_changed()
            && unlocked
            && let Some(r) = ctx.input(|i| i.viewport().outer_rect)
        {
            let mut next = self.config.clone();
            next.position.x = r.left().round() as i32;
            next.position.y = r.top().round() as i32;
            next.position.width = r.width().round() as u32;
            next.position.height = r.height().round() as u32;
            if next.position != self.config.position {
                match next.save_changes("config.json", &self.config) {
                    Ok(()) => self.config = next,
                    Err(e) => self.notify(&ctx, format!("No se pudo guardar: {e}")),
                }
            }
        }
        if unlocked {
            ui.painter().rect_stroke(
                rect,
                3.,
                (1., accent.gamma_multiply(0.55)),
                egui::StrokeKind::Inside,
            );
            for d in [5., 9., 13.] {
                let end = rect.max - vec2(3., 3.);
                ui.painter()
                    .line_segment([end - vec2(d, 0.), end - vec2(0., d)], (1., accent));
            }
        }
        if unlocked
            && !editing
            && ui
                .interact(
                    rect.shrink(6.),
                    ui.scope_id().with("move_background"),
                    Sense::drag(),
                )
                .drag_started()
        {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let mut show_menu = false;
        let mut handled = false;
        let layout = if vertical {
            egui::Layout::top_down(egui::Align::Center)
        } else {
            egui::Layout::left_to_right(egui::Align::Center)
        };
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect.shrink(7.))
                .layout(layout),
            |ui| {
                if editing {
                    ui.disable();
                }
                ui.spacing_mut().item_spacing = vec2(4., 4.);
                let mut controls = |ui: &mut egui::Ui| {
                    let text = if vertical { "" } else { "Inicio" };
                    let start = ui
                        .add(
                            Button::new(RichText::new(text).strong().color(Color32::BLACK))
                                .fill(accent)
                                .min_size(vec2(if vertical { 32. } else { 66. }, 32.)),
                        )
                        .on_hover_text("Inicio · Configuración y posición");
                    show_menu = start.clicked() || start.secondary_clicked();
                    if vertical {
                        for y in [-5., 0., 5.] {
                            let c = start.rect.center() + vec2(0., y);
                            ui.painter().line_segment(
                                [c - vec2(8., 0.), c + vec2(8., 0.)],
                                (2., Color32::BLACK),
                            );
                        }
                    }
                    if unlocked {
                        let grip = ui
                            .add(
                                Button::new("")
                                    .sense(Sense::drag())
                                    .min_size(vec2(24., 32.)),
                            )
                            .on_hover_cursor(egui::CursorIcon::Grab)
                            .on_hover_text("Arrastra para mover");
                        for x in [-3., 3.] {
                            for y in [-6., 0., 6.] {
                                ui.painter().circle_filled(
                                    grip.rect.center() + vec2(x, y),
                                    1.6,
                                    accent,
                                );
                            }
                        }
                        if grip.drag_started() {
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                    }
                    if let Some((msg, until)) = &self.notice
                        && Instant::now() < *until
                    {
                        let text = if vertical {
                            "!".to_string()
                        } else {
                            msg.clone()
                        };
                        if ui
                            .add(
                                egui::Label::new(RichText::new(text).color(Color32::LIGHT_RED))
                                    .truncate(),
                            )
                            .on_hover_text(msg)
                            .clicked()
                        {
                            self.notice = None;
                        }
                        return;
                    }
                    let rows = rect.height() >= 84.;
                    if vertical {
                        ui.horizontal_wrapped(|ui| self.items(ui, true, &mut handled));
                    } else if rows {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| self.items(ui, vertical, &mut handled));
                            });
                    } else {
                        egui::ScrollArea::horizontal().show(ui, |ui| {
                            ui.with_layout(layout, |ui| {
                                self.items(ui, rect.width() < 580., &mut handled)
                            });
                        });
                    }
                };
                if vertical {
                    egui::ScrollArea::vertical()
                        .min_scrolled_height(26.)
                        .show(ui, |ui| {
                            ui.with_layout(layout, &mut controls);
                        });
                } else {
                    controls(ui);
                }
            },
        );
        if !editing {
            if show_menu
                || ctx.input(|i| i.pointer.secondary_clicked()) && self.editor.is_none() && !handled
            {
                self.start(&ctx);
            }
            let files = ctx.input(|i| i.raw.dropped_files.clone());
            if !files.is_empty() {
                let mut next = self.config.clone();
                for file in files {
                    let path = file.path();
                    let mut item = next.new_item();
                    if let Err(e) = item.set_file(path) {
                        self.notify(&ctx, e);
                        return;
                    }
                    next.items.push(item);
                }
                self.commit(&ctx, next);
            }
        }
        if let Some(mut editor) = self.editor.take() {
            match editor.show(&ctx) {
                Action::Cancel => ctx.request_repaint(),
                Action::Save => {
                    if let Err(e) = self.apply(&ctx, editor.draft.clone(), true) {
                        editor.error = e;
                        self.editor = Some(editor);
                        ctx.request_repaint();
                    }
                }
                Action::Open => self.editor = Some(editor),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn free_size_and_position_stay_visible_on_startup() {
        let area = Rect::from_min_max(pos2(10., 20.), pos2(1010., 720.));
        let mut p = serde_json::from_str::<Config>(include_str!("default.json"))
            .unwrap()
            .position;
        p.x = -100;
        p.y = 900;
        p.width = 201;
        p.height = 173;
        let rect = bounds(&p, area);
        assert_eq!(rect.min, pos2(10., 547.));
        assert_eq!(rect.size(), vec2(201., 173.));
        p.width = 2000;
        p.height = 900;
        assert_eq!(bounds(&p, area), area);
    }
}
