//! Cuadros de diálogo modales.

use crate::app::{Action, App, JobHandle, Mode, APP_NAME, VERSION};
use crate::edit::{self, Adjust, Resample};
use crate::fileops::{self, Conflict};
use crate::imaging::{self, SaveFormat, SaveOpts, ALL_FORMATS};
use crate::jpegtran::Op;
use crate::settings::{Filter, FitMode, Settings, SortKey, Subsampling, Theme, UiStyle, ViewMode};
use crate::theme::{self, btn, Icon};
use crate::viewer::ViewerState;
use eframe::egui::{self, Color32, Key, Pos2, Rect, RichText, Sense, Stroke};
use image::{DynamicImage, GenericImageView};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

// ------------------------------------------------------------------ tipos

#[derive(Clone, Debug)]
pub enum InputPurpose {
    NewFolder,
    Rename(PathBuf),
}

#[derive(Clone, Debug)]
pub enum FolderPurpose {
    Goto,
    CopyTo(Vec<PathBuf>),
    MoveTo(Vec<PathBuf>),
    JobDest,
    StartupFolder,
}

pub struct FolderPickState {
    pub purpose: FolderPurpose,
    pub dir: PathBuf,
    pub text: String,
    pub subdirs: Vec<PathBuf>,
    pub recent: Vec<String>,
    pub new_name: Option<String>,
}

pub struct FileDlg {
    pub open_mode: bool,
    pub dir: PathBuf,
    pub dir_text: String,
    pub name: String,
    pub fmt: SaveFormat,
    pub entries: Vec<(String, bool)>,
    pub sel: Option<usize>,
    pub opts: SaveOpts,
    pub overwrite: Option<PathBuf>,
    pub estimate: Option<String>,
    pub scroll_top: bool,
}

pub struct PropsState {
    pub paths: Vec<PathBuf>,
    pub tab: usize,
    pub desc: String,
    pub desc_orig: String,
    pub file_rows: Vec<(String, String)>,
    pub image_rows: Vec<(String, String)>,
    pub exif_rows: Vec<(String, String)>,
    pub readonly: bool,
    pub readonly_orig: bool,
}

pub struct OptionsState {
    pub s: Settings,
    pub tab: usize,
}

pub struct ResizeState {
    pub ow: u32,
    pub oh: u32,
    pub w: u32,
    pub h: u32,
    pub pct: f32,
    pub keep: bool,
    pub filter: Resample,
}

impl ResizeState {
    pub fn new(w: u32, h: u32) -> Self {
        ResizeState { ow: w, oh: h, w, h, pct: 100.0, keep: true, filter: Resample::Lanczos }
    }
}

pub struct AdjustState {
    pub a: Adjust,
    pub last: Adjust,
    pub small: DynamicImage,
    pub tex: Option<egui::TextureHandle>,
    pub orig_tex: Option<egui::TextureHandle>,
    pub show_orig: bool,
}

impl AdjustState {
    pub fn new(v: &ViewerState) -> Self {
        let img = v.cur.as_ref().map(|c| c.image.clone()).unwrap_or_else(|| DynamicImage::new_rgb8(1, 1));
        let small = if img.width() > 520 || img.height() > 400 { img.thumbnail(520, 400) } else { img };
        AdjustState { a: Adjust::default(), last: Adjust { gamma: -1.0, ..Adjust::default() }, small, tex: None, orig_tex: None, show_orig: false }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DestMode {
    Same,
    Other,
}

pub struct ConvertState {
    pub paths: Vec<PathBuf>,
    pub fmt: SaveFormat,
    pub opts: SaveOpts,
    pub dest_mode: DestMode,
    pub dest: String,
    pub conflict: Conflict,
    pub delete_orig: bool,
}

impl ConvertState {
    pub fn new(paths: Vec<PathBuf>, s: &Settings) -> Self {
        let dest = paths.first().and_then(|p| p.parent()).map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
        ConvertState {
            paths,
            fmt: SaveFormat::MozJpeg,
            opts: SaveOpts { quality: s.moz_quality, subsampling: s.moz_subsampling, keep_exif: s.moz_keep_exif, png_compress: s.png_compress },
            dest_mode: DestMode::Same,
            dest,
            conflict: Conflict::Rename,
            delete_orig: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResizeMode {
    Percent,
    Fit,
    Exact,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResizeOut {
    Overwrite,
    Suffix,
    Folder,
}

pub struct BatchResizeState {
    pub paths: Vec<PathBuf>,
    pub mode: ResizeMode,
    pub pct: f32,
    pub w: u32,
    pub h: u32,
    pub only_shrink: bool,
    pub filter: Resample,
    pub out: ResizeOut,
    pub suffix: String,
    pub dest: String,
    pub moz: bool,
    pub quality: u8,
}

impl BatchResizeState {
    pub fn new(paths: Vec<PathBuf>) -> Self {
        let dest = paths.first().and_then(|p| p.parent()).map(|d| d.join("redimensionadas").to_string_lossy().to_string()).unwrap_or_default();
        BatchResizeState {
            paths,
            mode: ResizeMode::Fit,
            pct: 50.0,
            w: 1920,
            h: 1080,
            only_shrink: true,
            filter: Resample::Lanczos,
            out: ResizeOut::Suffix,
            suffix: "_red".into(),
            dest,
            moz: true,
            quality: 85,
        }
    }
}

pub struct RenameSeriesState {
    pub paths: Vec<PathBuf>,
    pub template: String,
    pub ext_template: String,
    pub start: u32,
    pub step: u32,
    pub case: NameCase,
    pub lower_ext: bool,
    pub find: String,
    pub replace: String,
    pub match_case: bool,
    exif_dates: HashMap<PathBuf, String>,
    sizes: HashMap<PathBuf, String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NameCase {
    Keep,
    Lower,
    Upper,
    Title,
}

/// Resultado de aplicar la plantilla a un archivo.
pub struct NewName {
    pub name: String,
    /// motivo por el que no se puede usar (vacío si es válido)
    pub problem: String,
}

impl RenameSeriesState {
    pub fn new(paths: Vec<PathBuf>) -> Self {
        RenameSeriesState {
            paths,
            template: "*".into(),
            ext_template: "*".into(),
            start: 1,
            step: 1,
            case: NameCase::Keep,
            lower_ext: false,
            find: String::new(),
            replace: String::new(),
            match_case: false,
            exif_dates: HashMap::new(),
            sizes: HashMap::new(),
        }
    }

    fn exif_date(&mut self, p: &Path) -> String {
        if let Some(d) = self.exif_dates.get(p) {
            return d.clone();
        }
        let d = imaging::exif_table(p)
            .into_iter()
            .find(|(k, _)| k == "DateTimeOriginal")
            .or_else(|| imaging::exif_table(p).into_iter().find(|(k, _)| k == "DateTime"))
            .map(|(_, v)| {
                // «2024-05-01 10:20:30» o «2024:05:01 10:20:30» → 2024-05-01
                let v = v.trim_matches('"').to_string();
                v.get(..10).unwrap_or(&v).replace(':', "-")
            })
            .unwrap_or_else(|| mod_date(p, "%Y-%m-%d"));
        self.exif_dates.insert(p.to_path_buf(), d.clone());
        d
    }

    fn size_text(&mut self, p: &Path) -> String {
        if let Some(d) = self.sizes.get(p) {
            return d.clone();
        }
        let i = imaging::read_info(p);
        let t = if i.ok { format!("{}x{}", i.width, i.height) } else { String::new() };
        self.sizes.insert(p.to_path_buf(), t.clone());
        t
    }

    /// Expande la plantilla para el archivo número `i` de la lista.
    fn expand(&mut self, i: usize, p: &Path) -> String {
        let n = self.start as u64 + i as u64 * self.step.max(1) as u64;
        let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let ext = p.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
        let folder = p.parent().and_then(|d| d.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let chars: Vec<char> = self.template.chars().collect();
        let mut out = String::new();
        let mut k = 0;
        while k < chars.len() {
            let c = chars[k];
            match c {
                '#' => {
                    let mut w = 0;
                    while k < chars.len() && chars[k] == '#' {
                        w += 1;
                        k += 1;
                    }
                    out.push_str(&format!("{:0w$}", n, w = w));
                    continue;
                }
                '*' => out.push_str(&stem),
                '?' => {
                    // como en «ren» de Windows: conserva el carácter de esa posición
                    let pos = out.chars().count();
                    if let Some(ch) = stem.chars().nth(pos) {
                        out.push(ch);
                    }
                }
                '[' => {
                    if let Some(end) = chars[k..].iter().position(|&ch| ch == ']') {
                        let tok: String = chars[k + 1..k + end].iter().collect();
                        if let Some(v) = self.token(&tok, p, &stem, &ext, &folder, n) {
                            out.push_str(&v);
                            k += end + 1;
                            continue;
                        }
                    }
                    out.push('[');
                }
                c => out.push(c),
            }
            k += 1;
        }
        out
    }

    fn token(&mut self, tok: &str, p: &Path, stem: &str, ext: &str, folder: &str, n: u64) -> Option<String> {
        let up = tok.to_uppercase();
        Some(match up.as_str() {
            "N" => stem.to_string(),
            "E" => ext.to_string(),
            "P" => folder.to_string(),
            "C" => n.to_string(),
            "F" => mod_date(p, "%Y-%m-%d"),
            "H" => mod_date(p, "%H-%M-%S"),
            "X" => self.exif_date(p),
            "R" => self.size_text(p),
            _ => {
                // [N2-5] = caracteres 2 a 5 del nombre; [N3] = desde el 3.º; [N-4] = los 4 últimos
                let rest = up.strip_prefix('N')?;
                let sc: Vec<char> = stem.chars().collect();
                let len = sc.len();
                let (a, b) = if let Some(t) = rest.strip_prefix('-') {
                    let k: usize = t.parse().ok()?;
                    (len.saturating_sub(k), len)
                } else if let Some((x, y)) = rest.split_once('-') {
                    let x: usize = x.parse().ok()?;
                    let y: usize = y.parse().ok()?;
                    (x.max(1) - 1, y.min(len))
                } else {
                    let x: usize = rest.parse().ok()?;
                    (x.max(1) - 1, len)
                };
                if a >= b {
                    String::new()
                } else {
                    sc[a..b].iter().collect()
                }
            }
        })
    }

    pub fn new_names(&mut self) -> Vec<NewName> {
        let paths = self.paths.clone();
        let mut names: Vec<String> = vec![];
        for (i, p) in paths.iter().enumerate() {
            let mut base = self.expand(i, p);
            if !self.find.is_empty() {
                base = replace_text(&base, &self.find, &self.replace, self.match_case);
            }
            base = match self.case {
                NameCase::Keep => base,
                NameCase::Lower => base.to_lowercase(),
                NameCase::Upper => base.to_uppercase(),
                NameCase::Title => title_case(&base),
            };
            let orig_ext = p.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
            let et = self.ext_template.trim().trim_start_matches('.');
            let mut ext = if et.is_empty() { orig_ext.clone() } else { et.replace('*', &orig_ext) };
            if self.lower_ext {
                ext = ext.to_lowercase();
            }
            names.push(if ext.is_empty() { base } else { format!("{base}.{ext}") });
        }
        // validar
        let mut count: HashMap<String, usize> = HashMap::new();
        for n in &names {
            *count.entry(n.to_lowercase()).or_default() += 1;
        }
        names
            .into_iter()
            .zip(paths.iter())
            .map(|(name, p)| {
                let dir = p.parent().unwrap_or(Path::new("."));
                let target = dir.join(&name);
                let stem_empty = Path::new(&name).file_stem().map(|s| s.is_empty()).unwrap_or(true);
                let problem = if name.trim().is_empty() || stem_empty || name.starts_with('.') && name.len() <= 1 {
                    "nombre vacío".to_string()
                } else if name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '\0')) {
                    "carácter no permitido".to_string()
                } else if count.get(&name.to_lowercase()).copied().unwrap_or(0) > 1 {
                    "nombre repetido (añada # para numerar)".to_string()
                } else if target.exists() && !self.paths.iter().any(|q| q == &target || q.to_string_lossy().to_lowercase() == target.to_string_lossy().to_lowercase()) {
                    "ya existe en la carpeta".to_string()
                } else {
                    String::new()
                };
                NewName { name, problem }
            })
            .collect()
    }
}

fn mod_date(p: &Path, fmt: &str) -> String {
    std::fs::metadata(p)
        .ok()
        .and_then(|m| m.modified().ok())
        .map(|t| {
            let d: chrono::DateTime<chrono::Local> = t.into();
            d.format(fmt).to_string()
        })
        .unwrap_or_default()
}

fn replace_text(s: &str, find: &str, rep: &str, match_case: bool) -> String {
    if match_case {
        return s.replace(find, rep);
    }
    let ls = s.to_lowercase();
    let lf = find.to_lowercase();
    if lf.is_empty() || ls.len() != s.len() {
        return s.replace(find, rep);
    }
    let mut out = String::new();
    let mut i = 0;
    while let Some(pos) = ls[i..].find(&lf) {
        out.push_str(&s[i..i + pos]);
        out.push_str(rep);
        i += pos + lf.len();
    }
    out.push_str(&s[i..]);
    out
}

fn title_case(s: &str) -> String {
    let mut out = String::new();
    let mut start = true;
    for c in s.chars() {
        if start {
            out.extend(c.to_uppercase());
        } else {
            out.extend(c.to_lowercase());
        }
        start = !c.is_alphanumeric();
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PrintFit {
    Fit,
    Actual,
    Scale,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Paper {
    A4,
    Letter,
}

pub struct PrintState {
    pub paths: Vec<PathBuf>,
    pub img: Option<DynamicImage>,
    pub printers: Vec<String>,
    pub printer: usize,
    pub copies: u32,
    pub landscape: bool,
    pub fit: PrintFit,
    pub scale: f32,
    pub paper: Paper,
    pub page: usize,
    pub preview: Option<(usize, egui::TextureHandle, (u32, u32))>,
    pub margin_mm: f32,
}

pub enum Dialog {
    Message { title: String, text: String, error: bool },
    Confirm { title: String, text: String, yes: Action },
    SaveChanges { then: Box<Action> },
    Conflict { paths: Vec<PathBuf>, dest: PathBuf, mv: bool, existing: Vec<PathBuf> },
    Input { title: String, label: String, text: String, purpose: InputPurpose, focus_set: bool },
    Description { paths: Vec<PathBuf>, text: String },
    Properties(Box<PropsState>),
    Options(Box<OptionsState>),
    File(Box<FileDlg>),
    FolderPick(Box<FolderPickState>),
    Resize(ResizeState),
    Adjust(Box<AdjustState>),
    Convert(Box<ConvertState>),
    Rotate { paths: Vec<PathBuf>, op: Op, lossless: bool },
    BatchResize(Box<BatchResizeState>),
    RenameSeries(RenameSeriesState),
    Filter { filter: Filter, custom: String, hidden: bool, folders: bool },
    Favorites { sel: Option<usize> },
    Print(Box<PrintState>),
    Shortcuts,
    About,
    Progress(JobHandle),
}

impl Dialog {
    pub fn folder_pick(purpose: FolderPurpose, start: &Path, s: &Settings) -> Dialog {
        let mut st = FolderPickState { purpose, dir: start.to_path_buf(), text: start.to_string_lossy().to_string(), subdirs: vec![], recent: s.recent_copy_dirs.clone(), new_name: None };
        if matches!(st.purpose, FolderPurpose::Goto | FolderPurpose::StartupFolder) {
            st.recent = s.recent_folders.clone();
        }
        st.reload();
        Dialog::FolderPick(Box::new(st))
    }

    pub fn file_open(dir: &Path) -> Dialog {
        let mut f = FileDlg {
            open_mode: true,
            dir: dir.to_path_buf(),
            dir_text: dir.to_string_lossy().to_string(),
            name: String::new(),
            fmt: SaveFormat::Jpeg,
            entries: vec![],
            sel: None,
            opts: SaveOpts { quality: 85, subsampling: Subsampling::S420, keep_exif: true, png_compress: 6 },
            overwrite: None,
            estimate: None,
            scroll_top: true,
        };
        f.reload();
        Dialog::File(Box::new(f))
    }

    pub fn save_as(dir: &Path, name: &str, fmt: Option<SaveFormat>, s: &Settings) -> Dialog {
        let ext = imaging::ext_lower(Path::new(name));
        let fmt = fmt.or_else(|| SaveFormat::from_ext(&ext)).unwrap_or(SaveFormat::MozJpeg);
        let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "imagen".into());
        let opts = format_defaults(fmt, s);
        let mut f = FileDlg {
            open_mode: false,
            dir: dir.to_path_buf(),
            dir_text: dir.to_string_lossy().to_string(),
            name: format!("{stem}.{}", fmt.ext()),
            fmt,
            entries: vec![],
            sel: None,
            opts,
            overwrite: None,
            estimate: None,
            scroll_top: true,
        };
        f.reload();
        Dialog::File(Box::new(f))
    }

    pub fn print(paths: Vec<PathBuf>, img: Option<DynamicImage>) -> Dialog {
        let printers = fileops::printers();
        Dialog::Print(Box::new(PrintState {
            paths,
            img,
            printers,
            printer: 0,
            copies: 1,
            landscape: false,
            fit: PrintFit::Fit,
            scale: 100.0,
            paper: Paper::A4,
            page: 0,
            preview: None,
            margin_mm: 10.0,
        }))
    }

    pub fn rename(p: &Path) -> Dialog {
        Dialog::Input {
            title: "Renombrar".into(),
            label: format!("Nuevo nombre para «{}»:", fileops::file_name(p)),
            text: fileops::file_name(p),
            purpose: InputPurpose::Rename(p.to_path_buf()),
            focus_set: false,
        }
    }
}

pub fn format_defaults(fmt: SaveFormat, s: &Settings) -> SaveOpts {
    match fmt {
        SaveFormat::MozJpeg => SaveOpts { quality: s.moz_quality, subsampling: s.moz_subsampling, keep_exif: s.moz_keep_exif, png_compress: s.png_compress },
        _ => SaveOpts { quality: s.jpeg_quality, subsampling: s.jpeg_subsampling, keep_exif: s.jpeg_keep_exif, png_compress: s.png_compress },
    }
}

impl FolderPickState {
    fn reload(&mut self) {
        self.subdirs = std::fs::read_dir(&self.dir)
            .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && !fileops::is_hidden(p)).collect())
            .unwrap_or_default();
        self.subdirs.sort_by(|a, b| natord::compare_ignore_case(&fileops::file_name(a), &fileops::file_name(b)));
        self.text = self.dir.to_string_lossy().to_string();
    }
    fn go(&mut self, p: PathBuf) {
        if p.is_dir() {
            self.dir = p;
            self.reload();
        }
    }
}

impl FileDlg {
    fn reload(&mut self) {
        let mut v: Vec<(String, bool)> = std::fs::read_dir(&self.dir)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| !fileops::is_hidden(&e.path()))
                    .filter_map(|e| {
                        let p = e.path();
                        let is_dir = p.is_dir();
                        let ok = is_dir || if self.open_mode { imaging::is_image(&p) } else { self.fmt.accepts_ext(&imaging::ext_lower(&p)) };
                        ok.then(|| (fileops::file_name(&p), is_dir))
                    })
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| natord::compare_ignore_case(&a.0, &b.0)));
        self.entries = v;
        self.sel = None;
        self.dir_text = self.dir.to_string_lossy().to_string();
        self.scroll_top = true;
    }
    fn go(&mut self, p: PathBuf) {
        if p.is_dir() {
            self.dir = p;
            self.reload();
        }
    }
}

// ------------------------------------------------------------------ constructores con datos

pub fn options_dialog(s: &Settings) -> Dialog {
    Dialog::Options(Box::new(OptionsState { s: s.clone(), tab: 0 }))
}

fn fmt_systime(t: Option<std::time::SystemTime>) -> String {
    match t {
        Some(t) => {
            let d: chrono::DateTime<chrono::Local> = t.into();
            d.format("%d/%m/%Y %H:%M:%S").to_string()
        }
        None => "-".into(),
    }
}

pub fn properties_dialog(paths: &[PathBuf]) -> Dialog {
    let mut st = PropsState {
        paths: paths.to_vec(),
        tab: 0,
        desc: String::new(),
        desc_orig: String::new(),
        file_rows: vec![],
        image_rows: vec![],
        exif_rows: vec![],
        readonly: false,
        readonly_orig: false,
    };
    if paths.len() == 1 {
        let p = &paths[0];
        let md = std::fs::metadata(p).ok();
        let is_dir = md.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        st.file_rows.push(("Nombre".into(), fileops::file_name(p)));
        st.file_rows.push(("Tipo".into(), imaging::type_name(p, is_dir)));
        st.file_rows.push(("Ubicación".into(), p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default()));
        if let Some(m) = &md {
            if is_dir {
                let (mut n, mut sz) = (0u64, 0u64);
                if let Ok(rd) = std::fs::read_dir(p) {
                    for e in rd.flatten() {
                        n += 1;
                        sz += e.metadata().map(|m| if m.is_file() { m.len() } else { 0 }).unwrap_or(0);
                    }
                }
                st.file_rows.push(("Contenido".into(), format!("{n} elementos ({})", imaging::human_size(sz))));
            } else {
                st.file_rows.push(("Tamaño".into(), format!("{} ({} bytes)", imaging::human_size(m.len()), imaging::group(m.len()))));
            }
            st.file_rows.push(("Creado".into(), fmt_systime(m.created().ok())));
            st.file_rows.push(("Modificado".into(), fmt_systime(m.modified().ok())));
            st.file_rows.push(("Último acceso".into(), fmt_systime(m.accessed().ok())));
            st.readonly = m.permissions().readonly();
            st.readonly_orig = st.readonly;
            st.file_rows.push(("Oculto".into(), if fileops::is_hidden(p) { "Sí" } else { "No" }.into()));
        }
        if !is_dir {
            if let Some(d) = p.parent() {
                st.desc = fileops::read_descriptions(d).get(&fileops::file_name(p)).cloned().unwrap_or_default();
                st.desc_orig = st.desc.clone();
            }
        }
        if imaging::is_image(p) {
            let info = imaging::read_info(p);
            if info.ok {
                st.image_rows.push(("Formato".into(), info.format.clone()));
                st.image_rows.push(("Dimensiones".into(), format!("{} x {} píxeles", info.width, info.height)));
                st.image_rows.push(("Megapíxeles".into(), format!("{:.2}", info.width as f64 * info.height as f64 / 1e6).replace('.', ",")));
                st.image_rows.push(("Profundidad de color".into(), format!("{} bits por píxel", info.bpp)));
                if let Some(m) = &md {
                    let raw = info.width as u64 * info.height as u64 * (info.bpp as u64).max(8) / 8;
                    if raw > 0 {
                        st.image_rows.push(("Compresión".into(), format!("{:.1} : 1", raw as f64 / m.len().max(1) as f64).replace('.', ",")));
                    }
                }
            } else {
                st.image_rows.push(("Estado".into(), "No se pudo leer la imagen".into()));
            }
            if imaging::is_jpeg(p) {
                if let Ok(data) = std::fs::read(p) {
                    if let Some(q) = edit::estimate_jpeg_quality(&data) {
                        st.image_rows.push(("Calidad JPEG (estimada)".into(), q.to_string()));
                    }
                    let prog = data.windows(2).take(200_000).any(|w| w == [0xFF, 0xC2]);
                    st.image_rows.push(("Codificación".into(), if prog { "Progresiva".into() } else { "Secuencial (baseline)".into() }));
                    let icc = data.windows(12).take(200_000).any(|w| w == b"ICC_PROFILE\0");
                    st.image_rows.push(("Perfil de color ICC".into(), if icc { "Incrustado".into() } else { "No".into() }));
                }
            }
            if let Ok(l) = imaging::load_image(p, false) {
                if l.frames.len() > 1 {
                    let total: u32 = l.frames.iter().map(|f| f.1).sum();
                    st.image_rows.push(("Fotogramas".into(), format!("{} ({:.1} s)", l.frames.len(), total as f32 / 1000.0).replace('.', ",")));
                }
                if let Some(e) = &l.exif {
                    let o = imaging::exif_orientation(e);
                    if o != 1 {
                        st.image_rows.push(("Orientación EXIF".into(), o.to_string()));
                    }
                }
            }
            st.exif_rows = imaging::exif_table(p);
        }
    } else {
        let total: u64 = paths.iter().filter_map(|p| std::fs::metadata(p).ok()).filter(|m| m.is_file()).map(|m| m.len()).sum();
        let ndirs = paths.iter().filter(|p| p.is_dir()).count();
        st.file_rows.push(("Elementos".into(), format!("{} archivo(s), {ndirs} carpeta(s)", paths.len() - ndirs)));
        st.file_rows.push(("Tamaño total".into(), format!("{} ({} bytes)", imaging::human_size(total), imaging::group(total))));
        st.file_rows.push(("Ubicación".into(), paths[0].parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default()));
    }
    Dialog::Properties(Box::new(st))
}

// ------------------------------------------------------------------ guardado desde el visor

pub fn save_current(app: &mut App, path: &Path, fmt: SaveFormat, opts: Option<SaveOpts>) {
    let Some(c) = &app.v.cur else { return };
    let o = opts.unwrap_or_else(|| format_defaults(fmt, &app.s));
    let mut exif = c.exif.clone();
    if app.s.exif_autorotate {
        if let Some(e) = exif.as_mut() {
            imaging::exif_reset_orientation_tiff(e);
        }
    }
    let t0 = Instant::now();
    let mut r = imaging::save_image(&c.image, path, fmt, &o, exif.as_deref(), c.icc.as_deref());
    let mut fmt = fmt;
    if let (Err(e), SaveFormat::MozJpeg) = (&r, fmt) {
        // respaldo: guardar con el JPEG estándar y avisar
        let e = e.clone();
        r = imaging::save_image(&c.image, path, SaveFormat::Jpeg, &o, exif.as_deref(), c.icc.as_deref());
        if r.is_ok() {
            fmt = SaveFormat::Jpeg;
            app.error(
                "MozJPEG",
                format!("No se pudo usar MozJPEG:\n{e}\n\nLa imagen se guardó con el codificador JPEG estándar (calidad {}).\nAyuda → Comprobar MozJPEG muestra un informe.", o.quality),
            );
        }
    }
    let Some(c) = &app.v.cur else { return };
    match r {
        Ok(()) => {
            let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            let old = c.path.clone();
            if let Some(c) = &mut app.v.cur {
                c.path = Some(path.to_path_buf());
                c.file_size = size;
                c.mtime = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
                c.info.format = if fmt == SaveFormat::MozJpeg { "JPEG".into() } else { format!("{:?}", fmt).to_uppercase() };
            }
            // la imagen guardada pasa a la lista del visor
            if old.as_deref() != Some(path) {
                if !app.v.list.iter().any(|p| p == path) {
                    let at = (app.v.index + 1).min(app.v.list.len());
                    if old.is_none() {
                        app.v.list.insert(at.min(app.v.list.len()), path.to_path_buf());
                        app.v.index = at.min(app.v.list.len() - 1);
                    } else {
                        app.v.list.insert(at, path.to_path_buf());
                        app.v.index = at;
                    }
                } else if let Some(i) = app.v.list.iter().position(|p| p == path) {
                    app.v.index = i;
                }
            }
            app.v.modified = false;
            app.v.undo.clear();
            app.invalidate_thumbs(path);
            let what = if fmt == SaveFormat::MozJpeg { format!("MozJPEG calidad {}", o.quality) } else { fmt.name().split(" - ").next().unwrap_or("").to_string() };
            app.status = format!("Guardado {} ({}, {}) en {:.1} s", fileops::file_name(path), what, imaging::human_size(size), t0.elapsed().as_secs_f32());
        }
        Err(e) => app.error("Guardar", format!("No se pudo guardar «{}»:\n{e}", path.display())),
    }
}

// ------------------------------------------------------------------ trabajos por lotes

fn job_step(h: &JobHandle, cur: &str) -> bool {
    let mut s = h.lock().unwrap();
    s.current = cur.to_string();
    !s.cancel
}

fn job_done(h: &JobHandle, msg: Option<String>, err: bool) {
    let mut s = h.lock().unwrap();
    s.done += 1;
    if let Some(m) = msg {
        s.log.push(m);
    }
    if err {
        s.errors += 1;
    }
}

pub fn start_rotate_job(app: &mut App, paths: Vec<PathBuf>, op: Op, lossless: bool) {
    let n = paths.len();
    for p in &paths {
        app.invalidate_thumbs(p);
    }
    app.start_job("Rotar / voltear", move |h| {
        h.lock().unwrap().total = n;
        for p in paths {
            if !job_step(&h, &fileops::file_name(&p)) {
                break;
            }
            let r = imaging::rotate_file(&p, op, lossless);
            let err = r.is_err();
            job_done(&h, r.err().map(|e| format!("{}: {e}", fileops::file_name(&p))), err);
        }
    });
}

pub fn start_moz_job(app: &mut App, paths: Vec<PathBuf>) {
    let n = paths.len();
    for p in &paths {
        app.invalidate_thumbs(p);
    }
    app.start_job("Optimizar con MozJPEG", move |h| {
        h.lock().unwrap().total = n;
        let (mut before, mut after) = (0u64, 0u64);
        for p in paths {
            if !job_step(&h, &fileops::file_name(&p)) {
                break;
            }
            match imaging::mozjpeg_optimize(&p) {
                Ok((b, a)) => {
                    before += b;
                    after += a;
                    let pct = if b > 0 { 100.0 * (b as f64 - a as f64) / b as f64 } else { 0.0 };
                    job_done(&h, Some(format!("{}: {} → {} (−{:.1} %)", fileops::file_name(&p), imaging::kb_size(b), imaging::kb_size(a), pct).replace('.', ",")), false);
                }
                Err(e) => job_done(&h, Some(format!("{}: {e}", fileops::file_name(&p))), true),
            }
        }
        let mut s = h.lock().unwrap();
        s.saved_bytes = before as i64 - after as i64;
        s.log.push(format!("Total ahorrado: {}", imaging::human_size((before.saturating_sub(after)) as u64)));
    });
}

fn start_convert_job(app: &mut App, st: ConvertState, autorotate: bool) {
    let n = st.paths.len();
    let dest_dir = if st.dest_mode == DestMode::Other { Some(PathBuf::from(st.dest.trim())) } else { None };
    if let Some(d) = &dest_dir {
        if let Err(e) = std::fs::create_dir_all(d) {
            app.error("Convertir", format!("No se puede crear la carpeta de destino:\n{e}"));
            return;
        }
    }
    app.start_job("Convertir formato", move |h| {
        h.lock().unwrap().total = n;
        for p in st.paths {
            if !job_step(&h, &fileops::file_name(&p)) {
                break;
            }
            let dir = dest_dir.clone().unwrap_or_else(|| p.parent().unwrap_or(Path::new(".")).to_path_buf());
            let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let mut target = dir.join(format!("{stem}.{}", st.fmt.ext()));
            let same_file = target == p;
            if target.exists() && !same_file {
                match st.conflict {
                    Conflict::Skip => {
                        job_done(&h, Some(format!("{}: omitido (ya existe)", fileops::file_name(&target))), false);
                        continue;
                    }
                    Conflict::Rename => target = imaging::unique_path(&target),
                    Conflict::Replace => {}
                }
            }
            let r = imaging::load_image(&p, autorotate).and_then(|l| {
                let mut exif = l.exif.clone();
                if autorotate {
                    if let Some(e) = exif.as_mut() {
                        imaging::exif_reset_orientation_tiff(e);
                    }
                }
                imaging::save_image(&l.image, &target, st.fmt, &st.opts, exif.as_deref(), l.icc.as_deref())
            });
            match r {
                Ok(()) => {
                    let sz = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
                    if st.delete_orig && !same_file && target != p {
                        let _ = trash::delete(&p);
                    }
                    job_done(&h, Some(format!("{} → {} ({})", fileops::file_name(&p), fileops::file_name(&target), imaging::kb_size(sz))), false);
                }
                Err(e) => job_done(&h, Some(format!("{}: {e}", fileops::file_name(&p))), true),
            }
        }
    });
}

fn start_resize_job(app: &mut App, st: BatchResizeState, autorotate: bool) {
    let n = st.paths.len();
    if st.out == ResizeOut::Folder {
        if let Err(e) = std::fs::create_dir_all(st.dest.trim()) {
            app.error("Redimensionar", format!("No se puede crear la carpeta de destino:\n{e}"));
            return;
        }
    }
    for p in &st.paths {
        app.invalidate_thumbs(p);
    }
    app.start_job("Redimensionar imágenes", move |h| {
        h.lock().unwrap().total = n;
        for p in st.paths {
            if !job_step(&h, &fileops::file_name(&p)) {
                break;
            }
            let r = (|| -> Result<String, String> {
                let l = imaging::load_image(&p, autorotate)?;
                let (w, h0) = l.image.dimensions();
                let (nw, nh) = match st.mode {
                    ResizeMode::Percent => (((w as f32) * st.pct / 100.0).round() as u32, ((h0 as f32) * st.pct / 100.0).round() as u32),
                    ResizeMode::Fit => {
                        let sc = (st.w as f32 / w as f32).min(st.h as f32 / h0 as f32);
                        ((w as f32 * sc).round() as u32, (h0 as f32 * sc).round() as u32)
                    }
                    ResizeMode::Exact => (st.w, st.h),
                };
                let (nw, nh) = (nw.max(1), nh.max(1));
                let target = match st.out {
                    ResizeOut::Overwrite => p.clone(),
                    ResizeOut::Suffix => {
                        let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        let ext = if st.moz { "jpg".to_string() } else { imaging::ext_lower(&p) };
                        imaging::unique_path(&p.with_file_name(format!("{stem}{}.{ext}", st.suffix)))
                    }
                    ResizeOut::Folder => {
                        let name = if st.moz { format!("{}.jpg", p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()) } else { fileops::file_name(&p) };
                        PathBuf::from(st.dest.trim()).join(name)
                    }
                };
                if st.only_shrink && nw >= w && nh >= h0 {
                    if target != p {
                        std::fs::copy(&p, &target).map_err(|e| e.to_string())?;
                    }
                    return Ok(format!("{}: sin cambios ({w}x{h0})", fileops::file_name(&p)));
                }
                let img = edit::resize(&l.image, nw, nh, st.filter);
                let fmt = if st.moz {
                    SaveFormat::MozJpeg
                } else {
                    let f = SaveFormat::from_ext(&imaging::ext_lower(&target)).unwrap_or(SaveFormat::Png);
                    if f == SaveFormat::Jpeg {
                        SaveFormat::MozJpeg
                    } else {
                        f
                    }
                };
                let o = SaveOpts { quality: st.quality, subsampling: Subsampling::S420, keep_exif: true, png_compress: 6 };
                let mut exif = l.exif.clone();
                if autorotate {
                    if let Some(e) = exif.as_mut() {
                        imaging::exif_reset_orientation_tiff(e);
                    }
                }
                imaging::save_image(&img, &target, fmt, &o, exif.as_deref(), l.icc.as_deref())?;
                Ok(format!("{}: {w}x{h0} → {nw}x{nh}", fileops::file_name(&target)))
            })();
            match r {
                Ok(m) => job_done(&h, Some(m), false),
                Err(e) => job_done(&h, Some(format!("{}: {e}", fileops::file_name(&p))), true),
            }
        }
    });
}

// ------------------------------------------------------------------ marco de ventana

struct Win {
    closed: bool,
}

fn window<R>(ctx: &egui::Context, id: &str, title: &str, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> (R, Win) {
    let pal = theme::pal(ctx);
    if !theme::classic() {
        return window_modern(ctx, id, title, width, add);
    }
    let mut closed = false;
    let frame = egui::Frame::new()
        .fill(pal.face)
        .stroke(Stroke::new(1.0, pal.dkshadow))
        .inner_margin(egui::Margin::same(3))
        .shadow(egui::epaint::Shadow { offset: [3, 3], blur: 0, spread: 0, color: Color32::from_black_alpha(100) });
    let r = egui::Modal::new(egui::Id::new(("dlg", id))).frame(frame).backdrop_color(Color32::from_black_alpha(40)).show(ctx, |ui| {
        ui.set_width(width);
        theme::bevel(ui.painter(), ui.max_rect().expand(2.0), &pal, true, true);
        // barra de título
        let cap = theme::caption_bar(ui, title, true);
        let xr = Rect::from_min_size(Pos2::new(cap.rect.right() - 18.0, cap.rect.top() + 2.0), egui::vec2(16.0, 14.0));
        let xresp = ui.interact(xr, ui.id().with("x"), Sense::click());
        ui.painter().rect_filled(xr, 0.0, pal.face);
        theme::bevel(ui.painter(), xr, &pal, !xresp.is_pointer_button_down_on(), false);
        let c = xr.center();
        let st = Stroke::new(1.6, pal.text);
        ui.painter().line_segment([c + egui::vec2(-3.5, -3.0), c + egui::vec2(3.5, 3.0)], st);
        ui.painter().line_segment([c + egui::vec2(3.5, -3.0), c + egui::vec2(-3.5, 3.0)], st);
        if xresp.clicked() {
            closed = true;
        }
        ui.add_space(6.0);
        let r = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| add(ui)).inner;
        ui.add_space(4.0);
        r
    });
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        closed = true;
    }
    (r.inner, Win { closed })
}

/// Ventana con aspecto de Windows 10/11: esquinas (redondeadas en 11), sombra
/// difusa, título plano y botón de cerrar que se vuelve rojo.
fn window_modern<R>(ctx: &egui::Context, id: &str, title: &str, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> (R, Win) {
    let pal = theme::pal(ctx);
    let mut closed = false;
    let w11 = theme::style() == UiStyle::Win11;
    let a = if pal.dark { 140 } else { 60 };
    let frame = egui::Frame::new()
        .fill(pal.face)
        .stroke(Stroke::new(1.0, if w11 { pal.border } else { pal.accent }))
        .corner_radius(pal.win_radius)
        .inner_margin(egui::Margin::ZERO)
        .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 32, spread: 0, color: Color32::from_black_alpha(a) });
    let r = egui::Modal::new(egui::Id::new(("dlg", id))).frame(frame).backdrop_color(Color32::from_black_alpha(if pal.dark { 90 } else { 50 })).show(ctx, |ui| {
        ui.set_width(width + 12.0);
        // barra de título
        let (cap, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), if w11 { 36.0 } else { 31.0 }), Sense::hover());
        ui.painter().text(cap.left_center() + egui::vec2(14.0, 0.0), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(13.0), pal.text);
        let xw = if w11 { 46.0 } else { 45.0 };
        let xr = Rect::from_min_size(Pos2::new(cap.right() - xw, cap.top()), egui::vec2(xw, cap.height()));
        let xresp = ui.interact(xr, ui.id().with("x"), Sense::click());
        let hot = xresp.hovered();
        if hot {
            let red = if xresp.is_pointer_button_down_on() { Color32::from_rgb(0xF1, 0x70, 0x7A) } else { Color32::from_rgb(0xC4, 0x2B, 0x1C) };
            let cr = if w11 { egui::CornerRadius { nw: 0, ne: pal.win_radius as u8, sw: 0, se: 0 } } else { egui::CornerRadius::ZERO };
            ui.painter().rect_filled(xr.shrink(1.0), cr, red);
        }
        let c = xr.center();
        let st = Stroke::new(1.0, if hot { Color32::WHITE } else { pal.text });
        ui.painter().line_segment([c + egui::vec2(-5.0, -5.0), c + egui::vec2(5.0, 5.0)], st);
        ui.painter().line_segment([c + egui::vec2(5.0, -5.0), c + egui::vec2(-5.0, 5.0)], st);
        if xresp.clicked() {
            closed = true;
        }
        let r = egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 4, bottom: 16 }).show(ui, |ui| add(ui)).inner;
        r
    });
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        closed = true;
    }
    (r.inner, Win { closed })
}

fn enter_pressed(ui: &egui::Ui) -> bool {
    ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift)
}

fn buttons_right(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(8.0);
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 25.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        add(ui);
    });
}

fn group<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let pal = theme::pal(ui.ctx());
    if !theme::classic() {
        // tarjeta: título encima y bloque con fondo propio
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(13.0).strong());
        ui.add_space(2.0);
        return egui::Frame::new()
            .fill(pal.card)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(pal.radius + if theme::style() == UiStyle::Win11 { 2.0 } else { 0.0 })
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui)
            })
            .inner;
    }
    ui.add_space(8.0);
    let r = egui::Frame::new().inner_margin(egui::Margin { left: 8, right: 8, top: 10, bottom: 6 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    let rect = r.response.rect;
    // marco grabado
    let rr = rect.shrink(0.5);
    ui.painter().rect_stroke(rr.translate(egui::vec2(1.0, 1.0)), 0.0, Stroke::new(1.0, pal.hilight), egui::StrokeKind::Inside);
    ui.painter().rect_stroke(rr, 0.0, Stroke::new(1.0, pal.shadow), egui::StrokeKind::Inside);
    let font = egui::FontId::proportional(12.5);
    let g = ui.painter().layout_no_wrap(title.to_string(), font, pal.text);
    let tr = Rect::from_min_size(rect.min + egui::vec2(8.0, -g.size().y / 2.0), g.size() + egui::vec2(6.0, 0.0));
    ui.painter().rect_filled(tr, 0.0, pal.face);
    ui.painter().galley(tr.min + egui::vec2(3.0, 0.0), g, pal.text);
    r.inner
}

fn tabs(ui: &mut egui::Ui, names: &[&str], cur: &mut usize) {
    let pal = theme::pal(ui.ctx());
    if !theme::classic() {
        let w11 = theme::style() == UiStyle::Win11;
        let top = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = if w11 { 4.0 } else { 0.0 };
            for (i, n) in names.iter().enumerate() {
                let sel = *cur == i;
                let font = egui::FontId::proportional(13.5);
                let g = ui.painter().layout_no_wrap(n.to_string(), font, if sel { pal.text } else { pal.gray_text });
                let (r, resp) = ui.allocate_exact_size(egui::vec2(g.size().x + 22.0, 32.0), Sense::click());
                let p = ui.painter();
                if w11 {
                    if resp.hovered() && !sel {
                        p.rect_filled(r.shrink(2.0), pal.radius, pal.hover);
                    }
                    if sel {
                        let bar = Rect::from_center_size(Pos2::new(r.center().x, r.bottom() - 2.0), egui::vec2(16.0, 3.0));
                        p.rect_filled(bar, 1.5, pal.accent);
                    }
                } else if sel {
                    p.rect(r, 0.0, pal.card, Stroke::new(1.0, pal.border), egui::StrokeKind::Inside);
                    p.rect_filled(Rect::from_min_max(r.left_bottom() + egui::vec2(1.0, -1.0), r.right_bottom() + egui::vec2(-1.0, 1.0)), 0.0, pal.card);
                } else if resp.hovered() {
                    p.rect_filled(r.shrink(1.0), 0.0, pal.hover);
                }
                p.galley(r.center() - g.size() / 2.0, g, pal.text);
                if resp.clicked() {
                    *cur = i;
                }
            }
        });
        let r = top.response.rect;
        ui.painter().line_segment([Pos2::new(ui.max_rect().left(), r.bottom()), Pos2::new(ui.max_rect().right(), r.bottom())], Stroke::new(1.0, pal.border));
        ui.add_space(6.0);
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, n) in names.iter().enumerate() {
            let sel = *cur == i;
            let font = egui::FontId::proportional(13.0);
            let g = ui.painter().layout_no_wrap(n.to_string(), font, pal.text);
            let size = egui::vec2(g.size().x + 18.0, if sel { 24.0 } else { 22.0 });
            let (r, resp) = ui.allocate_exact_size(egui::vec2(size.x, 24.0), Sense::click());
            let tr = Rect::from_min_size(Pos2::new(r.left(), r.bottom() - size.y), size);
            ui.painter().rect_filled(tr, 0.0, pal.face);
            let p = ui.painter();
            p.line_segment([tr.left_bottom(), tr.left_top()], Stroke::new(1.0, pal.hilight));
            p.line_segment([tr.left_top(), tr.right_top()], Stroke::new(1.0, pal.hilight));
            p.line_segment([tr.right_top(), tr.right_bottom()], Stroke::new(1.0, pal.dkshadow));
            p.galley(tr.center() - g.size() / 2.0, g, pal.text);
            if resp.clicked() {
                *cur = i;
            }
        }
    });
    let r = ui.available_rect_before_wrap();
    ui.painter().line_segment([Pos2::new(r.left(), r.top()), Pos2::new(r.right(), r.top())], Stroke::new(1.0, pal.hilight));
    ui.add_space(6.0);
}

fn tab_body(ui: &mut egui::Ui, h: f32, add: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    ui.allocate_ui_with_layout(egui::vec2(w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_size(egui::vec2(w, h));
        ui.set_max_height(h);
        add(ui);
    });
}

fn kv_grid(ui: &mut egui::Ui, id: &str, rows: &[(String, String)]) {
    egui::Grid::new(id).num_columns(2).spacing([14.0, 5.0]).striped(false).show(ui, |ui| {
        for (k, v) in rows {
            ui.label(format!("{k}:"));
            ui.add(egui::Label::new(v).wrap());
            ui.end_row();
        }
    });
}

fn format_combo(ui: &mut egui::Ui, id: &str, fmt: &mut SaveFormat, width: f32) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).width(width).selected_text(fmt.name()).show_ui(ui, |ui| {
        for f in ALL_FORMATS {
            if ui.selectable_value(fmt, *f, f.name()).changed() {
                changed = true;
            }
        }
    });
    changed
}

fn format_options(ui: &mut egui::Ui, fmt: SaveFormat, o: &mut SaveOpts) -> bool {
    let mut ch = false;
    match fmt {
        SaveFormat::MozJpeg | SaveFormat::Jpeg => {
            ui.horizontal(|ui| {
                ui.label("Calidad:");
                ch |= ui.add(egui::Slider::new(&mut o.quality, 1..=100)).changed();
            });
            ui.horizontal(|ui| {
                ui.label("Submuestreo de color:");
                for s in [Subsampling::S420, Subsampling::S422, Subsampling::S444] {
                    ch |= ui.radio_value(&mut o.subsampling, s, s.label()).changed();
                }
            });
            ch |= ui.checkbox(&mut o.keep_exif, "Conservar los datos EXIF").changed();
            if fmt == SaveFormat::MozJpeg {
                ui.colored_label(theme::pal(ui.ctx()).gray_text, "MozJPEG: progresivo, cuantización Trellis y tablas optimizadas.\nArchivos ~15-25 % más pequeños con la misma calidad visual.");
            }
        }
        SaveFormat::Png => {
            ui.horizontal(|ui| {
                ui.label("Compresión:");
                ch |= ui.add(egui::Slider::new(&mut o.png_compress, 0..=9)).changed();
            });
        }
        _ => {
            ui.colored_label(theme::pal(ui.ctx()).gray_text, "Este formato no tiene opciones.");
        }
    }
    ch
}

// ------------------------------------------------------------------ despacho

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(mut d) = app.dialogs.pop() else { return };
    let base = app.dialogs.len();
    let depth = base;
    let keep = show_one(app, ctx, &mut d, depth);
    if keep {
        app.dialogs.insert(base.min(app.dialogs.len()), d);
    }
}

fn show_one(app: &mut App, ctx: &egui::Context, d: &mut Dialog, depth: usize) -> bool {
    let id = format!("d{depth}");
    match d {
        Dialog::Message { title, text, error } => {
            let (ok, w) = window(ctx, &id, title, 380.0, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), Sense::hover());
                    if *error {
                        ui.painter().circle(r.center(), 15.0, Color32::from_rgb(0xD0, 0x20, 0x20), Stroke::new(1.0, Color32::BLACK));
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "✕", egui::FontId::proportional(18.0), Color32::WHITE);
                    } else {
                        theme::paint_icon(ui.painter(), r.shrink(2.0), Icon::Info, false, true);
                    }
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(text.as_str()).wrap());
                });
                let mut ok = false;
                buttons_right(ui, |ui| {
                    let b = ui.add(btn("Aceptar").default_btn());
                    ok = b.clicked();
                });
                ok || enter_pressed(ui)
            });
            !(ok || w.closed)
        }
        Dialog::Confirm { title, text, yes } => {
            let mut res = None;
            let (_, w) = window(ctx, &id, title, 400.0, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), Sense::hover());
                    theme::paint_icon(ui.painter(), r.shrink(2.0), Icon::Help, false, true);
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(text.as_str()).wrap());
                });
                buttons_right(ui, |ui| {
                    if ui.add(btn("No")).clicked() {
                        res = Some(false);
                    }
                    if ui.add(btn("Sí").default_btn()).clicked() || enter_pressed(ui) {
                        res = Some(true);
                    }
                });
            });
            if res == Some(true) {
                app.actions.push(yes.clone());
            }
            res.is_none() && !w.closed
        }
        Dialog::SaveChanges { then } => {
            let name = app.v.current_path().map(|p| fileops::file_name(&p)).unwrap_or_else(|| "Sin título".into());
            let mut res = None;
            let (_, w) = window(ctx, &id, APP_NAME, 400.0, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), Sense::hover());
                    theme::paint_icon(ui.painter(), r.shrink(2.0), Icon::Help, false, true);
                    ui.label(format!("La imagen «{name}» ha sido modificada.\n¿Desea guardar los cambios?"));
                });
                buttons_right(ui, |ui| {
                    if ui.add(btn("Cancelar")).clicked() {
                        res = Some(0);
                    }
                    if ui.add(btn("No")).clicked() {
                        res = Some(2);
                    }
                    if ui.add(btn("Sí").default_btn()).clicked() || enter_pressed(ui) {
                        res = Some(1);
                    }
                });
            });
            match res {
                Some(1) => {
                    let p = app.v.cur.as_ref().and_then(|c| c.path.clone());
                    match p {
                        Some(p) => {
                            let fmt = SaveFormat::from_ext(&imaging::ext_lower(&p)).map(|f| if f == SaveFormat::Jpeg { SaveFormat::MozJpeg } else { f });
                            match fmt {
                                Some(f) => {
                                    save_current(app, &p, f, None);
                                    if !app.v.modified {
                                        app.actions.push((**then).clone());
                                    }
                                }
                                None => app.actions.push(Action::SaveAs(None)),
                            }
                        }
                        None => app.actions.push(Action::SaveAs(None)),
                    }
                    false
                }
                Some(2) => {
                    app.actions.push(Action::Discard(then.clone()));
                    false
                }
                Some(_) => false,
                None => !w.closed,
            }
        }
        Dialog::Conflict { paths, dest, mv, existing } => {
            let mut res: Option<Option<Conflict>> = None;
            let (_, w) = window(ctx, &id, "Confirmar sustitución", 460.0, |ui| {
                ui.label(format!("Ya existen {} elemento(s) con el mismo nombre en\n{}:", existing.len(), dest.display()));
                for e in existing.iter().take(6) {
                    ui.label(format!("   • {}", fileops::file_name(e)));
                }
                if existing.len() > 6 {
                    ui.label(format!("   … y {} más", existing.len() - 6));
                }
                ui.add_space(4.0);
                ui.label("¿Qué desea hacer?");
                buttons_right(ui, |ui| {
                    if ui.add(btn("Cancelar")).clicked() {
                        res = Some(None);
                    }
                    if ui.add(btn("Omitir")).clicked() {
                        res = Some(Some(Conflict::Skip));
                    }
                    if ui.add(btn("Conservar ambos").min_w(110.0)).clicked() {
                        res = Some(Some(Conflict::Rename));
                    }
                    if ui.add(btn("Sustituir").default_btn()).clicked() {
                        res = Some(Some(Conflict::Replace));
                    }
                });
            });
            if let Some(Some(c)) = res {
                app.actions.push(Action::DoCopyMove(paths.clone(), dest.clone(), *mv, c));
            }
            res.is_none() && !w.closed
        }
        Dialog::Input { title, label, text, purpose, focus_set } => {
            let mut res = None;
            let (_, w) = window(ctx, &id, title, 400.0, |ui| {
                ui.label(label.as_str());
                let pal = theme::pal(ui.ctx());
                let r = theme::sunken_frame(ui, pal.window, |ui| {
                    let te = egui::TextEdit::singleline(text).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(4, 3));
                    let out = te.show(ui);
                    if !*focus_set {
                        out.response.request_focus();
                        // seleccionar el nombre sin la extensión
                        let n = Path::new(text.as_str()).file_stem().map(|s| s.to_string_lossy().chars().count()).unwrap_or(text.chars().count());
                        let n = if matches!(purpose, InputPurpose::Rename(ref p) if p.is_dir()) { text.chars().count() } else { n };
                        let mut st = out.state.clone();
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
                        st.store(ui.ctx(), out.response.id);
                        *focus_set = true;
                    }
                    if out.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        res = Some(true);
                    }
                });
                let _ = r;
                buttons_right(ui, |ui| {
                    if ui.add(btn("Cancelar")).clicked() {
                        res = Some(false);
                    }
                    if ui.add(btn("Aceptar").default_btn()).clicked() {
                        res = Some(true);
                    }
                });
            });
            if res == Some(true) {
                let t = text.trim().to_string();
                match purpose {
                    InputPurpose::NewFolder => {
                        let p = app.b.dir.join(&t);
                        match std::fs::create_dir(&p) {
                            Ok(()) => {
                                app.refresh();
                                app.b.select_only_path(&p);
                                app.b.tree_cache.remove(&app.b.dir.clone());
                            }
                            Err(e) => app.error("Nueva carpeta", format!("No se pudo crear la carpeta:\n{e}")),
                        }
                    }
                    InputPurpose::Rename(old) => {
                        if t != fileops::file_name(old) {
                            match fileops::rename(old, &t) {
                                Ok(newp) => {
                                    app.invalidate_thumbs(old);
                                    if app.mode == Mode::Viewer {
                                        app.v.rename_current(&newp);
                                    } else {
                                        app.refresh();
                                        app.b.select_only_path(&newp);
                                        if newp.is_dir() {
                                            app.b.tree_cache.clear();
                                        }
                                    }
                                }
                                Err(e) => {
                                    app.error("Renombrar", e);
                                    return true;
                                }
                            }
                        }
                    }
                }
                return false;
            }
            res.is_none() && !w.closed
        }
        Dialog::Description { paths, text } => {
            let mut res = None;
            let title = if paths.len() == 1 { format!("Descripción de «{}»", fileops::file_name(&paths[0])) } else { format!("Descripción de {} archivos", paths.len()) };
            let (_, w) = window(ctx, &id, &title, 440.0, |ui| {
                ui.label("Descripción (se guarda en el archivo descript.ion de la carpeta):");
                let pal = theme::pal(ui.ctx());
                theme::sunken_frame(ui, pal.window, |ui| {
                    let r = ui.add(egui::TextEdit::multiline(text).desired_width(f32::INFINITY).desired_rows(5));
                    if !r.has_focus() && ui.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                });
                buttons_right(ui, |ui| {
                    if ui.add(btn("Cancelar")).clicked() {
                        res = Some(false);
                    }
                    if ui.add(btn("Aceptar").default_btn()).clicked() {
                        res = Some(true);
                    }
                });
            });
            if res == Some(true) {
                for p in paths.iter() {
                    if let Err(e) = fileops::set_description(p, text) {
                        app.error("Descripción", e);
                        break;
                    }
                }
                app.b.descs = fileops::read_descriptions(&app.b.dir);
            }
            res.is_none() && !w.closed
        }
        Dialog::Properties(st) => properties_ui(app, ctx, &id, st),
        Dialog::Options(st) => options_ui(app, ctx, &id, st),
        Dialog::File(st) => file_ui(app, ctx, &id, st),
        Dialog::FolderPick(st) => folder_ui(app, ctx, &id, st),
        Dialog::Resize(st) => resize_ui(app, ctx, &id, st),
        Dialog::Adjust(st) => adjust_ui(app, ctx, &id, st),
        Dialog::Convert(st) => convert_ui(app, ctx, &id, st),
        Dialog::Rotate { paths, op, lossless } => {
            let mut res = None;
            let (_, w) = window(ctx, &id, "Rotar / voltear", 400.0, |ui| {
                ui.label(format!("{} imagen(es) seleccionada(s).", paths.len()));
                group(ui, "Operación", |ui| {
                    ui.radio_value(op, Op::Rot270, "Rotar 90° a la izquierda");
                    ui.radio_value(op, Op::Rot90, "Rotar 90° a la derecha");
                    ui.radio_value(op, Op::Rot180, "Rotar 180°");
                    ui.radio_value(op, Op::FlipH, "Voltear horizontalmente");
                    ui.radio_value(op, Op::FlipV, "Voltear verticalmente");
                });
                ui.add_space(4.0);
                ui.checkbox(lossless, "Transformación JPEG sin pérdida (MozJPEG)");
                buttons_right(ui, |ui| {
                    if ui.add(btn("Cancelar")).clicked() {
                        res = Some(false);
                    }
                    if ui.add(btn("Aceptar").default_btn()).clicked() || enter_pressed(ui) {
                        res = Some(true);
                    }
                });
            });
            if res == Some(true) {
                start_rotate_job(app, paths.clone(), *op, *lossless);
                return false;
            }
            res.is_none() && !w.closed
        }
        Dialog::BatchResize(st) => batch_resize_ui(app, ctx, &id, st),
        Dialog::RenameSeries(st) => rename_series_ui(app, ctx, &id, st),
        Dialog::Filter { filter, custom, hidden, folders } => {
            let mut res = None;
            let (_, w) = window(ctx, &id, "Filtro", 400.0, |ui| {
                group(ui, "Mostrar", |ui| {
                    ui.radio_value(filter, Filter::All, "Todos los archivos");
                    ui.radio_value(filter, Filter::Images, "Sólo imágenes");
                    ui.horizontal(|ui| {
                        ui.radio_value(filter, Filter::Custom, "Personalizado:");
                        ui.add_enabled(*filter == Filter::Custom, egui::TextEdit::singleline(custom).desired_width(200.0));
                    });
                    ui.colored_label(theme::pal(ui.ctx()).gray_text, "Ejemplo: *.jpg;*.png;foto*");
                });
                ui.add_space(4.0);
                ui.checkbox(folders, "Mostrar carpetas");
                ui.checkbox(hidden, "Mostrar archivos ocultos");
                buttons_right(ui, |ui| {
                    if ui.add(btn("Cancelar")).clicked() {
                        res = Some(false);
                    }
                    if ui.add(btn("Aceptar").default_btn()).clicked() || enter_pressed(ui) {
                        res = Some(true);
                    }
                });
            });
            if res == Some(true) {
                app.s.filter = *filter;
                app.s.filter_custom = custom.clone();
                app.s.show_hidden = *hidden;
                app.s.show_folders = *folders;
                app.b.tree_cache.clear();
                app.refresh();
                app.s.save();
            }
            res.is_none() && !w.closed
        }
        Dialog::Favorites { sel } => {
            let mut close = false;
            let pal = theme::pal(ctx);
            let (_, w) = window(ctx, &id, "Organizar favoritos", 500.0, |ui| {
                ui.horizontal(|ui| {
                    theme::sunken_frame(ui, pal.window, |ui| {
                        ui.set_min_size(egui::vec2(360.0, 220.0));
                        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                            for (i, f) in app.s.favorites.iter().enumerate() {
                                let r = ui.add_sized([350.0, 20.0], egui::SelectableLabel::new(*sel == Some(i), f));
                                if r.clicked() {
                                    *sel = Some(i);
                                }
                                if r.double_clicked() {
                                    app.actions.push(Action::Navigate(PathBuf::from(f)));
                                    close = true;
                                }
                            }
                        });
                    });
                    ui.vertical(|ui| {
                        let has = sel.map(|i| i < app.s.favorites.len()).unwrap_or(false);
                        if ui.add(btn("Ir").enabled(has)).clicked() {
                            if let Some(i) = *sel {
                                app.actions.push(Action::Navigate(PathBuf::from(&app.s.favorites[i])));
                                close = true;
                            }
                        }
                        if ui.add(btn("Subir").enabled(has && sel.unwrap_or(0) > 0)).clicked() {
                            let i = sel.unwrap();
                            app.s.favorites.swap(i, i - 1);
                            *sel = Some(i - 1);
                        }
                        if ui.add(btn("Bajar").enabled(has && sel.unwrap_or(0) + 1 < app.s.favorites.len())).clicked() {
                            let i = sel.unwrap();
                            app.s.favorites.swap(i, i + 1);
                            *sel = Some(i + 1);
                        }
                        if ui.add(btn("Eliminar").enabled(has)).clicked() {
                            let i = sel.unwrap();
                            app.s.favorites.remove(i);
                            *sel = None;
                        }
                    });
                });
                buttons_right(ui, |ui| {
                    if ui.add(btn("Cerrar").default_btn()).clicked() {
                        close = true;
                    }
                });
            });
            if close || w.closed {
                app.s.save();
            }
            !(close || w.closed)
        }
        Dialog::Print(st) => print_ui(app, ctx, &id, st),
        Dialog::Shortcuts => {
            let mut close = false;
            let (_, w) = window(ctx, &id, "Atajos de teclado", 760.0, |ui| {
                ui.columns(2, |cols| {
                    cols[0].label(RichText::new("Explorador").strong());
                    egui::ScrollArea::vertical().id_salt("sc1").max_height(430.0).show(&mut cols[0], |ui| {
                        egui::Grid::new("g1").num_columns(2).spacing([10.0, 2.0]).show(ui, |ui| {
                            for (k, t) in SHORTCUTS_BROWSER {
                                ui.label(RichText::new(*k).monospace());
                                ui.label(*t);
                                ui.end_row();
                            }
                        });
                    });
                    cols[1].label(RichText::new("Visor").strong());
                    egui::ScrollArea::vertical().id_salt("sc2").max_height(430.0).show(&mut cols[1], |ui| {
                        egui::Grid::new("g2").num_columns(2).spacing([10.0, 2.0]).show(ui, |ui| {
                            for (k, t) in SHORTCUTS_VIEWER {
                                ui.label(RichText::new(*k).monospace());
                                ui.label(*t);
                                ui.end_row();
                            }
                        });
                    });
                });
                buttons_right(ui, |ui| {
                    if ui.add(btn("Cerrar").default_btn()).clicked() || enter_pressed(ui) {
                        close = true;
                    }
                });
            });
            !(close || w.closed)
        }
        Dialog::About => {
            let mut close = false;
            let icon = app.app_icon.clone();
            let (_, w) = window(ctx, &id, &format!("Acerca de {APP_NAME}"), 430.0, |ui| {
                ui.horizontal(|ui| {
                    if let Some(t) = &icon {
                        ui.image((t.id(), egui::vec2(64.0, 64.0)));
                    }
                    ui.vertical(|ui| {
                        ui.label(RichText::new(APP_NAME).heading().strong());
                        ui.label(format!("Versión {VERSION} (Rust)"));
                        ui.label("Visor y explorador de imágenes con el aspecto y el\nmanejo de los visores clásicos de finales de los 90.");
                    });
                });
                ui.add_space(8.0);
                ui.label("• Modo oscuro (Ctrl+Mayús+D).");
                ui.label("• Guardado en JPEG optimizado con MozJPEG.");
                ui.label("• Rotación JPEG sin pérdida.");
                ui.add_space(6.0);
                ui.colored_label(
                    theme::pal(ui.ctx()).gray_text,
                    "Incluye MozJPEG (libjpeg-turbo, © IJG, Mozilla y colaboradores),\negui/eframe, image-rs y kamadak-exif.\nPrograma independiente: no contiene código ni recursos de\nningún otro visor comercial.",
                );
                buttons_right(ui, |ui| {
                    if ui.add(btn("Aceptar").default_btn()).clicked() || enter_pressed(ui) {
                        close = true;
                    }
                });
            });
            !(close || w.closed)
        }
        Dialog::Progress(h) => {
            let (title, done, total, current, log, finished, errors, auto_close) = {
                let s = h.lock().unwrap();
                (s.title.clone(), s.done, s.total, s.current.clone(), s.log.clone(), s.finished, s.errors, s.auto_close)
            };
            let mut close = finished && errors == 0 && auto_close;
            let pal = theme::pal(ctx);
            let (_, _w) = window(ctx, &id, &title, 520.0, |ui| {
                if finished {
                    ui.label(if errors > 0 { format!("Terminado: {done} de {total} procesado(s), {errors} error(es).") } else { format!("Terminado: {done} de {total} procesado(s).") });
                } else {
                    ui.label(format!("Procesando: {current}"));
                }
                let frac = if total > 0 { done as f32 / total as f32 } else { 0.0 };
                ui.add(egui::ProgressBar::new(frac).text(format!("{done} / {total}")).desired_width(ui.available_width()).corner_radius(0.0));
                theme::sunken_frame(ui, pal.window, |ui| {
                    egui::ScrollArea::vertical().max_height(180.0).stick_to_bottom(true).auto_shrink([false, true]).show(ui, |ui| {
                        ui.set_min_height(120.0);
                        for l in &log {
                            ui.label(RichText::new(l).size(12.0));
                        }
                    });
                });
                buttons_right(ui, |ui| {
                    if finished {
                        if ui.add(btn("Cerrar").default_btn()).clicked() || enter_pressed(ui) {
                            close = true;
                        }
                    } else if ui.add(btn("Cancelar")).clicked() {
                        h.lock().unwrap().cancel = true;
                    }
                });
            });
            if !finished {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            if close {
                if app.mode == Mode::Viewer {
                    let s = app.s.clone();
                    app.v.reload_current(&s);
                } else {
                    app.thumb_tex.clear();
                    app.thumb_pending.clear();
                    app.b.infos.clear();
                    app.refresh();
                }
            }
            !close
        }
    }
}

// ------------------------------------------------------------------ propiedades

fn properties_ui(app: &mut App, ctx: &egui::Context, id: &str, st: &mut PropsState) -> bool {
    let mut res = None;
    let title = if st.paths.len() == 1 { format!("Propiedades de «{}»", fileops::file_name(&st.paths[0])) } else { format!("Propiedades ({} elementos)", st.paths.len()) };
    let single_file = st.paths.len() == 1 && st.paths[0].is_file();
    let pal = theme::pal(ctx);
    let (_, w) = window(ctx, id, &title, 500.0, |ui| {
        let mut names = vec!["Archivo"];
        if single_file {
            names.push("Descripción");
        }
        if !st.image_rows.is_empty() {
            names.push("Imagen");
        }
        if !st.exif_rows.is_empty() {
            names.push("EXIF");
        }
        st.tab = st.tab.min(names.len() - 1);
        tabs(ui, &names, &mut st.tab);
        tab_body(ui, 300.0, |ui| match names[st.tab] {
            "Archivo" => {
                kv_grid(ui, "pf", &st.file_rows);
                if single_file {
                    ui.add_space(8.0);
                    ui.checkbox(&mut st.readonly, "Sólo lectura");
                }
            }
            "Descripción" => {
                ui.label("Descripción:");
                theme::sunken_frame(ui, pal.window, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut st.desc).desired_width(f32::INFINITY).desired_rows(8));
                });
            }
            "Imagen" => kv_grid(ui, "pi", &st.image_rows),
            _ => {
                theme::sunken_frame(ui, pal.window, |ui| {
                    egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                        egui::Grid::new("pe").num_columns(2).striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
                            for (k, v) in &st.exif_rows {
                                ui.label(k);
                                ui.add(egui::Label::new(v).wrap());
                                ui.end_row();
                            }
                        });
                    });
                });
            }
        });
        buttons_right(ui, |ui| {
            if ui.add(btn("Cancelar")).clicked() {
                res = Some(false);
            }
            if ui.add(btn("Aceptar").default_btn()).clicked() {
                res = Some(true);
            }
        });
    });
    if res == Some(true) && single_file {
        let p = st.paths[0].clone();
        if st.desc != st.desc_orig {
            if let Err(e) = fileops::set_description(&p, &st.desc) {
                app.error("Descripción", e);
            }
            app.b.descs = fileops::read_descriptions(&app.b.dir);
        }
        if st.readonly != st.readonly_orig {
            if let Ok(m) = std::fs::metadata(&p) {
                let mut perm = m.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perm.set_readonly(st.readonly);
                if let Err(e) = std::fs::set_permissions(&p, perm) {
                    app.error("Propiedades", e.to_string());
                }
            }
        }
    }
    res.is_none() && !w.closed
}

// ------------------------------------------------------------------ opciones

fn options_ui(app: &mut App, ctx: &egui::Context, id: &str, st: &mut OptionsState) -> bool {
    let mut res = None;
    let mut extra: Vec<Action> = vec![];
    let (_, w) = window(ctx, id, "Opciones", 560.0, |ui| {
        tabs(ui, &["General", "Apariencia", "Explorador", "Visor", "Presentación", "JPEG / MozJPEG"], &mut st.tab);
        let s = &mut st.s;
        let tab = st.tab;
        tab_body(ui, 380.0, |ui| match tab {
            0 => {
                group(ui, "Archivos", |ui| {
                    ui.checkbox(&mut s.use_trash, "Enviar a la papelera al eliminar (en vez de borrar)");
                    ui.checkbox(&mut s.confirm_delete, "Pedir confirmación antes de enviar a la papelera");
                    ui.checkbox(&mut s.exif_autorotate, "Girar automáticamente las fotos según la orientación EXIF");
                });
                group(ui, "Inicio", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Carpeta inicial:");
                        ui.add(egui::TextEdit::singleline(&mut s.startup_folder).desired_width(300.0).hint_text("(la última visitada)"));
                    });
                });
                group(ui, "Programas externos", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Editor de imágenes:");
                        let hint = fileops::default_editor().unwrap_or_else(|| "(ninguno)".into());
                        ui.add(egui::TextEdit::singleline(&mut s.external_editor).desired_width(260.0).hint_text(format!("automático: {hint}")));
                    });
                });
                group(ui, "Sistema", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let integ = if cfg!(windows) { "Integrar en Inicio / «Abrir con»" } else { "Integrar en el menú" };
                        if ui.add(btn(integ).min_w(150.0)).clicked() {
                            extra.push(Action::Integrate);
                        }
                        if ui.add(btn("Visor predeterminado").min_w(150.0)).clicked() {
                            extra.push(Action::SetDefault);
                        }
                        if ui.add(btn("Vaciar caché de miniaturas").min_w(150.0)).clicked() {
                            let n = crate::thumbs::clear_cache();
                            extra.push(Action::Refresh);
                            app.status = format!("Caché vaciada ({} liberados)", imaging::human_size(n));
                        }
                    });
                });
            }
            1 => {
                group(ui, "Estilo de la interfaz", |ui| {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut s.style, UiStyle::Win11, "Windows 11");
                        ui.radio_value(&mut s.style, UiStyle::Win10, "Windows 10");
                        ui.radio_value(&mut s.style, UiStyle::Classic, "Clásico (Windows 98)");
                    });
                });
                group(ui, "Colores", |ui| {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut s.theme, Theme::Light, "Claro");
                        ui.radio_value(&mut s.theme, Theme::Dark, "Oscuro");
                        ui.radio_value(&mut s.theme, Theme::System, "Seguir al sistema");
                    });
                });
                group(ui, "Paneles del explorador", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Vista previa:");
                        ui.radio_value(&mut s.preview_right, true, "a la derecha");
                        ui.radio_value(&mut s.preview_right, false, "a la izquierda, bajo el árbol");
                    });
                });
                group(ui, "Tamaño de la interfaz", |ui| {
                    ui.add(egui::Slider::new(&mut s.ui_scale, 0.8..=2.0).step_by(0.05).text("escala"));
                });
            }
            2 => {
                group(ui, "Vista", |ui| {
                    egui::Grid::new("ob").num_columns(2).show(ui, |ui| {
                        ui.label("Modo inicial:");
                        egui::ComboBox::from_id_salt("om").selected_text(match s.mode {
                            ViewMode::Thumbs => "Miniaturas",
                            ViewMode::Large => "Iconos grandes",
                            ViewMode::Small => "Iconos pequeños",
                            ViewMode::List => "Lista",
                            ViewMode::Details => "Detalles",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut s.mode, ViewMode::Thumbs, "Miniaturas");
                            ui.selectable_value(&mut s.mode, ViewMode::Large, "Iconos grandes");
                            ui.selectable_value(&mut s.mode, ViewMode::Small, "Iconos pequeños");
                            ui.selectable_value(&mut s.mode, ViewMode::List, "Lista");
                            ui.selectable_value(&mut s.mode, ViewMode::Details, "Detalles");
                        });
                        ui.end_row();
                        ui.label("Tamaño de miniaturas:");
                        ui.add(egui::Slider::new(&mut s.thumb_size, 48..=320).suffix(" px"));
                        ui.end_row();
                        ui.label("Ordenar:");
                        egui::ComboBox::from_id_salt("os").selected_text(match s.sort_key {
                            SortKey::Name => "por nombre",
                            SortKey::Ext => "por tipo",
                            SortKey::Size => "por tamaño",
                            SortKey::Date => "por fecha",
                            SortKey::Props => "por propiedades",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut s.sort_key, SortKey::Name, "por nombre");
                            ui.selectable_value(&mut s.sort_key, SortKey::Ext, "por tipo");
                            ui.selectable_value(&mut s.sort_key, SortKey::Size, "por tamaño");
                            ui.selectable_value(&mut s.sort_key, SortKey::Date, "por fecha");
                            ui.selectable_value(&mut s.sort_key, SortKey::Props, "por propiedades");
                        });
                        ui.end_row();
                    });
                });
                group(ui, "Miniaturas", |ui| {
                    ui.checkbox(&mut s.thumb_show_name, "Mostrar el nombre del archivo");
                    ui.checkbox(&mut s.thumb_show_info, "Mostrar dimensiones / tamaño");
                    ui.checkbox(&mut s.thumb_cache, "Guardar las miniaturas en caché (más rápido)");
                });
                group(ui, "Contenido", |ui| {
                    ui.checkbox(&mut s.show_folders, "Mostrar carpetas en la lista de archivos");
                    ui.checkbox(&mut s.show_hidden, "Mostrar archivos ocultos");
                });
            }
            3 => {
                group(ui, "Tamaño de la imagen", |ui| {
                    ui.radio_value(&mut s.fit, FitMode::Shrink, "Reducir las imágenes grandes para que quepan");
                    ui.radio_value(&mut s.fit, FitMode::Fit, "Ajustar todas a la ventana (ampliar las pequeñas)");
                    ui.radio_value(&mut s.fit, FitMode::None, "Tamaño real");
                    ui.checkbox(&mut s.zoom_lock, "Bloquear el zoom al cambiar de imagen");
                    ui.checkbox(&mut s.smooth, "Suavizar al reducir (alta calidad)");
                });
                group(ui, "Comportamiento", |ui| {
                    ui.checkbox(&mut s.viewer_fullscreen, "Abrir el visor a pantalla completa");
                    ui.checkbox(&mut s.wheel_zoom, "La rueda del ratón hace zoom (si no, cambia de imagen)");
                    ui.checkbox(&mut s.wrap, "Volver a la primera imagen al llegar al final");
                    ui.checkbox(&mut s.preload, "Precargar la imagen siguiente");
                    ui.checkbox(&mut s.fs_show_info, "Mostrar información en pantalla completa");
                });
                group(ui, "Color de fondo", |ui| {
                    ui.horizontal(|ui| {
                        ui.color_edit_button_srgb(&mut s.bg_color);
                        for (c, n) in [([0u8, 0, 0], "Negro"), ([128, 128, 128], "Gris"), ([255, 255, 255], "Blanco"), ([0x30, 0x30, 0x34], "Oscuro")] {
                            if ui.add(btn(n).min_w(55.0)).clicked() {
                                s.bg_color = c;
                            }
                        }
                    });
                });
            }
            4 => {
                group(ui, "Presentación", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Retardo entre imágenes:");
                        ui.add(egui::DragValue::new(&mut s.slide_delay).range(0.2..=600.0).speed(0.1).suffix(" s"));
                    });
                    ui.checkbox(&mut s.slide_loop, "Repetir (volver a empezar al terminar)");
                    ui.checkbox(&mut s.slide_random, "Orden aleatorio");
                    ui.checkbox(&mut s.slide_reverse, "Orden inverso");
                    ui.checkbox(&mut s.slide_fullscreen, "A pantalla completa");
                });
            }
            _ => {
                group(ui, "MozJPEG (formato recomendado)", |ui| {
                    let mut o = SaveOpts { quality: s.moz_quality, subsampling: s.moz_subsampling, keep_exif: s.moz_keep_exif, png_compress: s.png_compress };
                    format_options(ui, SaveFormat::MozJpeg, &mut o);
                    s.moz_quality = o.quality;
                    s.moz_subsampling = o.subsampling;
                    s.moz_keep_exif = o.keep_exif;
                });
                group(ui, "JPEG estándar", |ui| {
                    let mut o = SaveOpts { quality: s.jpeg_quality, subsampling: s.jpeg_subsampling, keep_exif: s.jpeg_keep_exif, png_compress: s.png_compress };
                    format_options(ui, SaveFormat::Jpeg, &mut o);
                    s.jpeg_quality = o.quality;
                    s.jpeg_subsampling = o.subsampling;
                    s.jpeg_keep_exif = o.keep_exif;
                });
                group(ui, "PNG", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Compresión:");
                        ui.add(egui::Slider::new(&mut s.png_compress, 0..=9));
                    });
                });
            }
        });
        buttons_right(ui, |ui| {
            if ui.add(btn("Aplicar")).clicked() {
                res = Some(1);
            }
            if ui.add(btn("Cancelar")).clicked() {
                res = Some(0);
            }
            if ui.add(btn("Aceptar").default_btn()).clicked() {
                res = Some(2);
            }
        });
    });
    app.actions.extend(extra);
    if matches!(res, Some(1) | Some(2)) {
        let keep_wall = (app.s.wallpaper_prev.clone(), app.s.wallpaper_prev_option.clone());
        let mut ns = st.s.clone();
        // conservar datos que pudieron cambiar mientras el diálogo estaba abierto
        ns.favorites = app.s.favorites.clone();
        ns.recent_folders = app.s.recent_folders.clone();
        ns.recent_copy_dirs = app.s.recent_copy_dirs.clone();
        ns.wallpaper_prev = keep_wall.0;
        ns.wallpaper_prev_option = keep_wall.1;
        ns.window_size = app.s.window_size;
        app.s = ns;
        app.actions.push(Action::ApplySettings);
    }
    !matches!(res, Some(0) | Some(2)) && !w.closed
}

// ------------------------------------------------------------------ abrir / guardar como

fn file_ui(app: &mut App, ctx: &egui::Context, id: &str, st: &mut FileDlg) -> bool {
    let mut res: Option<bool> = None;
    let pal = theme::pal(ctx);
    let title = if st.open_mode { "Abrir" } else { "Guardar como" };
    let (_, w) = window(ctx, id, title, 600.0, |ui| {
        ui.horizontal(|ui| {
            ui.label(if st.open_mode { "Buscar en:" } else { "Guardar en:" });
            let r = ui.add(egui::TextEdit::singleline(&mut st.dir_text).desired_width(400.0));
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let p = PathBuf::from(st.dir_text.trim());
                st.go(p);
            }
            if theme::tool_button(ui, Icon::Up, "Subir un nivel", st.dir.parent().is_some(), false).clicked() {
                if let Some(p) = st.dir.parent().map(|p| p.to_path_buf()) {
                    st.go(p);
                }
            }
            if theme::tool_button(ui, Icon::Home, "Carpeta personal", true, false).clicked() {
                if let Some(h) = dirs::home_dir() {
                    st.go(h);
                }
            }
            if theme::tool_button(ui, Icon::Image, "Imágenes", true, false).clicked() {
                if let Some(h) = dirs::picture_dir() {
                    st.go(h);
                }
            }
        });
        let mut go_to: Option<PathBuf> = None;
        let mut accept = false;
        theme::sunken_frame(ui, pal.window, |ui| {
            let mut sa = egui::ScrollArea::vertical().max_height(260.0).auto_shrink([false, false]);
            if st.scroll_top {
                sa = sa.vertical_scroll_offset(0.0);
                st.scroll_top = false;
            }
            sa.show(ui, |ui| {
                ui.set_min_height(250.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, (name, is_dir)) in st.entries.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 19.0), Sense::click());
                    let sel = st.sel == Some(i);
                    if sel {
                        ui.painter().rect_filled(r, 0.0, pal.sel);
                    }
                    theme::paint_icon(ui.painter(), Rect::from_min_size(r.min + egui::vec2(3.0, 1.5), egui::vec2(16.0, 16.0)), if *is_dir { Icon::Folder } else { Icon::Image }, pal.dark, true);
                    ui.painter().text(r.left_center() + egui::vec2(24.0, 0.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(13.0), if sel { pal.sel_text } else { pal.text });
                    if resp.clicked() {
                        st.sel = Some(i);
                        if !*is_dir {
                            st.name = name.clone();
                        }
                    }
                    if resp.double_clicked() {
                        if *is_dir {
                            go_to = Some(st.dir.join(name));
                        } else {
                            st.name = name.clone();
                            accept = true;
                        }
                    }
                }
            });
        });
        if let Some(p) = go_to {
            st.go(p);
        }
        ui.add_space(4.0);
        egui::Grid::new("fg").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label("Nombre:");
            let r = ui.add(egui::TextEdit::singleline(&mut st.name).desired_width(440.0));
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                accept = true;
            }
            ui.end_row();
            if !st.open_mode {
                ui.label("Tipo:");
                let old = st.fmt;
                if format_combo(ui, "ff", &mut st.fmt, 440.0) {
                    // cambiar la extensión del nombre
                    let stem = Path::new(&st.name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    st.name = format!("{stem}.{}", st.fmt.ext());
                    if (old == SaveFormat::MozJpeg) != (st.fmt == SaveFormat::MozJpeg) {
                        st.opts = format_defaults(st.fmt, &app.s);
                    }
                    st.estimate = None;
                    st.reload();
                }
                ui.end_row();
            }
        });
        if !st.open_mode && st.fmt.has_options() {
            group(ui, "Opciones del formato", |ui| {
                if format_options(ui, st.fmt, &mut st.opts) {
                    st.estimate = None;
                }
                ui.horizontal(|ui| {
                    if ui.add(btn("Estimar tamaño").min_w(110.0)).clicked() {
                        if let Some(c) = &app.v.cur {
                            st.estimate = Some(match imaging::encode(&c.image, st.fmt, &st.opts, c.exif.as_deref(), c.icc.as_deref()) {
                                Ok(d) => {
                                    let mut t = format!("Tamaño estimado: {}", imaging::human_size(d.len() as u64));
                                    if c.file_size > 0 {
                                        t.push_str(&format!("  (original: {})", imaging::human_size(c.file_size)));
                                    }
                                    t
                                }
                                Err(e) => e,
                            });
                        }
                    }
                    if let Some(e) = &st.estimate {
                        ui.label(e);
                    }
                });
            });
        }
        if let Some(p) = st.overwrite.clone() {
            ui.add_space(6.0);
            egui::Frame::new().fill(if pal.dark { Color32::from_rgb(0x50, 0x40, 0x10) } else { Color32::from_rgb(0xFF, 0xF4, 0xC0) }).inner_margin(6).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("«{}» ya existe. ¿Desea reemplazarlo?", fileops::file_name(&p)));
                    if ui.add(btn("Sí").min_w(50.0)).clicked() {
                        res = Some(true);
                    }
                    if ui.add(btn("No").min_w(50.0)).clicked() {
                        st.overwrite = None;
                    }
                });
            });
        }
        buttons_right(ui, |ui| {
            if ui.add(btn("Cancelar")).clicked() {
                res = Some(false);
            }
            if ui.add(btn(if st.open_mode { "Abrir" } else { "Guardar" }).default_btn()).clicked() {
                accept = true;
            }
        });
        if accept && res.is_none() {
            let name = st.name.trim().to_string();
            if !name.is_empty() {
                let p = if Path::new(&name).is_absolute() { PathBuf::from(&name) } else { st.dir.join(&name) };
                if p.is_dir() {
                    st.go(p);
                    st.name.clear();
                } else if st.open_mode {
                    if p.is_file() {
                        st.overwrite = Some(p);
                        res = Some(true);
                    }
                } else {
                    let p = if st.fmt.accepts_ext(&imaging::ext_lower(&p)) { p } else { PathBuf::from(format!("{}.{}", p.display(), st.fmt.ext())) };
                    if p.exists() {
                        st.overwrite = Some(p);
                    } else {
                        st.overwrite = Some(p);
                        res = Some(true);
                    }
                }
            }
        }
    });
    if res == Some(true) {
        if let Some(p) = st.overwrite.clone() {
            if st.open_mode {
                if let Some(d) = p.parent() {
                    if app.mode == Mode::Viewer && app.v.modified {
                        app.message("Abrir", "Guarde o descarte primero los cambios de la imagen actual.");
                        return false;
                    }
                    if app.mode == Mode::Viewer {
                        let c = ctx.clone();
                        app.close_viewer(&c);
                    }
                    app.navigate(&d.to_path_buf(), true);
                    app.b.select_only_path(&p);
                    crate::browser::open_images(app, Some(p.clone()), false);
                }
            } else {
                // recordar la calidad elegida
                match st.fmt {
                    SaveFormat::MozJpeg => {
                        app.s.moz_quality = st.opts.quality;
                        app.s.moz_subsampling = st.opts.subsampling;
                        app.s.moz_keep_exif = st.opts.keep_exif;
                    }
                    SaveFormat::Jpeg => {
                        app.s.jpeg_quality = st.opts.quality;
                        app.s.jpeg_subsampling = st.opts.subsampling;
                        app.s.jpeg_keep_exif = st.opts.keep_exif;
                    }
                    SaveFormat::Png => app.s.png_compress = st.opts.png_compress,
                    _ => {}
                }
                let o = st.opts.clone();
                save_current(app, &p, st.fmt, Some(o));
            }
        }
        return false;
    }
    res.is_none() && !w.closed
}

// ------------------------------------------------------------------ elegir carpeta

fn folder_ui(app: &mut App, ctx: &egui::Context, id: &str, st: &mut FolderPickState) -> bool {
    let mut res = None;
    let pal = theme::pal(ctx);
    let title = match &st.purpose {
        FolderPurpose::Goto => "Ir a carpeta".to_string(),
        FolderPurpose::CopyTo(p) => format!("Copiar {} elemento(s) a", p.len()),
        FolderPurpose::MoveTo(p) => format!("Mover {} elemento(s) a", p.len()),
        FolderPurpose::JobDest => "Carpeta de destino".to_string(),
        FolderPurpose::StartupFolder => "Carpeta inicial".to_string(),
    };
    let (_, w) = window(ctx, id, &title, 560.0, |ui| {
        ui.horizontal(|ui| {
            ui.label("Carpeta:");
            let r = ui.add(egui::TextEdit::singleline(&mut st.text).desired_width(400.0));
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let p = PathBuf::from(st.text.trim());
                if p.is_dir() {
                    st.go(p);
                }
            }
            if theme::tool_button(ui, Icon::Up, "Subir un nivel", st.dir.parent().is_some(), false).clicked() {
                if let Some(p) = st.dir.parent().map(|p| p.to_path_buf()) {
                    st.go(p);
                }
            }
            if theme::tool_button(ui, Icon::Home, "Carpeta personal", true, false).clicked() {
                if let Some(h) = dirs::home_dir() {
                    st.go(h);
                }
            }
        });
        ui.columns(2, |cols| {
            cols[0].label("Subcarpetas:");
            let mut go: Option<PathBuf> = None;
            theme::sunken_frame(&mut cols[0], pal.window, |ui| {
                egui::ScrollArea::vertical().id_salt("subs").max_height(240.0).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_min_height(230.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for p in &st.subdirs {
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 19.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r, 0.0, pal.sel.gamma_multiply(0.25));
                        }
                        theme::paint_icon(ui.painter(), Rect::from_min_size(r.min + egui::vec2(3.0, 1.5), egui::vec2(16.0, 16.0)), Icon::Folder, pal.dark, true);
                        ui.painter().text(r.left_center() + egui::vec2(24.0, 0.0), egui::Align2::LEFT_CENTER, fileops::file_name(p), egui::FontId::proportional(13.0), pal.text);
                        if resp.clicked() {
                            go = Some(p.clone());
                        }
                    }
                });
            });
            if let Some(p) = go {
                st.go(p);
            }
            cols[1].label("Recientes:");
            let mut go2: Option<PathBuf> = None;
            theme::sunken_frame(&mut cols[1], pal.window, |ui| {
                egui::ScrollArea::vertical().id_salt("rec").max_height(240.0).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_min_height(230.0);
                    for r in &st.recent {
                        if ui.add(egui::Label::new(r).truncate().sense(Sense::click())).on_hover_text(r).clicked() {
                            go2 = Some(PathBuf::from(r));
                        }
                    }
                });
            });
            if let Some(p) = go2 {
                st.go(p);
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if let Some(n) = &mut st.new_name {
                ui.label("Nombre:");
                ui.add(egui::TextEdit::singleline(n).desired_width(200.0));
                if ui.add(btn("Crear").min_w(60.0)).clicked() {
                    let p = st.dir.join(n.trim());
                    match std::fs::create_dir(&p) {
                        Ok(()) => {
                            st.new_name = None;
                            st.go(p);
                        }
                        Err(e) => app.error("Nueva carpeta", e.to_string()),
                    }
                }
            } else if ui.add(btn("Nueva carpeta").min_w(100.0)).clicked() {
                st.new_name = Some("Nueva carpeta".into());
            }
        });
        buttons_right(ui, |ui| {
            if ui.add(btn("Cancelar")).clicked() {
                res = Some(false);
            }
            if ui.add(btn("Aceptar").default_btn()).clicked() {
                res = Some(true);
            }
        });
    });
    if res == Some(true) {
        let dest = PathBuf::from(st.text.trim());
        if !dest.is_dir() {
            app.error("Carpeta", format!("La carpeta «{}» no existe.", dest.display()));
            return true;
        }
        match &st.purpose {
            FolderPurpose::Goto => app.actions.push(Action::Navigate(dest)),
            FolderPurpose::CopyTo(p) => app.copy_move(p.clone(), dest, false),
            FolderPurpose::MoveTo(p) => app.copy_move(p.clone(), dest, true),
            FolderPurpose::JobDest => {
                let d = dest.to_string_lossy().to_string();
                match app.dialogs.last_mut() {
                    Some(Dialog::Convert(c)) => {
                        c.dest = d;
                        c.dest_mode = DestMode::Other;
                    }
                    Some(Dialog::BatchResize(b)) => {
                        b.dest = d;
                        b.out = ResizeOut::Folder;
                    }
                    _ => {}
                }
            }
            FolderPurpose::StartupFolder => {
                if let Some(Dialog::Options(o)) = app.dialogs.last_mut() {
                    o.s.startup_folder = dest.to_string_lossy().to_string();
                }
            }
        }
        return false;
    }
    res.is_none() && !w.closed
}

// ------------------------------------------------------------------ redimensionar (visor)

fn resize_ui(app: &mut App, ctx: &egui::Context, id: &str, st: &mut ResizeState) -> bool {
    let mut res = None;
    let (_, w) = window(ctx, id, "Redimensionar imagen", 380.0, |ui| {
        ui.label(format!("Tamaño actual: {} x {} píxeles", st.ow, st.oh));
        group(ui, "Nuevo tamaño", |ui| {
            egui::Grid::new("rs").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("Porcentaje:");
                if ui.add(egui::DragValue::new(&mut st.pct).range(1.0..=1000.0).speed(0.5).suffix(" %")).changed() {
                    st.w = ((st.ow as f32 * st.pct / 100.0).round() as u32).max(1);
                    st.h = ((st.oh as f32 * st.pct / 100.0).round() as u32).max(1);
                }
                ui.end_row();
                ui.label("Ancho:");
                if ui.add(egui::DragValue::new(&mut st.w).range(1..=65_000).suffix(" px")).changed() && st.keep {
                    st.h = ((st.w as f32 * st.oh as f32 / st.ow as f32).round() as u32).max(1);
                    st.pct = st.w as f32 * 100.0 / st.ow as f32;
                }
                ui.end_row();
                ui.label("Alto:");
                if ui.add(egui::DragValue::new(&mut st.h).range(1..=65_000).suffix(" px")).changed() && st.keep {
                    st.w = ((st.h as f32 * st.ow as f32 / st.oh as f32).round() as u32).max(1);
                    st.pct = st.h as f32 * 100.0 / st.oh as f32;
                }
                ui.end_row();
            });
            ui.checkbox(&mut st.keep, "Mantener la proporción");
        });
        ui.horizontal(|ui| {
            ui.label("Método:");
            egui::ComboBox::from_id_salt("rf").selected_text(st.filter.label()).show_ui(ui, |ui| {
                for f in [Resample::Lanczos, Resample::Bicubic, Resample::Bilinear, Resample::Nearest] {
                    ui.selectable_value(&mut st.filter, f, f.label());
                }
            });
        });
        buttons_right(ui, |ui| {
            if ui.add(btn("Cancelar")).clicked() {
                res = Some(false);
            }
            if ui.add(btn("Aceptar").default_btn()).clicked() || enter_pressed(ui) {
                res = Some(true);
            }
        });
    });
    if res == Some(true) {
        if let Some(c) = &app.v.cur {
            let img = edit::resize(&c.image, st.w, st.h, st.filter);
            app.v.replace_image(img, false);
        }
    }
    res.is_none() && !w.closed
}

// ------------------------------------------------------------------ ajustes de color

fn adjust_ui(app: &mut App, ctx: &egui::Context, id: &str, st: &mut AdjustState) -> bool {
    let mut res = None;
    if st.a != st.last {
        let img = edit::apply_adjust(&st.small, &st.a);
        let rgba = img.to_rgba8();
        let ci = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
        st.tex = Some(ctx.load_texture("adjust-prev", ci, egui::TextureOptions::LINEAR));
        if st.orig_tex.is_none() {
            let o = st.small.to_rgba8();
            let ci = egui::ColorImage::from_rgba_unmultiplied([o.width() as usize, o.height() as usize], o.as_raw());
            st.orig_tex = Some(ctx.load_texture("adjust-orig", ci, egui::TextureOptions::LINEAR));
        }
        st.last = st.a;
    }
    let pal = theme::pal(ctx);
    let (_, w) = window(ctx, id, "Ajustes de color", 860.0, |ui| {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                let a = &mut st.a;
                let sl = |ui: &mut egui::Ui, v: &mut f32, r: std::ops::RangeInclusive<f32>, t: &str| {
                    ui.label(t);
                    ui.add(egui::Slider::new(v, r).step_by(1.0));
                };
                sl(ui, &mut a.brightness, -100.0..=100.0, "Brillo");
                sl(ui, &mut a.contrast, -100.0..=100.0, "Contraste");
                ui.label("Gamma");
                ui.add(egui::Slider::new(&mut a.gamma, 0.2..=4.0).step_by(0.01).logarithmic(true));
                sl(ui, &mut a.saturation, -100.0..=100.0, "Saturación");
                sl(ui, &mut a.sharpness, -100.0..=100.0, "Nitidez (negativo = desenfocar)");
                ui.add_space(4.0);
                ui.label(RichText::new("Balance de color").strong());
                sl(ui, &mut a.r, -100.0..=100.0, "Rojo");
                sl(ui, &mut a.g, -100.0..=100.0, "Verde");
                sl(ui, &mut a.b, -100.0..=100.0, "Azul");
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(btn("Restablecer")).clicked() {
                        *a = Adjust::default();
                    }
                    ui.checkbox(&mut st.show_orig, "Ver original");
                });
            });
            theme::sunken_frame(ui, if pal.dark { Color32::from_gray(20) } else { Color32::from_gray(90) }, |ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(520.0, 400.0), Sense::hover());
                let t = if st.show_orig { st.orig_tex.as_ref() } else { st.tex.as_ref() };
                if let Some(t) = t {
                    let ts = t.size_vec2();
                    let sc = (r.width() / ts.x).min(r.height() / ts.y).min(1.0);
                    ui.painter().image(t.id(), Rect::from_center_size(r.center(), ts * sc), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
            });
        });
        buttons_right(ui, |ui| {
            if ui.add(btn("Cancelar")).clicked() {
                res = Some(false);
            }
            if ui.add(btn("Aceptar").default_btn()).clicked() || enter_pressed(ui) {
                res = Some(true);
            }
        });
    });
    if res == Some(true) && !st.a.is_identity() {
        if let Some(c) = &app.v.cur {
            let img = edit::apply_adjust(&c.image, &st.a);
            app.v.replace_image(img, false);
        }
    }
    res.is_none() && !w.closed
}

// ------------------------------------------------------------------ convertir

fn convert_ui(app: &mut App, ctx: &egui::Context, id: &str, st: &mut ConvertState) -> bool {
    let mut res = None;
    let mut browse = false;
    let (_, w) = window(ctx, id, "Convertir formato", 520.0, |ui| {
        ui.label(format!("{} imagen(es) seleccionada(s).", st.paths.len()));
        group(ui, "Formato de destino", |ui| {
            let old = st.fmt;
            if format_combo(ui, "cf", &mut st.fmt, 440.0) && ((old == SaveFormat::MozJpeg) != (st.fmt == SaveFormat::MozJpeg)) {
                st.opts = format_defaults(st.fmt, &app.s);
            }
            ui.add_space(4.0);
            format_options(ui, st.fmt, &mut st.opts);
        });
        group(ui, "Destino", |ui| {
            ui.radio_value(&mut st.dest_mode, DestMode::Same, "En la misma carpeta que el original");
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.dest_mode, DestMode::Other, "En otra carpeta:");
                ui.add_enabled(st.dest_mode == DestMode::Other, egui::TextEdit::singleline(&mut st.dest).desired_width(250.0));
                if ui.add(btn("Examinar...").min_w(80.0)).clicked() {
                    browse = true;
                }
            });
        });
        group(ui, "Si el archivo de destino ya existe", |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.conflict, Conflict::Rename, "Renombrar");
                ui.radio_value(&mut st.conflict, Conflict::Replace, "Sustituir");
                ui.radio_value(&mut st.conflict, Conflict::Skip, "Omitir");
            });
        });
        ui.add_space(4.0);
        ui.checkbox(&mut st.delete_orig, "Enviar los originales a la papelera tras convertir");
        buttons_right(ui, |ui| {
            if ui.add(btn("Cancelar")).clicked() {
                res = Some(false);
            }
            if ui.add(btn("Convertir").default_btn()).clicked() {
                res = Some(true);
            }
        });
    });
    if browse {
        let start = PathBuf::from(st.dest.trim());
        let start = if start.is_dir() { start } else { app.b.dir.clone() };
        app.dialogs.push(Dialog::folder_pick(FolderPurpose::JobDest, &start, &app.s));
    }
    if res == Some(true) {
        let s2 = ConvertState {
            paths: st.paths.clone(),
            fmt: st.fmt,
            opts: st.opts.clone(),
            dest_mode: st.dest_mode,
            dest: st.dest.clone(),
            conflict: st.conflict,
            delete_orig: st.delete_orig,
        };
        let auto = app.s.exif_autorotate;
        start_convert_job(app, s2, auto);
        return false;
    }
    res.is_none() && !w.closed
}

// ------------------------------------------------------------------ redimensionar por lotes

fn batch_resize_ui(app: &mut App, ctx: &egui::Context, id: &str, st: &mut BatchResizeState) -> bool {
    let mut res = None;
    let mut browse = false;
    let (_, w) = window(ctx, id, "Redimensionar imágenes", 520.0, |ui| {
        ui.label(format!("{} imagen(es) seleccionada(s).", st.paths.len()));
        group(ui, "Tamaño", |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.mode, ResizeMode::Percent, "Porcentaje:");
                ui.add_enabled(st.mode == ResizeMode::Percent, egui::DragValue::new(&mut st.pct).range(1.0..=1000.0).suffix(" %"));
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.mode, ResizeMode::Fit, "Ajustar dentro de");
                ui.radio_value(&mut st.mode, ResizeMode::Exact, "Tamaño exacto");
            });
            ui.add_enabled_ui(st.mode != ResizeMode::Percent, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Ancho:");
                    ui.add(egui::DragValue::new(&mut st.w).range(1..=65_000).suffix(" px"));
                    ui.label("Alto:");
                    ui.add(egui::DragValue::new(&mut st.h).range(1..=65_000).suffix(" px"));
                });
            });
            ui.checkbox(&mut st.only_shrink, "Sólo reducir (no ampliar las imágenes pequeñas)");
            ui.horizontal(|ui| {
                ui.label("Método:");
                egui::ComboBox::from_id_salt("brf").selected_text(st.filter.label()).show_ui(ui, |ui| {
                    for f in [Resample::Lanczos, Resample::Bicubic, Resample::Bilinear, Resample::Nearest] {
                        ui.selectable_value(&mut st.filter, f, f.label());
                    }
                });
            });
        });
        group(ui, "Salida", |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.out, ResizeOut::Suffix, "Copias con el sufijo");
                ui.add_enabled(st.out == ResizeOut::Suffix, egui::TextEdit::singleline(&mut st.suffix).desired_width(80.0));
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.out, ResizeOut::Folder, "En la carpeta:");
                ui.add_enabled(st.out == ResizeOut::Folder, egui::TextEdit::singleline(&mut st.dest).desired_width(230.0));
                if ui.add(btn("Examinar...").min_w(80.0)).clicked() {
                    browse = true;
                }
            });
            ui.radio_value(&mut st.out, ResizeOut::Overwrite, "Sobrescribir los originales");
            ui.horizontal(|ui| {
                ui.checkbox(&mut st.moz, "Guardar como JPEG MozJPEG, calidad");
                ui.add_enabled(st.moz, egui::Slider::new(&mut st.quality, 1..=100));
            });
        });
        buttons_right(ui, |ui| {
            if ui.add(btn("Cancelar")).clicked() {
                res = Some(false);
            }
            if ui.add(btn("Aceptar").default_btn()).clicked() {
                res = Some(true);
            }
        });
    });
    if browse {
        let start = PathBuf::from(st.dest.trim());
        let start = if start.is_dir() { start } else { app.b.dir.clone() };
        app.dialogs.push(Dialog::folder_pick(FolderPurpose::JobDest, &start, &app.s));
    }
    if res == Some(true) {
        if st.out == ResizeOut::Overwrite {
            let s2 = std::mem::replace(st, BatchResizeState::new(vec![]));
            let auto = app.s.exif_autorotate;
            start_resize_job(app, s2, auto);
            return false;
        }
        let s2 = BatchResizeState {
            paths: st.paths.clone(),
            mode: st.mode,
            pct: st.pct,
            w: st.w,
            h: st.h,
            only_shrink: st.only_shrink,
            filter: st.filter,
            out: st.out,
            suffix: st.suffix.clone(),
            dest: st.dest.clone(),
            moz: st.moz,
            quality: st.quality,
        };
        let auto = app.s.exif_autorotate;
        start_resize_job(app, s2, auto);
        return false;
    }
    res.is_none() && !w.closed
}

// ------------------------------------------------------------------ renombrar en serie

fn rename_series_ui(app: &mut App, ctx: &egui::Context, id: &str, st: &mut RenameSeriesState) -> bool {
    let mut res = None;
    let pal = theme::pal(ctx);
    let names = st.new_names();
    let bad = names.iter().filter(|n| !n.problem.is_empty()).count();
    let changed = names.iter().zip(st.paths.iter()).filter(|(n, p)| n.name != fileops::file_name(p)).count();
    let title = format!("Renombrar {} archivos", st.paths.len());
    let (_, w) = window(ctx, id, &title, 640.0, |ui| {
        let mut insert: Option<&str> = None;
        egui::Grid::new("rsg").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label("Nombre:");
            let te = ui.add(egui::TextEdit::singleline(&mut st.template).desired_width(330.0).hint_text("p. ej.  Vacaciones ###"));
            if st.paths.len() > 1 && !ui.memory(|m| m.focused().is_some()) {
                te.request_focus();
            }
            ui.end_row();
            ui.label("");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (t, tip) in [
                    ("*", "Nombre original"),
                    ("###", "Contador (tantas cifras como #)"),
                    ("[N1-3]", "Caracteres 1 a 3 del nombre original"),
                    ("[F]", "Fecha de modificación (AAAA-MM-DD)"),
                    ("[X]", "Fecha de la foto según EXIF"),
                    ("[H]", "Hora de modificación (HH-MM-SS)"),
                    ("[R]", "Resolución (ancho x alto)"),
                    ("[P]", "Nombre de la carpeta"),
                ] {
                    if ui.add(egui::Button::new(RichText::new(t).monospace()).small()).on_hover_text(tip).clicked() {
                        insert = Some(t);
                    }
                }
            });
            ui.end_row();
            ui.label("Extensión:");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut st.ext_template).desired_width(80.0));
                ui.colored_label(pal.gray_text, "* = la original");
                ui.checkbox(&mut st.lower_ext, "en minúsculas");
            });
            ui.end_row();
            ui.label("Contador:");
            ui.horizontal(|ui| {
                ui.label("empezar en");
                ui.add(egui::DragValue::new(&mut st.start).range(0..=9_999_999));
                ui.label("incremento");
                ui.add(egui::DragValue::new(&mut st.step).range(1..=1000));
            });
            ui.end_row();
            ui.label("Buscar:");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut st.find).desired_width(140.0));
                ui.label("reemplazar por");
                ui.add(egui::TextEdit::singleline(&mut st.replace).desired_width(140.0));
                ui.checkbox(&mut st.match_case, "Aa");
            });
            ui.end_row();
            ui.label("Mayúsculas:");
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.case, NameCase::Keep, "sin cambios");
                ui.radio_value(&mut st.case, NameCase::Lower, "minúsculas");
                ui.radio_value(&mut st.case, NameCase::Upper, "MAYÚSCULAS");
                ui.radio_value(&mut st.case, NameCase::Title, "Tipo Título");
            });
            ui.end_row();
        });
        if let Some(t) = insert {
            st.template.push_str(t);
        }
        ui.colored_label(
            pal.gray_text,
            "*  nombre original     #  contador (### → 001)     ?  conserva esa letra del original\n[N2-5]  letras 2 a 5     [N-4]  últimas 4     [F] fecha    [X] fecha EXIF    [R] resolución",
        );
        ui.add_space(4.0);
        theme::sunken_frame(ui, pal.window, |ui| {
            egui::ScrollArea::vertical().max_height(240.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("rsp").num_columns(3).spacing([10.0, 3.0]).striped(true).show(ui, |ui| {
                    ui.label(RichText::new("Nombre actual").strong());
                    ui.label("");
                    ui.label(RichText::new("Nombre nuevo").strong());
                    ui.end_row();
                    for (p, n) in st.paths.iter().zip(names.iter()) {
                        ui.label(fileops::file_name(p));
                        ui.label("→");
                        if n.problem.is_empty() {
                            ui.label(&n.name);
                        } else {
                            ui.colored_label(Color32::from_rgb(0xD0, 0x30, 0x30), format!("{}   ({})", n.name, n.problem));
                        }
                        ui.end_row();
                    }
                });
            });
        });
        ui.horizontal(|ui| {
            if bad > 0 {
                ui.colored_label(Color32::from_rgb(0xD0, 0x30, 0x30), format!("{bad} nombre(s) no válido(s)"));
            } else {
                ui.colored_label(pal.gray_text, format!("Cambiarán {changed} de {} nombres", st.paths.len()));
            }
        });
        buttons_right(ui, |ui| {
            if ui.add(btn("Cancelar")).clicked() {
                res = Some(false);
            }
            let ok = bad == 0 && changed > 0;
            if ui.add(btn("Renombrar").default_btn().enabled(ok)).clicked() || (ok && enter_pressed(ui)) {
                res = Some(true);
            }
        });
    });
    if res == Some(true) {
        let names: Vec<String> = names.into_iter().map(|n| n.name).collect();
        let dir = st.paths[0].parent().unwrap_or(Path::new(".")).to_path_buf();
        // dos fases para permitir permutaciones de nombres
        let mut temps = vec![];
        let mut descs = fileops::read_descriptions(&dir);
        for (i, p) in st.paths.iter().enumerate() {
            if fileops::file_name(p) == names[i] {
                continue;
            }
            let tmp = p.with_file_name(format!(".rv-ren-{}-{i}", std::process::id()));
            if let Err(e) = std::fs::rename(p, &tmp) {
                app.error("Renombrar por lotes", format!("{}: {e}", fileops::file_name(p)));
                for (orig, t) in temps.iter() {
                    let _ = std::fs::rename(t, orig);
                }
                return true;
            }
            temps.push((p.clone(), tmp));
        }
        let mut errors = vec![];
        for (orig, tmp) in temps.iter() {
            let i = st.paths.iter().position(|q| q == orig).unwrap_or(0);
            let n = &names[i];
            let target = orig.parent().unwrap_or(&dir).join(n);
            if let Err(e) = std::fs::rename(tmp, &target) {
                let _ = std::fs::rename(tmp, orig);
                errors.push(format!("{}: {e}", fileops::file_name(orig)));
            } else {
                if let Some(d) = descs.remove(&fileops::file_name(orig)) {
                    descs.insert(n.clone(), d);
                }
                app.invalidate_thumbs(orig);
            }
        }
        let _ = fileops::write_descriptions(&dir, &descs);
        app.refresh();
        if !errors.is_empty() {
            app.error("Renombrar por lotes", errors.join("\n"));
        } else {
            app.status = format!("{} archivo(s) renombrado(s)", temps.len());
        }
        return false;
    }
    res.is_none() && !w.closed
}

// ------------------------------------------------------------------ imprimir

fn page_px(st: &PrintState) -> (u32, u32) {
    // 150 ppp
    let (w, h) = match st.paper {
        Paper::A4 => (1240u32, 1754u32),
        Paper::Letter => (1275, 1650),
    };
    if st.landscape {
        (h, w)
    } else {
        (w, h)
    }
}

fn compose_page(st: &PrintState, img: &DynamicImage) -> image::RgbImage {
    let (pw, ph) = page_px(st);
    let mut page = image::RgbImage::from_pixel(pw, ph, image::Rgb([255, 255, 255]));
    let margin = (st.margin_mm / 25.4 * 150.0) as u32;
    let (aw, ah) = (pw.saturating_sub(2 * margin).max(1), ph.saturating_sub(2 * margin).max(1));
    let (iw, ih) = img.dimensions();
    let (tw, th) = match st.fit {
        PrintFit::Fit => {
            let sc = (aw as f32 / iw as f32).min(ah as f32 / ih as f32);
            ((iw as f32 * sc) as u32, (ih as f32 * sc) as u32)
        }
        PrintFit::Actual => {
            // 96 ppp como en pantalla
            let sc = 150.0 / 96.0;
            ((iw as f32 * sc) as u32, (ih as f32 * sc) as u32)
        }
        PrintFit::Scale => {
            let sc = 150.0 / 96.0 * st.scale / 100.0;
            ((iw as f32 * sc) as u32, (ih as f32 * sc) as u32)
        }
    };
    let (tw, th) = (tw.clamp(1, aw), th.clamp(1, ah));
    let scaled = img.resize(tw, th, image::imageops::FilterType::Lanczos3).to_rgb8();
    let x = margin + (aw - scaled.width()) / 2;
    let y = margin + (ah - scaled.height()) / 2;
    image::imageops::overlay(&mut page, &scaled, x as i64, y as i64);
    page
}

fn print_ui(app: &mut App, ctx: &egui::Context, id: &str, st: &mut PrintState) -> bool {
    let mut res = None;
    let pal = theme::pal(ctx);
    let npages = if st.img.is_some() { 1 } else { st.paths.len() };
    st.page = st.page.min(npages.saturating_sub(1));
    // vista previa (se regenera al cambiar opciones)
    let key = (st.page, st.landscape as u32 * 10 + st.fit as u32 + (st.paper == Paper::Letter) as u32 * 100 + (st.scale as u32) * 1000, (st.margin_mm * 10.0) as u32);
    let need = st.preview.as_ref().map(|(p, _, k)| *p != st.page || *k != (key.1, key.2)).unwrap_or(true);
    if need {
        let img = if let Some(i) = &st.img { Some(i.clone()) } else { st.paths.get(st.page).and_then(|p| imaging::load_image(p, app.s.exif_autorotate).ok()).map(|l| l.image) };
        if let Some(img) = img {
            let small = if img.width() > 900 || img.height() > 900 { img.thumbnail(900, 900) } else { img };
            let page = compose_page(st, &small);
            let page = DynamicImage::ImageRgb8(page).thumbnail(420, 420).to_rgba8();
            let ci = egui::ColorImage::from_rgba_unmultiplied([page.width() as usize, page.height() as usize], page.as_raw());
            st.preview = Some((st.page, ctx.load_texture("print-prev", ci, egui::TextureOptions::LINEAR), (key.1, key.2)));
        }
    }
    let (_, w) = window(ctx, id, "Imprimir", 760.0, |ui| {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                group(ui, "Impresora", |ui| {
                    if st.printers.is_empty() {
                        ui.label(if cfg!(windows) { "Se usará el asistente de impresión de Windows." } else { "Impresora predeterminada del sistema" });
                    } else {
                        egui::ComboBox::from_id_salt("pr").width(260.0).selected_text(st.printers.get(st.printer).cloned().unwrap_or_default()).show_ui(ui, |ui| {
                            for (i, p) in st.printers.iter().enumerate() {
                                ui.selectable_value(&mut st.printer, i, p);
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.label("Copias:");
                        ui.add(egui::DragValue::new(&mut st.copies).range(1..=99));
                    });
                });
                group(ui, "Papel", |ui| {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut st.paper, Paper::A4, "A4");
                        ui.radio_value(&mut st.paper, Paper::Letter, "Carta");
                    });
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut st.landscape, false, "Vertical");
                        ui.radio_value(&mut st.landscape, true, "Horizontal");
                    });
                    ui.horizontal(|ui| {
                        ui.label("Márgenes:");
                        ui.add(egui::DragValue::new(&mut st.margin_mm).range(0.0..=50.0).suffix(" mm"));
                    });
                });
                group(ui, "Tamaño de la imagen", |ui| {
                    ui.radio_value(&mut st.fit, PrintFit::Fit, "Ajustar a la página");
                    ui.radio_value(&mut st.fit, PrintFit::Actual, "Tamaño real (96 ppp)");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut st.fit, PrintFit::Scale, "Escala:");
                        ui.add_enabled(st.fit == PrintFit::Scale, egui::DragValue::new(&mut st.scale).range(5.0..=1000.0).suffix(" %"));
                    });
                });
            });
            ui.vertical(|ui| {
                theme::sunken_frame(ui, Color32::from_gray(if pal.dark { 40 } else { 128 }), |ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(430.0, 430.0), Sense::hover());
                    if let Some((_, t, _)) = &st.preview {
                        let ts = t.size_vec2();
                        let pr = Rect::from_center_size(r.center(), ts);
                        ui.painter().rect_filled(pr.translate(egui::vec2(3.0, 3.0)), 0.0, Color32::from_black_alpha(120));
                        ui.painter().image(t.id(), pr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                });
                if npages > 1 {
                    ui.horizontal(|ui| {
                        if ui.add(btn("◀").min_w(30.0).enabled(st.page > 0)).clicked() {
                            st.page -= 1;
                        }
                        ui.label(format!("Página {} de {npages}", st.page + 1));
                        if ui.add(btn("▶").min_w(30.0).enabled(st.page + 1 < npages)).clicked() {
                            st.page += 1;
                        }
                    });
                }
            });
        });
        buttons_right(ui, |ui| {
            if ui.add(btn("Cancelar")).clicked() {
                res = Some(0);
            }
            if ui.add(btn("Guardar página...").min_w(110.0)).on_hover_text("Guarda la página compuesta como imagen PNG").clicked() {
                res = Some(2);
            }
            if ui.add(btn("Imprimir").default_btn()).clicked() {
                res = Some(1);
            }
        });
    });
    match res {
        Some(1) | Some(2) => {
            let printer = st.printers.get(st.printer).cloned().unwrap_or_default();
            let mut errs = vec![];
            let mut saved = vec![];
            for k in 0..npages {
                let img = if let Some(i) = &st.img { Some(i.clone()) } else { st.paths.get(k).and_then(|p| imaging::load_image(p, app.s.exif_autorotate).ok()).map(|l| l.image) };
                let Some(img) = img else {
                    errs.push(format!("No se pudo leer la imagen {}", k + 1));
                    continue;
                };
                let page = compose_page(st, &img);
                let name = format!("retrovisor-pagina-{}-{}.png", std::process::id(), k + 1);
                let target = if res == Some(2) {
                    let base = st.paths.get(k).and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| app.b.dir.clone());
                    imaging::unique_path(&base.join(format!("Página impresa {}.png", k + 1)))
                } else {
                    std::env::temp_dir().join(name)
                };
                if let Err(e) = page.save(&target) {
                    errs.push(e.to_string());
                    continue;
                }
                if res == Some(1) {
                    if let Err(e) = fileops::print_file(&target, &printer, st.copies, st.landscape) {
                        errs.push(e);
                        break;
                    }
                } else {
                    saved.push(target);
                }
            }
            if !errs.is_empty() {
                app.error("Imprimir", errs.join("\n"));
            } else if res == Some(2) {
                app.message("Imprimir", format!("Se guardaron {} página(s):\n{}", saved.len(), saved.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n")));
            } else {
                app.status = format!("{npages} página(s) enviada(s) a la impresora.");
            }
            false
        }
        Some(_) => false,
        None => !w.closed,
    }
}

// ------------------------------------------------------------------ listas de atajos

pub const SHORTCUTS_BROWSER: &[(&str, &str)] = &[
    ("Intro", "Abrir / ver la imagen"),
    ("Ctrl+O", "Abrir archivo"),
    ("Ctrl+N", "Nueva carpeta"),
    ("Ctrl+P", "Imprimir"),
    ("Alt+Intro", "Propiedades"),
    ("Ctrl+Q", "Salir"),
    ("Ctrl+X / C / V", "Cortar / copiar / pegar"),
    ("Supr", "Eliminar (papelera)"),
    ("Mayús+Supr", "Eliminar definitivamente"),
    ("F2", "Renombrar (con varios seleccionados: por lotes, con * y ###)"),
    ("Ctrl+Mayús+R", "Renombrar por lotes"),
    ("Ctrl+Mayús+M", "Copiar a carpeta"),
    ("Ctrl+M", "Mover a carpeta"),
    ("Ctrl+A", "Seleccionar todo"),
    ("Ctrl+Mayús+A", "Seleccionar sólo imágenes"),
    ("Ctrl+I", "Invertir selección"),
    ("Ctrl+Mayús+E", "Descripción"),
    ("F9 / F8", "Árbol de carpetas / vista previa"),
    ("Ctrl+1 … 5", "Miniaturas, iconos, lista, detalles"),
    ("F5", "Actualizar"),
    ("Ctrl+Mayús+D", "Modo oscuro"),
    ("F11", "Pantalla completa"),
    ("Alt+Izq. / Der.", "Atrás / adelante"),
    ("Retroceso, Alt+Arriba", "Carpeta superior"),
    ("Alt+Inicio", "Carpeta personal"),
    ("Ctrl+G, Ctrl+L", "Ir a carpeta"),
    ("Ctrl+S", "Presentación"),
    ("Ctrl+D", "Añadir a favoritos"),
    ("Ctrl+F", "Convertir formato"),
    ("Ctrl+J", "Rotar a la derecha (sin pérdida)"),
    ("Ctrl+Mayús+J", "Rotar a la izquierda (sin pérdida)"),
    ("Ctrl+R", "Rotar / voltear"),
    ("Ctrl+Mayús+P", "Vista previa a la derecha / izquierda"),
    ("Ctrl+[ / Ctrl+]", "Rotar sin pérdida izq. / der."),
    ("Ctrl+Mayús+Z", "Redimensionar"),
    ("Ctrl+E", "Editar con programa externo"),
    ("Ctrl+Mayús+O", "Abrir con la aplicación predeterminada"),
    ("Alt+O", "Opciones"),
    ("F1", "Esta ayuda"),
];

pub const SHORTCUTS_VIEWER: &[(&str, &str)] = &[
    ("Intro", "Volver al explorador"),
    ("Esc", "Salir de pantalla completa / volver"),
    ("Re Pág, Retroceso", "Imagen anterior"),
    ("Av Pág, Espacio", "Imagen siguiente"),
    ("Inicio / Fin", "Primera / última imagen"),
    ("Flechas", "Cambiar de imagen o desplazar"),
    ("Rueda", "Imagen anterior / siguiente"),
    ("Ctrl+rueda", "Zoom"),
    ("+ / -", "Acercar / alejar"),
    ("*", "Ajustar a la ventana"),
    ("/", "Tamaño real"),
    ("Ctrl+L", "Bloquear zoom"),
    ("F, F11, doble clic", "Pantalla completa"),
    ("S", "Presentación automática"),
    ("[ / ]", "Rotar izquierda / derecha"),
    ("Ctrl+H", "Voltear horizontalmente"),
    ("Ctrl+Mayús+V", "Voltear verticalmente"),
    ("Mayús+arrastrar", "Seleccionar zona"),
    ("Ctrl+X", "Recortar a la selección"),
    ("Ctrl+R", "Redimensionar"),
    ("Ctrl+J", "Rotar a la derecha"),
    ("Ctrl+Mayús+J", "Rotar a la izquierda"),
    ("Ctrl+Mayús+A", "Ajustes de color"),
    ("Ctrl+Z", "Deshacer"),
    ("Ctrl+C / Ctrl+V", "Copiar / pegar imagen"),
    ("Ctrl+S", "Guardar como"),
    ("Ctrl+Mayús+S", "Guardar como JPEG MozJPEG"),
    ("Ctrl+P", "Imprimir"),
    ("Supr", "Eliminar"),
    ("F2", "Renombrar"),
    ("Alt+Intro, Ctrl+I", "Propiedades"),
    ("Ctrl+E", "Editar con programa externo"),
    ("Ctrl+W", "Fondo de escritorio (mosaico)"),
    ("Ctrl+T / Ctrl+B", "Barra de herramientas / de estado"),
    ("I", "Mostrar información"),
    ("Ctrl+Mayús+D", "Modo oscuro"),
    ("Ctrl+O", "Opciones"),
    ("Ctrl+Q", "Salir"),
];
