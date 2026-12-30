//! Estado global, acciones y bucle principal.

use crate::browser::BrowserState;
use crate::dialogs::{self, Dialog};
use crate::fileops::{self, Conflict, WallMode};
use crate::imaging::{self, ImageInfo, SaveFormat};
use crate::jpegtran::Op;
use crate::settings::{Settings, SortKey, Theme, ViewMode};
use crate::theme;
use crate::thumbs::{Job, ThumbLoader};
use crate::viewer::ViewerState;
use eframe::egui::{self, Key, Modifiers};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const APP_NAME: &str = "RetroVisor";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub static ICON_PNG: &[u8] = include_bytes!("../assets/retrovisor.png");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Browser,
    Viewer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterOp {
    Gray,
    Negative,
    Sharpen,
    Blur,
    AutoContrast,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    // navegación del explorador
    Navigate(PathBuf),
    Back,
    Forward,
    Up,
    Home,
    Goto,
    Refresh,
    OpenSelected,
    ViewSelected,
    Slideshow,
    OpenDefault,
    Edit,
    OpenFile,
    NewFolder,
    Acquire,
    Print,
    Props,
    Exit,
    Cut,
    Copy,
    Paste,
    Delete(bool),
    Rename,
    RenameSeries,
    CopyTo,
    MoveTo,
    SelectAll,
    SelectImages,
    InvertSel,
    SelectNone,
    Description,
    ToggleToolbar,
    ToggleStatus,
    ToggleTree,
    TogglePreview,
    TogglePreviewSide,
    SetStyle(crate::settings::UiStyle),
    SetMode(ViewMode),
    SetSort(SortKey),
    ToggleSortDesc,
    ThumbSize(u32),
    FilterDlg,
    ToggleDark,
    Fullscreen,
    AddFavorite,
    OrganizeFavorites,
    Convert,
    RotateDlg,
    QuickRotate(Op),
    BatchResize,
    MozOptimize,
    Wallpaper(WallMode),
    RestoreWallpaper,
    ShowInFm,
    Terminal,
    Options,
    Integrate,
    SetDefault,
    Shortcuts,
    About,
    MozSelfTest,
    // visor
    VBrowse,
    VEscape,
    VPrev,
    VNext,
    VFirst,
    VLast,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Zoom100,
    ZoomSet(f32),
    ZoomLock,
    VSlideshow,
    Transform(Op),
    Resize,
    Crop,
    Adjust,
    ApplyFilter(FilterOp),
    Undo,
    CopyImage,
    PasteImage,
    Save,
    SaveAs(Option<SaveFormat>),
    VInfo,
    // internas
    DoDelete(Vec<PathBuf>, bool),
    DoCopyMove(Vec<PathBuf>, PathBuf, bool, Conflict),
    DoMozOptimize(Vec<PathBuf>),
    OpenViewer(Vec<PathBuf>, usize, bool),
    Discard(Box<Action>),
    ApplySettings,
    SelectPath(PathBuf),
}

pub struct Thumb {
    pub tex: Option<egui::TextureHandle>,
    pub info: ImageInfo,
}

/// Trabajo por lotes en segundo plano.
#[derive(Default)]
pub struct JobState {
    pub title: String,
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub log: Vec<String>,
    pub errors: usize,
    pub finished: bool,
    pub cancel: bool,
    pub saved_bytes: i64,
    /// cerrar el cuadro de progreso al terminar si no hubo errores
    pub auto_close: bool,
}

pub type JobHandle = Arc<Mutex<JobState>>;

pub struct App {
    pub s: Settings,
    pub mode: Mode,
    pub b: BrowserState,
    pub v: ViewerState,
    pub dialogs: Vec<Dialog>,
    pub actions: Vec<Action>,
    pub thumbs: ThumbLoader,
    pub thumb_tex: HashMap<(PathBuf, u32), Thumb>,
    pub thumb_pending: HashSet<(PathBuf, u32)>,
    pub file_clip: Option<(Vec<PathBuf>, bool)>,
    pub status: String,
    pub fullscreen: bool,
    pub dark: bool,
    pub quit: bool,
    pub start_slideshow: bool,
    pub viewer_only: bool,
    pub app_icon: Option<egui::TextureHandle>,
    last_title: String,
    applied_theme: Option<(bool, f32, crate::settings::UiStyle)>,
    started: Instant,
}

pub struct StartArgs {
    pub paths: Vec<PathBuf>,
    pub slideshow: bool,
    pub fullscreen: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, args: StartArgs) -> Self {
        let s = Settings::load();
        let ctx = cc.egui_ctx.clone();
        egui_extras_install(&ctx);
        let thumbs = ThumbLoader::new(ctx.clone());
        let mut app = App {
            b: BrowserState::new(),
            v: ViewerState::new(ctx.clone()),
            s,
            mode: Mode::Browser,
            dialogs: vec![],
            actions: vec![],
            thumbs,
            thumb_tex: HashMap::new(),
            thumb_pending: HashSet::new(),
            file_clip: None,
            status: String::new(),
            fullscreen: false,
            dark: false,
            quit: false,
            start_slideshow: args.slideshow,
            viewer_only: false,
            app_icon: None,
            last_title: String::new(),
            applied_theme: None,
            started: Instant::now(),
        };
        app.apply_theme(&ctx);
        // carpeta o imágenes iniciales
        let mut start_dir: Option<PathBuf> = None;
        let mut files: Vec<PathBuf> = vec![];
        for p in &args.paths {
            let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
            if p.is_dir() {
                start_dir.get_or_insert(p);
            } else if p.is_file() {
                files.push(p);
            }
        }
        let dir = start_dir
            .or_else(|| files.first().and_then(|f| f.parent().map(|d| d.to_path_buf())))
            .or_else(|| (!app.s.startup_folder.is_empty()).then(|| PathBuf::from(&app.s.startup_folder)).filter(|p| p.is_dir()))
            .or_else(|| (!app.s.last_folder.is_empty()).then(|| PathBuf::from(&app.s.last_folder)).filter(|p| p.is_dir()))
            .or_else(dirs::picture_dir)
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        app.navigate(&dir, true);
        if !files.is_empty() {
            let (list, idx) = if files.len() == 1 {
                let f = files[0].clone();
                app.b.select_only_path(&f);
                let list: Vec<PathBuf> = app.b.image_paths();
                let i = list.iter().position(|p| *p == f).unwrap_or(0);
                if list.is_empty() || !list.contains(&f) {
                    (vec![f], 0)
                } else {
                    (list, i)
                }
            } else {
                (files.clone(), 0)
            };
            app.viewer_only = false;
            app.actions.push(Action::OpenViewer(list, idx, args.slideshow));
            if args.fullscreen {
                app.v.want_fullscreen = true;
            }
        } else if args.slideshow {
            let list = app.b.image_paths();
            if !list.is_empty() {
                app.actions.push(Action::OpenViewer(list, 0, true));
            }
        } else if args.fullscreen {
            app.fullscreen = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
        app
    }

    pub fn effective_dark(&self, ctx: &egui::Context) -> bool {
        match self.s.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(false),
        }
    }

    pub fn apply_theme(&mut self, ctx: &egui::Context) {
        let dark = self.effective_dark(ctx);
        let key = (dark, self.s.ui_scale, self.s.style);
        if self.applied_theme != Some(key) {
            theme::apply(ctx, self.s.style, dark, self.s.ui_scale);
            self.applied_theme = Some(key);
            self.dark = dark;
        }
    }

    // ------------------------------------------------------------------ utilidades

    pub fn message(&mut self, title: &str, text: impl Into<String>) {
        self.dialogs.push(Dialog::Message { title: title.into(), text: text.into(), error: false });
    }

    pub fn error(&mut self, title: &str, text: impl Into<String>) {
        self.dialogs.push(Dialog::Message { title: title.into(), text: text.into(), error: true });
    }

    pub fn confirm(&mut self, title: &str, text: impl Into<String>, yes: Action) {
        self.dialogs.push(Dialog::Confirm { title: title.into(), text: text.into(), yes });
    }

    pub fn save_settings(&mut self) {
        self.s.last_folder = self.b.dir.to_string_lossy().to_string();
        self.s.save();
    }

    pub fn navigate(&mut self, dir: &Path, push_history: bool) {
        let gen = self.thumbs.new_generation();
        let _ = gen;
        self.thumb_pending.clear();
        match self.b.load_dir(dir, &self.s, push_history) {
            Ok(()) => {
                let d = self.b.dir.to_string_lossy().to_string();
                Settings::push_recent(&mut self.s.recent_folders, &d, 12);
                self.status.clear();
            }
            Err(e) => self.error("Error", format!("No se puede abrir la carpeta «{}»:\n{e}", dir.display())),
        }
        // liberar miniaturas de otras carpetas si hay demasiadas
        if self.thumb_tex.len() > 3000 {
            let keep: HashSet<PathBuf> = self.b.entries.iter().map(|e| e.path.clone()).collect();
            self.thumb_tex.retain(|(p, _), _| keep.contains(p));
        }
    }

    pub fn refresh(&mut self) {
        let sel = self.b.selected_paths();
        let focus = self.b.focus_path();
        let dir = self.b.dir.clone();
        // invalidar miniaturas de archivos modificados
        self.thumb_tex.retain(|(p, _), _| p.exists());
        self.thumbs.new_generation();
        self.thumb_pending.clear();
        if let Err(e) = self.b.load_dir(&dir, &self.s, false) {
            self.error("Error", e);
            let up = dir.parent().map(|p| p.to_path_buf()).or_else(dirs::home_dir).unwrap_or_default();
            self.navigate(&up, true);
            return;
        }
        self.b.restore_selection(&sel, focus.as_deref());
    }

    /// Miniatura (o None si aún no está lista); la solicita si hace falta.
    pub fn thumb(&mut self, ctx: &egui::Context, path: &Path, size: u32) -> Option<&Thumb> {
        let key = (path.to_path_buf(), size);
        if self.thumb_tex.contains_key(&key) {
            return self.thumb_tex.get(&key);
        }
        if !self.thumb_pending.contains(&key) {
            self.thumb_pending.insert(key.clone());
            self.thumbs.request(Job {
                path: path.to_path_buf(),
                size,
                gen: self.thumbs.gen(),
                autorotate: self.s.exif_autorotate,
                // las previsualizaciones grandes no se guardan en la caché de disco
                use_cache: self.s.thumb_cache && size <= 400,
            });
        }
        let _ = ctx;
        None
    }

    pub fn invalidate_thumbs(&mut self, path: &Path) {
        self.thumb_tex.retain(|(p, _), _| p != path);
        self.thumb_pending.retain(|(p, _)| p != path);
        self.b.infos.remove(path);
    }

    fn receive_thumbs(&mut self, ctx: &egui::Context) {
        let gen = self.thumbs.gen();
        let mut n = 0;
        while let Ok(d) = self.thumbs.rx.try_recv() {
            let key = (d.path.clone(), d.size);
            self.thumb_pending.remove(&key);
            if d.gen != gen {
                continue;
            }
            let tex = d.image.map(|img| {
                let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                // con mipmaps la imagen reducida en pantalla sigue nítida y sin dientes
                let opts = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
                ctx.load_texture(format!("th:{}:{}", d.path.display(), d.size), ci, opts)
            });
            if d.info.ok {
                self.b.infos.insert(d.path.clone(), d.info.clone());
            }
            self.thumb_tex.insert(key, Thumb { tex, info: d.info });
            n += 1;
            if n > 40 {
                ctx.request_repaint();
                break;
            }
        }
    }

    // ------------------------------------------------------------------ atajos de teclado

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if !self.dialogs.is_empty() {
            return;
        }
        let typing = ctx.wants_keyboard_input();
        let ctrl = Modifiers::COMMAND;
        let cs = Modifiers::COMMAND | Modifiers::SHIFT;
        let alt = Modifiers::ALT;
        let shift = Modifiers::SHIFT;
        let none = Modifiers::NONE;
        let mut out: Vec<Action> = vec![];
        let browser = self.mode == Mode::Browser;
        ctx.input_mut(|i| {
            let mut k = |m: Modifiers, key: Key, a: Action, out: &mut Vec<Action>| {
                if i.consume_key(m, key) {
                    out.push(a);
                }
            };
            if browser {
                // primero las combinaciones con más modificadores
                k(cs, Key::D, Action::ToggleDark, &mut out);
                k(cs, Key::J, Action::QuickRotate(Op::Rot270), &mut out);
                k(cs, Key::P, Action::TogglePreviewSide, &mut out);
                k(cs, Key::R, Action::RenameSeries, &mut out);
                k(cs, Key::M, Action::CopyTo, &mut out);
                k(cs, Key::A, Action::SelectImages, &mut out);
                k(cs, Key::E, Action::Description, &mut out);
                k(cs, Key::Z, Action::BatchResize, &mut out);
                k(cs, Key::O, Action::OpenDefault, &mut out);
                k(alt, Key::Enter, Action::Props, &mut out);
                k(alt, Key::ArrowLeft, Action::Back, &mut out);
                k(alt, Key::ArrowRight, Action::Forward, &mut out);
                k(alt, Key::ArrowUp, Action::Up, &mut out);
                k(alt, Key::Home, Action::Home, &mut out);
                k(alt, Key::O, Action::Options, &mut out);
                if !typing {
                    k(shift, Key::Delete, Action::Delete(true), &mut out);
                }
                k(ctrl, Key::O, Action::OpenFile, &mut out);
                k(ctrl, Key::N, Action::NewFolder, &mut out);
                k(ctrl, Key::P, Action::Print, &mut out);
                k(ctrl, Key::Q, Action::Exit, &mut out);
                if !typing {
                    k(ctrl, Key::X, Action::Cut, &mut out);
                    k(ctrl, Key::C, Action::Copy, &mut out);
                    k(ctrl, Key::V, Action::Paste, &mut out);
                    k(ctrl, Key::A, Action::SelectAll, &mut out);
                }
                k(ctrl, Key::M, Action::MoveTo, &mut out);
                k(ctrl, Key::I, Action::InvertSel, &mut out);
                k(ctrl, Key::Num1, Action::SetMode(ViewMode::Thumbs), &mut out);
                k(ctrl, Key::Num2, Action::SetMode(ViewMode::Large), &mut out);
                k(ctrl, Key::Num3, Action::SetMode(ViewMode::Small), &mut out);
                k(ctrl, Key::Num4, Action::SetMode(ViewMode::List), &mut out);
                k(ctrl, Key::Num5, Action::SetMode(ViewMode::Details), &mut out);
                k(ctrl, Key::G, Action::Goto, &mut out);
                k(ctrl, Key::L, Action::Goto, &mut out);
                k(ctrl, Key::S, Action::Slideshow, &mut out);
                k(ctrl, Key::D, Action::AddFavorite, &mut out);
                k(ctrl, Key::F, Action::Convert, &mut out);
                k(ctrl, Key::J, Action::QuickRotate(Op::Rot90), &mut out);
                k(ctrl, Key::R, Action::RotateDlg, &mut out);
                k(ctrl, Key::OpenBracket, Action::QuickRotate(Op::Rot270), &mut out);
                k(ctrl, Key::CloseBracket, Action::QuickRotate(Op::Rot90), &mut out);
                k(ctrl, Key::E, Action::Edit, &mut out);
                k(none, Key::F1, Action::Shortcuts, &mut out);
                k(none, Key::F2, Action::Rename, &mut out);
                k(none, Key::F5, Action::Refresh, &mut out);
                k(none, Key::F8, Action::TogglePreview, &mut out);
                k(none, Key::F9, Action::ToggleTree, &mut out);
                k(none, Key::F11, Action::Fullscreen, &mut out);
                if !typing {
                    k(none, Key::Delete, Action::Delete(false), &mut out);
                    k(none, Key::Backspace, Action::Up, &mut out);
                    k(none, Key::Enter, Action::OpenSelected, &mut out);
                }
                if self.fullscreen && !typing {
                    k(none, Key::Escape, Action::Fullscreen, &mut out);
                }
            } else {
                k(cs, Key::D, Action::ToggleDark, &mut out);
                k(cs, Key::S, Action::SaveAs(Some(SaveFormat::MozJpeg)), &mut out);
                k(cs, Key::V, Action::Transform(Op::FlipV), &mut out);
                k(cs, Key::J, Action::Transform(Op::Rot270), &mut out);
                k(cs, Key::A, Action::Adjust, &mut out);
                k(alt, Key::Enter, Action::Props, &mut out);
                k(ctrl, Key::H, Action::Transform(Op::FlipH), &mut out);
                k(ctrl, Key::R, Action::Resize, &mut out);
                k(ctrl, Key::X, Action::Crop, &mut out);
                k(ctrl, Key::J, Action::Transform(Op::Rot90), &mut out);
                k(ctrl, Key::Z, Action::Undo, &mut out);
                k(ctrl, Key::C, Action::CopyImage, &mut out);
                k(ctrl, Key::V, Action::PasteImage, &mut out);
                k(ctrl, Key::S, Action::SaveAs(None), &mut out);
                k(ctrl, Key::P, Action::Print, &mut out);
                k(ctrl, Key::E, Action::Edit, &mut out);
                k(ctrl, Key::W, Action::Wallpaper(WallMode::Tile), &mut out);
                k(ctrl, Key::T, Action::ToggleToolbar, &mut out);
                k(ctrl, Key::B, Action::ToggleStatus, &mut out);
                k(ctrl, Key::O, Action::Options, &mut out);
                k(ctrl, Key::Q, Action::Exit, &mut out);
                k(ctrl, Key::I, Action::Props, &mut out);
                k(ctrl, Key::L, Action::ZoomLock, &mut out);
                k(ctrl, Key::Num0, Action::ZoomFit, &mut out);
                k(ctrl, Key::Num1, Action::Zoom100, &mut out);
                k(ctrl, Key::Plus, Action::ZoomIn, &mut out);
                k(ctrl, Key::Equals, Action::ZoomIn, &mut out);
                k(ctrl, Key::Minus, Action::ZoomOut, &mut out);
                k(none, Key::Enter, Action::VBrowse, &mut out);
                k(none, Key::Escape, Action::VEscape, &mut out);
                k(none, Key::PageUp, Action::VPrev, &mut out);
                k(none, Key::Backspace, Action::VPrev, &mut out);
                k(none, Key::PageDown, Action::VNext, &mut out);
                k(none, Key::Space, Action::VNext, &mut out);
                k(none, Key::Home, Action::VFirst, &mut out);
                k(none, Key::End, Action::VLast, &mut out);
                k(none, Key::F11, Action::Fullscreen, &mut out);
                k(none, Key::F, Action::Fullscreen, &mut out);
                k(none, Key::S, Action::VSlideshow, &mut out);
                k(none, Key::I, Action::VInfo, &mut out);
                k(none, Key::F1, Action::Shortcuts, &mut out);
                k(none, Key::F2, Action::Rename, &mut out);
                k(none, Key::Delete, Action::Delete(false), &mut out);
                // teclas de carácter (+ - * / [ ])
                let mut chars = vec![];
                i.events.retain(|e| {
                    if let egui::Event::Text(t) = e {
                        if ["+", "=", "-", "*", "/", "[", "]"].contains(&t.as_str()) {
                            chars.push(t.clone());
                            return false;
                        }
                    }
                    true
                });
                for c in chars {
                    out.push(match c.as_str() {
                        "+" | "=" => Action::ZoomIn,
                        "-" => Action::ZoomOut,
                        "*" => Action::ZoomFit,
                        "/" => Action::Zoom100,
                        "[" => Action::Transform(Op::Rot270),
                        _ => Action::Transform(Op::Rot90),
                    });
                }
                // evitar que +/- generen además la acción de tecla
                i.consume_key(none, Key::Plus);
                i.consume_key(none, Key::Minus);
                i.consume_key(none, Key::Equals);
                i.consume_key(none, Key::OpenBracket);
                i.consume_key(none, Key::CloseBracket);
                i.consume_key(none, Key::Slash);
            }
        });
        self.actions.extend(out);
    }

    // ------------------------------------------------------------------ acciones

    pub fn run(&mut self, ctx: &egui::Context, a: Action) {
        // en el visor, comprobar cambios sin guardar antes de cambiar de imagen
        if self.mode == Mode::Viewer && self.v.modified {
            let leaves = matches!(
                a,
                Action::VPrev | Action::VNext | Action::VFirst | Action::VLast | Action::VBrowse | Action::VEscape | Action::Exit | Action::Delete(_) | Action::Rename
            ) || (matches!(a, Action::VEscape) && !self.fullscreen);
            let esc_fs = matches!(a, Action::VEscape) && self.fullscreen;
            if leaves && !esc_fs {
                self.dialogs.push(Dialog::SaveChanges { then: Box::new(a) });
                return;
            }
        }
        match a {
            Action::Discard(inner) => {
                self.v.modified = false;
                self.v.undo.clear();
                self.run(ctx, *inner);
            }
            Action::ApplySettings => {
                self.applied_theme = None;
                self.apply_theme(ctx);
                self.refresh();
                self.v.apply_settings(&self.s);
                self.s.save();
            }
            Action::SetStyle(st) => {
                self.s.style = st;
                self.applied_theme = None;
                self.apply_theme(ctx);
                self.s.save();
            }
            Action::ToggleDark => {
                self.s.theme = if self.dark { Theme::Light } else { Theme::Dark };
                self.applied_theme = None;
                self.apply_theme(ctx);
                self.s.save();
            }
            Action::Fullscreen => {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            Action::Exit => {
                self.quit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Action::Shortcuts => self.dialogs.push(Dialog::Shortcuts),
            Action::About => self.dialogs.push(Dialog::About),
            Action::MozSelfTest => {
                let (ok, rep) = imaging::mozjpeg_selftest();
                let log = crate::settings::data_dir().join("retrovisor.log");
                let text = format!(
                    "{}\n{rep}\nSistema: {} {}  -  RetroVisor {VERSION}\nRegistro de errores: {}",
                    if ok { "MozJPEG funciona correctamente." } else { "Se encontraron problemas:" },
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    log.display()
                );
                if ok {
                    self.message("Comprobar MozJPEG", text);
                } else {
                    self.error("Comprobar MozJPEG", text);
                }
            }
            Action::Options => self.dialogs.push(dialogs::options_dialog(&self.s)),
            Action::OpenViewer(list, idx, slideshow) => self.open_viewer(ctx, list, idx, slideshow),
            Action::DoDelete(paths, perm) => self.do_delete(&paths, perm),
            Action::DoCopyMove(paths, dest, mv, pol) => self.do_copy_move(&paths, &dest, mv, pol),
            Action::DoMozOptimize(paths) => dialogs::start_moz_job(self, paths),
            Action::Integrate => match fileops::integrate_desktop(ICON_PNG) {
                Ok(m) => self.message("Integración", m),
                Err(e) => self.error("Integración", e),
            },
            Action::SetDefault => {
                if !cfg!(windows) {
                    let _ = fileops::integrate_desktop(ICON_PNG);
                }
                match fileops::set_default_viewer() {
                    Ok(m) => self.message("Visor predeterminado", m),
                    Err(e) => self.error("Visor predeterminado", e),
                }
            }
            Action::RestoreWallpaper => {
                let (p, o) = (self.s.wallpaper_prev.clone(), self.s.wallpaper_prev_option.clone());
                match fileops::restore_wallpaper(&p, &o) {
                    Ok(()) => self.status = "Fondo de escritorio restaurado.".into(),
                    Err(e) => self.error("Fondo de escritorio", e),
                }
            }
            Action::Wallpaper(mode) => {
                let target = if self.mode == Mode::Viewer { self.v.current_path() } else { self.b.focus_image() };
                if let Some(p) = target {
                    match fileops::set_wallpaper(&p, mode) {
                        Ok((prev, opt)) => {
                            if !prev.is_empty() && !prev.contains("retrovisor") {
                                self.s.wallpaper_prev = prev;
                                self.s.wallpaper_prev_option = opt;
                                self.s.save();
                            }
                            self.status = "Fondo de escritorio cambiado.".into();
                        }
                        Err(e) => self.error("Fondo de escritorio", e),
                    }
                } else {
                    self.message("Fondo de escritorio", "Seleccione primero una imagen.");
                }
            }
            a if self.mode == Mode::Viewer => crate::viewer::run_action(self, ctx, a),
            a => crate::browser::run_action(self, ctx, a),
        }
    }

    pub fn open_viewer(&mut self, ctx: &egui::Context, list: Vec<PathBuf>, idx: usize, slideshow: bool) {
        if list.is_empty() {
            return;
        }
        self.mode = Mode::Viewer;
        self.v.open(ctx, &self.s, list, idx);
        if slideshow || self.start_slideshow {
            self.start_slideshow = false;
            self.v.start_slideshow(&self.s);
            if self.s.slide_fullscreen && !self.fullscreen {
                self.fullscreen = true;
                self.v.fs_from_slideshow = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
            }
        } else if (self.s.viewer_fullscreen || self.v.want_fullscreen) && !self.fullscreen {
            self.v.want_fullscreen = false;
            self.fullscreen = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
    }

    pub fn close_viewer(&mut self, ctx: &egui::Context) {
        let last = self.v.current_path();
        self.v.stop_slideshow();
        self.v.close();
        self.mode = Mode::Browser;
        if self.fullscreen {
            self.fullscreen = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        // volver al explorador: refrescar por si hubo cambios y seleccionar la última imagen
        if let Some(p) = last {
            if p.parent() != Some(self.b.dir.as_path()) {
                if let Some(d) = p.parent() {
                    self.navigate(&d.to_path_buf(), true);
                }
            } else {
                self.refresh();
            }
            self.b.select_only_path(&p);
            self.b.scroll_to_focus = true;
        } else {
            self.refresh();
        }
    }

    pub fn do_delete(&mut self, paths: &[PathBuf], perm: bool) {
        let r = if perm || !self.s.use_trash {
            fileops::delete_permanent(paths)
        } else {
            fileops::trash(paths).or_else(|e| Err(format!("No se pudo mover a la papelera: {e}")))
        };
        for p in paths {
            self.invalidate_thumbs(p);
        }
        // eliminar también sus descripciones
        if let Some(dir) = paths.first().and_then(|p| p.parent()) {
            let mut d = fileops::read_descriptions(dir);
            let before = d.len();
            for p in paths {
                d.remove(&fileops::file_name(p));
            }
            if d.len() != before {
                let _ = fileops::write_descriptions(dir, &d);
            }
        }
        if let Err(e) = r {
            self.error("Eliminar", e);
        }
        if self.mode == Mode::Viewer {
            self.v.remove_paths(paths);
            if self.v.list.is_empty() {
                let ctx = self.v.ctx.clone();
                self.close_viewer(&ctx);
            }
        } else {
            let idx = self.b.focus.unwrap_or(0);
            self.refresh();
            self.b.select_index_clamped(idx);
        }
    }

    pub fn do_copy_move(&mut self, paths: &[PathBuf], dest: &Path, mv: bool, pol: Conflict) {
        match fileops::copy_or_move(paths, dest, mv, pol) {
            Ok(out) => {
                let verb = if mv { "movido" } else { "copiado" };
                self.status = format!("{} elemento(s) {verb}(s) a {}", out.len(), dest.display());
                // las descripciones viajan con los archivos
                if let Some(src) = paths.first().and_then(|p| p.parent()) {
                    let sd = fileops::read_descriptions(src);
                    if !sd.is_empty() && src != dest {
                        let mut dd = fileops::read_descriptions(dest);
                        let mut sd2 = sd.clone();
                        for (p, o) in paths.iter().zip(out.iter()) {
                            if let Some(t) = sd.get(&fileops::file_name(p)) {
                                dd.insert(fileops::file_name(o), t.clone());
                                if mv {
                                    sd2.remove(&fileops::file_name(p));
                                }
                            }
                        }
                        let _ = fileops::write_descriptions(dest, &dd);
                        if mv {
                            let _ = fileops::write_descriptions(src, &sd2);
                        }
                    }
                }
                let d = dest.to_string_lossy().to_string();
                Settings::push_recent(&mut self.s.recent_copy_dirs, &d, 10);
            }
            Err(e) => self.error(if mv { "Mover" } else { "Copiar" }, e),
        }
        if mv {
            for p in paths {
                self.invalidate_thumbs(p);
            }
        }
        if self.mode == Mode::Viewer && mv {
            self.v.remove_paths(paths);
            if self.v.list.is_empty() {
                let ctx = self.v.ctx.clone();
                self.close_viewer(&ctx);
            }
        } else {
            self.refresh();
        }
    }

    /// Copiar o mover pidiendo qué hacer si hay conflictos.
    pub fn copy_move(&mut self, paths: Vec<PathBuf>, dest: PathBuf, mv: bool) {
        if paths.is_empty() {
            return;
        }
        let c = fileops::conflicts(&paths, &dest);
        let c: Vec<PathBuf> = c.into_iter().filter(|d| !paths.contains(d)).collect();
        if c.is_empty() {
            self.actions.push(Action::DoCopyMove(paths, dest, mv, Conflict::Rename));
        } else {
            self.dialogs.push(Dialog::Conflict { paths, dest, mv, existing: c });
        }
    }

    pub fn start_job(&mut self, title: &str, f: impl FnOnce(JobHandle) + Send + 'static) {
        let h: JobHandle = Arc::new(Mutex::new(JobState { title: title.into(), ..Default::default() }));
        let h2 = h.clone();
        let ctx = self.v.ctx.clone();
        std::thread::spawn(move || {
            let h3 = h2.clone();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(h2)));
            let mut s = h3.lock().unwrap();
            if r.is_err() {
                s.log.push("Error interno durante el proceso.".into());
                s.errors += 1;
            }
            s.finished = true;
            ctx.request_repaint();
        });
        self.dialogs.push(Dialog::Progress(h));
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let t = match self.mode {
            Mode::Browser => format!("{} - {APP_NAME}", self.b.dir.display()),
            Mode::Viewer => {
                let name = self.v.current_path().map(|p| fileops::file_name(&p)).unwrap_or_else(|| "Sin título".into());
                let m = if self.v.modified { " *" } else { "" };
                format!("{name}{m} - {APP_NAME}")
            }
        };
        if t != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.clone()));
            self.last_title = t;
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if dropped.is_empty() {
            return;
        }
        let first = dropped[0].clone();
        if first.is_dir() {
            if self.mode == Mode::Viewer {
                self.close_viewer(ctx);
            }
            self.navigate(&first, true);
            return;
        }
        let imgs: Vec<PathBuf> = dropped.into_iter().filter(|p| imaging::is_image(p)).collect();
        if imgs.is_empty() {
            return;
        }
        if imgs.len() == 1 {
            if let Some(d) = imgs[0].parent() {
                if self.mode == Mode::Browser || d != self.b.dir {
                    self.navigate(&d.to_path_buf(), true);
                }
            }
            self.b.select_only_path(&imgs[0]);
            let list = self.b.image_paths();
            let idx = list.iter().position(|p| *p == imgs[0]).unwrap_or(0);
            self.actions.push(Action::OpenViewer(if list.is_empty() { imgs } else { list }, idx, false));
        } else {
            self.actions.push(Action::OpenViewer(imgs, 0, false));
        }
    }
}

fn egui_extras_install(ctx: &egui::Context) {
    // las tipografías las instala theme::apply según el estilo
    ctx.options_mut(|o| {
        o.zoom_with_keyboard = false;
    });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.s.theme == Theme::System || self.applied_theme.is_none() {
            self.apply_theme(ctx);
        }
        if self.app_icon.is_none() {
            if let Ok(img) = image::load_from_memory(ICON_PNG) {
                let img = img.thumbnail(64, 64).to_rgba8();
                let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                self.app_icon = Some(ctx.load_texture("app-icon", ci, egui::TextureOptions::LINEAR));
            }
        }
        self.receive_thumbs(ctx);
        self.v.poll(ctx, &self.s);
        self.handle_dropped_files(ctx);
        self.shortcuts(ctx);

        // cierre de ventana con cambios sin guardar
        if ctx.input(|i| i.viewport().close_requested()) && self.mode == Mode::Viewer && self.v.modified && !self.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.dialogs.push(Dialog::SaveChanges { then: Box::new(Action::Exit) });
        }

        match self.mode {
            Mode::Browser => crate::browser::ui(self, ctx),
            Mode::Viewer => crate::viewer::ui(self, ctx),
        }
        dialogs::show(self, ctx);

        // ejecutar las acciones acumuladas
        let mut guard = 0;
        while !self.actions.is_empty() && guard < 50 {
            let a = self.actions.remove(0);
            self.run(ctx, a);
            guard += 1;
        }
        self.update_title(ctx);

        // vigilar cambios en la carpeta (cada 2 s)
        if self.mode == Mode::Browser && self.dialogs.is_empty() && self.b.dir_changed_on_disk() {
            self.refresh();
        }
        if self.mode == Mode::Browser {
            ctx.request_repaint_after(Duration::from_secs(2));
        }
        let _ = self.started;
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_settings();
    }
}
