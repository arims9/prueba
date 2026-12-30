//! Opciones persistentes (JSON en la carpeta de configuración del usuario).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Light,
    Dark,
    System,
}

/// Estilo visual de la interfaz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiStyle {
    Classic,
    Win10,
    Win11,
}

impl UiStyle {
    pub fn label(self) -> &'static str {
        match self {
            UiStyle::Classic => "Clásico (Windows 98)",
            UiStyle::Win10 => "Windows 10",
            UiStyle::Win11 => "Windows 11",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Thumbs,
    Large,
    Small,
    List,
    Details,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortKey {
    Name,
    Ext,
    Size,
    Date,
    Props,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FitMode {
    Shrink,
    Fit,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Filter {
    All,
    Images,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Subsampling {
    S420,
    S422,
    S444,
}

impl Subsampling {
    pub fn label(self) -> &'static str {
        match self {
            Subsampling::S420 => "4:2:0",
            Subsampling::S422 => "4:2:2",
            Subsampling::S444 => "4:4:4",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Apariencia
    pub theme: Theme,
    pub style: UiStyle,
    pub ui_scale: f32,
    // General
    pub confirm_delete: bool,
    pub use_trash: bool,
    pub exif_autorotate: bool,
    pub startup_folder: String,
    pub last_folder: String,
    pub external_editor: String,
    pub recent_copy_dirs: Vec<String>,
    pub recent_folders: Vec<String>,
    pub favorites: Vec<String>,
    // Explorador
    pub mode: ViewMode,
    pub thumb_size: u32,
    pub sort_key: SortKey,
    pub sort_desc: bool,
    pub filter: Filter,
    pub filter_custom: String,
    pub show_hidden: bool,
    pub show_folders: bool,
    pub show_tree: bool,
    pub show_preview: bool,
    pub show_toolbar: bool,
    pub show_statusbar: bool,
    pub thumb_cache: bool,
    pub thumb_show_name: bool,
    pub thumb_show_info: bool,
    pub left_panel_width: f32,
    pub preview_right: bool,
    pub right_panel_width: f32,
    // Visor
    pub bg_color: [u8; 3],
    pub fit: FitMode,
    pub zoom_lock: bool,
    pub smooth: bool,
    pub viewer_fullscreen: bool,
    pub wheel_zoom: bool,
    pub wrap: bool,
    pub viewer_toolbar: bool,
    pub viewer_statusbar: bool,
    pub fs_show_info: bool,
    pub preload: bool,
    // Presentación
    pub slide_delay: f32,
    pub slide_loop: bool,
    pub slide_random: bool,
    pub slide_reverse: bool,
    pub slide_fullscreen: bool,
    // JPEG
    pub jpeg_quality: u8,
    pub jpeg_subsampling: Subsampling,
    pub jpeg_keep_exif: bool,
    pub moz_quality: u8,
    pub moz_subsampling: Subsampling,
    pub moz_keep_exif: bool,
    pub png_compress: u8,
    // Ventana
    pub window_size: [f32; 2],
    pub window_maximized: bool,
    // Fondo de escritorio anterior (para restaurar)
    pub wallpaper_prev: String,
    pub wallpaper_prev_option: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: Theme::Light,
            style: UiStyle::Win11,
            ui_scale: 1.0,
            confirm_delete: true,
            use_trash: true,
            exif_autorotate: false,
            startup_folder: String::new(),
            last_folder: String::new(),
            external_editor: String::new(),
            recent_copy_dirs: vec![],
            recent_folders: vec![],
            favorites: vec![],
            mode: ViewMode::Thumbs,
            thumb_size: 96,
            sort_key: SortKey::Name,
            sort_desc: false,
            filter: Filter::All,
            filter_custom: "*.jpg;*.png".into(),
            show_hidden: false,
            show_folders: true,
            show_tree: true,
            show_preview: true,
            show_toolbar: true,
            show_statusbar: true,
            thumb_cache: true,
            thumb_show_name: true,
            thumb_show_info: false,
            left_panel_width: 260.0,
            preview_right: true,
            right_panel_width: 300.0,
            bg_color: [0, 0, 0],
            fit: FitMode::Shrink,
            zoom_lock: false,
            smooth: true,
            viewer_fullscreen: false,
            wheel_zoom: false,
            wrap: true,
            viewer_toolbar: true,
            viewer_statusbar: true,
            fs_show_info: false,
            preload: true,
            slide_delay: 3.0,
            slide_loop: true,
            slide_random: false,
            slide_reverse: false,
            slide_fullscreen: true,
            jpeg_quality: 85,
            jpeg_subsampling: Subsampling::S420,
            jpeg_keep_exif: true,
            moz_quality: 80,
            moz_subsampling: Subsampling::S420,
            moz_keep_exif: true,
            png_compress: 6,
            window_size: [1100.0, 760.0],
            window_maximized: false,
            wallpaper_prev: String::new(),
            wallpaper_prev_option: String::new(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    let d = dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("retrovisor");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn cache_dir() -> PathBuf {
    let d = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("retrovisor");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn data_dir() -> PathBuf {
    let d = dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("retrovisor");
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Settings {
    fn path() -> PathBuf {
        config_dir().join("retrovisor.json")
    }

    pub fn load() -> Settings {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let p = Self::path();
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(tmp, p);
            }
        }
    }

    pub fn push_recent(list: &mut Vec<String>, item: &str, max: usize) {
        list.retain(|x| x != item);
        list.insert(0, item.to_string());
        list.truncate(max);
    }
}
