use crate::{
    config::{self, Config, Kind, Position},
    editor::{Action, Editor},
    icon, launcher,
    native::{self, Monitor},
    theme::{self, Theme},
};
use eframe::egui::{
    self, Button, Context, Rect, RichText, Sense, ViewportCommand, WindowLevel, pos2, vec2,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    collections::HashMap,
    path::Path,
    time::{Duration, Instant},
};

fn size(p: &Position) -> egui::Vec2 {
    vec2(p.width.max(52) as f32, p.height.max(48) as f32)
}

/// Physical rectangle for a saved position, kept inside one work area.
/// Positions are saved in points of the monitor that contains the bar.
fn placement(p: &Position, monitors: &[Monitor]) -> Option<Rect> {
    let saved = Rect::from_min_size(pos2(p.x as f32, p.y as f32), size(p));
    let distance = |m: &Monitor| (m.bounds / m.scale).distance_sq_to_pos(saved.center());
    let monitor = monitors
        .iter()
        .find(|m| Some(&m.name) == p.monitor.as_ref() && distance(m) == 0.)
        .or_else(|| {
            monitors
                .iter()
                .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        })?;
    let area = monitor.work / monitor.scale;
    let size = saved.size().min(area.size());
    let min = saved.min.clamp(area.min, area.max - size);
    Some(Rect::from_min_size(min, size) * monitor.scale)
}

/// Adds the supported files and returns the names of the rejected ones.
fn add_files<'a>(config: &mut Config, paths: impl Iterator<Item = &'a Path>) -> Vec<String> {
    let mut rejected = Vec::new();
    for path in paths {
        let mut item = config.new_item();
        if item.set_file(path).is_ok() {
            config.items.push(item);
        } else {
            let name = path.file_name().unwrap_or(path.as_os_str());
            rejected.push(name.to_string_lossy().into_owned());
        }
    }
    rejected
}

pub fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_icon(native::icon5())
        .with_decorations(false)
        .with_drag_and_drop(true)
        .with_resizable(!config.position.locked)
        .with_min_inner_size([52., 48.])
        .with_transparent(true)
        .with_inner_size(size(&config.position));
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
            native::install_tray(hwnd);
            if let Some(rect) = placement(&config.position, &native::monitors()) {
                native::place(hwnd, rect);
            }
            apply_theme(&cc.egui_ctx, &config);
            Ok(Box::new(Bar {
                config,
                hwnd,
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

struct Bar {
    config: Config,
    hwnd: isize,
    editor: Option<Editor>,
    icons: HashMap<icon::Key, Option<egui::TextureHandle>>,
    notice: Option<(String, Instant)>,
    drag: Option<usize>,
    errors: (
        std::sync::mpsc::Sender<String>,
        std::sync::mpsc::Receiver<String>,
    ),
}

/// Both system modes get the same style, so Windows cannot change the colors.
fn apply_theme(ctx: &Context, config: &Config) {
    let theme = Theme::new(&config.appearance);
    ctx.all_styles_mut(|style| theme.style(style));
}

/// What the user pressed on the bar during one frame.
#[derive(Default)]
struct Clicks {
    menu: bool,
    launch: Option<usize>,
    context: Option<usize>,
    drop_target: Option<usize>,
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
            next.save_changes(config::path(), &self.config)
                .map_err(|e| format!("No se pudo guardar: {e}"))?;
        }
        if next.position != self.config.position || !save {
            if let Some(rect) = placement(&next.position, &native::monitors()) {
                native::place_after_frame(self.hwnd, rect);
            }
            ctx.send_viewport_cmd(ViewportCommand::Resizable(!next.position.locked));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(
                if next.position.always_on_top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                },
            ));
        }
        if !save {
            self.icons.clear();
        }
        self.icons
            .retain(|key, _| next.items.iter().any(|item| icon::Key::new(item) == *key));
        self.config = next;
        apply_theme(ctx, &self.config);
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
        let rotate = if pos.is_vertical() {
            "Cambiar a barra horizontal"
        } else {
            "Cambiar a barra vertical"
        };
        let top = if pos.always_on_top {
            "Dejar de estar siempre encima"
        } else {
            "Siempre encima"
        };
        let tray = native::tray_ready();
        let startup = native::starts_with_windows();
        let choice = native::menu(
            self.hwnd,
            &[
                "Añadir acceso…",
                "Configuración…",
                "",
                "Restablecer tamaño y posición",
                rotate,
                lock,
                top,
                if startup {
                    "No iniciar con Windows"
                } else {
                    "Iniciar con Windows"
                },
                "",
                "Recargar config.json",
                "Abrir config.json",
                "",
                if tray {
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
                pos.monitor = None;
                pos.locked = false;
                self.commit(ctx, next);
            }
            5 => {
                pos.rotate();
                self.commit(ctx, next);
            }
            6 => {
                pos.locked = !pos.locked;
                self.commit(ctx, next);
            }
            7 => {
                pos.always_on_top = !pos.always_on_top;
                self.commit(ctx, next);
            }
            8 => {
                if let Err(e) = native::set_start_with_windows(!startup) {
                    self.notify(ctx, e);
                }
            }
            10 => {
                let result = Config::load_or_create_default(config::path())
                    .map_err(|e| e.to_string())
                    .and_then(|c| self.apply(ctx, c, false));
                if let Err(e) = result {
                    self.notify(ctx, e);
                }
            }
            11 => {
                if let Err(e) = native::open_config() {
                    self.notify(ctx, e);
                }
            }
            13 if tray => native::hide(self.hwnd),
            14 => ctx.send_viewport_cmd(ViewportCommand::Close),
            _ => {}
        }
        ctx.request_repaint();
    }

    fn item_buttons(&mut self, ui: &mut egui::Ui, vertical: bool, clicks: &mut Clicks) {
        let ctx = ui.ctx().clone();
        let theme = Theme::new(&self.config.appearance);
        let font_size = self.config.appearance.font_size;
        let compact = vertical || ui.available_width() < 460.;
        for (n, item) in self
            .config
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.enabled)
        {
            let icon = self
                .icons
                .entry(icon::Key::new(item))
                .or_insert_with_key(|key| {
                    key.load()
                        .map(|image| ctx.load_texture(&item.path, image, Default::default()))
                });
            let kind = match item.kind {
                Kind::Program => "Programa",
                Kind::Bat => "Script .bat / .cmd",
            };
            let response = theme
                .item_button(ui, &item.name, icon.as_ref(), font_size, compact)
                .on_hover_text(format!("{} · {kind}\n{}", item.name, item.path));
            if response.clicked() {
                clicks.launch = Some(n);
            }
            if response.secondary_clicked() {
                clicks.context = Some(n);
            }
            if response.drag_started() {
                self.drag = Some(n);
            }
            if self.drag.is_some() && response.contains_pointer() {
                clicks.drop_target = Some(n);
                ui.painter().rect_stroke(
                    response.rect,
                    4.,
                    (2., theme.accent),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }

    fn finish_reorder(&mut self, ctx: &Context, target: Option<usize>) {
        if ctx.input(|i| i.pointer.any_released())
            && let (Some(from), Some(to)) = (self.drag.take(), target)
            && from != to
            && from < self.config.items.len()
        {
            let mut next = self.config.clone();
            let item = next.items.remove(from);
            next.items.insert(to, item);
            self.commit(ctx, next);
        }
    }

    fn launch(&mut self, ctx: &Context, n: usize) {
        let item = self.config.items[n].clone();
        let errors = self.errors.0.clone();
        let wake = ctx.clone();
        if let Err(e) = std::thread::Builder::new().spawn(move || {
            if let Err(message) = launcher::launch_item(&item) {
                let _ = errors.send(message);
                wake.request_repaint();
            }
        }) {
            self.notify(ctx, e.to_string());
        }
    }

    fn item_menu(&mut self, ctx: &Context, n: usize) {
        match native::menu(
            self.hwnd,
            &["Editar…", "Desactivar", "Eliminar…", "Añadir acceso…"],
        ) {
            1 => self.editor = Some(Editor::new(&self.config, n)),
            2 => {
                let mut next = self.config.clone();
                next.items[n].enabled = false;
                self.commit(ctx, next);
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

    /// Saves the geometry once Windows reports the end of a move or resize.
    fn save_geometry(&mut self, ctx: &Context) {
        let Some((r, monitor)) = native::geometry(self.hwnd) else {
            return;
        };
        let mut next = self.config.clone();
        next.position.x = r.left().round() as i32;
        next.position.y = r.top().round() as i32;
        next.position.width = r.width().round() as u32;
        next.position.height = r.height().round() as u32;
        next.position.monitor = monitor;
        if next.position != self.config.position {
            match next.save_changes(config::path(), &self.config) {
                Ok(()) => self.config = next,
                Err(e) => self.notify(ctx, format!("No se pudo guardar: {e}")),
            }
        }
    }

    fn background(&self, ui: &egui::Ui, rect: Rect) {
        let theme = Theme::new(&self.config.appearance);
        let opacity = self.config.appearance.opacity.clamp(0.15, 1.);
        ui.painter().rect(
            rect,
            12.,
            theme.bg.gamma_multiply(opacity),
            (1., theme.border),
            egui::StrokeKind::Inside,
        );
    }

    fn start_button(ui: &mut egui::Ui) -> bool {
        let logo = theme::logo(ui.ctx());
        let size = vec2(theme::BUTTON, theme::BUTTON);
        let (rect, start) = ui.allocate_exact_size(size, Sense::click());
        let side = if start.hovered() || start.has_focus() {
            34.
        } else {
            30.
        };
        logo.paint_at(ui, Rect::from_center_size(rect.center(), vec2(side, side)));
        start.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Inicio"));
        let start = start.on_hover_text("Inicio · Configuración y posición");
        start.clicked() || start.secondary_clicked()
    }

    /// Six dots to move the bar.
    fn grip(ui: &mut egui::Ui, theme: &Theme, vertical: bool) {
        let turn = |x: f32, y: f32| if vertical { vec2(y, x) } else { vec2(x, y) };
        let (rect, grip) = ui.allocate_exact_size(turn(16., theme::BUTTON), Sense::drag());
        let grip = grip
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text("Arrastra para mover");
        let color = if grip.hovered() {
            theme.accent
        } else {
            theme.muted
        };
        for x in [-2.5, 2.5] {
            for y in [-5., 0., 5.] {
                ui.painter()
                    .circle_filled(rect.center() + turn(x, y), 1.4, color);
            }
        }
        if grip.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }

    fn divider(ui: &mut egui::Ui, theme: &Theme, vertical: bool) {
        let turn = |x: f32, y: f32| if vertical { vec2(y, x) } else { vec2(x, y) };
        let (rect, _) = ui.allocate_exact_size(turn(5., 24.), Sense::hover());
        let half = turn(0., 12.);
        ui.painter().line_segment(
            [rect.center() - half, rect.center() + half],
            (1., theme.border),
        );
    }

    /// Shows the notice without hiding the items. The horizontal bar calls this
    /// from right to left, so the close button comes first.
    fn notice(&mut self, ui: &mut egui::Ui, theme: &Theme, vertical: bool) {
        let Some((msg, until)) = &self.notice else {
            return;
        };
        if Instant::now() >= *until {
            self.notice = None;
            return;
        }
        let width = ui.available_width();
        let dismissed = if vertical || width < 300. {
            let mark = RichText::new("!").color(theme.danger).size(16.);
            let button = Button::new(mark)
                .fill(theme.danger_fill())
                .min_size(vec2(28., 28.));
            ui.add(button).on_hover_text(msg).clicked()
        } else {
            egui::Frame::new()
                .fill(theme.danger_fill())
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin {
                    left: 10,
                    right: 4,
                    top: 4,
                    bottom: 4,
                })
                .show(ui, |ui| {
                    ui.set_max_width(width * 0.45);
                    let close = theme.close_button(ui, "Cerrar aviso").clicked();
                    ui.add(egui::Label::new(RichText::new(msg).color(theme.fg)).truncate())
                        .on_hover_text(msg);
                    close
                })
                .inner
        };
        if dismissed {
            self.notice = None;
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui, rect: Rect, vertical: bool, clicks: &mut Clicks) {
        let theme = Theme::new(&self.config.appearance);
        clicks.menu = Self::start_button(ui);
        if !self.config.position.locked {
            Self::grip(ui, &theme, vertical);
        }
        Self::divider(ui, &theme, vertical);
        if vertical {
            self.notice(ui, &theme, true);
            // The surrounding layout is a column: one item per row at any width.
            self.item_buttons(ui, true, clicks);
            return;
        }
        let layout = *ui.layout();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            self.notice(ui, &theme, false);
            ui.with_layout(layout, |ui| {
                if rect.height() >= 84. {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| self.item_buttons(ui, false, clicks));
                        });
                } else {
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        ui.with_layout(layout, |ui| {
                            self.item_buttons(ui, rect.width() < 580., clicks)
                        });
                    });
                }
            });
        });
    }

    fn contents(&mut self, ui: &mut egui::Ui, rect: Rect) -> Clicks {
        let vertical = rect.width() < config::VERTICAL_BELOW as f32;
        let layout = if vertical {
            egui::Layout::top_down(egui::Align::Center)
        } else {
            egui::Layout::left_to_right(egui::Align::Center)
        };
        let mut clicks = Clicks::default();
        // Centers one row of buttons in the usual height of 52 points.
        let margin = vec2(8., ((rect.height() - theme::BUTTON) / 2.).clamp(4., 8.));
        let builder = egui::UiBuilder::new()
            .max_rect(rect.shrink2(margin))
            .layout(layout);
        ui.scope_builder(builder, |ui| {
            if self.editor.is_some() {
                ui.disable();
            }
            ui.spacing_mut().item_spacing = vec2(4., 4.);
            if vertical {
                egui::ScrollArea::vertical()
                    .min_scrolled_height(26.)
                    .show(ui, |ui| {
                        ui.with_layout(layout, |ui| self.controls(ui, rect, true, &mut clicks));
                    });
            } else {
                self.controls(ui, rect, false, &mut clicks);
            }
        });
        clicks
    }

    fn accept_dropped_files(&mut self, ctx: &Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        if files.is_empty() {
            return;
        }
        let mut next = self.config.clone();
        let rejected = add_files(&mut next, files.iter().map(|file| file.path()));
        let mut messages = Vec::new();
        if next != self.config
            && let Err(e) = self.apply(ctx, next, true)
        {
            messages.push(e);
        }
        if !rejected.is_empty() {
            messages.push(format!(
                "Solo se admiten .exe, .bat y .cmd. Sin añadir: {}",
                rejected.join(", ")
            ));
        }
        if !messages.is_empty() {
            self.notify(ctx, messages.join(" · "));
        }
    }

    fn show_editor(&mut self, ctx: &Context) {
        let Some(mut editor) = self.editor.take() else {
            return;
        };
        match editor.show(ctx) {
            Action::Cancel => ctx.request_repaint(),
            Action::Save => {
                let base = config::path().parent().unwrap_or(Path::new(""));
                let saved = icon::import(&mut editor.draft, base)
                    .and_then(|()| self.apply(ctx, editor.draft.clone(), true));
                if let Err(e) = saved {
                    editor.error = e;
                    self.editor = Some(editor);
                    ctx.request_repaint();
                }
            }
            Action::Open => self.editor = Some(editor),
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
        let rect = ui.available_rect_before_wrap();
        let editing = self.editor.is_some();
        let unlocked = !self.config.position.locked;
        self.background(ui, rect);
        native::allow_resize(unlocked && !editing);
        if native::geometry_changed() && unlocked {
            self.save_geometry(&ctx);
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
        let clicks = self.contents(ui, rect);
        self.finish_reorder(&ctx, clicks.drop_target);
        if let Some(n) = clicks.launch {
            self.launch(&ctx, n);
        }
        if let Some(n) = clicks.context {
            self.item_menu(&ctx, n);
        }
        if !editing {
            let background_menu = clicks.context.is_none()
                && self.editor.is_none()
                && ctx.input(|i| i.pointer.secondary_clicked());
            if clicks.menu || background_menu {
                self.start(&ctx);
            }
            self.accept_dropped_files(&ctx);
        }
        self.show_editor(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_config() -> Config {
        serde_json::from_str(include_str!("default.json")).unwrap()
    }

    fn monitor(name: &str, min: egui::Pos2, max: egui::Pos2, scale: f32) -> Monitor {
        let bounds = Rect::from_min_max(min, max);
        // Leave room for a 40 point taskbar at the bottom.
        let work = Rect::from_min_max(min, max - vec2(0., 40. * scale));
        Monitor {
            name: name.into(),
            bounds,
            work,
            scale,
        }
    }

    #[test]
    fn free_size_and_position_stay_visible_on_startup() {
        let monitors = [monitor("A", pos2(10., 20.), pos2(1010., 760.), 1.)];
        let mut p = default_config().position;
        p.x = -100;
        p.y = 900;
        p.width = 201;
        p.height = 173;
        let rect = placement(&p, &monitors).unwrap();
        assert_eq!(rect.min, pos2(10., 547.));
        assert_eq!(rect.size(), vec2(201., 173.));
        p.width = 2000;
        p.height = 900;
        assert_eq!(placement(&p, &monitors), Some(monitors[0].work));
        assert_eq!(placement(&p, &[]), None);
    }

    #[test]
    fn keeps_the_saved_monitor_and_falls_back_to_the_nearest() {
        // In points, B spans 1280..2560 and overlaps A, which spans 0..1920.
        let monitors = [
            monitor("A", pos2(0., 0.), pos2(1920., 1080.), 1.),
            monitor("B", pos2(1920., 0.), pos2(3840., 1080.), 1.5),
        ];
        let mut p = default_config().position;
        p.x = 1400;
        let expected = |x, y, scale| Rect::from_min_size(pos2(x, y), vec2(360., 52.) * scale);
        assert_eq!(placement(&p, &monitors), Some(expected(1400., 100., 1.)));
        p.monitor = Some("B".into());
        assert_eq!(placement(&p, &monitors), Some(expected(2100., 150., 1.5)));
        // B is disconnected.
        assert_eq!(
            placement(&p, &monitors[..1]),
            Some(expected(1400., 100., 1.))
        );
        // A manual edit may leave the old name next to new coordinates.
        p.x = 100;
        assert_eq!(placement(&p, &monitors), Some(expected(100., 100., 1.)));
        // Negative coordinates belong to a monitor on the left.
        let left = [
            monitor("A", pos2(0., 0.), pos2(1920., 1080.), 1.),
            monitor("C", pos2(-1920., 0.), pos2(0., 1080.), 1.),
        ];
        p.x = -1000;
        assert_eq!(placement(&p, &left), Some(expected(-1000., 100., 1.)));
    }

    fn test_bar(config: Config) -> Bar {
        Bar {
            config,
            hwnd: 0,
            editor: None,
            icons: Default::default(),
            notice: None,
            drag: None,
            errors: std::sync::mpsc::channel(),
        }
    }

    #[test]
    fn vertical_bar_stacks_one_item_per_row() {
        let mut config = default_config();
        for (item, name) in config.items.iter_mut().zip(["X", "Y", "Z"]) {
            // Without an icon the initial is painted, which the test can locate.
            item.kind = Kind::Program;
            item.path = r"C:\no existe\a.exe".into();
            item.name = name.into();
        }
        let mut bar = test_bar(config);
        for width in [52., 84., 120., 159.] {
            let texts = painted(&mut bar, vec2(width, 400.));
            let rect = |name| texts.iter().find(|(t, _)| t == name).unwrap().1;
            for (above, below) in [("X", "Y"), ("Y", "Z")] {
                let (above, below) = (rect(above), rect(below));
                assert!(below.top() > above.bottom(), "{width}: {texts:?}");
                assert!((below.center().x - above.center().x).abs() < 2.);
                assert!((above.center().x - width / 2.).abs() < 3., "{width}");
            }
        }
    }

    /// Texts painted by one frame of the bar, without opening a window.
    fn painted(bar: &mut Bar, size: egui::Vec2) -> Vec<(String, Rect)> {
        let rect = Rect::from_min_size(pos2(0., 0.), size);
        let input = egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        };
        let ctx = Context::default();
        let mut texts = Vec::new();
        // The first frame only measures some layouts.
        for _ in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                bar.contents(ui, rect);
            });
            output.textures_delta.clear();
            texts = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) if s.clip_rect.intersects(t.visual_bounding_rect()) => {
                        Some((t.galley.text().to_owned(), t.visual_bounding_rect()))
                    }
                    _ => None,
                })
                .collect();
        }
        texts
    }

    #[test]
    fn notice_is_shown_next_to_the_items_and_expires() {
        let mut config = default_config();
        for item in &mut config.items {
            item.path = r"C:\no existe\a.exe".into();
        }
        let mut bar = test_bar(config);
        let message = "Archivo no encontrado: una ruta bastante larga para la barra";
        for (size, notice, item) in [
            (vec2(640., 52.), message, "B"),
            (vec2(640., 120.), message, "B"),
            (vec2(1200., 120.), message, "Bloc de notas"),
            (vec2(360., 52.), "!", "B"),
            (vec2(60., 400.), "!", "B"),
        ] {
            bar.notice = Some((message.into(), Instant::now() + Duration::from_secs(60)));
            let texts = painted(&mut bar, size);
            assert!(texts.iter().any(|(t, _)| t == notice), "{size:?} {texts:?}");
            assert!(
                texts.iter().any(|(t, _)| t.starts_with(item)),
                "{size:?} {texts:?}"
            );
        }
        bar.notice = Some((message.into(), Instant::now()));
        let texts = painted(&mut bar, vec2(640., 52.));
        assert!(!texts.iter().any(|(t, _)| t == message));
        assert!(bar.notice.is_none());
    }

    #[test]
    fn dropped_files_keep_valid_and_report_rejected() {
        let mut config = default_config();
        let before = config.items.len();
        let paths = [r"C:\a\uno.exe", r"C:\a\foto.png", r"C:\a\dos.CMD"];
        let rejected = add_files(&mut config, paths.iter().map(Path::new));
        assert_eq!(rejected, ["foto.png"]);
        let added = &config.items[before..];
        assert_eq!(added.len(), 2);
        assert_eq!((&*added[0].name, &*added[1].name), ("uno", "dos"));
        assert_ne!(added[0].id, added[1].id);
    }
}
