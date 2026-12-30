//! Ventana del explorador: árbol de carpetas, vista previa y lista de archivos.

use crate::app::{Action, App, Mode};
use crate::dialogs::{self, Dialog};
use crate::fileops::{self, WallMode};
use crate::imaging::{self, ImageInfo};
use crate::jpegtran::Op;
use crate::settings::{Filter, Settings, SortKey, UiStyle, ViewMode};
use crate::theme::{self, Icon};
use eframe::egui::{self, Color32, Key, Pos2, Rect, Sense, Stroke, StrokeKind};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: Option<SystemTime>,
    pub is_image: bool,
    pub ext: String,
}

pub struct BrowserState {
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
    pub selected: HashSet<usize>,
    pub focus: Option<usize>,
    pub anchor: Option<usize>,
    pub history: Vec<PathBuf>,
    pub hist_pos: usize,
    pub address: String,
    pub infos: HashMap<PathBuf, ImageInfo>,
    pub descs: HashMap<String, String>,
    pub expanded: HashSet<PathBuf>,
    pub tree_cache: HashMap<PathBuf, Vec<PathBuf>>,
    pub scroll_to_focus: bool,
    pub tree_scroll: bool,
    dir_mtime: Option<SystemTime>,
    last_check: Instant,
    pub cols: usize,
    pub page_rows: usize,
    type_ahead: (String, Instant),
    scroll_y: f32,
    view_h: f32,
    pub drag_count: usize,
}

pub fn fmt_time(t: Option<SystemTime>) -> String {
    match t {
        Some(t) => {
            let dt: chrono::DateTime<chrono::Local> = t.into();
            dt.format("%d/%m/%Y %H:%M").to_string()
        }
        None => String::new(),
    }
}

pub fn match_filter(name: &str, patterns: &str) -> bool {
    let n = name.to_lowercase();
    patterns.split([';', ',', ' ']).map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()).any(|p| glob(&p, &n))
}

fn glob(p: &str, s: &str) -> bool {
    let (p, s): (Vec<char>, Vec<char>) = (p.chars().collect(), s.chars().collect());
    let (mut pi, mut si, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while si < s.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == s[si]) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = si;
            pi += 1;
        } else if let Some(st) = star {
            pi = st + 1;
            mark += 1;
            si = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

impl BrowserState {
    pub fn new() -> Self {
        BrowserState {
            dir: PathBuf::new(),
            entries: vec![],
            selected: HashSet::new(),
            focus: None,
            anchor: None,
            history: vec![],
            hist_pos: 0,
            address: String::new(),
            infos: HashMap::new(),
            descs: HashMap::new(),
            expanded: HashSet::new(),
            tree_cache: HashMap::new(),
            scroll_to_focus: false,
            tree_scroll: false,
            dir_mtime: None,
            last_check: Instant::now(),
            cols: 1,
            page_rows: 5,
            type_ahead: (String::new(), Instant::now()),
            scroll_y: 0.0,
            view_h: 400.0,
            drag_count: 0,
        }
    }

    pub fn load_dir(&mut self, dir: &Path, s: &Settings, push_history: bool) -> Result<(), String> {
        let rd = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
        let changed_dir = self.dir != dir;
        let mut entries = vec![];
        for e in rd.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name == "descript.ion" {
                continue;
            }
            if !s.show_hidden && fileops::is_hidden(&path) {
                continue;
            }
            let md = std::fs::metadata(&path).ok();
            let is_dir = md.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            if is_dir && !s.show_folders {
                continue;
            }
            let is_image = !is_dir && imaging::is_image(&path);
            if !is_dir {
                match s.filter {
                    Filter::All => {}
                    Filter::Images => {
                        if !is_image {
                            continue;
                        }
                    }
                    Filter::Custom => {
                        if !match_filter(&name, &s.filter_custom) {
                            continue;
                        }
                    }
                }
            }
            entries.push(Entry {
                ext: imaging::ext_lower(&path),
                size: md.as_ref().map(|m| m.len()).unwrap_or(0),
                mtime: md.as_ref().and_then(|m| m.modified().ok()),
                path,
                name,
                is_dir,
                is_image,
            });
        }
        if s.sort_key == SortKey::Props {
            for e in entries.iter().filter(|e| e.is_image) {
                if !self.infos.contains_key(&e.path) {
                    let i = imaging::read_info(&e.path);
                    if i.ok {
                        self.infos.insert(e.path.clone(), i);
                    }
                }
            }
        }
        let infos = &self.infos;
        let key = s.sort_key;
        let desc = s.sort_desc;
        entries.sort_by(|a, b| {
            use std::cmp::Ordering;
            match (a.is_dir, b.is_dir) {
                (true, false) => return Ordering::Less,
                (false, true) => return Ordering::Greater,
                _ => {}
            }
            let by_name = || natord::compare_ignore_case(&a.name, &b.name);
            let o = if a.is_dir {
                by_name()
            } else {
                match key {
                    SortKey::Name => by_name(),
                    SortKey::Ext => a.ext.cmp(&b.ext).then_with(by_name),
                    SortKey::Size => a.size.cmp(&b.size).then_with(by_name),
                    SortKey::Date => a.mtime.cmp(&b.mtime).then_with(by_name),
                    SortKey::Props => {
                        let pa = infos.get(&a.path).map(|i| i.width as u64 * i.height as u64).unwrap_or(0);
                        let pb = infos.get(&b.path).map(|i| i.width as u64 * i.height as u64).unwrap_or(0);
                        pa.cmp(&pb).then_with(by_name)
                    }
                }
            };
            if desc && !a.is_dir {
                o.reverse()
            } else {
                o
            }
        });
        self.entries = entries;
        self.dir = dir.to_path_buf();
        self.address = dir.to_string_lossy().to_string();
        self.descs = fileops::read_descriptions(dir);
        self.dir_mtime = std::fs::metadata(dir).ok().and_then(|m| m.modified().ok());
        self.last_check = Instant::now();
        if changed_dir {
            self.selected.clear();
            self.focus = None;
            self.anchor = None;
            self.scroll_y = 0.0;
            self.scroll_to_focus = true;
            self.tree_scroll = true;
            self.expand_to(dir);
        }
        if push_history && (self.history.get(self.hist_pos).map(|p| p != dir).unwrap_or(true)) {
            if !self.history.is_empty() {
                self.history.truncate(self.hist_pos + 1);
            }
            self.history.push(dir.to_path_buf());
            self.hist_pos = self.history.len() - 1;
        }
        Ok(())
    }

    pub fn dir_changed_on_disk(&mut self) -> bool {
        if self.last_check.elapsed().as_secs_f32() < 2.0 {
            return false;
        }
        self.last_check = Instant::now();
        let m = std::fs::metadata(&self.dir).ok().and_then(|m| m.modified().ok());
        if m != self.dir_mtime {
            self.dir_mtime = m;
            self.tree_cache.remove(&self.dir);
            return true;
        }
        false
    }

    pub fn expand_to(&mut self, dir: &Path) {
        let mut p = dir.parent();
        while let Some(d) = p {
            self.expanded.insert(d.to_path_buf());
            p = d.parent();
        }
    }

    pub fn selected_paths(&self) -> Vec<PathBuf> {
        let mut v: Vec<usize> = self.selected.iter().copied().filter(|&i| i < self.entries.len()).collect();
        v.sort();
        v.into_iter().map(|i| self.entries[i].path.clone()).collect()
    }

    pub fn selected_images(&self) -> Vec<PathBuf> {
        let mut v: Vec<usize> = self.selected.iter().copied().filter(|&i| i < self.entries.len() && self.entries[i].is_image).collect();
        v.sort();
        v.into_iter().map(|i| self.entries[i].path.clone()).collect()
    }

    /// Imágenes seleccionadas, o todas si no hay ninguna seleccionada.
    pub fn target_images(&self) -> Vec<PathBuf> {
        let s = self.selected_images();
        if s.is_empty() {
            self.image_paths()
        } else {
            s
        }
    }

    pub fn image_paths(&self) -> Vec<PathBuf> {
        self.entries.iter().filter(|e| e.is_image).map(|e| e.path.clone()).collect()
    }

    pub fn focus_path(&self) -> Option<PathBuf> {
        self.focus.and_then(|i| self.entries.get(i)).map(|e| e.path.clone())
    }

    pub fn focus_image(&self) -> Option<PathBuf> {
        self.focus.and_then(|i| self.entries.get(i)).filter(|e| e.is_image).map(|e| e.path.clone()).or_else(|| self.selected_images().first().cloned())
    }

    pub fn select_only(&mut self, i: usize) {
        self.selected.clear();
        if i < self.entries.len() {
            self.selected.insert(i);
            self.focus = Some(i);
            self.anchor = Some(i);
        }
    }

    pub fn select_only_path(&mut self, p: &Path) {
        if let Some(i) = self.entries.iter().position(|e| e.path == p) {
            self.select_only(i);
            self.scroll_to_focus = true;
        }
    }

    pub fn select_index_clamped(&mut self, i: usize) {
        if self.entries.is_empty() {
            return;
        }
        self.select_only(i.min(self.entries.len() - 1));
        self.scroll_to_focus = true;
    }

    pub fn restore_selection(&mut self, sel: &[PathBuf], focus: Option<&Path>) {
        self.selected.clear();
        let set: HashSet<&PathBuf> = sel.iter().collect();
        for (i, e) in self.entries.iter().enumerate() {
            if set.contains(&e.path) {
                self.selected.insert(i);
            }
        }
        self.focus = focus.and_then(|f| self.entries.iter().position(|e| e.path == f));
        if self.focus.is_none() {
            self.focus = self.selected.iter().min().copied();
        }
    }

    fn click(&mut self, i: usize, m: egui::Modifiers) {
        if m.shift {
            let a = self.anchor.unwrap_or(i);
            if !m.command {
                self.selected.clear();
            }
            for k in a.min(i)..=a.max(i) {
                self.selected.insert(k);
            }
            self.focus = Some(i);
        } else if m.command {
            if !self.selected.remove(&i) {
                self.selected.insert(i);
            }
            self.focus = Some(i);
            self.anchor = Some(i);
        } else {
            self.select_only(i);
        }
    }

    fn move_focus(&mut self, to: isize, m: egui::Modifiers) {
        if self.entries.is_empty() {
            return;
        }
        let to = to.clamp(0, self.entries.len() as isize - 1) as usize;
        if m.shift {
            let a = self.anchor.unwrap_or(self.focus.unwrap_or(0));
            self.selected.clear();
            for k in a.min(to)..=a.max(to) {
                self.selected.insert(k);
            }
            self.focus = Some(to);
        } else if m.command {
            self.focus = Some(to);
        } else {
            self.select_only(to);
        }
        self.scroll_to_focus = true;
    }

    fn total_selected_size(&self) -> u64 {
        self.selected.iter().filter_map(|&i| self.entries.get(i)).filter(|e| !e.is_dir).map(|e| e.size).sum()
    }
}

// ------------------------------------------------------------------ acciones del explorador

pub fn run_action(app: &mut App, ctx: &egui::Context, a: Action) {
    let b = &mut app.b;
    match a {
        Action::Navigate(p) => {
            if p.is_dir() {
                app.navigate(&p, true);
            } else if p.is_file() {
                if let Some(d) = p.parent() {
                    app.navigate(&d.to_path_buf(), true);
                }
                app.b.select_only_path(&p);
            } else {
                app.error("Ir a", format!("No existe «{}».", p.display()));
            }
        }
        Action::SelectPath(p) => b.select_only_path(&p),
        Action::Back => {
            if b.hist_pos > 0 {
                b.hist_pos -= 1;
                let d = b.history[b.hist_pos].clone();
                let child = app.b.dir.clone();
                app.navigate(&d, false);
                app.b.select_only_path(&child);
            }
        }
        Action::Forward => {
            if b.hist_pos + 1 < b.history.len() {
                b.hist_pos += 1;
                let d = b.history[b.hist_pos].clone();
                app.navigate(&d, false);
            }
        }
        Action::Up => {
            if let Some(p) = b.dir.parent().map(|p| p.to_path_buf()) {
                let child = b.dir.clone();
                app.navigate(&p, true);
                app.b.select_only_path(&child);
            }
        }
        Action::Home => {
            if let Some(h) = dirs::home_dir() {
                app.navigate(&h, true);
            }
        }
        Action::Goto => app.dialogs.push(Dialog::folder_pick(dialogs::FolderPurpose::Goto, &b.dir, &app.s)),
        Action::Refresh => {
            app.b.tree_cache.clear();
            app.refresh();
        }
        Action::OpenSelected => {
            let Some(i) = b.focus.or_else(|| b.selected.iter().min().copied()) else { return };
            let Some(e) = b.entries.get(i).cloned() else { return };
            if e.is_dir {
                app.navigate(&e.path, true);
            } else if e.is_image {
                open_images(app, Some(e.path), false);
            } else if let Err(err) = fileops::open_default(&e.path) {
                app.error("Abrir", err);
            }
        }
        Action::ViewSelected => {
            let f = b.focus_image();
            open_images(app, f, false);
        }
        Action::Slideshow => {
            let sel = app.b.selected_images();
            let (list, start) = if sel.len() > 1 { (sel, 0) } else { (app.b.image_paths(), 0) };
            if list.is_empty() {
                app.message("Presentación", "No hay imágenes en esta carpeta.");
            } else {
                app.actions.push(Action::OpenViewer(list, start, true));
            }
        }
        Action::OpenDefault => {
            for p in b.selected_paths().iter().take(10) {
                if let Err(e) = fileops::open_default(p) {
                    app.error("Abrir", e);
                    break;
                }
            }
        }
        Action::Edit => {
            let imgs = b.selected_images();
            if imgs.is_empty() {
                app.message("Editar", "Seleccione una o más imágenes.");
            } else if let Err(e) = fileops::open_in_editor(&imgs, &app.s.external_editor) {
                app.error("Editar", e);
            }
        }
        Action::OpenFile => app.dialogs.push(Dialog::file_open(&b.dir)),
        Action::NewFolder => app.dialogs.push(Dialog::Input {
            title: "Nueva carpeta".into(),
            label: "Nombre de la nueva carpeta:".into(),
            text: "Nueva carpeta".into(),
            purpose: dialogs::InputPurpose::NewFolder,
            focus_set: false,
        }),
        Action::Acquire => {
            if let Err(e) = fileops::acquire() {
                app.error("Adquirir", e);
            }
        }
        Action::Print => {
            let imgs = b.target_images();
            if imgs.is_empty() {
                app.message("Imprimir", "No hay imágenes para imprimir.");
            } else {
                app.dialogs.push(Dialog::print(imgs, None));
            }
        }
        Action::Props => {
            let sel = b.selected_paths();
            let sel = if sel.is_empty() { vec![b.dir.clone()] } else { sel };
            app.dialogs.push(dialogs::properties_dialog(&sel));
        }
        Action::Cut | Action::Copy => {
            let sel = b.selected_paths();
            if !sel.is_empty() {
                let cut = a == Action::Cut;
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set().file_list(&sel);
                }
                app.status = format!("{} elemento(s) {} al portapapeles", sel.len(), if cut { "cortado(s)" } else { "copiado(s)" });
                app.file_clip = Some((sel, cut));
            }
        }
        Action::Paste => {
            let (files, cut) = match &app.file_clip {
                Some((f, c)) => (f.clone(), *c),
                None => {
                    let f = arboard::Clipboard::new().ok().and_then(|mut c| c.get().file_list().ok()).unwrap_or_default();
                    (f, false)
                }
            };
            let files: Vec<PathBuf> = files.into_iter().filter(|p| p.exists()).collect();
            if files.is_empty() {
                // ¿hay una imagen en el portapapeles? → guardarla como archivo nuevo
                if let Some(img) = arboard::Clipboard::new().ok().and_then(|mut c| c.get_image().ok()) {
                    if let Some(buf) = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned()) {
                        let p = imaging::unique_path(&app.b.dir.join("Imagen pegada.png"));
                        match image::DynamicImage::ImageRgba8(buf).save(&p) {
                            Ok(()) => {
                                app.refresh();
                                app.b.select_only_path(&p);
                            }
                            Err(e) => app.error("Pegar", e.to_string()),
                        }
                    }
                }
                return;
            }
            let dest = app.b.dir.clone();
            if cut {
                app.file_clip = None;
            }
            app.copy_move(files, dest, cut);
        }
        Action::Delete(perm) => {
            let sel = b.selected_paths();
            if sel.is_empty() {
                return;
            }
            let what = if sel.len() == 1 { format!("«{}»", fileops::file_name(&sel[0])) } else { format!("estos {} elementos", sel.len()) };
            let perm = perm || !app.s.use_trash;
            if perm {
                app.confirm("Confirmar eliminación", format!("¿Está seguro de que desea eliminar definitivamente {what}?\nNo se podrá deshacer."), Action::DoDelete(sel, true));
            } else if app.s.confirm_delete {
                app.confirm("Confirmar eliminación", format!("¿Desea enviar {what} a la papelera?"), Action::DoDelete(sel, false));
            } else {
                app.do_delete(&sel, false);
            }
        }
        Action::Rename if b.selected.len() > 1 => {
            // varios archivos: renombrado por lotes con comodines
            let sel = b.selected_paths().into_iter().filter(|p| p.is_file()).collect::<Vec<_>>();
            if !sel.is_empty() {
                app.dialogs.push(Dialog::RenameSeries(dialogs::RenameSeriesState::new(sel)));
            }
        }
        Action::Rename => {
            let Some(p) = b.focus_path().filter(|_| !b.selected.is_empty()) else { return };
            app.dialogs.push(Dialog::rename(&p));
        }
        Action::RenameSeries => {
            let sel = b.selected_paths().into_iter().filter(|p| p.is_file()).collect::<Vec<_>>();
            if sel.is_empty() {
                app.message("Renombrar por lotes", "Seleccione los archivos que quiere renombrar.");
            } else {
                app.dialogs.push(Dialog::RenameSeries(dialogs::RenameSeriesState::new(sel)));
            }
        }
        Action::CopyTo | Action::MoveTo => {
            let sel = b.selected_paths();
            if sel.is_empty() {
                return;
            }
            let purpose = if a == Action::MoveTo { dialogs::FolderPurpose::MoveTo(sel) } else { dialogs::FolderPurpose::CopyTo(sel) };
            let start = app.s.recent_copy_dirs.first().map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(|| b.dir.clone());
            app.dialogs.push(Dialog::folder_pick(purpose, &start, &app.s));
        }
        Action::SelectAll => {
            b.selected = (0..b.entries.len()).collect();
        }
        Action::SelectImages => {
            b.selected = b.entries.iter().enumerate().filter(|(_, e)| e.is_image).map(|(i, _)| i).collect();
        }
        Action::InvertSel => {
            b.selected = (0..b.entries.len()).filter(|i| !b.selected.contains(i)).collect();
        }
        Action::SelectNone => b.selected.clear(),
        Action::Description => {
            let sel = b.selected_paths().into_iter().filter(|p| p.is_file()).collect::<Vec<_>>();
            if sel.is_empty() {
                return;
            }
            let text = b.descs.get(&fileops::file_name(&sel[0])).cloned().unwrap_or_default();
            app.dialogs.push(Dialog::Description { paths: sel, text });
        }
        Action::ToggleToolbar => app.s.show_toolbar = !app.s.show_toolbar,
        Action::ToggleStatus => app.s.show_statusbar = !app.s.show_statusbar,
        Action::ToggleTree => app.s.show_tree = !app.s.show_tree,
        Action::TogglePreview => app.s.show_preview = !app.s.show_preview,
        Action::TogglePreviewSide => {
            app.s.preview_right = !app.s.preview_right;
            app.s.show_preview = true;
        }
        Action::SetMode(m) => {
            app.s.mode = m;
            app.b.scroll_to_focus = true;
        }
        Action::SetSort(k) => {
            if app.s.sort_key == k {
                app.s.sort_desc = !app.s.sort_desc;
            } else {
                app.s.sort_key = k;
                app.s.sort_desc = false;
            }
            app.refresh();
            app.b.scroll_to_focus = true;
        }
        Action::ToggleSortDesc => {
            app.s.sort_desc = !app.s.sort_desc;
            app.refresh();
        }
        Action::ThumbSize(px) => {
            app.s.thumb_size = px;
            app.b.scroll_to_focus = true;
        }
        Action::FilterDlg => app.dialogs.push(Dialog::Filter { filter: app.s.filter, custom: app.s.filter_custom.clone(), hidden: app.s.show_hidden, folders: app.s.show_folders }),
        Action::AddFavorite => {
            let d = app.b.dir.to_string_lossy().to_string();
            if !app.s.favorites.contains(&d) {
                app.s.favorites.push(d);
                app.s.save();
            }
            app.status = "Carpeta añadida a favoritos.".into();
        }
        Action::OrganizeFavorites => app.dialogs.push(Dialog::Favorites { sel: None }),
        Action::Convert => {
            let imgs = b.target_images();
            if imgs.is_empty() {
                app.message("Convertir", "No hay imágenes seleccionadas.");
            } else {
                app.dialogs.push(Dialog::Convert(Box::new(dialogs::ConvertState::new(imgs, &app.s))));
            }
        }
        Action::RotateDlg => {
            let imgs = b.target_images();
            if imgs.is_empty() {
                app.message("Rotar / voltear", "No hay imágenes seleccionadas.");
            } else {
                app.dialogs.push(Dialog::Rotate { paths: imgs, op: Op::Rot90, lossless: true });
            }
        }
        Action::QuickRotate(op) => {
            let imgs = b.selected_images();
            if imgs.is_empty() {
                return;
            }
            dialogs::start_rotate_job(app, imgs, op, true);
            if let Some(Dialog::Progress(h)) = app.dialogs.last() {
                h.lock().unwrap().auto_close = true;
            }
        }
        Action::BatchResize => {
            let imgs = b.target_images();
            if imgs.is_empty() {
                app.message("Redimensionar", "No hay imágenes seleccionadas.");
            } else {
                app.dialogs.push(Dialog::BatchResize(Box::new(dialogs::BatchResizeState::new(imgs))));
            }
        }
        Action::MozOptimize => {
            let imgs: Vec<PathBuf> = b.target_images().into_iter().filter(|p| imaging::is_jpeg(p)).collect();
            if imgs.is_empty() {
                app.message("Optimizar con MozJPEG", "No hay archivos JPEG seleccionados.");
            } else {
                let n = imgs.len();
                app.confirm(
                    "Optimizar con MozJPEG",
                    format!("Se recomprimirán sin pérdida {n} archivo(s) JPEG con MozJPEG\n(tablas Huffman optimizadas y codificación progresiva).\nLa calidad de imagen no cambia. ¿Continuar?"),
                    Action::DoMozOptimize(imgs),
                );
            }
        }
        Action::ShowInFm => {
            let p = b.focus_path().unwrap_or_else(|| b.dir.clone());
            if let Err(e) = fileops::show_in_file_manager(&p) {
                app.error("Gestor de archivos", e);
            }
        }
        Action::Terminal => {
            if let Err(e) = fileops::open_terminal(&b.dir) {
                app.error("Terminal", e);
            }
        }
        _ => {}
    }
    let _ = ctx;
}

/// Abre el visor con la imagen indicada (o la selección múltiple).
pub fn open_images(app: &mut App, focus: Option<PathBuf>, slideshow: bool) {
    let sel = app.b.selected_images();
    let (list, idx) = if sel.len() > 1 {
        let i = focus.as_ref().and_then(|f| sel.iter().position(|p| p == f)).unwrap_or(0);
        (sel, i)
    } else {
        let all = app.b.image_paths();
        let i = focus.as_ref().and_then(|f| all.iter().position(|p| p == f)).unwrap_or(0);
        (all, i)
    };
    if !list.is_empty() {
        app.actions.push(Action::OpenViewer(list, idx, slideshow));
    }
}

// ------------------------------------------------------------------ interfaz

pub fn ui(app: &mut App, ctx: &egui::Context) {
    let pal = theme::pal(ctx);
    keyboard(app, ctx);

    let classic = theme::classic();
    let m = if classic { 2 } else { 6 };
    egui::TopBottomPanel::top("menubar")
        .frame(egui::Frame::new().fill(pal.face).inner_margin(egui::Margin::symmetric(if classic { 2 } else { 4 }, if classic { 1 } else { 3 })))
        .show_separator_line(classic)
        .show(ctx, |ui| {
            egui::menu::bar(ui, |ui| menus(app, ui));
        });
    if app.s.show_toolbar {
        egui::TopBottomPanel::top("toolbar")
            .frame(egui::Frame::new().fill(pal.face).inner_margin(egui::Margin::symmetric(if classic { 3 } else { 6 }, 2)))
            .show_separator_line(classic)
            .show(ctx, |ui| {
                if classic {
                    let r = ui.max_rect();
                    theme::bevel(ui.painter(), r.expand(2.0), &pal, true, false);
                }
                toolbar(app, ui);
            });
    }
    egui::TopBottomPanel::top("addressbar")
        .frame(egui::Frame::new().fill(pal.face).inner_margin(egui::Margin::symmetric(if classic { 4 } else { 8 }, if classic { 3 } else { 5 })))
        .show_separator_line(classic)
        .show(ctx, |ui| {
            address_bar(app, ui);
        });
    if app.s.show_statusbar {
        egui::TopBottomPanel::bottom("statusbar")
            .frame(egui::Frame::new().fill(pal.face).inner_margin(egui::Margin::symmetric(if classic { 2 } else { 6 }, 2)))
            .show_separator_line(classic)
            .show(ctx, |ui| {
                status_bar(app, ui);
            });
    }
    let preview_left = app.s.show_preview && !app.s.preview_right;
    let preview_right = app.s.show_preview && app.s.preview_right;
    if app.s.show_tree || preview_left {
        let resp = egui::SidePanel::left("left")
            .resizable(true)
            .default_width(app.s.left_panel_width)
            .width_range(160.0..=600.0)
            .show_separator_line(classic)
            .frame(egui::Frame::new().fill(pal.face).inner_margin(egui::Margin::same(m)))
            .show(ctx, |ui| left_panel(app, ui));
        app.s.left_panel_width = resp.response.rect.width();
    }
    if preview_right {
        let resp = egui::SidePanel::right("right")
            .resizable(true)
            .default_width(app.s.right_panel_width)
            .width_range(160.0..=700.0)
            .show_separator_line(classic)
            .frame(egui::Frame::new().fill(pal.face).inner_margin(egui::Margin::same(m)))
            .show(ctx, |ui| preview_panel(app, ui));
        app.s.right_panel_width = resp.response.rect.width();
    }
    egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.face).inner_margin(egui::Margin::same(m))).show(ctx, |ui| {
        file_view(app, ui);
    });

    // indicador al arrastrar archivos
    if let Some(n) = egui::DragAndDrop::payload::<Vec<PathBuf>>(ctx).map(|p| p.len()) {
        app.b.drag_count = n;
        if let Some(pos) = ctx.pointer_hover_pos() {
            let copy = ctx.input(|i| i.modifiers.command);
            egui::Area::new(egui::Id::new("dnd-tip")).fixed_pos(pos + egui::vec2(14.0, 10.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(format!("{} {n} elemento(s) (Ctrl = copiar)", if copy { "Copiar" } else { "Mover" }));
                });
            });
        }
    }
}

fn keyboard(app: &mut App, ctx: &egui::Context) {
    if !app.dialogs.is_empty() || ctx.wants_keyboard_input() {
        return;
    }
    let b = &mut app.b;
    let n = b.entries.len() as isize;
    if n == 0 {
        return;
    }
    let cols = b.cols.max(1) as isize;
    let cur = b.focus.map(|f| f as isize).unwrap_or(-1);
    let list_mode = app.s.mode == ViewMode::List;
    let details = app.s.mode == ViewMode::Details;
    let (h_step, v_step) = if list_mode {
        (b.page_rows.max(1) as isize, 1)
    } else if details {
        (1, 1)
    } else {
        (1, cols)
    };
    let page = if details || list_mode { b.page_rows.max(1) as isize } else { cols * b.page_rows.max(1) as isize };
    let mut moves: Vec<(isize, egui::Modifiers)> = vec![];
    let mut typed = String::new();
    ctx.input(|i| {
        for e in &i.events {
            match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } if !modifiers.alt => {
                    let to = match key {
                        Key::ArrowRight if !details => Some(cur + h_step),
                        Key::ArrowLeft if !details => Some(cur - h_step),
                        Key::ArrowDown => Some(cur + v_step),
                        Key::ArrowUp => Some(if cur < 0 { 0 } else { cur - v_step }),
                        Key::Home => Some(0),
                        Key::End => Some(n - 1),
                        Key::PageDown => Some(cur + page),
                        Key::PageUp => Some(cur - page),
                        _ => None,
                    };
                    if let Some(t) = to {
                        moves.push((t.max(0), *modifiers));
                    }
                }
                egui::Event::Text(t) if !i.modifiers.command && !i.modifiers.alt => typed.push_str(t),
                _ => {}
            }
        }
    });
    for (t, m) in moves {
        b.move_focus(t, m);
    }
    if !typed.trim().is_empty() {
        if b.type_ahead.1.elapsed().as_secs_f32() > 1.0 {
            b.type_ahead.0.clear();
        }
        b.type_ahead.0.push_str(&typed.to_lowercase());
        b.type_ahead.1 = Instant::now();
        let pref = b.type_ahead.0.clone();
        let start = b.focus.map(|f| if pref.chars().count() == 1 { f + 1 } else { f }).unwrap_or(0);
        let len = b.entries.len();
        if let Some(k) = (0..len).map(|k| (start + k) % len).find(|&k| b.entries[k].name.to_lowercase().starts_with(&pref)) {
            b.select_only(k);
            b.scroll_to_focus = true;
        }
    }
}

fn mi(ui: &mut egui::Ui, icon: Option<Icon>, text: &str, sc: &str, enabled: bool, out: &mut Vec<Action>, a: Action) {
    if theme::menu_item(ui, icon, text, sc, enabled).clicked() {
        out.push(a);
        ui.close_menu();
    }
}

fn check(ui: &mut egui::Ui, on: bool, text: &str, sc: &str, out: &mut Vec<Action>, a: Action) {
    if theme::menu_check(ui, on, text, sc).clicked() {
        out.push(a);
        ui.close_menu();
    }
}

fn radio(ui: &mut egui::Ui, on: bool, text: &str, sc: &str, out: &mut Vec<Action>, a: Action) {
    if theme::menu_radio(ui, on, text, sc).clicked() {
        out.push(a);
        ui.close_menu();
    }
}

pub fn mode_items(ui: &mut egui::Ui, s: &Settings, out: &mut Vec<Action>) {
    for (m, t, k) in [
        (ViewMode::Thumbs, "Miniaturas", "Ctrl+1"),
        (ViewMode::Large, "Iconos grandes", "Ctrl+2"),
        (ViewMode::Small, "Iconos pequeños", "Ctrl+3"),
        (ViewMode::List, "Lista", "Ctrl+4"),
        (ViewMode::Details, "Detalles", "Ctrl+5"),
    ] {
        radio(ui, s.mode == m, t, k, out, Action::SetMode(m));
    }
}

pub fn sort_items(ui: &mut egui::Ui, s: &Settings, out: &mut Vec<Action>) {
    for (k, t) in [
        (SortKey::Name, "por nombre"),
        (SortKey::Ext, "por tipo (extensión)"),
        (SortKey::Size, "por tamaño"),
        (SortKey::Date, "por fecha"),
        (SortKey::Props, "por propiedades de imagen"),
    ] {
        radio(ui, s.sort_key == k, t, "", out, Action::SetSort(k));
    }
    ui.separator();
    check(ui, s.sort_desc, "Orden descendente", "", out, Action::ToggleSortDesc);
}

fn wallpaper_items(ui: &mut egui::Ui, out: &mut Vec<Action>) {
    mi(ui, None, "Centrado", "", true, out, Action::Wallpaper(WallMode::Center));
    mi(ui, None, "Mosaico", "", true, out, Action::Wallpaper(WallMode::Tile));
    mi(ui, None, "Ajustado (llenar)", "", true, out, Action::Wallpaper(WallMode::Fill));
    mi(ui, None, "Estirado", "", true, out, Action::Wallpaper(WallMode::Stretch));
    ui.separator();
    mi(ui, None, "Restaurar fondo anterior", "", true, out, Action::RestoreWallpaper);
}

fn menus(app: &mut App, ui: &mut egui::Ui) {
    let mut out = vec![];
    let has_sel = !app.b.selected.is_empty();
    let has_img = !app.b.selected_images().is_empty();
    let s = app.s.clone();
    ui.menu_button("Archivo", |ui| {
        mi(ui, Some(Icon::FolderOpen), "Abrir...", "Ctrl+O", true, &mut out, Action::OpenFile);
        mi(ui, Some(Icon::NewFolder), "Nueva carpeta...", "Ctrl+N", true, &mut out, Action::NewFolder);
        ui.separator();
        mi(ui, None, "Adquirir (escáner)...", "", true, &mut out, Action::Acquire);
        mi(ui, Some(Icon::Print), "Imprimir...", "Ctrl+P", true, &mut out, Action::Print);
        ui.separator();
        mi(ui, Some(Icon::Props), "Propiedades", "Alt+Intro", true, &mut out, Action::Props);
        ui.separator();
        theme::submenu(ui, "Carpetas recientes", |ui| {
            if s.recent_folders.is_empty() {
                theme::menu_item(ui, None, "(vacío)", "", false);
            }
            for d in s.recent_folders.iter() {
                mi(ui, Some(Icon::Folder), d, "", true, &mut out, Action::Navigate(PathBuf::from(d)));
            }
        });
        ui.separator();
        mi(ui, None, "Salir", "Ctrl+Q", true, &mut out, Action::Exit);
    });
    ui.menu_button("Edición", |ui| {
        mi(ui, Some(Icon::Cut), "Cortar", "Ctrl+X", has_sel, &mut out, Action::Cut);
        mi(ui, Some(Icon::Copy), "Copiar", "Ctrl+C", has_sel, &mut out, Action::Copy);
        mi(ui, Some(Icon::Paste), "Pegar", "Ctrl+V", true, &mut out, Action::Paste);
        ui.separator();
        mi(ui, Some(Icon::Delete), "Eliminar", "Supr", has_sel, &mut out, Action::Delete(false));
        mi(ui, None, "Eliminar definitivamente", "Mayús+Supr", has_sel, &mut out, Action::Delete(true));
        mi(ui, Some(Icon::Rename), "Renombrar", "F2", has_sel, &mut out, Action::Rename);
        mi(ui, None, "Renombrar varios (por lotes)...", "Ctrl+Mayús+R", has_sel, &mut out, Action::RenameSeries);
        ui.separator();
        mi(ui, Some(Icon::Copy), "Copiar a carpeta...", "Ctrl+Mayús+M", has_sel, &mut out, Action::CopyTo);
        mi(ui, Some(Icon::Folder), "Mover a carpeta...", "Ctrl+M", has_sel, &mut out, Action::MoveTo);
        ui.separator();
        mi(ui, None, "Seleccionar todo", "Ctrl+A", true, &mut out, Action::SelectAll);
        mi(ui, None, "Seleccionar sólo imágenes", "Ctrl+Mayús+A", true, &mut out, Action::SelectImages);
        mi(ui, None, "Invertir selección", "Ctrl+I", true, &mut out, Action::InvertSel);
        mi(ui, None, "Anular selección", "", has_sel, &mut out, Action::SelectNone);
        ui.separator();
        mi(ui, None, "Descripción...", "Ctrl+Mayús+E", has_sel, &mut out, Action::Description);
    });
    ui.menu_button("Ver", |ui| {
        check(ui, s.show_toolbar, "Barra de herramientas", "", &mut out, Action::ToggleToolbar);
        check(ui, s.show_statusbar, "Barra de estado", "", &mut out, Action::ToggleStatus);
        check(ui, s.show_tree, "Árbol de carpetas", "F9", &mut out, Action::ToggleTree);
        check(ui, s.show_preview, "Vista previa", "F8", &mut out, Action::TogglePreview);
        check(ui, s.preview_right, "Vista previa a la derecha", "Ctrl+Mayús+P", &mut out, Action::TogglePreviewSide);
        ui.separator();
        theme::submenu(ui, "Modo", |ui| mode_items(ui, &s, &mut out));
        theme::submenu(ui, "Ordenar", |ui| sort_items(ui, &s, &mut out));
        theme::submenu(ui, "Tamaño de miniaturas", |ui| {
            for px in [48u32, 64, 80, 96, 120, 160, 200, 256, 320] {
                radio(ui, s.thumb_size == px, &format!("{px} x {px}"), "", &mut out, Action::ThumbSize(px));
            }
        });
        mi(ui, Some(Icon::Filter), "Filtro...", "", true, &mut out, Action::FilterDlg);
        ui.separator();
        theme::submenu(ui, "Estilo", |ui| {
            for st in [UiStyle::Win11, UiStyle::Win10, UiStyle::Classic] {
                radio(ui, s.style == st, st.label(), "", &mut out, Action::SetStyle(st));
            }
        });
        check(ui, app.dark, "Modo oscuro", "Ctrl+Mayús+D", &mut out, Action::ToggleDark);
        mi(ui, Some(Icon::Full), "Pantalla completa", "F11", true, &mut out, Action::Fullscreen);
        ui.separator();
        mi(ui, Some(Icon::Refresh), "Actualizar", "F5", true, &mut out, Action::Refresh);
    });
    ui.menu_button("Ir", |ui| {
        mi(ui, Some(Icon::Back), "Atrás", "Alt+Izq.", app.b.hist_pos > 0, &mut out, Action::Back);
        mi(ui, Some(Icon::Forward), "Adelante", "Alt+Der.", app.b.hist_pos + 1 < app.b.history.len(), &mut out, Action::Forward);
        mi(ui, Some(Icon::Up), "Carpeta superior", "Retroceso", app.b.dir.parent().is_some(), &mut out, Action::Up);
        mi(ui, Some(Icon::Home), "Carpeta personal", "Alt+Inicio", true, &mut out, Action::Home);
        mi(ui, None, "Ir a carpeta...", "Ctrl+G", true, &mut out, Action::Goto);
        ui.separator();
        mi(ui, Some(Icon::View), "Ver imagen", "Intro", has_img || app.b.focus_image().is_some(), &mut out, Action::ViewSelected);
        mi(ui, Some(Icon::Slideshow), "Presentación", "Ctrl+S", true, &mut out, Action::Slideshow);
    });
    ui.menu_button("Favoritos", |ui| {
        mi(ui, Some(Icon::Star), "Añadir carpeta a favoritos", "Ctrl+D", true, &mut out, Action::AddFavorite);
        mi(ui, None, "Organizar favoritos...", "", true, &mut out, Action::OrganizeFavorites);
        if !s.favorites.is_empty() {
            ui.separator();
        }
        for f in &s.favorites {
            mi(ui, Some(Icon::Folder), f, "", true, &mut out, Action::Navigate(PathBuf::from(f)));
        }
    });
    ui.menu_button("Herramientas", |ui| {
        mi(ui, Some(Icon::Convert), "Convertir formato...", "Ctrl+F", true, &mut out, Action::Convert);
        mi(ui, Some(Icon::RotR), "Rotar / voltear...", "Ctrl+R", true, &mut out, Action::RotateDlg);
        mi(ui, Some(Icon::RotL), "Rotar a la izquierda (sin pérdida)", "Ctrl+Mayús+J", has_img, &mut out, Action::QuickRotate(Op::Rot270));
        mi(ui, Some(Icon::RotR), "Rotar a la derecha (sin pérdida)", "Ctrl+J", has_img, &mut out, Action::QuickRotate(Op::Rot90));
        mi(ui, Some(Icon::Resize), "Redimensionar...", "Ctrl+Mayús+Z", true, &mut out, Action::BatchResize);
        mi(ui, Some(Icon::SaveMoz), "Optimizar JPEG con MozJPEG (sin pérdida)...", "", true, &mut out, Action::MozOptimize);
        ui.separator();
        theme::submenu(ui, "Fondo de escritorio", |ui| wallpaper_items(ui, &mut out));
        ui.separator();
        mi(ui, Some(Icon::Edit), "Editar con programa externo", "Ctrl+E", has_img, &mut out, Action::Edit);
        mi(ui, None, "Abrir con la aplicación predeterminada", "Ctrl+Mayús+O", has_sel, &mut out, Action::OpenDefault);
        mi(ui, Some(Icon::Folder), "Abrir en el gestor de archivos", "", true, &mut out, Action::ShowInFm);
        mi(ui, None, "Abrir terminal aquí", "", true, &mut out, Action::Terminal);
        ui.separator();
        let integ = if cfg!(windows) { "Integrar en el menú Inicio y «Abrir con»" } else { "Integrar en el menú de aplicaciones" };
        mi(ui, None, integ, "", true, &mut out, Action::Integrate);
        mi(ui, None, "Establecer como visor predeterminado de imágenes", "", true, &mut out, Action::SetDefault);
        ui.separator();
        mi(ui, Some(Icon::Options), "Opciones...", "Alt+O", true, &mut out, Action::Options);
    });
    ui.menu_button("Ayuda", |ui| {
        mi(ui, Some(Icon::Help), "Atajos de teclado", "F1", true, &mut out, Action::Shortcuts);
        mi(ui, None, "Comprobar MozJPEG", "", true, &mut out, Action::MozSelfTest);
        ui.separator();
        mi(ui, Some(Icon::Info), "Acerca de RetroVisor", "", true, &mut out, Action::About);
    });
    app.actions.extend(out);
}

fn drop_button(ui: &mut egui::Ui, id: &str, icon: Icon, tip: &str, add: impl FnOnce(&mut egui::Ui)) {
    let r = theme::tool_button(ui, icon, tip, true, false);
    let pid = ui.make_persistent_id(id);
    // flechita del desplegable
    let pal = theme::pal(ui.ctx());
    let (ar, ar_resp) = ui.allocate_exact_size(egui::vec2(10.0, 24.0), Sense::click());
    let c = ar.center();
    ui.painter().add(egui::Shape::convex_polygon(vec![c + egui::vec2(-3.0, -1.5), c + egui::vec2(3.0, -1.5), c + egui::vec2(0.0, 1.5)], pal.text, Stroke::NONE));
    if r.clicked() || ar_resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(pid));
    }
    egui::popup_below_widget(ui, pid, &r, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(220.0);
        add(ui);
    });
}

fn toolbar(app: &mut App, ui: &mut egui::Ui) {
    let mut out = vec![];
    let has_sel = !app.b.selected.is_empty();
    let s = app.s.clone();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        let tb = |ui: &mut egui::Ui, ic: Icon, tip: &str, en: bool, on: bool, a: Action, out: &mut Vec<Action>| {
            if theme::tool_button(ui, ic, tip, en, on).clicked() {
                out.push(a);
            }
        };
        tb(ui, Icon::View, "Ver la imagen seleccionada (Intro)", true, false, Action::ViewSelected, &mut out);
        theme::toolbar_separator(ui);
        tb(ui, Icon::Back, "Atrás (Alt+Izquierda)", app.b.hist_pos > 0, false, Action::Back, &mut out);
        tb(ui, Icon::Forward, "Adelante (Alt+Derecha)", app.b.hist_pos + 1 < app.b.history.len(), false, Action::Forward, &mut out);
        tb(ui, Icon::Up, "Carpeta superior (Retroceso)", app.b.dir.parent().is_some(), false, Action::Up, &mut out);
        theme::toolbar_separator(ui);
        tb(ui, Icon::Tree, "Árbol de carpetas (F9)", true, s.show_tree, Action::ToggleTree, &mut out);
        tb(ui, Icon::Preview, "Vista previa (F8)", true, s.show_preview, Action::TogglePreview, &mut out);
        theme::toolbar_separator(ui);
        let mode_icon = match s.mode {
            ViewMode::Thumbs => Icon::Thumbs,
            ViewMode::Details => Icon::Details,
            _ => Icon::ListIcon,
        };
        drop_button(ui, "mode-pop", mode_icon, "Modo de vista", |ui| mode_items(ui, &s, &mut out));
        drop_button(ui, "sort-pop", Icon::Details, "Ordenar", |ui| sort_items(ui, &s, &mut out));
        theme::toolbar_separator(ui);
        tb(ui, Icon::Copy, "Copiar a carpeta... (Ctrl+Mayús+M)", has_sel, false, Action::CopyTo, &mut out);
        tb(ui, Icon::Folder, "Mover a carpeta... (Ctrl+M)", has_sel, false, Action::MoveTo, &mut out);
        tb(ui, Icon::Delete, "Eliminar (Supr)", has_sel, false, Action::Delete(false), &mut out);
        tb(ui, Icon::Rename, "Renombrar (F2)", has_sel, false, Action::Rename, &mut out);
        tb(ui, Icon::Props, "Propiedades (Alt+Intro)", true, false, Action::Props, &mut out);
        theme::toolbar_separator(ui);
        tb(ui, Icon::Convert, "Convertir formato... (Ctrl+F)", true, false, Action::Convert, &mut out);
        tb(ui, Icon::RotL, "Rotar a la izquierda (Ctrl+Mayús+J)", has_sel, false, Action::QuickRotate(Op::Rot270), &mut out);
        tb(ui, Icon::RotR, "Rotar a la derecha (Ctrl+J)", has_sel, false, Action::QuickRotate(Op::Rot90), &mut out);
        tb(ui, Icon::Slideshow, "Presentación (Ctrl+S)", true, false, Action::Slideshow, &mut out);
        tb(ui, Icon::Print, "Imprimir... (Ctrl+P)", true, false, Action::Print, &mut out);
        theme::toolbar_separator(ui);
        tb(ui, Icon::Adjust, "Modo oscuro (Ctrl+Mayús+D)", true, app.dark, Action::ToggleDark, &mut out);
    });
    app.actions.extend(out);
}

fn address_bar(app: &mut App, ui: &mut egui::Ui) {
    let pal = theme::pal(ui.ctx());
    ui.horizontal(|ui| {
        ui.label("Dirección:");
        let w = ui.available_width() - if theme::classic() { 44.0 } else { 58.0 };
        let r = theme::sunken_frame(ui, pal.window, |ui| {
            let te = egui::TextEdit::singleline(&mut app.b.address).desired_width(w).font(egui::TextStyle::Body).margin(egui::Margin::symmetric(4, 2));
            let r = ui.add(te);
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let p = PathBuf::from(app.b.address.trim());
                let p = if let Some(rest) = app.b.address.trim().strip_prefix("~") {
                    dirs::home_dir().map(|h| h.join(rest.trim_start_matches(['/', '\\']))).unwrap_or(p)
                } else {
                    p
                };
                if p.is_file() && imaging::is_image(&p) {
                    app.actions.push(Action::Navigate(p.clone()));
                    app.actions.push(Action::ViewSelected);
                } else {
                    app.actions.push(Action::Navigate(p));
                }
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                app.b.address = app.b.dir.to_string_lossy().to_string();
            }
        });
        let _ = r;
        let pid = ui.make_persistent_id("recent-pop");
        let br = ui.add(theme::btn("").min_w(30.0)).on_hover_text("Carpetas recientes");
        {
            let c = br.rect.center();
            let col = theme::pal(ui.ctx()).text;
            ui.painter().add(egui::Shape::convex_polygon(vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(4.0, -2.0), c + egui::vec2(0.0, 2.5)], col, Stroke::NONE));
        }
        if br.clicked() {
            ui.memory_mut(|m| m.toggle_popup(pid));
        }
        let recent = app.s.recent_folders.clone();
        let mut out = vec![];
        egui::popup_below_widget(ui, pid, &br, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(360.0);
            for d in recent {
                mi(ui, Some(Icon::Folder), &d, "", true, &mut out, Action::Navigate(PathBuf::from(&d)));
            }
        });
        app.actions.extend(out);
    });
}

fn status_bar(app: &mut App, ui: &mut egui::Ui) {
    let b = &app.b;
    let n = b.entries.len();
    let nsel = b.selected.len();
    let total = if nsel > 0 { b.total_selected_size() } else { b.entries.iter().filter(|e| !e.is_dir).map(|e| e.size).sum() };
    let focus = b.focus.and_then(|i| b.entries.get(i));
    let mut info = String::new();
    let mut desc = String::new();
    if let Some(e) = focus {
        if let Some(i) = b.infos.get(&e.path) {
            info = format!("{}x{}x{}", i.width, i.height, i.bpp);
        }
        desc = b.descs.get(&e.name).cloned().unwrap_or_default();
        if desc.is_empty() {
            desc = format!("{}  {}", e.name, fmt_time(e.mtime));
        }
    }
    if !app.status.is_empty() {
        desc = app.status.clone();
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let t1 = if nsel > 0 { format!("{n} objeto(s) ({nsel} seleccionado(s))") } else { format!("{n} objeto(s)") };
        theme::status_cell(ui, &t1, 220.0);
        theme::status_cell(ui, &format!("Total: {}", imaging::human_size(total)), 140.0);
        theme::status_cell(ui, &info, 120.0);
        theme::status_cell(ui, &desc, 0.0);
    });
}

// ------------------------------------------------------------------ panel izquierdo

fn left_panel(app: &mut App, ui: &mut egui::Ui) {
    let pal = theme::pal(ui.ctx());
    let total_h = ui.available_height();
    let show_preview = app.s.show_preview && !app.s.preview_right;
    let preview_h = if show_preview { (ui.available_width() + 70.0).min(total_h * 0.55) } else { 0.0 };
    if app.s.show_tree {
        let h = if show_preview { total_h - preview_h - 6.0 } else { total_h };
        ui.allocate_ui(egui::vec2(ui.available_width(), h), |ui| {
            if theme::caption_bar(ui, "Carpetas", true).double_clicked() {
                app.actions.push(Action::ToggleTree);
            }
            theme::sunken_frame(ui, pal.window, |ui| {
                ui.set_min_size(ui.available_size());
                egui::ScrollArea::both().id_salt("tree").auto_shrink([false, false]).show(ui, |ui| tree(app, ui));
            });
        });
    }
    if show_preview {
        ui.add_space(4.0);
        preview_panel(app, ui);
    }
}

/// Panel de vista previa (a la izquierda, bajo el árbol, o en el lateral derecho).
fn preview_panel(app: &mut App, ui: &mut egui::Ui) {
    let pal = theme::pal(ui.ctx());
    ui.allocate_ui(egui::vec2(ui.available_width(), ui.available_height()), |ui| {
        let cap = theme::caption_bar(ui, "Vista previa", false);
        cap.context_menu(|ui| {
            let t = if app.s.preview_right { "Mover a la izquierda" } else { "Mover a la derecha" };
            if theme::menu_item(ui, None, t, "Ctrl+Mayús+P", true).clicked() {
                app.actions.push(Action::TogglePreviewSide);
                ui.close_menu();
            }
            if theme::menu_item(ui, None, "Ocultar", "F8", true).clicked() {
                app.actions.push(Action::TogglePreview);
                ui.close_menu();
            }
        });
        theme::sunken_frame(ui, pal.window, |ui| {
            ui.set_min_size(ui.available_size());
            preview(app, ui);
        });
    });
}

fn tree(app: &mut App, ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let roots = fileops::roots();
    // raíz más específica que contiene la carpeta actual
    let cur = app.b.dir.clone();
    let best = roots.iter().filter(|(_, p)| cur.starts_with(p)).max_by_key(|(_, p)| p.components().count()).map(|(_, p)| p.clone());
    let mut out = vec![];
    for (label, p) in roots {
        let is_best = best.as_ref() == Some(&p);
        tree_node(app, ui, &p, &label, 0, is_best, &mut out);
    }
    app.b.tree_scroll = false;
    app.actions.extend(out);
}

fn list_subdirs(app: &mut App, p: &Path) -> Vec<PathBuf> {
    if let Some(v) = app.b.tree_cache.get(p) {
        return v.clone();
    }
    let mut v: Vec<PathBuf> = std::fs::read_dir(p)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && (app.s.show_hidden || !fileops::is_hidden(p)))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| natord::compare_ignore_case(&fileops::file_name(a), &fileops::file_name(b)));
    app.b.tree_cache.insert(p.to_path_buf(), v.clone());
    v
}

fn tree_node(app: &mut App, ui: &mut egui::Ui, p: &Path, label: &str, depth: usize, track: bool, out: &mut Vec<Action>) {
    let pal = theme::pal(ui.ctx());
    let expanded = app.b.expanded.contains(p) && (track || depth == 0 || true);
    let is_cur = app.b.dir == p;
    let row_h = match theme::style() {
        UiStyle::Classic => 18.0,
        UiStyle::Win10 => 22.0,
        UiStyle::Win11 => 26.0,
    };
    let indent = 14.0 * depth as f32 + 2.0;
    let font = egui::FontId::proportional(13.0);
    let tw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), pal.text).size().x;
    let w = (indent + 40.0 + tw + 6.0).max(ui.available_width());
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, row_h), Sense::click());
    let resp = resp.on_hover_text(p.to_string_lossy());
    let p_ = ui.painter();
    // expansor
    let ex = Rect::from_center_size(Pos2::new(rect.left() + indent + 5.0, rect.center().y), egui::vec2(9.0, 9.0));
    let known_children = app.b.tree_cache.get(p).map(|v| !v.is_empty());
    let has_children = known_children.unwrap_or(true);
    if !theme::classic() {
        let full = Rect::from_min_max(Pos2::new(ui.clip_rect().left() + 2.0, rect.top()), Pos2::new(ui.clip_rect().right() - 2.0, rect.bottom()));
        theme::item_bg(p_, full, &pal, is_cur, resp.hovered(), false);
        if is_cur && theme::style() == UiStyle::Win11 {
            let bar = Rect::from_min_size(Pos2::new(full.left(), full.center().y - 7.0), egui::vec2(3.0, 14.0));
            p_.rect_filled(bar, 1.5, pal.accent);
        }
    }
    if has_children && !theme::classic() {
        let c = ex.center();
        let st = Stroke::new(1.2, pal.gray_text);
        if expanded {
            p_.line_segment([c + egui::vec2(-3.5, -1.5), c + egui::vec2(0.0, 2.0)], st);
            p_.line_segment([c + egui::vec2(0.0, 2.0), c + egui::vec2(3.5, -1.5)], st);
        } else {
            p_.line_segment([c + egui::vec2(-1.5, -3.5), c + egui::vec2(2.0, 0.0)], st);
            p_.line_segment([c + egui::vec2(2.0, 0.0), c + egui::vec2(-1.5, 3.5)], st);
        }
    } else if has_children {
        p_.rect(ex, 0.0, pal.window, Stroke::new(1.0, pal.shadow), StrokeKind::Inside);
        p_.line_segment([ex.left_center() + egui::vec2(2.0, 0.0), ex.right_center() - egui::vec2(2.0, 0.0)], Stroke::new(1.0, pal.text));
        if !expanded {
            p_.line_segment([ex.center_top() + egui::vec2(0.0, 2.0), ex.center_bottom() - egui::vec2(0.0, 2.0)], Stroke::new(1.0, pal.text));
        }
    }
    let icon_r = Rect::from_center_size(Pos2::new(rect.left() + indent + 21.0, rect.center().y), egui::vec2(16.0, 16.0));
    let ic = if depth == 0 && !label.is_empty() && p.parent().is_none() { Icon::Drive } else if is_cur { Icon::FolderOpen } else { Icon::Folder };
    theme::paint_icon(p_, icon_r, ic, pal.dark, true);
    let text_pos = Pos2::new(icon_r.right() + 4.0, rect.center().y);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, if is_cur { pal.sel_text } else { pal.text });
    let classic = theme::classic();
    let text_rect = Rect::from_min_size(Pos2::new(text_pos.x - 2.0, rect.top() + 1.0), egui::vec2(galley.size().x + 4.0, row_h - 2.0));
    // destino de arrastre
    let hovering_drop = resp.dnd_hover_payload::<Vec<PathBuf>>().is_some();
    if is_cur && classic {
        ui.painter().rect_filled(text_rect, 0.0, pal.sel);
    } else if hovering_drop {
        ui.painter().rect_stroke(text_rect, 0.0, Stroke::new(1.0, pal.sel), StrokeKind::Inside);
    }
    ui.painter().galley(Pos2::new(text_pos.x, rect.center().y - galley.size().y / 2.0), galley, pal.text);
    if is_cur && app.b.tree_scroll {
        resp.scroll_to_me(Some(egui::Align::Center));
    }
    if let Some(payload) = resp.dnd_release_payload::<Vec<PathBuf>>() {
        let copy = ui.input(|i| i.modifiers.command);
        let files: Vec<PathBuf> = payload.iter().filter(|f| f.parent() != Some(p) && f.as_path() != p).cloned().collect();
        if !files.is_empty() {
            app.copy_move(files, p.to_path_buf(), !copy);
        }
    }
    let ex_click = resp.clicked() && resp.interact_pointer_pos().map(|pp| pp.x < icon_r.left()).unwrap_or(false);
    if ex_click || resp.double_clicked() {
        if expanded {
            app.b.expanded.remove(p);
        } else {
            app.b.expanded.insert(p.to_path_buf());
        }
    } else if resp.clicked() {
        out.push(Action::Navigate(p.to_path_buf()));
        app.b.expanded.insert(p.to_path_buf());
    }
    let pp = p.to_path_buf();
    resp.context_menu(|ui| {
        mi(ui, Some(Icon::FolderOpen), "Abrir", "", true, out, Action::Navigate(pp.clone()));
        mi(ui, Some(Icon::Folder), "Abrir en el gestor de archivos", "", true, out, Action::ShowInFm);
        if theme::menu_item(ui, Some(Icon::Star), "Añadir a favoritos", "", true).clicked() {
            let d = pp.to_string_lossy().to_string();
            if !app.s.favorites.contains(&d) {
                app.s.favorites.push(d);
            }
            ui.close_menu();
        }
        if theme::menu_item(ui, Some(Icon::Refresh), "Actualizar", "", true).clicked() {
            app.b.tree_cache.clear();
            ui.close_menu();
        }
    });
    if expanded {
        let kids = list_subdirs(app, p);
        for k in kids {
            let name = fileops::file_name(&k);
            tree_node(app, ui, &k, &name, depth + 1, track, out);
        }
    }
}

fn preview(app: &mut App, ui: &mut egui::Ui) {
    let pal = theme::pal(ui.ctx());
    let Some(i) = app.b.focus else {
        ui.centered_and_justified(|ui| ui.colored_label(pal.gray_text, "(Sin selección)"));
        return;
    };
    let Some(e) = app.b.entries.get(i).cloned() else { return };
    let avail = ui.available_rect_before_wrap();
    let img_h = (avail.height() - 40.0).max(40.0);
    let area = Rect::from_min_size(avail.min + egui::vec2(4.0, 4.0), egui::vec2(avail.width() - 8.0, img_h - 8.0));
    if e.is_image {
        // la vista previa se decodifica a la resolución real del panel (en píxeles
        // físicos), por escalones para no recargar con cada pequeño cambio de tamaño
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let need = (area.width().max(area.height()) * ppp).ceil() as u32;
        let size = [256u32, 384, 512, 640, 768, 1024, 1280, 1536, 2048, 2560].into_iter().find(|&s| s >= need).unwrap_or(2560);
        // liberar las previsualizaciones grandes de otros archivos
        let cur = e.path.clone();
        app.thumb_tex.retain(|(p, s), _| *s <= 400 || *p == cur);
        let _ = app.thumb(&ctx, &e.path, size);
        // mientras llega, mostrar la mayor ya disponible de este archivo
        let best = app
            .thumb_tex
            .iter()
            .filter(|((p, _), t)| *p == cur && t.tex.is_some())
            .max_by_key(|((_, s), _)| if *s <= size { *s as i64 } else { size as i64 - *s as i64 })
            .map(|(_, t)| (t.tex.clone().unwrap(), t.info.clone()));
        let failed = app.thumb_tex.get(&(cur.clone(), size)).map(|t| t.tex.is_none()).unwrap_or(false);
        if let Some((t, info)) = best {
            {
                let ts = t.size_vec2();
                // tamaño real de la imagen en puntos (no ampliar por encima del 100 %)
                let full = if info.width > 0 && info.height > 0 { egui::vec2(info.width as f32, info.height as f32) / ppp } else { ts / ppp };
                let sc = (area.width() / ts.x).min(area.height() / ts.y).min(full.x.max(full.y) / ts.x.max(ts.y));
                let r = Rect::from_center_size(area.center(), ts * sc);
                let r = Rect::from_min_size((r.min.to_vec2() * ppp).round().to_pos2() / ppp, (r.size() * ppp).round() / ppp);
                ui.painter().image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
        } else if failed {
            ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, "No se puede mostrar", egui::FontId::proportional(12.0), pal.gray_text);
        } else {
            ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, "Cargando...", egui::FontId::proportional(12.0), pal.gray_text);
        }
    } else {
        let r = Rect::from_center_size(area.center(), egui::vec2(64.0, 64.0));
        theme::paint_icon(ui.painter(), r, if e.is_dir { Icon::Folder } else { Icon::File }, pal.dark, true);
    }
    let mut lines = vec![e.name.clone()];
    if let Some(inf) = app.b.infos.get(&e.path) {
        lines.push(format!("{} x {} x {} bpp  -  {}", inf.width, inf.height, inf.bpp, if e.is_dir { String::new() } else { imaging::human_size(e.size) }));
    } else if !e.is_dir {
        lines.push(imaging::human_size(e.size));
    }
    let y = avail.top() + img_h;
    for (k, l) in lines.iter().enumerate() {
        ui.painter().with_clip_rect(avail).text(
            Pos2::new(avail.center().x, y + k as f32 * 16.0),
            egui::Align2::CENTER_TOP,
            l,
            egui::FontId::proportional(12.0),
            pal.text,
        );
    }
}

// ------------------------------------------------------------------ vista de archivos

struct ItemCtx {
    idx: usize,
    resp: egui::Response,
}

fn file_view(app: &mut App, ui: &mut egui::Ui) {
    let pal = theme::pal(ui.ctx());
    theme::sunken_frame(ui, pal.window, |ui| {
        ui.set_min_size(ui.available_size());
        if app.b.entries.is_empty() {
            let r = ui.allocate_rect(ui.max_rect(), Sense::click());
            ui.painter().text(r.rect.center_top() + egui::vec2(0.0, 30.0), egui::Align2::CENTER_CENTER, "(Carpeta vacía)", egui::FontId::proportional(13.0), pal.gray_text);
            background_menu(app, &r);
            return;
        }
        let bg = ui.interact(ui.max_rect(), ui.id().with("bg"), Sense::click());
        let items: Vec<ItemCtx> = match app.s.mode {
            ViewMode::Details => details_view(app, ui),
            ViewMode::List => list_view(app, ui),
            _ => grid_view(app, ui),
        };
        handle_items(app, ui, items, bg);
    });
}

fn handle_items(app: &mut App, ui: &mut egui::Ui, items: Vec<ItemCtx>, bg: egui::Response) {
    let mods = ui.input(|i| i.modifiers);
    let mut clicked_item = false;
    for it in &items {
        let r = &it.resp;
        if r.drag_started() {
            if !app.b.selected.contains(&it.idx) {
                app.b.select_only(it.idx);
            }
            egui::DragAndDrop::set_payload(ui.ctx(), app.b.selected_paths());
        }
        if r.clicked() || r.secondary_clicked() {
            clicked_item = true;
            if r.secondary_clicked() {
                if !app.b.selected.contains(&it.idx) {
                    app.b.select_only(it.idx);
                }
            } else {
                app.b.click(it.idx, mods);
            }
        }
        if r.double_clicked() {
            app.b.select_only(it.idx);
            app.actions.push(Action::OpenSelected);
        }
    }
    for it in items {
        item_context_menu(app, &it.resp);
    }
    // clic en zona vacía: anular selección
    if bg.clicked() && !clicked_item && !mods.command && !mods.shift {
        app.b.selected.clear();
    }
    if !clicked_item {
        background_menu(app, &bg);
    }
}

fn item_context_menu(app: &mut App, r: &egui::Response) {
    let mut out = vec![];
    let has_img = !app.b.selected_images().is_empty();
    let is_dir = app.b.focus.and_then(|i| app.b.entries.get(i)).map(|e| e.is_dir).unwrap_or(false);
    let clip = app.file_clip.is_some();
    r.context_menu(|ui| {
        if is_dir {
            mi(ui, Some(Icon::FolderOpen), "Abrir", "Intro", true, &mut out, Action::OpenSelected);
        } else {
            mi(ui, Some(Icon::View), "Ver", "Intro", true, &mut out, Action::OpenSelected);
        }
        mi(ui, None, "Abrir con la aplicación predeterminada", "Ctrl+Mayús+O", true, &mut out, Action::OpenDefault);
        mi(ui, Some(Icon::Edit), "Editar con programa externo", "Ctrl+E", has_img, &mut out, Action::Edit);
        mi(ui, Some(Icon::Slideshow), "Presentación", "Ctrl+S", true, &mut out, Action::Slideshow);
        ui.separator();
        mi(ui, Some(Icon::RotL), "Rotar a la izquierda (sin pérdida)", "Ctrl+Mayús+J", has_img, &mut out, Action::QuickRotate(Op::Rot270));
        mi(ui, Some(Icon::RotR), "Rotar a la derecha (sin pérdida)", "Ctrl+J", has_img, &mut out, Action::QuickRotate(Op::Rot90));
        mi(ui, Some(Icon::Convert), "Convertir formato...", "Ctrl+F", has_img, &mut out, Action::Convert);
        mi(ui, Some(Icon::Resize), "Redimensionar...", "Ctrl+Mayús+Z", has_img, &mut out, Action::BatchResize);
        theme::submenu(ui, "Fondo de escritorio", |ui| wallpaper_items(ui, &mut out));
        ui.separator();
        mi(ui, Some(Icon::Cut), "Cortar", "Ctrl+X", true, &mut out, Action::Cut);
        mi(ui, Some(Icon::Copy), "Copiar", "Ctrl+C", true, &mut out, Action::Copy);
        mi(ui, Some(Icon::Paste), "Pegar", "Ctrl+V", clip, &mut out, Action::Paste);
        mi(ui, None, "Copiar a carpeta...", "Ctrl+Mayús+M", true, &mut out, Action::CopyTo);
        mi(ui, None, "Mover a carpeta...", "Ctrl+M", true, &mut out, Action::MoveTo);
        ui.separator();
        mi(ui, Some(Icon::Delete), "Eliminar", "Supr", true, &mut out, Action::Delete(false));
        mi(ui, Some(Icon::Rename), "Renombrar", "F2", true, &mut out, Action::Rename);
        mi(ui, None, "Descripción...", "Ctrl+Mayús+E", true, &mut out, Action::Description);
        ui.separator();
        mi(ui, Some(Icon::Print), "Imprimir...", "Ctrl+P", has_img, &mut out, Action::Print);
        mi(ui, Some(Icon::Props), "Propiedades", "Alt+Intro", true, &mut out, Action::Props);
    });
    app.actions.extend(out);
}

fn background_menu(app: &mut App, r: &egui::Response) {
    let mut out = vec![];
    let s = app.s.clone();
    let clip = app.file_clip.is_some();
    r.context_menu(|ui| {
        theme::submenu(ui, "Modo", |ui| mode_items(ui, &s, &mut out));
        theme::submenu(ui, "Ordenar", |ui| sort_items(ui, &s, &mut out));
        mi(ui, Some(Icon::Refresh), "Actualizar", "F5", true, &mut out, Action::Refresh);
        ui.separator();
        mi(ui, Some(Icon::Paste), "Pegar", "Ctrl+V", clip, &mut out, Action::Paste);
        mi(ui, Some(Icon::NewFolder), "Nueva carpeta...", "Ctrl+N", true, &mut out, Action::NewFolder);
        mi(ui, None, "Seleccionar todo", "Ctrl+A", true, &mut out, Action::SelectAll);
        ui.separator();
        mi(ui, Some(Icon::Slideshow), "Presentación", "Ctrl+S", true, &mut out, Action::Slideshow);
        mi(ui, None, "Abrir terminal aquí", "", true, &mut out, Action::Terminal);
        mi(ui, Some(Icon::Props), "Propiedades", "Alt+Intro", true, &mut out, Action::Props);
    });
    app.actions.extend(out);
}

/// Dibuja el icono/miniatura de un elemento dentro de `r`.
fn draw_item_image(app: &mut App, ui: &egui::Ui, idx: usize, r: Rect, thumb_size: u32) {
    let pal = theme::pal(ui.ctx());
    let e = app.b.entries[idx].clone();
    if e.is_image {
        let ctx = ui.ctx().clone();
        // pedir la miniatura en píxeles físicos (pantallas con escala > 100 %)
        let ppp = ctx.pixels_per_point();
        let px = ((thumb_size as f32 * ppp).round() as u32).max(16);
        match app.thumb(&ctx, &e.path, px) {
            Some(th) => {
                if let Some(t) = &th.tex {
                    let ts = t.size_vec2() / ppp;
                    let sc = (r.width() / ts.x).min(r.height() / ts.y).min(1.0);
                    let ir = Rect::from_center_size(r.center(), ts * sc);
                    let ir = Rect::from_min_size((ir.min.to_vec2() * ppp).round().to_pos2() / ppp, (ir.size() * ppp).round() / ppp);
                    ui.painter().image(t.id(), ir, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                } else {
                    // imagen dañada o formato no compatible
                    let ir = Rect::from_center_size(r.center(), egui::vec2(32.0, 32.0).min(r.size()));
                    theme::paint_icon(ui.painter(), ir, Icon::Image, pal.dark, false);
                    ui.painter().text(ir.center(), egui::Align2::CENTER_CENTER, "✕", egui::FontId::proportional(14.0), Color32::RED);
                }
            }
            None => {
                let ir = Rect::from_center_size(r.center(), egui::vec2(32.0, 32.0).min(r.size()));
                theme::paint_icon(ui.painter(), ir, Icon::Image, pal.dark, false);
            }
        }
    } else {
        let s = (r.width().min(r.height()) * 0.6).clamp(16.0, 64.0);
        let ir = Rect::from_center_size(r.center(), egui::vec2(s, s));
        theme::paint_icon(ui.painter(), ir, if e.is_dir { Icon::Folder } else { Icon::File }, pal.dark, true);
        if !e.is_dir && s >= 32.0 && !e.ext.is_empty() {
            ui.painter().text(ir.center() + egui::vec2(0.0, s * 0.12), egui::Align2::CENTER_CENTER, e.ext.to_uppercase(), egui::FontId::proportional(s * 0.2), Color32::from_rgb(0x30, 0x30, 0x90));
        }
    }
}

fn grid_view(app: &mut App, ui: &mut egui::Ui) -> Vec<ItemCtx> {
    let pal = theme::pal(ui.ctx());
    let mode = app.s.mode;
    let ts = app.s.thumb_size as f32;
    let (cell, img_size, thumb_px) = match mode {
        ViewMode::Thumbs => {
            let extra = if app.s.thumb_show_name { 18.0 } else { 0.0 } + if app.s.thumb_show_info { 15.0 } else { 0.0 };
            (egui::vec2(ts + 18.0, ts + 18.0 + extra), egui::vec2(ts + 6.0, ts + 6.0), app.s.thumb_size)
        }
        ViewMode::Large => (egui::vec2(96.0, 84.0), egui::vec2(48.0, 48.0), 96),
        _ => (egui::vec2(220.0, 20.0), egui::vec2(16.0, 16.0), 48),
    };
    let width = ui.available_width() - 16.0;
    let cols = ((width / cell.x).floor() as usize).max(1);
    let n = app.b.entries.len();
    let rows = n.div_ceil(cols);
    app.b.cols = cols;
    let view_h = ui.available_height();
    app.b.page_rows = ((view_h / cell.y).floor() as usize).max(1);
    let mut sa = egui::ScrollArea::vertical().id_salt(("grid", mode as u8, app.s.thumb_size)).auto_shrink([false, false]);
    if app.b.scroll_to_focus {
        if let Some(f) = app.b.focus {
            let row = (f / cols) as f32;
            let top = row * cell.y;
            if top < app.b.scroll_y {
                sa = sa.vertical_scroll_offset(top);
            } else if top + cell.y > app.b.scroll_y + app.b.view_h {
                sa = sa.vertical_scroll_offset(top + cell.y - app.b.view_h);
            }
        } else {
            sa = sa.vertical_scroll_offset(0.0);
        }
        app.b.scroll_to_focus = false;
    }
    let mut items = vec![];
    let out = sa.show_rows(ui, cell.y, rows, |ui, range| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        for row in range {
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                for c in 0..cols {
                    let idx = row * cols + c;
                    if idx >= n {
                        break;
                    }
                    let (rect, resp) = ui.allocate_exact_size(cell, Sense::click_and_drag());
                    if !ui.is_rect_visible(rect) {
                        items.push(ItemCtx { idx, resp });
                        continue;
                    }
                    let sel = app.b.selected.contains(&idx);
                    let foc = app.b.focus == Some(idx);
                    let e = app.b.entries[idx].clone();
                    let modern = !theme::classic();
                    if modern {
                        // estilos modernos: toda la celda se resalta, como en el Explorador
                        let hov = resp.hovered();
                        theme::item_bg(ui.painter(), rect.shrink(2.0), &pal, sel, hov, foc);
                    }
                    match mode {
                        ViewMode::Thumbs if modern => {
                            let frame = Rect::from_min_size(rect.min + egui::vec2((cell.x - img_size.x) / 2.0, 6.0), img_size);
                            draw_item_image(app, ui, idx, frame.shrink(2.0), thumb_px);
                            let mut y = frame.bottom() + 4.0;
                            if app.s.thumb_show_name {
                                draw_label(ui, &e.name, Rect::from_min_size(Pos2::new(rect.left() + 4.0, y), egui::vec2(cell.x - 8.0, 16.0)), sel, foc);
                                y += 17.0;
                            }
                            if app.s.thumb_show_info {
                                let info = app.b.infos.get(&e.path).map(|i| format!("{}x{}", i.width, i.height)).unwrap_or_else(|| if e.is_dir { String::new() } else { imaging::kb_size(e.size) });
                                ui.painter().text(Pos2::new(rect.center().x, y), egui::Align2::CENTER_TOP, info, egui::FontId::proportional(11.0), pal.gray_text);
                            }
                        }
                        ViewMode::Thumbs => {
                            let frame = Rect::from_min_size(rect.min + egui::vec2((cell.x - img_size.x) / 2.0, 5.0), img_size);
                            if sel {
                                ui.painter().rect_filled(frame.expand(3.0), 0.0, if pal.dark { pal.sel } else { Color32::from_rgb(0xC8, 0xD8, 0xF0) });
                            }
                            ui.painter().rect_filled(frame, 0.0, if pal.dark { Color32::from_rgb(0x2A, 0x2B, 0x2F) } else { pal.face });
                            theme::bevel(ui.painter(), frame, &pal, sel, false);
                            draw_item_image(app, ui, idx, frame.shrink(3.0), thumb_px);
                            let mut y = frame.bottom() + 3.0;
                            if app.s.thumb_show_name {
                                draw_label(ui, &e.name, Rect::from_min_size(Pos2::new(rect.left() + 2.0, y), egui::vec2(cell.x - 4.0, 16.0)), sel, foc);
                                y += 17.0;
                            }
                            if app.s.thumb_show_info {
                                let info = app.b.infos.get(&e.path).map(|i| format!("{}x{}", i.width, i.height)).unwrap_or_else(|| if e.is_dir { String::new() } else { imaging::kb_size(e.size) });
                                ui.painter().text(Pos2::new(rect.center().x, y), egui::Align2::CENTER_TOP, info, egui::FontId::proportional(11.0), pal.gray_text);
                            }
                        }
                        ViewMode::Large => {
                            let ir = Rect::from_min_size(rect.min + egui::vec2((cell.x - img_size.x) / 2.0, 4.0), img_size);
                            draw_item_image(app, ui, idx, ir, thumb_px);
                            if sel && !modern {
                                ui.painter().rect_filled(ir, 0.0, pal.sel.gamma_multiply(0.35));
                            }
                            draw_label(ui, &e.name, Rect::from_min_size(Pos2::new(rect.left() + 2.0, ir.bottom() + 4.0), egui::vec2(cell.x - 4.0, 16.0)), sel, foc);
                        }
                        _ => {
                            let ir = Rect::from_min_size(rect.min + egui::vec2(2.0, 2.0), img_size);
                            draw_item_image(app, ui, idx, ir, thumb_px);
                            draw_label_left(ui, &e.name, Rect::from_min_max(Pos2::new(ir.right() + 4.0, rect.top() + 1.0), Pos2::new(rect.right() - 4.0, rect.bottom() - 1.0)), sel, foc);
                        }
                    }
                    let resp = resp.on_hover_text_at_pointer(tooltip(app, idx));
                    items.push(ItemCtx { idx, resp });
                }
            });
        }
    });
    app.b.scroll_y = out.state.offset.y;
    app.b.view_h = out.inner_rect.height();
    items
}

fn tooltip(app: &App, idx: usize) -> String {
    let e = &app.b.entries[idx];
    let mut t = e.name.clone();
    if !e.is_dir {
        t.push_str(&format!("\n{}  -  {}", imaging::type_name(&e.path, false), imaging::human_size(e.size)));
    }
    if let Some(i) = app.b.infos.get(&e.path) {
        t.push_str(&format!("\n{} x {} x {} bpp", i.width, i.height, i.bpp));
    }
    t.push_str(&format!("\n{}", fmt_time(e.mtime)));
    if let Some(d) = app.b.descs.get(&e.name) {
        t.push_str(&format!("\n{d}"));
    }
    t
}

fn elide(ui: &egui::Ui, text: &str, max_w: f32, font: &egui::FontId) -> String {
    let w = |s: &str| ui.painter().layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE).size().x;
    if w(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if w(&s) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

fn draw_label(ui: &egui::Ui, text: &str, r: Rect, sel: bool, focus: bool) {
    let pal = theme::pal(ui.ctx());
    let font = egui::FontId::proportional(12.0);
    let t = elide(ui, text, r.width() - 4.0, &font);
    let g = ui.painter().layout_no_wrap(t, font, if sel { pal.sel_text } else { pal.text });
    let tr = Rect::from_center_size(Pos2::new(r.center().x, r.center().y), egui::vec2(g.size().x + 4.0, r.height()));
    if theme::classic() {
        theme::item_bg(ui.painter(), tr, &pal, sel, false, focus);
    }
    ui.painter().galley(tr.center() - g.size() / 2.0, g, pal.text);
}

fn draw_label_left(ui: &egui::Ui, text: &str, r: Rect, sel: bool, focus: bool) {
    let pal = theme::pal(ui.ctx());
    let font = egui::FontId::proportional(12.5);
    let t = elide(ui, text, r.width() - 4.0, &font);
    let g = ui.painter().layout_no_wrap(t, font, if sel { pal.sel_text } else { pal.text });
    let tr = Rect::from_min_size(r.min, egui::vec2(g.size().x + 4.0, r.height()));
    if theme::classic() {
        theme::item_bg(ui.painter(), tr, &pal, sel, false, focus);
    }
    ui.painter().galley(Pos2::new(tr.left() + 2.0, tr.center().y - g.size().y / 2.0), g, pal.text);
}

fn list_view(app: &mut App, ui: &mut egui::Ui) -> Vec<ItemCtx> {
    let pal = theme::pal(ui.ctx());
    let row_h = match theme::style() {
        UiStyle::Classic => 19.0,
        UiStyle::Win10 => 22.0,
        UiStyle::Win11 => 26.0,
    };
    let col_w = 230.0;
    let avail_h = ui.available_height() - 18.0;
    let per_col = ((avail_h / row_h).floor() as usize).max(1);
    app.b.page_rows = per_col;
    app.b.cols = 1;
    let n = app.b.entries.len();
    let ncols = n.div_ceil(per_col);
    let mut sa = egui::ScrollArea::horizontal().id_salt("list").auto_shrink([false, false]);
    if app.b.scroll_to_focus {
        if let Some(f) = app.b.focus {
            let x = (f / per_col) as f32 * col_w;
            if x < app.b.scroll_y {
                sa = sa.horizontal_scroll_offset(x);
            } else if x + col_w > app.b.scroll_y + app.b.view_h {
                sa = sa.horizontal_scroll_offset(x + col_w - app.b.view_h);
            }
        }
        app.b.scroll_to_focus = false;
    }
    let mut items = vec![];
    let out = sa.show_viewport(ui, |ui, vp| {
        ui.set_min_size(egui::vec2(ncols as f32 * col_w, per_col as f32 * row_h));
        let origin = ui.min_rect().min;
        let c0 = (vp.left() / col_w).floor().max(0.0) as usize;
        let c1 = ((vp.right() / col_w).ceil() as usize).min(ncols);
        for c in c0..c1 {
            for r in 0..per_col {
                let idx = c * per_col + r;
                if idx >= n {
                    break;
                }
                let rect = Rect::from_min_size(origin + egui::vec2(c as f32 * col_w, r as f32 * row_h), egui::vec2(col_w, row_h));
                let resp = ui.interact(rect, ui.id().with(("li", idx)), Sense::click_and_drag());
                if !theme::classic() {
                    theme::item_bg(ui.painter(), rect.shrink2(egui::vec2(2.0, 1.0)), &pal, app.b.selected.contains(&idx), resp.hovered(), app.b.focus == Some(idx));
                }
                let ir = Rect::from_min_size(Pos2::new(rect.left() + 5.0, rect.center().y - 8.0), egui::vec2(16.0, 16.0));
                draw_item_image(app, ui, idx, ir, 48);
                let name = app.b.entries[idx].name.clone();
                draw_label_left(ui, &name, Rect::from_min_max(Pos2::new(ir.right() + 4.0, rect.top() + 1.0), Pos2::new(rect.right() - 6.0, rect.bottom() - 1.0)), app.b.selected.contains(&idx), app.b.focus == Some(idx));
                let resp = resp.on_hover_text_at_pointer(tooltip(app, idx));
                items.push(ItemCtx { idx, resp });
            }
        }
    });
    app.b.scroll_y = out.state.offset.x;
    app.b.view_h = out.inner_rect.width();
    items
}

fn details_view(app: &mut App, ui: &mut egui::Ui) -> Vec<ItemCtx> {
    use egui_extras::{Column, TableBuilder};
    let pal = theme::pal(ui.ctx());
    let n = app.b.entries.len();
    let row_h = match theme::style() {
        UiStyle::Classic => 19.0,
        UiStyle::Win10 => 22.0,
        UiStyle::Win11 => 26.0,
    };
    app.b.cols = 1;
    app.b.page_rows = ((ui.available_height() / row_h) as usize).saturating_sub(2).max(1);
    let mut items = vec![];
    let mut sort_click: Option<SortKey> = None;
    let mut tb = TableBuilder::new(ui)
        .id_salt("details")
        .striped(false)
        .resizable(true)
        .sense(Sense::click_and_drag())
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(260.0).at_least(80.0).clip(true))
        .column(Column::initial(80.0).at_least(40.0).clip(true))
        .column(Column::initial(120.0).at_least(40.0).clip(true))
        .column(Column::initial(120.0).at_least(40.0).clip(true))
        .column(Column::initial(130.0).at_least(40.0).clip(true))
        .column(Column::remainder().at_least(60.0).clip(true));
    if app.b.scroll_to_focus {
        if let Some(f) = app.b.focus {
            tb = tb.scroll_to_row(f, None);
        }
        app.b.scroll_to_focus = false;
    }
    let s = app.s.clone();
    tb.header(21.0, |mut h| {
        for (k, t) in [
            (Some(SortKey::Name), "Nombre"),
            (Some(SortKey::Size), "Tamaño"),
            (Some(SortKey::Ext), "Tipo"),
            (Some(SortKey::Date), "Modificado"),
            (Some(SortKey::Props), "Propiedades de imagen"),
            (None, "Descripción"),
        ] {
            h.col(|ui| {
                let r = ui.max_rect();
                if theme::classic() {
                    ui.painter().rect_filled(r, 0.0, pal.face);
                    theme::bevel(ui.painter(), r, &pal, true, false);
                } else {
                    ui.painter().rect_filled(r, 0.0, pal.window);
                    let x = r.right() - 0.5;
                    ui.painter().line_segment([Pos2::new(x, r.top() + 3.0), Pos2::new(x, r.bottom() - 3.0)], Stroke::new(1.0, pal.border));
                    ui.painter().line_segment([r.left_bottom() - egui::vec2(0.0, 0.5), r.right_bottom() - egui::vec2(0.0, 0.5)], Stroke::new(1.0, pal.border));
                }
                let arrow = if k == Some(s.sort_key) { if s.sort_desc { " ▼" } else { " ▲" } } else { "" };
                ui.add_space(4.0);
                let resp = ui.add(egui::Label::new(format!("{t}{arrow}")).selectable(false).sense(Sense::click()));
                let whole = ui.interact(r, ui.id().with(("hdr", t)), Sense::click());
                if resp.clicked() || whole.clicked() {
                    sort_click = k;
                }
            });
        }
    })
    .body(|body| {
        body.rows(row_h, n, |mut row| {
            let idx = row.index();
            let sel = app.b.selected.contains(&idx);
            row.set_selected(sel);
            let e = app.b.entries[idx].clone();
            let info = app.b.infos.get(&e.path).cloned();
            let tc = if sel { pal.sel_text } else { pal.text };
            row.col(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(18.0, 16.0), Sense::hover());
                let ir = Rect::from_min_size(r.min + egui::vec2(1.0, 0.0), egui::vec2(16.0, 16.0));
                draw_item_image(app, ui, idx, ir, 48);
                ui.add(egui::Label::new(egui::RichText::new(&e.name).color(tc)).selectable(false).truncate());
            });
            row.col(|ui| {
                if !e.is_dir {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(imaging::kb_size(e.size)).color(tc)).selectable(false));
                    });
                }
            });
            row.col(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(imaging::type_name(&e.path, e.is_dir)).color(tc)).selectable(false).truncate());
            });
            row.col(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(fmt_time(e.mtime)).color(tc)).selectable(false));
            });
            row.col(|ui| {
                let t = info.map(|i| format!("{}x{}x{}", i.width, i.height, i.bpp)).unwrap_or_default();
                ui.add(egui::Label::new(egui::RichText::new(t).color(tc)).selectable(false));
            });
            row.col(|ui| {
                let d = app.b.descs.get(&e.name).cloned().unwrap_or_default();
                ui.add(egui::Label::new(egui::RichText::new(d).color(tc)).selectable(false).truncate());
            });
            if e.is_image && info_needed(app, &e.path) {
                let ctx = ui_ctx(&row);
                let _ = app.thumb(&ctx, &e.path, 48);
            }
            let resp = row.response();
            let resp = resp.on_hover_text_at_pointer(tooltip(app, idx));
            items.push(ItemCtx { idx, resp });
        });
    });
    if let Some(k) = sort_click {
        app.actions.push(Action::SetSort(k));
    }
    items
}

fn info_needed(app: &App, p: &Path) -> bool {
    !app.b.infos.contains_key(p)
}

fn ui_ctx(row: &egui_extras::TableRow<'_, '_>) -> egui::Context {
    row.response().ctx.clone()
}

pub fn apply_mode_label(m: Mode) -> &'static str {
    match m {
        Mode::Browser => "Explorador",
        Mode::Viewer => "Visor",
    }
}
