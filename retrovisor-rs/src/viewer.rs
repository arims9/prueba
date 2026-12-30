//! Visor de imágenes a pantalla completa o en ventana.

use crate::app::{Action, App, FilterOp, Mode};
use crate::dialogs::{self, Dialog};
use crate::edit;
use crate::fileops::{self, WallMode};
use crate::imaging::{self, ImageInfo, Loaded, SaveFormat};
use crate::jpegtran::Op;
use crate::settings::{FitMode, Settings};
use crate::theme::{self, Icon};
use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::{self, Color32, Key, Pos2, Rect, Sense, Stroke, Vec2};
use image::{DynamicImage, GenericImageView, RgbaImage};
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const ZOOM_STEPS: &[f32] = &[
    0.02, 0.03, 0.05, 0.0625, 0.0833, 0.1, 0.125, 0.1667, 0.2, 0.25, 0.3333, 0.5, 0.6667, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0,
    12.0, 16.0, 20.0, 24.0, 32.0,
];

pub struct Current {
    pub path: Option<PathBuf>,
    pub image: DynamicImage,
    pub frames: Vec<(RgbaImage, u32)>,
    pub info: ImageInfo,
    pub file_size: u64,
    pub exif: Option<Vec<u8>>,
    pub icc: Option<Vec<u8>>,
    pub mtime: Option<SystemTime>,
    pub load_ms: u128,
}

struct Tile {
    px: Rect, // en píxeles de imagen
    tex: egui::TextureHandle,
}

enum LoadMsg {
    Done(PathBuf, Result<Loaded, String>),
}

pub struct ViewerState {
    pub ctx: egui::Context,
    pub list: Vec<PathBuf>,
    pub index: usize,
    pub cur: Option<Current>,
    tiles: Vec<Tile>,
    frame_tex: Vec<(egui::TextureHandle, u32)>,
    frame_idx: usize,
    next_frame: Instant,
    pub zoom: f32,
    pub auto_fit: bool,
    pub fit: FitMode,
    pub zoom_lock: bool,
    pan: Vec2,
    pub modified: bool,
    pub undo: Vec<(DynamicImage, Vec<(RgbaImage, u32)>)>,
    pub selection: Option<Rect>,
    sel_start: Option<Pos2>,
    pub slideshow: bool,
    next_slide: Instant,
    order: Vec<usize>,
    order_pos: usize,
    pub show_info: bool,
    req_tx: Sender<(PathBuf, bool)>,
    res_rx: Receiver<LoadMsg>,
    cache: HashMap<PathBuf, Loaded>,
    pending: HashSet<PathBuf>,
    pub waiting: Option<PathBuf>,
    pub error: Option<String>,
    pub want_fullscreen: bool,
    pub fs_from_slideshow: bool,
    canvas: Rect,
    smooth: bool,
    bg: Color32,
    wrap: bool,
    preload: bool,
    message: Option<(String, Instant)>,
    cursor_hidden_at: Instant,
    last_mouse: Pos2,
}

impl ViewerState {
    pub fn new(ctx: egui::Context) -> Self {
        let (req_tx, req_rx) = unbounded::<(PathBuf, bool)>();
        let (res_tx, res_rx) = unbounded::<LoadMsg>();
        for _ in 0..2 {
            let rx = req_rx.clone();
            let tx = res_tx.clone();
            let c = ctx.clone();
            std::thread::Builder::new()
                .name("carga".into())
                .spawn(move || {
                    while let Ok((p, auto)) = rx.recv() {
                        let r = std::panic::catch_unwind(|| imaging::load_image(&p, auto)).unwrap_or_else(|_| Err("Error al decodificar la imagen".into()));
                        if tx.send(LoadMsg::Done(p, r)).is_err() {
                            return;
                        }
                        c.request_repaint();
                    }
                })
                .ok();
        }
        ViewerState {
            ctx,
            list: vec![],
            index: 0,
            cur: None,
            tiles: vec![],
            frame_tex: vec![],
            frame_idx: 0,
            next_frame: Instant::now(),
            zoom: 1.0,
            auto_fit: true,
            fit: FitMode::Shrink,
            zoom_lock: false,
            pan: Vec2::ZERO,
            modified: false,
            undo: vec![],
            selection: None,
            sel_start: None,
            slideshow: false,
            next_slide: Instant::now(),
            order: vec![],
            order_pos: 0,
            show_info: false,
            req_tx,
            res_rx,
            cache: HashMap::new(),
            pending: HashSet::new(),
            waiting: None,
            error: None,
            want_fullscreen: false,
            fs_from_slideshow: false,
            canvas: Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0)),
            smooth: true,
            bg: Color32::BLACK,
            wrap: true,
            preload: true,
            message: None,
            cursor_hidden_at: Instant::now(),
            last_mouse: Pos2::ZERO,
        }
    }

    pub fn apply_settings(&mut self, s: &Settings) {
        let smooth_changed = self.smooth != s.smooth;
        self.smooth = s.smooth;
        self.bg = Color32::from_rgb(s.bg_color[0], s.bg_color[1], s.bg_color[2]);
        self.wrap = s.wrap;
        self.preload = s.preload;
        self.fit = s.fit;
        self.zoom_lock = s.zoom_lock;
        self.show_info = s.fs_show_info && self.show_info;
        if smooth_changed {
            self.rebuild_textures();
        }
    }

    pub fn open(&mut self, ctx: &egui::Context, s: &Settings, list: Vec<PathBuf>, idx: usize) {
        self.ctx = ctx.clone();
        self.apply_settings(s);
        self.fit = s.fit;
        self.zoom_lock = s.zoom_lock;
        self.list = list;
        self.index = idx.min(self.list.len().saturating_sub(1));
        self.modified = false;
        self.undo.clear();
        self.show_index(self.index, s);
    }

    pub fn close(&mut self) {
        self.cur = None;
        self.tiles.clear();
        self.frame_tex.clear();
        self.cache.clear();
        self.waiting = None;
        self.modified = false;
        self.undo.clear();
        self.selection = None;
    }

    pub fn current_path(&self) -> Option<PathBuf> {
        match &self.cur {
            Some(c) => c.path.clone(),
            None => self.list.get(self.index).cloned(),
        }
    }

    fn request(&mut self, p: &Path, s: &Settings) {
        if self.cache.contains_key(p) || self.pending.contains(p) {
            return;
        }
        self.pending.insert(p.to_path_buf());
        let _ = self.req_tx.send((p.to_path_buf(), s.exif_autorotate));
    }

    pub fn show_index(&mut self, idx: usize, s: &Settings) {
        if self.list.is_empty() {
            return;
        }
        let idx = idx.min(self.list.len() - 1);
        // guardar la imagen actual en la caché para volver rápido
        if let Some(c) = self.cur.take() {
            if let (Some(p), false) = (c.path.clone(), self.modified) {
                self.cache.insert(
                    p.clone(),
                    Loaded { path: p, image: c.image, frames: c.frames, info: c.info, file_size: c.file_size, exif: c.exif, icc: c.icc, load_ms: c.load_ms },
                );
            }
        }
        self.modified = false;
        self.undo.clear();
        self.selection = None;
        self.index = idx;
        self.error = None;
        let p = self.list[idx].clone();
        // vaciar caché lejana
        let keep: HashSet<PathBuf> = [idx.wrapping_sub(1), idx, idx + 1].iter().filter_map(|&i| self.list.get(i).cloned()).collect();
        self.cache.retain(|k, _| keep.contains(k));
        if let Some(l) = self.cache.remove(&p) {
            self.set_loaded(l);
        } else {
            self.waiting = Some(p.clone());
            self.request(&p, s);
        }
        if self.preload {
            for j in [idx + 1, idx.wrapping_sub(1)] {
                if let Some(q) = self.list.get(j).cloned() {
                    self.request(&q, s);
                }
            }
        }
    }

    fn set_loaded(&mut self, l: Loaded) {
        let mtime = std::fs::metadata(&l.path).ok().and_then(|m| m.modified().ok());
        self.waiting = None;
        self.cur = Some(Current {
            path: Some(l.path),
            image: l.image,
            frames: l.frames,
            info: l.info,
            file_size: l.file_size,
            exif: l.exif,
            icc: l.icc,
            mtime,
            load_ms: l.load_ms,
        });
        self.rebuild_textures();
        if !self.zoom_lock {
            self.auto_fit = true;
        }
        self.pan = Vec2::ZERO;
        self.recompute_fit();
    }

    /// Cambia la imagen en memoria (edición) y la marca como modificada.
    pub fn replace_image(&mut self, img: DynamicImage, keep_frames: bool) {
        if let Some(c) = &mut self.cur {
            self.undo.push((c.image.clone(), c.frames.clone()));
            if self.undo.len() > 10 {
                self.undo.remove(0);
            }
            if !keep_frames {
                c.frames.clear();
            }
            c.info.width = img.width();
            c.info.height = img.height();
            c.info.bpp = img.color().bits_per_pixel();
            c.image = img;
            self.modified = true;
            self.selection = None;
            self.rebuild_textures();
            self.recompute_fit();
        }
    }

    pub fn undo(&mut self) {
        if let (Some((img, frames)), Some(c)) = (self.undo.pop(), self.cur.as_mut()) {
            c.info.width = img.width();
            c.info.height = img.height();
            c.image = img;
            c.frames = frames;
            if self.undo.is_empty() {
                self.modified = false;
            }
            self.rebuild_textures();
            self.recompute_fit();
        }
    }

    fn tex_options(&self) -> egui::TextureOptions {
        if self.smooth {
            egui::TextureOptions {
                magnification: egui::TextureFilter::Nearest,
                minification: egui::TextureFilter::Linear,
                wrap_mode: egui::TextureWrapMode::ClampToEdge,
                mipmap_mode: Some(egui::TextureFilter::Linear),
            }
        } else {
            egui::TextureOptions::NEAREST
        }
    }

    fn rebuild_textures(&mut self) {
        self.tiles.clear();
        self.frame_tex.clear();
        self.frame_idx = 0;
        let opts = self.tex_options();
        let Some(c) = &self.cur else { return };
        if c.frames.len() > 1 {
            for (k, (f, d)) in c.frames.iter().enumerate() {
                let ci = egui::ColorImage::from_rgba_unmultiplied([f.width() as usize, f.height() as usize], f.as_raw());
                self.frame_tex.push((self.ctx.load_texture(format!("frame{k}"), ci, opts), *d));
            }
            self.next_frame = Instant::now() + Duration::from_millis(self.frame_tex[0].1 as u64);
            return;
        }
        let max = self.ctx.input(|i| i.max_texture_side).clamp(1024, 8192) as u32;
        let tile = max.min(4096);
        let (w, h) = c.image.dimensions();
        let mut y = 0;
        while y < h {
            let th = tile.min(h - y);
            let mut x = 0;
            while x < w {
                let tw = tile.min(w - x);
                let sub = c.image.view(x, y, tw, th).to_image();
                let ci = egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], sub.as_raw());
                let tex = self.ctx.load_texture(format!("tile{x}_{y}"), ci, opts);
                self.tiles.push(Tile { px: Rect::from_min_size(Pos2::new(x as f32, y as f32), egui::vec2(tw as f32, th as f32)), tex });
                x += tw;
            }
            y += th;
        }
    }

    fn img_size(&self) -> Vec2 {
        self.cur.as_ref().map(|c| egui::vec2(c.image.width() as f32, c.image.height() as f32)).unwrap_or(Vec2::ZERO)
    }

    fn fit_zoom(&self) -> f32 {
        let s = self.img_size();
        if s.x <= 0.0 || s.y <= 0.0 {
            return 1.0;
        }
        (self.canvas.width() / s.x).min(self.canvas.height() / s.y)
    }

    fn recompute_fit(&mut self) {
        if !self.auto_fit {
            return;
        }
        let f = self.fit_zoom();
        self.zoom = match self.fit {
            FitMode::Shrink => f.min(1.0),
            FitMode::Fit => f,
            FitMode::None => 1.0,
        };
        self.clamp_pan();
    }

    pub fn set_zoom(&mut self, z: f32, anchor: Option<Pos2>) {
        let z = z.clamp(0.01, 64.0);
        if let Some(a) = anchor {
            // mantener fijo el punto bajo el cursor
            let c = self.canvas.center() + self.pan;
            let rel = (a - c) / self.zoom;
            self.zoom = z;
            let newc = a - rel * z;
            self.pan = newc - self.canvas.center();
        } else {
            self.pan *= z / self.zoom;
            self.zoom = z;
        }
        self.auto_fit = false;
        self.clamp_pan();
    }

    pub fn zoom_step(&mut self, dir: i32, anchor: Option<Pos2>) {
        let z = self.zoom;
        let nz = if dir > 0 {
            ZOOM_STEPS.iter().copied().find(|&s| s > z * 1.001).unwrap_or(z)
        } else {
            ZOOM_STEPS.iter().rev().copied().find(|&s| s < z * 0.999).unwrap_or(z)
        };
        self.set_zoom(nz, anchor);
    }

    pub fn zoom_fit(&mut self) {
        let f = self.fit_zoom();
        self.zoom = f;
        self.pan = Vec2::ZERO;
        self.auto_fit = true;
        if self.fit == FitMode::None {
            self.fit = FitMode::Fit;
        }
        self.recompute_fit();
        self.zoom = f;
    }

    fn clamp_pan(&mut self) {
        let s = self.img_size() * self.zoom;
        let c = self.canvas.size();
        let mx = ((s.x - c.x) / 2.0).max(0.0);
        let my = ((s.y - c.y) / 2.0).max(0.0);
        self.pan.x = self.pan.x.clamp(-mx, mx);
        self.pan.y = self.pan.y.clamp(-my, my);
    }

    fn image_rect(&self) -> Rect {
        let s = self.img_size() * self.zoom;
        let c = self.canvas.center() + self.pan;
        let r = Rect::from_center_size(c, s);
        Rect::from_min_size(r.min.round(), s)
    }

    fn fits(&self) -> bool {
        let s = self.img_size() * self.zoom;
        s.x <= self.canvas.width() + 0.5 && s.y <= self.canvas.height() + 0.5
    }

    pub fn poll(&mut self, ctx: &egui::Context, s: &Settings) {
        let _ = ctx;
        while let Ok(LoadMsg::Done(p, r)) = self.res_rx.try_recv() {
            self.pending.remove(&p);
            let is_waiting = self.waiting.as_ref() == Some(&p);
            match r {
                Ok(l) => {
                    if is_waiting {
                        self.set_loaded(l);
                    } else if self.list.iter().position(|q| *q == p).map(|i| i.abs_diff(self.index) <= 1).unwrap_or(false) {
                        self.cache.insert(p, l);
                    }
                }
                Err(e) => {
                    if is_waiting {
                        self.waiting = None;
                        self.cur = None;
                        self.tiles.clear();
                        self.frame_tex.clear();
                        self.error = Some(e);
                    }
                }
            }
        }
        let _ = s;
    }

    pub fn start_slideshow(&mut self, s: &Settings) {
        self.slideshow = true;
        let n = self.list.len();
        self.order = (0..n).collect();
        if s.slide_random {
            self.order.shuffle(&mut rand::thread_rng());
            // empezar por la imagen actual
            if let Some(p) = self.order.iter().position(|&i| i == self.index) {
                self.order.swap(0, p);
            }
        } else if s.slide_reverse {
            self.order.reverse();
            if let Some(p) = self.order.iter().position(|&i| i == self.index) {
                self.order.rotate_left(p);
            }
        } else if let Some(p) = self.order.iter().position(|&i| i == self.index) {
            self.order.rotate_left(p);
        }
        self.order_pos = 0;
        self.next_slide = Instant::now() + Duration::from_secs_f32(s.slide_delay.max(0.2));
        self.flash("Presentación iniciada (S o Esc para detener)");
    }

    pub fn stop_slideshow(&mut self) {
        if self.slideshow {
            self.slideshow = false;
            self.flash("Presentación detenida");
        }
    }

    fn flash(&mut self, m: &str) {
        self.message = Some((m.to_string(), Instant::now()));
    }

    /// Avanza la presentación; devuelve true si debe terminar.
    fn slide_tick(&mut self, s: &Settings) -> bool {
        if !self.slideshow || self.waiting.is_some() {
            return false;
        }
        if Instant::now() < self.next_slide {
            return false;
        }
        self.order_pos += 1;
        if self.order_pos >= self.order.len() {
            if !s.slide_loop {
                self.slideshow = false;
                return true;
            }
            self.order_pos = 0;
            if s.slide_random {
                self.order.shuffle(&mut rand::thread_rng());
            }
        }
        let i = self.order.get(self.order_pos).copied().unwrap_or(0);
        self.show_index(i, s);
        // precargar la siguiente según el orden de la presentación
        if let Some(&nx) = self.order.get(self.order_pos + 1) {
            if let Some(p) = self.list.get(nx).cloned() {
                self.request(&p, s);
            }
        }
        self.next_slide = Instant::now() + Duration::from_secs_f32(s.slide_delay.max(0.2));
        false
    }

    pub fn remove_paths(&mut self, paths: &[PathBuf]) {
        let cur = self.index;
        let before = self.list.len();
        self.list.retain(|p| !paths.contains(p));
        for p in paths {
            self.cache.remove(p);
        }
        if self.list.len() != before {
            self.cur = None;
            self.tiles.clear();
            self.frame_tex.clear();
            if !self.list.is_empty() {
                let i = cur.min(self.list.len() - 1);
                self.index = i;
                self.modified = false;
                let p = self.list[i].clone();
                self.waiting = Some(p.clone());
                self.pending.remove(&p);
                self.pending.insert(p.clone());
                let _ = self.req_tx.send((p, false));
            }
        }
    }

    pub fn reload_current(&mut self, s: &Settings) {
        if let Some(p) = self.current_path() {
            self.cache.remove(&p);
            self.cur = None;
            self.modified = false;
            self.undo.clear();
            self.waiting = Some(p.clone());
            self.pending.remove(&p);
            self.request(&p, s);
        }
    }

    pub fn rename_current(&mut self, new: &Path) {
        if let Some(c) = &mut self.cur {
            if let Some(old) = c.path.replace(new.to_path_buf()) {
                if let Some(e) = self.list.iter_mut().find(|p| **p == old) {
                    *e = new.to_path_buf();
                }
            }
        }
    }
}

// ------------------------------------------------------------------ acciones del visor

pub fn run_action(app: &mut App, ctx: &egui::Context, a: Action) {
    let s = app.s.clone();
    match a {
        Action::VBrowse => app.close_viewer(ctx),
        Action::VEscape => {
            if app.v.slideshow {
                app.v.stop_slideshow();
            }
            if app.fullscreen {
                app.fullscreen = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            } else {
                app.close_viewer(ctx);
            }
        }
        Action::VPrev | Action::VNext => {
            let n = app.v.list.len();
            if n == 0 {
                return;
            }
            let i = app.v.index;
            let next = if a == Action::VNext {
                if i + 1 < n {
                    Some(i + 1)
                } else if app.v.wrap {
                    Some(0)
                } else {
                    None
                }
            } else if i > 0 {
                Some(i - 1)
            } else if app.v.wrap {
                Some(n - 1)
            } else {
                None
            };
            match next {
                Some(k) => app.v.show_index(k, &s),
                None => app.v.flash(if a == Action::VNext { "Última imagen" } else { "Primera imagen" }),
            }
            if app.v.slideshow {
                app.v.next_slide = Instant::now() + Duration::from_secs_f32(s.slide_delay);
            }
        }
        Action::VFirst => app.v.show_index(0, &s),
        Action::VLast => {
            let n = app.v.list.len();
            app.v.show_index(n.saturating_sub(1), &s)
        }
        Action::ZoomIn => app.v.zoom_step(1, None),
        Action::ZoomOut => app.v.zoom_step(-1, None),
        Action::ZoomFit => app.v.zoom_fit(),
        Action::Zoom100 => {
            app.v.pan = Vec2::ZERO;
            app.v.set_zoom(1.0, None);
        }
        Action::ZoomSet(z) => app.v.set_zoom(z, None),
        Action::ZoomLock => {
            app.v.zoom_lock = !app.v.zoom_lock;
            app.s.zoom_lock = app.v.zoom_lock;
            app.v.flash(if app.v.zoom_lock { "Zoom bloqueado" } else { "Zoom desbloqueado" });
        }
        Action::VSlideshow => {
            if app.v.slideshow {
                app.v.stop_slideshow();
            } else {
                app.v.start_slideshow(&s);
            }
        }
        Action::VInfo => app.v.show_info = !app.v.show_info,
        Action::ToggleToolbar => app.s.viewer_toolbar = !app.s.viewer_toolbar,
        Action::ToggleStatus => app.s.viewer_statusbar = !app.s.viewer_statusbar,
        Action::Transform(op) => {
            let Some(c) = &app.v.cur else { return };
            let f = |i: &DynamicImage| match op {
                Op::Rot90 => i.rotate90(),
                Op::Rot180 => i.rotate180(),
                Op::Rot270 => i.rotate270(),
                Op::FlipH => i.fliph(),
                Op::FlipV => i.flipv(),
                Op::None => i.clone(),
            };
            let img = f(&c.image);
            let frames: Vec<(RgbaImage, u32)> = c
                .frames
                .iter()
                .map(|(fr, d)| (f(&DynamicImage::ImageRgba8(fr.clone())).to_rgba8(), *d))
                .collect();
            let had_frames = !frames.is_empty();
            app.v.replace_image(img, true);
            if had_frames {
                if let Some(c) = &mut app.v.cur {
                    c.frames = frames;
                }
                app.v.rebuild_textures();
            }
        }
        Action::Resize => {
            if let Some(c) = &app.v.cur {
                app.dialogs.push(Dialog::Resize(dialogs::ResizeState::new(c.image.width(), c.image.height())));
            }
        }
        Action::Crop => {
            let Some(sel) = app.v.selection else {
                app.message("Recortar", "Primero seleccione una zona de la imagen arrastrando con Mayús pulsada.");
                return;
            };
            if let Some(c) = &app.v.cur {
                let img = edit::crop(&c.image, sel.left() as u32, sel.top() as u32, sel.width().round() as u32, sel.height().round() as u32);
                app.v.replace_image(img, false);
            }
        }
        Action::Adjust => {
            if app.v.cur.is_some() {
                app.dialogs.push(Dialog::Adjust(Box::new(dialogs::AdjustState::new(&app.v))));
            }
        }
        Action::ApplyFilter(f) => {
            let Some(c) = &app.v.cur else { return };
            let img = match f {
                FilterOp::Gray => edit::grayscale(&c.image),
                FilterOp::Negative => edit::negative(&c.image),
                FilterOp::Sharpen => edit::sharpen(&c.image),
                FilterOp::Blur => edit::blur(&c.image),
                FilterOp::AutoContrast => edit::autocontrast(&c.image),
            };
            app.v.replace_image(img, false);
        }
        Action::Undo => app.v.undo(),
        Action::CopyImage => {
            if let Some(c) = &app.v.cur {
                let rgba = c.image.to_rgba8();
                let r = arboard::Clipboard::new().and_then(|mut cb| {
                    cb.set_image(arboard::ImageData { width: rgba.width() as usize, height: rgba.height() as usize, bytes: std::borrow::Cow::Owned(rgba.into_raw()) })
                });
                match r {
                    Ok(()) => app.v.flash("Imagen copiada al portapapeles"),
                    Err(e) => app.error("Copiar", e.to_string()),
                }
            }
        }
        Action::PasteImage => {
            let r = arboard::Clipboard::new().and_then(|mut cb| cb.get_image());
            match r {
                Ok(img) => {
                    if let Some(buf) = RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned()) {
                        let im = DynamicImage::ImageRgba8(buf);
                        let opaque = im.as_rgba8().map(|b| b.pixels().all(|p| p.0[3] == 255)).unwrap_or(false);
                        let im = if opaque { DynamicImage::ImageRgb8(im.to_rgb8()) } else { im };
                        let info = ImageInfo { width: im.width(), height: im.height(), bpp: im.color().bits_per_pixel(), format: "Portapapeles".into(), frames: 1, ok: true };
                        app.v.cur = Some(Current { path: None, image: im, frames: vec![], info, file_size: 0, exif: None, icc: None, mtime: None, load_ms: 0 });
                        app.v.modified = true;
                        app.v.undo.clear();
                        app.v.rebuild_textures();
                        app.v.auto_fit = true;
                        app.v.recompute_fit();
                    }
                }
                Err(_) => app.message("Pegar", "El portapapeles no contiene ninguna imagen."),
            }
        }
        Action::Save => {
            let Some(c) = &app.v.cur else { return };
            match c.path.clone() {
                Some(p) => {
                    let ext = imaging::ext_lower(&p);
                    match SaveFormat::from_ext(&ext) {
                        Some(f) => dialogs::save_current(app, &p, if f == SaveFormat::Jpeg { SaveFormat::MozJpeg } else { f }, None),
                        None => app.actions.push(Action::SaveAs(None)),
                    }
                }
                None => app.actions.push(Action::SaveAs(None)),
            }
        }
        Action::SaveAs(fmt) => {
            if app.v.cur.is_some() {
                let start = app.v.current_path().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| app.b.dir.clone());
                let name = app.v.current_path().map(|p| fileops::file_name(&p)).unwrap_or_else(|| "imagen.jpg".into());
                app.dialogs.push(Dialog::save_as(&start, &name, fmt, &app.s));
            }
        }
        Action::Print => {
            if let Some(p) = app.v.current_path() {
                let img = if app.v.modified { app.v.cur.as_ref().map(|c| c.image.clone()) } else { None };
                app.dialogs.push(Dialog::print(vec![p], img));
            } else if let Some(c) = &app.v.cur {
                app.dialogs.push(Dialog::print(vec![], Some(c.image.clone())));
            }
        }
        Action::Delete(perm) => {
            let Some(p) = app.v.cur.as_ref().and_then(|c| c.path.clone()).or_else(|| app.v.list.get(app.v.index).cloned()) else { return };
            let perm = perm || !s.use_trash;
            if perm || s.confirm_delete {
                let t = if perm { "¿Eliminar definitivamente" } else { "¿Enviar a la papelera" };
                app.confirm("Confirmar eliminación", format!("{t} «{}»?", fileops::file_name(&p)), Action::DoDelete(vec![p], perm));
            } else {
                app.do_delete(&[p], false);
            }
        }
        Action::Rename => {
            if let Some(p) = app.v.cur.as_ref().and_then(|c| c.path.clone()) {
                app.dialogs.push(Dialog::rename(&p));
            }
        }
        Action::Props => {
            if let Some(p) = app.v.current_path() {
                app.dialogs.push(dialogs::properties_dialog(&[p]));
            }
        }
        Action::Edit => {
            if let Some(p) = app.v.current_path() {
                if let Err(e) = fileops::open_in_editor(&[p], &s.external_editor) {
                    app.error("Editar", e);
                }
            }
        }
        Action::OpenDefault => {
            if let Some(p) = app.v.current_path() {
                if let Err(e) = fileops::open_default(&p) {
                    app.error("Abrir", e);
                }
            }
        }
        Action::Back | Action::Up => app.close_viewer(ctx),
        Action::OpenFile => app.dialogs.push(Dialog::file_open(&app.b.dir)),
        _ => {}
    }
}

// ------------------------------------------------------------------ interfaz

fn vtb(ui: &mut egui::Ui, ic: Icon, tip: &str, en: bool, on: bool, a: Action, out: &mut Vec<Action>) {
    if theme::tool_button(ui, ic, tip, en, on).clicked() {
        out.push(a);
    }
}

pub fn ui(app: &mut App, ctx: &egui::Context) {
    let pal = theme::pal(ctx);
    let s = app.s.clone();
    if app.v.slide_tick(&s) {
        app.actions.push(Action::VEscape);
    }
    if app.v.slideshow {
        let rem = app.v.next_slide.saturating_duration_since(Instant::now());
        ctx.request_repaint_after(rem.max(Duration::from_millis(30)));
    }
    let chrome = !app.fullscreen;
    let mut out: Vec<Action> = vec![];
    if chrome && s.viewer_toolbar {
        let classic = theme::classic();
        egui::TopBottomPanel::top("vtoolbar").frame(egui::Frame::new().fill(pal.face).inner_margin(egui::Margin::symmetric(if classic { 3 } else { 6 }, 2))).show_separator_line(classic).show(ctx, |ui| {
            if classic {
                let r = ui.max_rect();
                theme::bevel(ui.painter(), r.expand(2.0), &pal, true, false);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                let has = app.v.cur.is_some();
                let n = app.v.list.len();
                vtb(ui, Icon::Browse, "Explorar (Intro)", true, false, Action::VBrowse, &mut out);
                theme::toolbar_separator(ui);
                vtb(ui, Icon::Prev, "Imagen anterior (Re Pág)", n > 1, false, Action::VPrev, &mut out);
                vtb(ui, Icon::Next, "Imagen siguiente (Av Pág)", n > 1, false, Action::VNext, &mut out);
                theme::toolbar_separator(ui);
                vtb(ui, Icon::Slideshow, "Presentación automática (S)", n > 1, app.v.slideshow, Action::VSlideshow, &mut out);
                theme::toolbar_separator(ui);
                vtb(ui, Icon::ZoomIn, "Acercar (+)", has, false, Action::ZoomIn, &mut out);
                vtb(ui, Icon::ZoomOut, "Alejar (-)", has, false, Action::ZoomOut, &mut out);
                vtb(ui, Icon::Fit, "Ajustar a la ventana (*)", has, app.v.auto_fit, Action::ZoomFit, &mut out);
                vtb(ui, Icon::Actual, "Tamaño real (/)", has, (app.v.zoom - 1.0).abs() < 1e-4, Action::Zoom100, &mut out);
                vtb(ui, Icon::Full, "Pantalla completa (F)", true, false, Action::Fullscreen, &mut out);
                theme::toolbar_separator(ui);
                vtb(ui, Icon::RotL, "Rotar a la izquierda (Ctrl+Mayús+J)", has, false, Action::Transform(Op::Rot270), &mut out);
                vtb(ui, Icon::RotR, "Rotar a la derecha (Ctrl+J)", has, false, Action::Transform(Op::Rot90), &mut out);
                theme::toolbar_separator(ui);
                vtb(ui, Icon::Copy, "Copiar imagen (Ctrl+C)", has, false, Action::CopyImage, &mut out);
                vtb(ui, Icon::Save, "Guardar como... (Ctrl+S)", has, false, Action::SaveAs(None), &mut out);
                vtb(ui, Icon::SaveMoz, "Guardar como JPEG MozJPEG... (Ctrl+Mayús+S)", has, false, Action::SaveAs(Some(SaveFormat::MozJpeg)), &mut out);
                vtb(ui, Icon::Print, "Imprimir... (Ctrl+P)", has, false, Action::Print, &mut out);
                theme::toolbar_separator(ui);
                vtb(ui, Icon::Delete, "Eliminar (Supr)", has, false, Action::Delete(false), &mut out);
                vtb(ui, Icon::Props, "Propiedades (Alt+Intro)", has, false, Action::Props, &mut out);
                vtb(ui, Icon::Edit, "Editar con programa externo (Ctrl+E)", has, false, Action::Edit, &mut out);
                theme::toolbar_separator(ui);
                vtb(ui, Icon::Adjust, "Modo oscuro (Ctrl+Mayús+D)", true, app.dark, Action::ToggleDark, &mut out);
            });
        });
    }
    if chrome && s.viewer_statusbar {
        egui::TopBottomPanel::bottom("vstatus").frame(egui::Frame::new().fill(pal.face).inner_margin(egui::Margin::symmetric(if theme::classic() { 2 } else { 6 }, 2))).show_separator_line(theme::classic()).show(ctx, |ui| {
            status(app, ui);
        });
    }
    egui::CentralPanel::default().frame(egui::Frame::new().fill(app.v.bg)).show(ctx, |ui| {
        canvas(app, ui, &mut out);
    });
    app.actions.extend(out);
}

fn status(app: &App, ui: &mut egui::Ui) {
    let v = &app.v;
    let n = v.list.len();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        theme::status_cell(ui, &if n > 0 { format!("{}/{}", v.index + 1, n) } else { String::new() }, 70.0);
        let (name, dims, size, date) = match &v.cur {
            Some(c) => (
                c.path.as_ref().map(|p| fileops::file_name(p)).unwrap_or_else(|| "Sin título".into()),
                format!("{}x{}x{}", c.info.width, c.info.height, c.info.bpp),
                if c.file_size > 0 { imaging::human_size(c.file_size) } else { String::new() },
                crate::browser::fmt_time(c.mtime),
            ),
            None => (v.list.get(v.index).map(|p| fileops::file_name(p)).unwrap_or_default(), String::new(), String::new(), String::new()),
        };
        let w = ui.available_width() - (120.0 + 90.0 + 80.0 + 130.0 + 90.0 + 12.0);
        theme::status_cell(ui, &name, w.max(80.0));
        theme::status_cell(ui, &dims, 120.0);
        theme::status_cell(ui, &size, 90.0);
        let z = format!("{}%{}", (v.zoom * 100.0).round(), if v.zoom_lock { " 🔒" } else { "" });
        theme::status_cell(ui, &z, 80.0);
        theme::status_cell(ui, &date, 130.0);
        let m = if let Some(sel) = v.selection {
            format!("{}x{}", sel.width().round(), sel.height().round())
        } else if v.modified {
            "Modificada".into()
        } else {
            String::new()
        };
        theme::status_cell(ui, &m, 0.0);
    });
}

fn canvas(app: &mut App, ui: &mut egui::Ui, out: &mut Vec<Action>) {
    let rect = ui.max_rect();
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let size_changed = (app.v.canvas.size() - rect.size()).length() > 0.5;
    app.v.canvas = rect;
    if size_changed {
        app.v.recompute_fit();
        app.v.clamp_pan();
    }
    let painter = ui.painter_at(rect);
    let pal = theme::pal(ui.ctx());
    // fotogramas de animación
    if app.v.frame_tex.len() > 1 {
        let now = Instant::now();
        if now >= app.v.next_frame {
            app.v.frame_idx = (app.v.frame_idx + 1) % app.v.frame_tex.len();
            app.v.next_frame = now + Duration::from_millis(app.v.frame_tex[app.v.frame_idx].1 as u64);
        }
        ui.ctx().request_repaint_after(app.v.next_frame.saturating_duration_since(now));
    }
    let ir = app.v.image_rect();
    if !app.v.frame_tex.is_empty() {
        let (t, _) = &app.v.frame_tex[app.v.frame_idx.min(app.v.frame_tex.len() - 1)];
        painter.image(t.id(), ir, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    } else {
        for t in &app.v.tiles {
            let r = Rect::from_min_size(ir.min + t.px.min.to_vec2() * app.v.zoom, t.px.size() * app.v.zoom);
            if r.intersects(rect) {
                painter.image(t.tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
        }
    }
    let fg = if app.v.bg.r() as u32 + app.v.bg.g() as u32 + app.v.bg.b() as u32 > 380 { Color32::BLACK } else { Color32::from_gray(220) };
    if app.v.cur.is_none() {
        let t = if let Some(e) = &app.v.error {
            format!("No se puede mostrar la imagen:\n{}\n\n{e}", app.v.list.get(app.v.index).map(|p| p.display().to_string()).unwrap_or_default())
        } else if app.v.waiting.is_some() {
            "Cargando...".to_string()
        } else {
            String::new()
        };
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(15.0), fg);
    }
    // selección
    if let Some(sel) = app.v.selection {
        let z = app.v.zoom;
        let sr = Rect::from_min_max(ir.min + sel.min.to_vec2() * z, ir.min + sel.max.to_vec2() * z);
        painter.rect_filled(sr, 0.0, Color32::from_rgba_unmultiplied(80, 120, 255, 40));
        let t = (ui.input(|i| i.time) * 8.0) as f32 % 8.0;
        let pts = [sr.left_top(), sr.right_top(), sr.right_bottom(), sr.left_bottom(), sr.left_top()];
        painter.rect_stroke(sr, 0.0, Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Inside);
        let mut dashes = egui::Shape::dashed_line_with_offset(&pts, Stroke::new(1.0, Color32::WHITE), &[4.0], &[4.0], t);
        for d in dashes.drain(..) {
            painter.add(d);
        }
        ui.ctx().request_repaint_after(Duration::from_millis(120));
    }

    // ratón
    let (mods, scroll, pointer) = ui.input(|i| (i.modifiers, i.raw_scroll_delta, i.pointer.hover_pos()));
    if let Some(pp) = pointer {
        if (pp - app.v.last_mouse).length() > 1.0 {
            app.v.last_mouse = pp;
            app.v.cursor_hidden_at = Instant::now();
        }
    }
    if resp.hovered() && scroll.y.abs() > 0.0 {
        if mods.command || app.s.wheel_zoom {
            app.v.zoom_step(if scroll.y > 0.0 { 1 } else { -1 }, pointer);
        } else if mods.shift {
            app.v.pan.x += scroll.y;
            app.v.clamp_pan();
        } else {
            out.push(if scroll.y < 0.0 { Action::VNext } else { Action::VPrev });
        }
    }
    if resp.hovered() && scroll.x.abs() > 0.0 && !mods.command {
        app.v.pan.x += scroll.x;
        app.v.clamp_pan();
    }
    let to_img = |p: Pos2, v: &ViewerState| -> Pos2 {
        let ir = v.image_rect();
        let s = v.img_size();
        let q = ((p - ir.min) / v.zoom).to_pos2();
        Pos2::new(q.x.clamp(0.0, s.x), q.y.clamp(0.0, s.y))
    };
    if resp.drag_started_by(egui::PointerButton::Primary) {
        if mods.shift {
            if let Some(pp) = resp.interact_pointer_pos() {
                app.v.sel_start = Some(to_img(pp, &app.v));
            }
        } else {
            app.v.sel_start = None;
        }
    }
    if resp.dragged_by(egui::PointerButton::Primary) {
        if let (Some(st), Some(pp)) = (app.v.sel_start, resp.interact_pointer_pos()) {
            let q = to_img(pp, &app.v);
            let r = Rect::from_two_pos(st.round(), q.round());
            app.v.selection = if r.width() >= 1.0 && r.height() >= 1.0 { Some(r) } else { None };
        } else {
            app.v.pan += resp.drag_delta();
            app.v.clamp_pan();
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    } else if resp.hovered() && !app.v.fits() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if resp.drag_stopped() {
        app.v.sel_start = None;
    }
    if resp.clicked() && !mods.shift {
        app.v.selection = None;
    }
    if resp.double_clicked() {
        out.push(Action::Fullscreen);
    }
    // ocultar el cursor en pantalla completa tras 2 s quieto
    if app.fullscreen && app.v.cursor_hidden_at.elapsed() > Duration::from_secs(2) && resp.hovered() && !resp.context_menu_opened() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::None);
    } else if app.fullscreen {
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }

    // flechas: cambiar de imagen si cabe; si no, desplazar
    if app.dialogs.is_empty() && !ui.ctx().wants_keyboard_input() {
        let fits = app.v.fits();
        let step = 64.0;
        ui.input(|i| {
            for (k, d) in [(Key::ArrowLeft, egui::vec2(step, 0.0)), (Key::ArrowRight, egui::vec2(-step, 0.0)), (Key::ArrowUp, egui::vec2(0.0, step)), (Key::ArrowDown, egui::vec2(0.0, -step))] {
                if i.key_pressed(k) && !i.modifiers.alt {
                    let horiz = matches!(k, Key::ArrowLeft | Key::ArrowRight);
                    let s = app.v.img_size() * app.v.zoom;
                    let scrollable = if horiz { s.x > app.v.canvas.width() } else { s.y > app.v.canvas.height() };
                    if (fits || !scrollable) && !i.modifiers.command {
                        out.push(if matches!(k, Key::ArrowLeft | Key::ArrowUp) { Action::VPrev } else { Action::VNext });
                    } else {
                        app.v.pan += d;
                    }
                }
            }
        });
        app.v.clamp_pan();
    }

    // información superpuesta
    if app.v.show_info || (app.fullscreen && app.s.fs_show_info) {
        if let Some(c) = &app.v.cur {
            let mut lines = vec![];
            lines.push(format!("{}  ({}/{})", c.path.as_ref().map(|p| fileops::file_name(p)).unwrap_or_else(|| "Sin título".into()), app.v.index + 1, app.v.list.len()));
            lines.push(format!("{} x {} x {} bpp  -  {}  -  {}", c.info.width, c.info.height, c.info.bpp, c.info.format, imaging::human_size(c.file_size)));
            lines.push(format!("Zoom {}%  -  {}", (app.v.zoom * 100.0).round(), crate::browser::fmt_time(c.mtime)));
            if let Some(ex) = &c.exif {
                if let Ok(e) = exif::Reader::new().read_raw(ex.clone()) {
                    let g = |t| e.get_field(t, exif::In::PRIMARY).map(|f| f.display_value().with_unit(&e).to_string().trim_matches('"').to_string());
                    let cam = [g(exif::Tag::Make), g(exif::Tag::Model)].into_iter().flatten().collect::<Vec<_>>().join(" ");
                    if !cam.is_empty() {
                        lines.push(cam);
                    }
                    let shot = [g(exif::Tag::ExposureTime), g(exif::Tag::FNumber), g(exif::Tag::PhotographicSensitivity).map(|v| format!("ISO {v}")), g(exif::Tag::FocalLength)]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join("  ");
                    if !shot.is_empty() {
                        lines.push(shot);
                    }
                    if let Some(d) = g(exif::Tag::DateTimeOriginal) {
                        lines.push(format!("Tomada: {d}"));
                    }
                }
            }
            let text = lines.join("\n");
            let g = painter.layout(text, egui::FontId::proportional(13.0), Color32::WHITE, 600.0);
            let br = Rect::from_min_size(rect.min + egui::vec2(10.0, 10.0), g.size() + egui::vec2(16.0, 12.0));
            painter.rect_filled(br, 3.0, Color32::from_black_alpha(160));
            painter.galley(br.min + egui::vec2(8.0, 6.0), g, Color32::WHITE);
        }
    }
    // mensajes breves
    if let Some((m, t)) = &app.v.message {
        let el = t.elapsed().as_secs_f32();
        if el < 1.6 {
            let a = ((1.6 - el) / 0.4).min(1.0);
            let g = painter.layout_no_wrap(m.clone(), egui::FontId::proportional(15.0), Color32::WHITE);
            let br = Rect::from_center_size(Pos2::new(rect.center().x, rect.bottom() - 50.0), g.size() + egui::vec2(24.0, 14.0));
            painter.rect_filled(br, 4.0, Color32::from_black_alpha((180.0 * a) as u8));
            painter.galley(br.center() - g.size() / 2.0, g, Color32::WHITE.gamma_multiply(a));
            ui.ctx().request_repaint();
        } else {
            app.v.message = None;
        }
    }
    let _ = pal;

    // menú contextual
    let n = app.v.list.len();
    let has = app.v.cur.is_some();
    let can_undo = !app.v.undo.is_empty();
    let has_sel = app.v.selection.is_some();
    let modified = app.v.modified;
    let (slideshow, zoom_lock, show_info, dark) = (app.v.slideshow, app.v.zoom_lock, app.v.show_info, app.dark);
    let (tbv, sbv) = (app.s.viewer_toolbar, app.s.viewer_statusbar);
    resp.context_menu(|ui| {
        mitem(ui, out, Some(Icon::Browse), "Explorar", "Intro", true, Action::VBrowse);
        ui.separator();
        mitem(ui, out, Some(Icon::Prev), "Imagen anterior", "Re Pág", n > 1, Action::VPrev);
        mitem(ui, out, Some(Icon::Next), "Imagen siguiente", "Av Pág", n > 1, Action::VNext);
        mitem(ui, out, Some(Icon::First), "Primera imagen", "Inicio", n > 1, Action::VFirst);
        mitem(ui, out, Some(Icon::Last), "Última imagen", "Fin", n > 1, Action::VLast);
        if theme::menu_check(ui, slideshow, "Presentación automática", "S").clicked() {
            out.push(Action::VSlideshow);
            ui.close_menu();
        }
        ui.separator();
        theme::submenu(ui, "Zoom", |ui| {
            mitem(ui, out, Some(Icon::ZoomIn), "Acercar", "+", has, Action::ZoomIn);
            mitem(ui, out, Some(Icon::ZoomOut), "Alejar", "-", has, Action::ZoomOut);
            mitem(ui, out, Some(Icon::Fit), "Ajustar a la ventana", "*", has, Action::ZoomFit);
            mitem(ui, out, Some(Icon::Actual), "Tamaño real", "/", has, Action::Zoom100);
            ui.separator();
            if theme::menu_check(ui, zoom_lock, "Bloquear zoom", "Ctrl+L").clicked() {
                out.push(Action::ZoomLock);
                ui.close_menu();
            }
            ui.separator();
            for pct in [25.0f32, 50.0, 100.0, 200.0, 400.0] {
                mitem(ui, out, None, &format!("{pct} %"), "", has, Action::ZoomSet(pct / 100.0));
            }
        });
        mitem(ui, out, Some(Icon::Full), "Pantalla completa", "F", true, Action::Fullscreen);
        ui.separator();
        theme::submenu(ui, "Modificar", |ui| {
            mitem(ui, out, Some(Icon::Undo), "Deshacer", "Ctrl+Z", can_undo && has, Action::Undo);
            ui.separator();
            mitem(ui, out, Some(Icon::RotL), "Rotar a la izquierda", "Ctrl+Mayús+J", has, Action::Transform(Op::Rot270));
            mitem(ui, out, Some(Icon::RotR), "Rotar a la derecha", "Ctrl+J", has, Action::Transform(Op::Rot90));
            mitem(ui, out, None, "Rotar 180°", "", has, Action::Transform(Op::Rot180));
            mitem(ui, out, Some(Icon::FlipH), "Voltear horizontalmente", "Ctrl+H", has, Action::Transform(Op::FlipH));
            mitem(ui, out, Some(Icon::FlipV), "Voltear verticalmente", "Ctrl+Mayús+V", has, Action::Transform(Op::FlipV));
            ui.separator();
            mitem(ui, out, Some(Icon::Resize), "Redimensionar...", "Ctrl+R", has, Action::Resize);
            mitem(ui, out, Some(Icon::Crop), "Recortar a la selección", "Ctrl+X", has_sel && has, Action::Crop);
            ui.separator();
            mitem(ui, out, Some(Icon::Adjust), "Ajustes de color...", "Ctrl+Mayús+A", has, Action::Adjust);
            mitem(ui, out, None, "Autocontraste", "", has, Action::ApplyFilter(FilterOp::AutoContrast));
            mitem(ui, out, None, "Escala de grises", "", has, Action::ApplyFilter(FilterOp::Gray));
            mitem(ui, out, None, "Negativo", "", has, Action::ApplyFilter(FilterOp::Negative));
            mitem(ui, out, None, "Enfocar", "", has, Action::ApplyFilter(FilterOp::Sharpen));
            mitem(ui, out, None, "Desenfocar", "", has, Action::ApplyFilter(FilterOp::Blur));
        });
        mitem(ui, out, Some(Icon::Edit), "Editar con programa externo", "Ctrl+E", has, Action::Edit);
        mitem(ui, out, None, "Abrir con la aplicación predeterminada", "", has, Action::OpenDefault);
        ui.separator();
        mitem(ui, out, Some(Icon::Copy), "Copiar imagen", "Ctrl+C", has, Action::CopyImage);
        mitem(ui, out, Some(Icon::Paste), "Pegar imagen", "Ctrl+V", true, Action::PasteImage);
        mitem(ui, out, Some(Icon::Save), "Guardar", "", modified, Action::Save);
        mitem(ui, out, Some(Icon::Save), "Guardar como...", "Ctrl+S", has, Action::SaveAs(None));
        mitem(ui, out, Some(Icon::SaveMoz), "Guardar como JPEG MozJPEG...", "Ctrl+Mayús+S", has, Action::SaveAs(Some(SaveFormat::MozJpeg)));
        mitem(ui, out, Some(Icon::Print), "Imprimir...", "Ctrl+P", has, Action::Print);
        theme::submenu(ui, "Fondo de escritorio", |ui| {
            mitem(ui, out, None, "Centrado", "", true, Action::Wallpaper(WallMode::Center));
            mitem(ui, out, None, "Mosaico", "Ctrl+W", true, Action::Wallpaper(WallMode::Tile));
            mitem(ui, out, None, "Ajustado (llenar)", "", true, Action::Wallpaper(WallMode::Fill));
            mitem(ui, out, None, "Estirado", "", true, Action::Wallpaper(WallMode::Stretch));
            ui.separator();
            mitem(ui, out, None, "Restaurar fondo anterior", "", true, Action::RestoreWallpaper);
        });
        ui.separator();
        mitem(ui, out, Some(Icon::Rename), "Renombrar...", "F2", has, Action::Rename);
        mitem(ui, out, Some(Icon::Delete), "Eliminar", "Supr", has, Action::Delete(false));
        mitem(ui, out, Some(Icon::Props), "Propiedades...", "Alt+Intro", has, Action::Props);
        ui.separator();
        theme::submenu(ui, "Ver", |ui| {
            mcheck(ui, out, tbv, "Barra de herramientas", "Ctrl+T", Action::ToggleToolbar);
            mcheck(ui, out, sbv, "Barra de estado", "Ctrl+B", Action::ToggleStatus);
            mcheck(ui, out, show_info, "Mostrar información", "I", Action::VInfo);
            mcheck(ui, out, dark, "Modo oscuro", "Ctrl+Mayús+D", Action::ToggleDark);
        });
        mitem(ui, out, Some(Icon::Options), "Opciones...", "Ctrl+O", true, Action::Options);
        ui.separator();
        mitem(ui, out, None, "Cerrar", "Ctrl+Q", true, Action::Exit);
    });
    let _ = Mode::Viewer;
}

fn mitem(ui: &mut egui::Ui, out: &mut Vec<Action>, ic: Option<Icon>, t: &str, k: &str, en: bool, a: Action) {
    if theme::menu_item(ui, ic, t, k, en).clicked() {
        out.push(a);
        ui.close_menu();
    }
}

fn mcheck(ui: &mut egui::Ui, out: &mut Vec<Action>, on: bool, t: &str, k: &str, a: Action) {
    if theme::menu_check(ui, on, t, k).clicked() {
        out.push(a);
        ui.close_menu();
    }
}
