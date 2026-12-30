//! Estilos visuales (clásico de los 90, Windows 10, Windows 11), cada uno en
//! claro y oscuro; widgets propios e iconos vectoriales.

use crate::settings::UiStyle;
use eframe::egui::{
    self, epaint::CornerRadius, Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    Widget,
};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy)]
pub struct Pal {
    pub dark: bool,
    pub style: UiStyle,
    pub face: Color32,     // fondo de ventanas y paneles
    pub light: Color32,    // borde iluminado
    pub hilight: Color32,  // blanco del bisel
    pub shadow: Color32,   // sombra
    pub dkshadow: Color32, // sombra oscura
    pub window: Color32,   // fondo de listas
    pub text: Color32,
    pub gray_text: Color32,
    pub sel: Color32,
    pub sel_text: Color32,
    pub title_a: Color32,
    pub title_b: Color32,
    // estilos modernos
    pub accent: Color32,
    pub on_accent: Color32,
    pub border: Color32,
    pub ctrl: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub sel_border: Color32,
    pub card: Color32,
    pub radius: f32,
    pub win_radius: f32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const LIGHT: Pal = Pal {
    dark: false,
    style: UiStyle::Classic,
    face: rgb(0xC0, 0xC0, 0xC0),
    light: rgb(0xDF, 0xDF, 0xDF),
    hilight: Color32::WHITE,
    shadow: rgb(0x80, 0x80, 0x80),
    dkshadow: Color32::BLACK,
    window: Color32::WHITE,
    text: Color32::BLACK,
    gray_text: rgb(0x80, 0x80, 0x80),
    sel: rgb(0x00, 0x00, 0x80),
    sel_text: Color32::WHITE,
    title_a: rgb(0x00, 0x00, 0x80),
    title_b: rgb(0x10, 0x84, 0xD0),
    accent: rgb(0x00, 0x00, 0x80),
    on_accent: Color32::WHITE,
    border: rgb(0x80, 0x80, 0x80),
    ctrl: rgb(0xC0, 0xC0, 0xC0),
    hover: rgb(0xD4, 0xD0, 0xC8),
    pressed: rgb(0x80, 0x80, 0x80),
    sel_border: rgb(0x00, 0x00, 0x80),
    card: rgb(0xC0, 0xC0, 0xC0),
    radius: 0.0,
    win_radius: 0.0,
};

pub const DARK: Pal = Pal {
    dark: true,
    style: UiStyle::Classic,
    face: rgb(0x35, 0x37, 0x3B),
    light: rgb(0x4A, 0x4D, 0x52),
    hilight: rgb(0x5E, 0x62, 0x68),
    shadow: rgb(0x22, 0x23, 0x26),
    dkshadow: rgb(0x10, 0x10, 0x12),
    window: rgb(0x1F, 0x20, 0x23),
    text: rgb(0xE4, 0xE4, 0xE4),
    gray_text: rgb(0x8A, 0x8D, 0x92),
    sel: rgb(0x2A, 0x5A, 0x9C),
    sel_text: Color32::WHITE,
    title_a: rgb(0x1C, 0x2E, 0x52),
    title_b: rgb(0x2E, 0x55, 0x8E),
    accent: rgb(0x2A, 0x5A, 0x9C),
    on_accent: Color32::WHITE,
    border: rgb(0x22, 0x23, 0x26),
    ctrl: rgb(0x35, 0x37, 0x3B),
    hover: rgb(0x4A, 0x4D, 0x52),
    pressed: rgb(0x22, 0x23, 0x26),
    sel_border: rgb(0x2A, 0x5A, 0x9C),
    card: rgb(0x35, 0x37, 0x3B),
    radius: 0.0,
    win_radius: 0.0,
};

pub const W10_LIGHT: Pal = Pal {
    dark: false,
    style: UiStyle::Win10,
    face: rgb(0xF0, 0xF0, 0xF0),
    light: rgb(0xF5, 0xF5, 0xF5),
    hilight: Color32::WHITE,
    shadow: rgb(0xA0, 0xA0, 0xA0),
    dkshadow: rgb(0x70, 0x70, 0x70),
    window: Color32::WHITE,
    text: rgb(0x00, 0x00, 0x00),
    gray_text: rgb(0x6D, 0x6D, 0x6D),
    sel: rgb(0xCC, 0xE8, 0xFF),
    sel_text: Color32::BLACK,
    title_a: rgb(0xF0, 0xF0, 0xF0),
    title_b: rgb(0xF0, 0xF0, 0xF0),
    accent: rgb(0x00, 0x78, 0xD7),
    on_accent: Color32::WHITE,
    border: rgb(0xAD, 0xAD, 0xAD),
    ctrl: rgb(0xE1, 0xE1, 0xE1),
    hover: rgb(0xE5, 0xF3, 0xFF),
    pressed: rgb(0xCC, 0xE4, 0xF7),
    sel_border: rgb(0x99, 0xD1, 0xFF),
    card: Color32::WHITE,
    radius: 0.0,
    win_radius: 0.0,
};

pub const W10_DARK: Pal = Pal {
    dark: true,
    style: UiStyle::Win10,
    face: rgb(0x2B, 0x2B, 0x2B),
    light: rgb(0x3C, 0x3C, 0x3C),
    hilight: rgb(0x55, 0x55, 0x55),
    shadow: rgb(0x55, 0x55, 0x55),
    dkshadow: rgb(0x10, 0x10, 0x10),
    window: rgb(0x19, 0x19, 0x19),
    text: Color32::WHITE,
    gray_text: rgb(0xA0, 0xA0, 0xA0),
    sel: rgb(0x4D, 0x4D, 0x4D),
    sel_text: Color32::WHITE,
    title_a: rgb(0x2B, 0x2B, 0x2B),
    title_b: rgb(0x2B, 0x2B, 0x2B),
    accent: rgb(0x00, 0x78, 0xD7),
    on_accent: Color32::WHITE,
    border: rgb(0x55, 0x55, 0x55),
    ctrl: rgb(0x33, 0x33, 0x33),
    hover: rgb(0x3E, 0x3E, 0x3E),
    pressed: rgb(0x66, 0x66, 0x66),
    sel_border: rgb(0x99, 0x99, 0x99),
    card: rgb(0x1F, 0x1F, 0x1F),
    radius: 0.0,
    win_radius: 0.0,
};

pub const W11_LIGHT: Pal = Pal {
    dark: false,
    style: UiStyle::Win11,
    face: rgb(0xF3, 0xF3, 0xF3),
    light: rgb(0xF7, 0xF7, 0xF7),
    hilight: Color32::WHITE,
    shadow: rgb(0xC4, 0xC4, 0xC4),
    dkshadow: rgb(0x8A, 0x8A, 0x8A),
    window: rgb(0xFF, 0xFF, 0xFF),
    text: rgb(0x1B, 0x1B, 0x1B),
    gray_text: rgb(0x61, 0x61, 0x61),
    sel: rgb(0xD3, 0xE5, 0xF8),
    sel_text: rgb(0x1B, 0x1B, 0x1B),
    title_a: rgb(0xF3, 0xF3, 0xF3),
    title_b: rgb(0xF3, 0xF3, 0xF3),
    accent: rgb(0x00, 0x5F, 0xB8),
    on_accent: Color32::WHITE,
    border: rgb(0xE0, 0xE0, 0xE0),
    ctrl: rgb(0xFB, 0xFB, 0xFB),
    hover: rgb(0xEC, 0xEC, 0xEC),
    pressed: rgb(0xE2, 0xE2, 0xE2),
    sel_border: rgb(0xB6, 0xD3, 0xF2),
    card: rgb(0xFB, 0xFB, 0xFB),
    radius: 4.0,
    win_radius: 8.0,
};

pub const W11_DARK: Pal = Pal {
    dark: true,
    style: UiStyle::Win11,
    face: rgb(0x20, 0x20, 0x20),
    light: rgb(0x2D, 0x2D, 0x2D),
    hilight: rgb(0x3A, 0x3A, 0x3A),
    shadow: rgb(0x45, 0x45, 0x45),
    dkshadow: rgb(0x0C, 0x0C, 0x0C),
    window: rgb(0x1A, 0x1A, 0x1A),
    text: rgb(0xFF, 0xFF, 0xFF),
    gray_text: rgb(0x9E, 0x9E, 0x9E),
    sel: rgb(0x2F, 0x3C, 0x4B),
    sel_text: Color32::WHITE,
    title_a: rgb(0x20, 0x20, 0x20),
    title_b: rgb(0x20, 0x20, 0x20),
    accent: rgb(0x60, 0xCD, 0xFF),
    on_accent: rgb(0x00, 0x00, 0x00),
    border: rgb(0x3A, 0x3A, 0x3A),
    ctrl: rgb(0x2D, 0x2D, 0x2D),
    hover: rgb(0x33, 0x33, 0x33),
    pressed: rgb(0x29, 0x29, 0x29),
    sel_border: rgb(0x3F, 0x5A, 0x78),
    card: rgb(0x2B, 0x2B, 0x2B),
    radius: 4.0,
    win_radius: 8.0,
};

static STYLE: AtomicU8 = AtomicU8::new(2);

fn style_code(s: UiStyle) -> u8 {
    match s {
        UiStyle::Classic => 0,
        UiStyle::Win10 => 1,
        UiStyle::Win11 => 2,
    }
}

/// Estilo activo.
pub fn style() -> UiStyle {
    match STYLE.load(Ordering::Relaxed) {
        0 => UiStyle::Classic,
        1 => UiStyle::Win10,
        _ => UiStyle::Win11,
    }
}

pub fn classic() -> bool {
    style() == UiStyle::Classic
}

pub fn palette(style: UiStyle, dark: bool) -> Pal {
    match (style, dark) {
        (UiStyle::Classic, false) => LIGHT,
        (UiStyle::Classic, true) => DARK,
        (UiStyle::Win10, false) => W10_LIGHT,
        (UiStyle::Win10, true) => W10_DARK,
        (UiStyle::Win11, false) => W11_LIGHT,
        (UiStyle::Win11, true) => W11_DARK,
    }
}

pub fn pal(ctx: &egui::Context) -> Pal {
    palette(style(), ctx.style().visuals.dark_mode)
}

// ------------------------------------------------------------------ tipografías

fn read_first(cands: &[&str]) -> Option<Vec<u8>> {
    cands.iter().find_map(|c| std::fs::read(c).ok())
}

/// Busca un archivo de fuente cuyo nombre empiece por alguno de los prefijos.
fn find_in(dir: &str, prefixes: &[&str]) -> Option<Vec<u8>> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut names: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    names.sort();
    for pre in prefixes {
        for p in &names {
            let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if n.starts_with(pre) && (n.ends_with(".ttf") || n.ends_with(".otf")) {
                if let Ok(d) = std::fs::read(p) {
                    return Some(d);
                }
            }
        }
    }
    None
}

struct FontFiles {
    classic: Option<Vec<u8>>,
    modern: Option<Vec<u8>>,
}

fn font_files() -> &'static FontFiles {
    static F: OnceLock<FontFiles> = OnceLock::new();
    F.get_or_init(|| {
        if cfg!(windows) {
            let w = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
            let f = |n: &str| format!("{w}\\Fonts\\{n}");
            FontFiles {
                classic: read_first(&[&f("tahoma.ttf"), &f("micross.ttf"), &f("arial.ttf")]),
                modern: read_first(&[&f("segoeui.ttf"), &f("arial.ttf")]),
            }
        } else {
            FontFiles {
                classic: read_first(&[
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                    "/usr/share/fonts/TTF/DejaVuSans.ttf",
                    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
                ]),
                modern: find_in("/usr/share/fonts/truetype/ubuntu", &["Ubuntu-R.", "Ubuntu["])
                    .or_else(|| {
                        read_first(&[
                            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
                            "/usr/share/fonts/opentype/noto/NotoSans-Regular.otf",
                            "/usr/share/fonts/truetype/open-sans/OpenSans-Regular.ttf",
                            "/usr/share/fonts/opentype/cantarell/Cantarell-Regular.otf",
                            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                        ])
                    }),
            }
        }
    })
}

fn install_fonts(ctx: &egui::Context, style: UiStyle) {
    let ff = font_files();
    let data = if style == UiStyle::Classic { ff.classic.as_ref().or(ff.modern.as_ref()) } else { ff.modern.as_ref().or(ff.classic.as_ref()) };
    let mut fonts = egui::FontDefinitions::default();
    if let Some(d) = data {
        fonts.font_data.insert("sistema".into(), Arc::new(egui::FontData::from_owned(d.clone())));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "sistema".into());
        fonts.families.entry(egui::FontFamily::Monospace).or_default().push("sistema".into());
    }
    ctx.set_fonts(fonts);
}

// ------------------------------------------------------------------ aplicar

pub fn apply(ctx: &egui::Context, style: UiStyle, dark: bool, scale: f32) {
    let prev = STYLE.swap(style_code(style), Ordering::Relaxed);
    static FONTS_FOR: AtomicU8 = AtomicU8::new(255);
    if FONTS_FOR.load(Ordering::Relaxed) != style_code(style) || prev != style_code(style) {
        install_fonts(ctx, style);
        FONTS_FOR.store(style_code(style), Ordering::Relaxed);
    }
    let p = palette(style, dark);
    let modern = style != UiStyle::Classic;
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let r_ctrl = CornerRadius::same(p.radius as u8);
    let r_win = CornerRadius::same(p.win_radius as u8);
    v.window_corner_radius = r_win;
    v.menu_corner_radius = r_win;
    v.panel_fill = p.face;
    v.window_fill = if modern { if dark { p.card } else { p.window } } else { p.face };
    v.faint_bg_color = if dark { p.light } else { rgb(0xF2, 0xF2, 0xF2) };
    v.extreme_bg_color = p.window;
    v.code_bg_color = p.window;
    v.text_cursor.stroke = Stroke::new(if modern { 1.5 } else { 1.0 }, p.text);
    if modern {
        v.window_stroke = Stroke::new(1.0, p.border);
        let a = if dark { 120 } else { 45 };
        v.window_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(a) };
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(a) };
        v.selection.bg_fill = if dark { p.sel_border } else { p.sel };
        v.selection.stroke = Stroke::new(1.0, p.text);
        v.hyperlink_color = p.accent;
    } else {
        v.window_stroke = Stroke::new(1.0, p.dkshadow);
        v.window_shadow = egui::epaint::Shadow { offset: [2, 2], blur: 0, spread: 0, color: Color32::from_black_alpha(90) };
        v.popup_shadow = egui::epaint::Shadow { offset: [2, 2], blur: 0, spread: 0, color: Color32::from_black_alpha(90) };
        v.selection.bg_fill = p.sel;
        v.selection.stroke = Stroke::new(1.0, p.sel_text);
        v.hyperlink_color = if dark { rgb(0x7A, 0xB4, 0xFF) } else { rgb(0, 0, 0xEE) };
    }
    v.override_text_color = Some(p.text);
    v.striped = false;
    v.slider_trailing_fill = true;
    v.handle_shape = if modern { egui::style::HandleShape::Circle } else { egui::style::HandleShape::Rect { aspect_ratio: 0.5 } };
    v.indent_has_left_vline = !modern;
    v.collapsing_header_frame = false;
    let w = &mut v.widgets;
    if modern {
        let hover_stroke = if style == UiStyle::Win10 { p.accent } else { p.border };
        for (ws, fill, stroke) in [
            (&mut w.noninteractive, p.face, p.border),
            (&mut w.inactive, p.ctrl, p.border),
            (&mut w.hovered, p.hover, hover_stroke),
            (&mut w.active, p.pressed, hover_stroke),
            (&mut w.open, p.hover, p.border),
        ] {
            ws.corner_radius = r_ctrl;
            ws.bg_fill = fill;
            ws.weak_bg_fill = fill;
            ws.bg_stroke = Stroke::new(1.0, stroke);
            ws.fg_stroke = Stroke::new(1.0, p.text);
            ws.expansion = 0.0;
        }
        // los botones de la barra de menús no llevan borde
        w.inactive.weak_bg_fill = Color32::TRANSPARENT;
        w.inactive.bg_stroke = Stroke::new(1.0, if dark { rgb(0x8B, 0x8B, 0x8B) } else { rgb(0x8A, 0x8A, 0x8A) });
        w.hovered.fg_stroke = Stroke::new(1.5, p.text);
        w.active.fg_stroke = Stroke::new(1.5, p.text);
    } else {
        for (ws, fill, stroke) in [
            (&mut w.noninteractive, p.face, p.shadow),
            (&mut w.inactive, p.face, p.shadow),
            (&mut w.hovered, if dark { p.light } else { rgb(0xD4, 0xD0, 0xC8) }, p.dkshadow),
            (&mut w.active, p.shadow, p.dkshadow),
            (&mut w.open, p.face, p.dkshadow),
        ] {
            ws.corner_radius = CornerRadius::ZERO;
            ws.bg_fill = fill;
            ws.weak_bg_fill = fill;
            ws.bg_stroke = Stroke::new(1.0, stroke);
            ws.fg_stroke = Stroke::new(1.0, p.text);
            ws.expansion = 0.0;
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, p.shadow);
        w.active.fg_stroke = Stroke::new(1.0, p.text);
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        match style {
            UiStyle::Classic => {
                s.spacing.item_spacing = egui::vec2(6.0, 4.0);
                s.spacing.button_padding = egui::vec2(8.0, 3.0);
                s.spacing.menu_margin = egui::Margin::same(3);
                s.spacing.window_margin = egui::Margin::same(8);
                s.spacing.interact_size.y = 20.0;
                s.spacing.scroll = egui::style::ScrollStyle::solid();
                s.spacing.scroll.bar_width = 14.0;
                s.spacing.scroll.floating = false;
            }
            UiStyle::Win10 => {
                s.spacing.item_spacing = egui::vec2(7.0, 5.0);
                s.spacing.button_padding = egui::vec2(10.0, 4.0);
                s.spacing.menu_margin = egui::Margin::same(3);
                s.spacing.window_margin = egui::Margin::same(10);
                s.spacing.interact_size.y = 23.0;
                s.spacing.scroll = egui::style::ScrollStyle::solid();
                s.spacing.scroll.bar_width = 12.0;
                s.spacing.scroll.floating = false;
            }
            UiStyle::Win11 => {
                s.spacing.item_spacing = egui::vec2(8.0, 6.0);
                s.spacing.button_padding = egui::vec2(11.0, 5.0);
                s.spacing.menu_margin = egui::Margin::same(5);
                s.spacing.window_margin = egui::Margin::same(12);
                s.spacing.interact_size.y = 26.0;
                s.spacing.scroll = egui::style::ScrollStyle::thin();
                s.spacing.scroll.bar_width = 8.0;
            }
        }
        s.interaction.tooltip_delay = 0.5;
        use egui::{FontFamily::Proportional, FontId, TextStyle};
        let body = if style == UiStyle::Classic { 13.0 } else { 13.5 };
        s.text_styles = [
            (TextStyle::Small, FontId::new(10.5, Proportional)),
            (TextStyle::Body, FontId::new(body, Proportional)),
            (TextStyle::Button, FontId::new(body, Proportional)),
            (TextStyle::Heading, FontId::new(18.0, Proportional)),
            (TextStyle::Monospace, FontId::new(12.5, egui::FontFamily::Monospace)),
        ]
        .into();
    });
    ctx.set_zoom_factor(scale.clamp(0.75, 2.5));
}

// ------------------------------------------------------------------ primitivas

/// Bisel 3D (`raised` = relieve; si no, hundido). En los estilos modernos es un
/// borde fino redondeado.
pub fn bevel(p: &Painter, r: Rect, pal: &Pal, raised: bool, double: bool) {
    if pal.style != UiStyle::Classic {
        p.rect_stroke(r, pal.radius, Stroke::new(1.0, pal.border), StrokeKind::Inside);
        return;
    }
    let (tl1, br1, tl2, br2) = if raised {
        (pal.hilight, pal.dkshadow, pal.light, pal.shadow)
    } else {
        (pal.shadow, pal.hilight, pal.dkshadow, pal.light)
    };
    let r = r.shrink(0.5);
    edge(p, r, tl1, br1);
    if double {
        edge(p, r.shrink(1.0), tl2, br2);
    }
}

fn edge(p: &Painter, r: Rect, tl: Color32, br: Color32) {
    p.line_segment([r.left_bottom(), r.left_top()], Stroke::new(1.0, tl));
    p.line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, tl));
    p.line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.0, br));
    p.line_segment([r.right_bottom(), r.left_bottom() - egui::vec2(0.5, 0.0)], Stroke::new(1.0, br));
}

/// Botón (bisel clásico o plano redondeado según el estilo).
pub struct Btn<'a> {
    text: &'a str,
    min_w: f32,
    enabled: bool,
    default: bool,
}

pub fn btn(text: &str) -> Btn<'_> {
    Btn { text, min_w: 75.0, enabled: true, default: false }
}

impl<'a> Btn<'a> {
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    pub fn default_btn(mut self) -> Self {
        self.default = true;
        self
    }
    pub fn min_w(mut self, w: f32) -> Self {
        self.min_w = w;
        self
    }
}

impl Widget for Btn<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let pal = pal(ui.ctx());
        let font = egui::TextStyle::Button.resolve(ui.style());
        let modern = pal.style != UiStyle::Classic;
        let accent_fill = modern && self.default && self.enabled && pal.style == UiStyle::Win11;
        let color = if !self.enabled {
            pal.gray_text
        } else if accent_fill {
            pal.on_accent
        } else {
            pal.text
        };
        let galley = ui.painter().layout_no_wrap(self.text.to_string(), font, color);
        let h = match pal.style {
            UiStyle::Classic => 23.0,
            UiStyle::Win10 => 24.0,
            UiStyle::Win11 => 28.0,
        };
        let min_w = if modern && self.min_w >= 75.0 { self.min_w.max(84.0) } else { self.min_w };
        let size = egui::vec2((galley.size().x + 24.0).max(min_w), h);
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(size, sense);
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            let down = resp.is_pointer_button_down_on();
            let hov = resp.hovered() && self.enabled;
            if modern {
                let (fill, stroke) = if accent_fill {
                    let f = if down { pal.accent.gamma_multiply(0.8) } else if hov { pal.accent.gamma_multiply(0.9) } else { pal.accent };
                    (f, Stroke::new(1.0, f))
                } else if pal.style == UiStyle::Win10 {
                    let f = if down { pal.pressed } else if hov { pal.hover } else { pal.ctrl };
                    let s = if down || hov || self.default || resp.has_focus() { pal.accent } else { pal.border };
                    let w = if (self.default || resp.has_focus()) && !hov { 2.0 } else { 1.0 };
                    (f, Stroke::new(w, s))
                } else {
                    let f = if down { pal.pressed } else if hov { pal.hover } else { pal.ctrl };
                    (f, Stroke::new(1.0, pal.border))
                };
                p.rect(rect, pal.radius, fill, stroke, StrokeKind::Inside);
                if pal.style == UiStyle::Win11 && !accent_fill && !pal.dark {
                    // borde inferior algo más oscuro, como los controles de WinUI
                    let b = Rect::from_min_max(Pos2::new(rect.left() + pal.radius, rect.bottom() - 1.0), rect.right_bottom() - egui::vec2(pal.radius, 0.0));
                    p.rect_filled(b, 0.0, pal.shadow);
                }
                if resp.has_focus() && pal.style == UiStyle::Win11 {
                    p.rect_stroke(rect.expand(2.0), pal.radius + 2.0, Stroke::new(2.0, pal.text), StrokeKind::Inside);
                }
                p.galley(rect.center() - galley.size() / 2.0, galley, color);
                return resp;
            }
            p.rect_filled(rect, 0.0, pal.face);
            let mut inner = rect;
            if self.default || resp.has_focus() {
                p.rect_stroke(rect, 0.0, Stroke::new(1.0, pal.dkshadow), StrokeKind::Inside);
                inner = rect.shrink(1.0);
            }
            if down {
                p.rect_stroke(inner, 0.0, Stroke::new(1.0, pal.shadow), StrokeKind::Inside);
            } else {
                bevel(p, inner, &pal, true, true);
            }
            let off = if down { egui::vec2(1.0, 1.0) } else { Vec2::ZERO };
            let pos = rect.center() - galley.size() / 2.0 + off;
            if !self.enabled && !pal.dark {
                p.galley(pos + egui::vec2(1.0, 1.0), galley.clone(), pal.hilight);
            }
            p.galley(pos, galley, color);
            if resp.has_focus() {
                let fr = rect.shrink(4.0);
                dotted_rect(p, fr, pal.text);
            }
        }
        resp
    }
}

pub fn dotted_rect(p: &Painter, r: Rect, c: Color32) {
    p.extend(Shape::dotted_line(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], c, 2.0, 0.5));
}

/// Marco hundido (para listas, vistas previas, campos de texto...).
pub fn sunken_frame(ui: &mut Ui, fill: Color32, add: impl FnOnce(&mut Ui)) -> Response {
    let pal = pal(ui.ctx());
    if pal.style != UiStyle::Classic {
        let fr = egui::Frame::new().fill(fill).inner_margin(egui::Margin::same(3)).corner_radius(pal.radius).stroke(Stroke::new(1.0, pal.border));
        return fr.show(ui, add).response;
    }
    let fr = egui::Frame::new().fill(fill).inner_margin(egui::Margin::same(2));
    let r = fr.show(ui, add);
    bevel(ui.painter(), r.response.rect, &pal, false, true);
    r.response
}

/// Cabecera de panel: barra de título degradada (clásico) o rótulo plano.
pub fn caption_bar(ui: &mut Ui, text: &str, active: bool) -> Response {
    let pal = pal(ui.ctx());
    if pal.style != UiStyle::Classic {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::click());
        ui.painter().text(
            rect.left_center() + egui::vec2(6.0, 0.0),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(13.0),
            if active { pal.text } else { pal.gray_text },
        );
        return resp;
    }
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), Sense::click());
    let (a, b) = if active { (pal.title_a, pal.title_b) } else { (pal.shadow, pal.light) };
    gradient_h(ui.painter(), rect, a, b);
    ui.painter().text(
        rect.left_center() + egui::vec2(4.0, 0.0),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(12.0),
        if active || pal.dark { Color32::WHITE } else { pal.face },
    );
    resp
}

pub fn gradient_h(p: &Painter, r: Rect, a: Color32, b: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(r.left_top(), a);
    mesh.colored_vertex(r.right_top(), b);
    mesh.colored_vertex(r.right_bottom(), b);
    mesh.colored_vertex(r.left_bottom(), a);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
}

/// Fondo de un elemento de lista (archivo, nodo del árbol...) según el estilo.
pub fn item_bg(p: &Painter, r: Rect, pal: &Pal, sel: bool, hovered: bool, focus: bool) {
    match pal.style {
        UiStyle::Classic => {
            if sel {
                p.rect_filled(r, 0.0, pal.sel);
            }
            if focus {
                dotted_rect(p, r, if sel { pal.sel_text } else { pal.text });
            }
        }
        UiStyle::Win10 => {
            if sel {
                p.rect(r, 0.0, pal.sel, Stroke::new(1.0, pal.sel_border), StrokeKind::Inside);
            } else if hovered {
                p.rect_filled(r, 0.0, pal.hover);
            } else if focus {
                p.rect_stroke(r, 0.0, Stroke::new(1.0, pal.sel_border), StrokeKind::Inside);
            }
        }
        UiStyle::Win11 => {
            if sel {
                p.rect_filled(r, pal.radius, if hovered { pal.sel_border.lerp_to_gamma(pal.sel, 0.6) } else { pal.sel });
            } else if hovered {
                p.rect_filled(r, pal.radius, pal.hover);
            }
            if focus && sel {
                p.rect_stroke(r, pal.radius, Stroke::new(1.0, pal.sel_border), StrokeKind::Inside);
            }
        }
    }
}

/// Texto que va encima de `item_bg`.
pub fn item_text_color(pal: &Pal, sel: bool) -> Color32 {
    if sel {
        pal.sel_text
    } else {
        pal.text
    }
}

// ------------------------------------------------------------------ iconos

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Back,
    Forward,
    Up,
    Refresh,
    Home,
    Folder,
    FolderOpen,
    NewFolder,
    File,
    Image,
    View,
    Browse,
    Slideshow,
    Prev,
    Next,
    First,
    Last,
    RotL,
    RotR,
    FlipH,
    FlipV,
    ZoomIn,
    ZoomOut,
    Fit,
    Actual,
    Lock,
    Full,
    Save,
    SaveMoz,
    Print,
    Copy,
    Cut,
    Paste,
    Delete,
    Rename,
    Props,
    Options,
    Thumbs,
    Details,
    ListIcon,
    Tree,
    Preview,
    Star,
    Convert,
    Resize,
    Crop,
    Adjust,
    Undo,
    Wallpaper,
    Edit,
    Help,
    Drive,
    Info,
    Filter,
}

fn sc(r: Rect, x: f32, y: f32) -> Pos2 {
    // coordenadas en una rejilla de 16×16
    Pos2::new(r.left() + r.width() * x / 16.0, r.top() + r.height() * y / 16.0)
}

fn poly(p: &Painter, r: Rect, pts: &[(f32, f32)], fill: Color32, stroke: Stroke) {
    let v: Vec<Pos2> = pts.iter().map(|&(x, y)| sc(r, x, y)).collect();
    p.add(Shape::convex_polygon(v, fill, stroke));
}

fn line(p: &Painter, r: Rect, pts: &[(f32, f32)], stroke: Stroke) {
    let v: Vec<Pos2> = pts.iter().map(|&(x, y)| sc(r, x, y)).collect();
    p.add(Shape::line(v, stroke));
}

fn rectf(p: &Painter, r: Rect, x0: f32, y0: f32, x1: f32, y1: f32, fill: Color32, stroke: Stroke) {
    let rr = Rect::from_min_max(sc(r, x0, y0), sc(r, x1, y1));
    p.rect(rr, 0.0, fill, stroke, StrokeKind::Inside);
}

fn arrow(p: &Painter, r: Rect, dir: (f32, f32), fill: Color32, out: Stroke) {
    // flecha gruesa centrada que apunta en la dirección `dir`
    let pts: [(f32, f32); 7] = [(-6.0, -2.0), (1.0, -2.0), (1.0, -6.0), (7.0, 0.0), (1.0, 6.0), (1.0, 2.0), (-6.0, 2.0)];
    let (dx, dy) = dir;
    let tr: Vec<Pos2> = pts
        .iter()
        .map(|&(x, y)| {
            let (rx, ry) = (x * dx - y * dy, x * dy + y * dx);
            sc(r, 8.0 + rx, 8.0 + ry)
        })
        .collect();
    // no convexo: dividir en dos piezas convexas
    p.add(Shape::convex_polygon(vec![tr[0], tr[1], tr[5], tr[6]], fill, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![tr[2], tr[3], tr[4]], fill, Stroke::NONE));
    let mut closed = tr.clone();
    closed.push(tr[0]);
    p.add(Shape::line(closed, out));
}

pub fn paint_icon(p: &Painter, r: Rect, icon: Icon, dark: bool, enabled: bool) {
    let k = if dark { Color32::from_rgb(0xD8, 0xD8, 0xD8) } else { Color32::BLACK };
    let s = Stroke::new((r.width() / 16.0).max(1.0), k);
    let s1 = Stroke::new(1.0, k);
    let mut yellow = Color32::from_rgb(0xF6, 0xD3, 0x5B);
    let mut green = Color32::from_rgb(0x2E, 0xA0, 0x43);
    let mut blue = Color32::from_rgb(0x2F, 0x6F, 0xD8);
    let mut red = Color32::from_rgb(0xD0, 0x30, 0x30);
    let mut white = if dark { Color32::from_rgb(0xEE, 0xEE, 0xEE) } else { Color32::WHITE };
    let mut sky = Color32::from_rgb(0x8C, 0xC8, 0xF0);
    if !enabled {
        let g = Color32::from_rgb(0x90, 0x90, 0x90);
        yellow = g;
        green = g;
        blue = g;
        red = g;
        white = Color32::from_rgb(0xB0, 0xB0, 0xB0);
        sky = Color32::from_rgb(0xA8, 0xA8, 0xA8);
    }
    let picture = |p: &Painter, rr: Rect| {
        rectf(p, rr, 1.0, 2.5, 15.0, 13.5, sky, s1);
        poly(p, rr, &[(1.5, 13.0), (6.0, 7.0), (10.0, 13.0)], green, Stroke::NONE);
        poly(p, rr, &[(7.0, 13.0), (11.0, 8.5), (14.5, 13.0)], green.gamma_multiply(0.75), Stroke::NONE);
        p.circle_filled(sc(rr, 11.5, 5.5), rr.width() * 1.6 / 16.0, yellow);
        rectf(p, rr, 1.0, 2.5, 15.0, 13.5, Color32::TRANSPARENT, s1);
    };
    let folder = |p: &Painter, rr: Rect, open: bool| {
        poly(p, rr, &[(1.0, 4.0), (6.0, 4.0), (7.0, 5.0), (7.0, 6.0), (1.0, 6.0)], yellow, s1);
        rectf(p, rr, 1.0, 5.0, 14.0, 13.5, yellow, s1);
        if open {
            poly(p, rr, &[(3.0, 8.0), (15.5, 8.0), (13.5, 13.5), (1.0, 13.5)], yellow.gamma_multiply(1.1), s1);
        }
    };
    let page = |p: &Painter, rr: Rect| {
        poly(p, rr, &[(3.0, 1.0), (10.0, 1.0), (13.0, 4.0), (13.0, 15.0), (3.0, 15.0)], white, s1);
        line(p, rr, &[(10.0, 1.0), (10.0, 4.0), (13.0, 4.0)], s1);
    };
    match icon {
        Icon::Back => arrow(p, r, (-1.0, 0.0), green, s1),
        Icon::Forward => arrow(p, r, (1.0, 0.0), green, s1),
        Icon::Up => {
            folder(p, r, false);
            let rr = Rect::from_center_size(sc(r, 8.0, 9.0), r.size() * 0.6);
            arrow(p, rr, (0.0, -1.0), green, s1);
        }
        Icon::Refresh => {
            let c = sc(r, 8.0, 8.0);
            let rad = r.width() * 5.0 / 16.0;
            let pts: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = 0.6 + i as f32 * (5.0 / 20.0);
                    c + egui::vec2(a.cos(), a.sin()) * rad
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(r.width() * 2.0 / 16.0, green)));
            poly(p, r, &[(12.0, 1.5), (14.5, 6.0), (9.5, 5.5)], green, Stroke::NONE);
        }
        Icon::Home => {
            poly(p, r, &[(1.0, 8.0), (8.0, 1.5), (15.0, 8.0)], red, s1);
            rectf(p, r, 3.0, 8.0, 13.0, 15.0, white, s1);
            rectf(p, r, 6.5, 10.0, 9.5, 15.0, yellow, s1);
        }
        Icon::Folder => folder(p, r, false),
        Icon::FolderOpen => folder(p, r, true),
        Icon::NewFolder => {
            folder(p, r, false);
            p.circle_filled(sc(r, 12.5, 3.5), r.width() * 3.0 / 16.0, yellow.gamma_multiply(1.2));
            line(p, r, &[(12.5, 0.5), (12.5, 6.5)], s1);
            line(p, r, &[(9.5, 3.5), (15.5, 3.5)], s1);
        }
        Icon::File => page(p, r),
        Icon::Image | Icon::Wallpaper => {
            picture(p, r);
            if icon == Icon::Wallpaper {
                rectf(p, r, 5.0, 13.5, 11.0, 15.5, Color32::GRAY, s1);
            }
        }
        Icon::View => {
            picture(p, r);
            p.circle_stroke(sc(r, 6.0, 7.0), r.width() * 3.2 / 16.0, Stroke::new(r.width() / 8.0, k));
            line(p, r, &[(8.5, 9.5), (13.5, 14.5)], Stroke::new(r.width() / 6.0, k));
        }
        Icon::Browse => {
            for (x, y) in [(1.0, 1.0), (9.0, 1.0), (1.0, 9.0), (9.0, 9.0)] {
                rectf(p, r, x, y, x + 6.0, y + 6.0, sky, s1);
                poly(p, r, &[(x + 0.5, y + 5.5), (x + 3.0, y + 2.5), (x + 5.5, y + 5.5)], green, Stroke::NONE);
            }
        }
        Icon::Slideshow => {
            rectf(p, r, 1.0, 1.5, 15.0, 11.5, white, s1);
            poly(p, r, &[(6.0, 3.5), (11.0, 6.5), (6.0, 9.5)], blue, Stroke::NONE);
            line(p, r, &[(8.0, 11.5), (5.0, 15.0)], s1);
            line(p, r, &[(8.0, 11.5), (11.0, 15.0)], s1);
        }
        Icon::Prev | Icon::Next | Icon::First | Icon::Last => {
            let dir = if matches!(icon, Icon::Prev | Icon::First) { -1.0 } else { 1.0 };
            let tri = |cx: f32| {
                poly(p, r, &[(cx - 3.5 * dir, 3.0), (cx + 3.5 * dir, 8.0), (cx - 3.5 * dir, 13.0)], blue, s1);
            };
            if dir < 0.0 {
                // los polígonos deben ser convexos y en orden; da igual el sentido
            }
            tri(8.0);
            if matches!(icon, Icon::First | Icon::Last) {
                let x = if dir < 0.0 { 3.0 } else { 12.5 };
                rectf(p, r, x, 3.0, x + 1.5, 13.0, blue, s1);
            }
        }
        Icon::RotL | Icon::RotR => {
            let left = icon == Icon::RotL;
            let c = sc(r, 8.0, 9.0);
            let rad = r.width() * 5.0 / 16.0;
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = -std::f32::consts::PI * (i as f32 / 16.0) * 1.3 - 0.2;
                    let a = if left { std::f32::consts::PI - a } else { a };
                    c + egui::vec2(a.cos(), a.sin()) * rad
                })
                .collect();
            let tip = *pts.last().unwrap();
            p.add(Shape::line(pts, Stroke::new(r.width() * 2.0 / 16.0, blue)));
            let d: f32 = if left { 1.0 } else { -1.0 };
            let w = r.width() / 16.0;
            p.add(Shape::convex_polygon(
                vec![tip + egui::vec2(-2.5 * w, -1.0 * w), tip + egui::vec2(2.5 * w, -1.0 * w), tip + egui::vec2(0.0, 3.0 * w * d.abs())],
                blue,
                Stroke::NONE,
            ));
        }
        Icon::FlipH => {
            poly(p, r, &[(1.0, 3.0), (7.0, 8.0), (1.0, 13.0)], blue, s1);
            poly(p, r, &[(15.0, 3.0), (15.0, 13.0), (9.0, 8.0)], white, s1);
            line(p, r, &[(8.0, 1.0), (8.0, 15.0)], Stroke::new(1.0, red));
        }
        Icon::FlipV => {
            poly(p, r, &[(3.0, 1.0), (13.0, 1.0), (8.0, 7.0)], blue, s1);
            poly(p, r, &[(8.0, 9.0), (13.0, 15.0), (3.0, 15.0)], white, s1);
            line(p, r, &[(1.0, 8.0), (15.0, 8.0)], Stroke::new(1.0, red));
        }
        Icon::ZoomIn | Icon::ZoomOut | Icon::Fit | Icon::Actual => {
            p.circle(sc(r, 6.5, 6.5), r.width() * 5.0 / 16.0, white, Stroke::new(r.width() / 10.0, k));
            line(p, r, &[(10.0, 10.0), (14.5, 14.5)], Stroke::new(r.width() / 5.0, k));
            let st = Stroke::new(r.width() / 9.0, blue);
            match icon {
                Icon::ZoomIn => {
                    line(p, r, &[(4.0, 6.5), (9.0, 6.5)], st);
                    line(p, r, &[(6.5, 4.0), (6.5, 9.0)], st);
                }
                Icon::ZoomOut => line(p, r, &[(4.0, 6.5), (9.0, 6.5)], st),
                Icon::Fit => {
                    rectf(p, r, 4.0, 4.5, 9.0, 8.5, Color32::TRANSPARENT, Stroke::new(1.0, blue));
                }
                _ => {
                    p.text(sc(r, 6.5, 6.7), egui::Align2::CENTER_CENTER, "1", egui::FontId::proportional(r.height() * 0.45), blue);
                }
            }
        }
        Icon::Lock => {
            rectf(p, r, 3.0, 7.0, 13.0, 15.0, yellow, s1);
            p.add(Shape::line(
                (0..=12)
                    .map(|i| {
                        let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
                        sc(r, 8.0, 7.0) + egui::vec2(a.cos(), a.sin()) * r.width() * 3.5 / 16.0
                    })
                    .collect(),
                Stroke::new(r.width() / 8.0, k),
            ));
        }
        Icon::Full => {
            rectf(p, r, 1.0, 2.0, 15.0, 14.0, sky, s1);
            for (a, b) in [((2.0, 3.0), (5.0, 6.0)), ((14.0, 3.0), (11.0, 6.0)), ((2.0, 13.0), (5.0, 10.0)), ((14.0, 13.0), (11.0, 10.0))] {
                line(p, r, &[a, b], Stroke::new(r.width() / 9.0, k));
            }
        }
        Icon::Save | Icon::SaveMoz => {
            rectf(p, r, 1.5, 1.5, 14.5, 14.5, blue, s1);
            rectf(p, r, 4.0, 1.5, 12.0, 6.5, white, s1);
            rectf(p, r, 4.0, 9.5, 12.0, 14.5, Color32::from_gray(200), s1);
            if icon == Icon::SaveMoz {
                p.text(sc(r, 8.0, 12.2), egui::Align2::CENTER_CENTER, "M", egui::FontId::proportional(r.height() * 0.38), red);
            }
        }
        Icon::Print => {
            rectf(p, r, 4.0, 1.0, 12.0, 6.0, white, s1);
            rectf(p, r, 1.0, 6.0, 15.0, 12.0, Color32::from_gray(170), s1);
            rectf(p, r, 4.0, 10.0, 12.0, 15.0, white, s1);
            p.circle_filled(sc(r, 13.0, 8.0), r.width() / 16.0, green);
        }
        Icon::Copy => {
            rectf(p, r, 1.0, 1.0, 9.0, 11.0, white, s1);
            rectf(p, r, 6.0, 5.0, 14.0, 15.0, white, s1);
        }
        Icon::Cut => {
            p.circle_stroke(sc(r, 4.5, 12.0), r.width() * 2.3 / 16.0, Stroke::new(r.width() / 10.0, red));
            p.circle_stroke(sc(r, 11.5, 12.0), r.width() * 2.3 / 16.0, Stroke::new(r.width() / 10.0, red));
            line(p, r, &[(5.5, 10.0), (11.0, 1.0)], s);
            line(p, r, &[(10.5, 10.0), (5.0, 1.0)], s);
        }
        Icon::Paste => {
            rectf(p, r, 1.5, 2.5, 12.0, 15.0, Color32::from_rgb(0xB0, 0x80, 0x40), s1);
            rectf(p, r, 4.0, 1.0, 9.5, 4.0, Color32::from_gray(180), s1);
            rectf(p, r, 7.0, 6.0, 15.0, 15.0, white, s1);
        }
        Icon::Delete => {
            line(p, r, &[(3.0, 3.0), (13.0, 13.0)], Stroke::new(r.width() / 5.5, red));
            line(p, r, &[(13.0, 3.0), (3.0, 13.0)], Stroke::new(r.width() / 5.5, red));
        }
        Icon::Rename => {
            rectf(p, r, 1.0, 4.0, 15.0, 12.0, white, s1);
            p.text(sc(r, 5.5, 8.0), egui::Align2::CENTER_CENTER, "ab", egui::FontId::proportional(r.height() * 0.4), k);
            line(p, r, &[(11.0, 2.5), (11.0, 13.5)], s1);
        }
        Icon::Props => {
            page(p, r);
            for y in [5.0, 7.5, 10.0, 12.5] {
                line(p, r, &[(5.0, y), (11.0, y)], Stroke::new(1.0, blue));
            }
        }
        Icon::Options => {
            let c = sc(r, 8.0, 8.0);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                p.line_segment([c, c + egui::vec2(a.cos(), a.sin()) * r.width() * 6.5 / 16.0], Stroke::new(r.width() / 6.0, Color32::from_gray(120)));
            }
            p.circle(c, r.width() * 4.5 / 16.0, Color32::from_gray(160), s1);
            p.circle(c, r.width() * 1.8 / 16.0, white, s1);
        }
        Icon::Thumbs => {
            for (x, y) in [(1.0, 1.0), (9.0, 1.0), (1.0, 9.0), (9.0, 9.0)] {
                rectf(p, r, x, y, x + 6.0, y + 6.0, white, s1);
                rectf(p, r, x + 1.5, y + 1.5, x + 4.5, y + 4.5, sky, Stroke::NONE);
            }
        }
        Icon::Details | Icon::ListIcon => {
            for y in [2.0, 6.0, 10.0, 14.0] {
                rectf(p, r, 1.0, y - 1.0, 3.0, y + 1.0, sky, s1);
                line(p, r, &[(5.0, y), (if icon == Icon::Details { 15.0 } else { 10.0 }, y)], s1);
            }
        }
        Icon::Tree => {
            line(p, r, &[(3.0, 2.0), (3.0, 13.0), (8.0, 13.0)], s1);
            line(p, r, &[(3.0, 7.5), (8.0, 7.5)], s1);
            rectf(p, r, 1.0, 1.0, 6.0, 4.0, yellow, s1);
            rectf(p, r, 8.0, 6.0, 14.0, 9.0, yellow, s1);
            rectf(p, r, 8.0, 11.5, 14.0, 14.5, yellow, s1);
        }
        Icon::Preview => {
            rectf(p, r, 1.0, 1.0, 15.0, 15.0, white, s1);
            rectf(p, r, 3.0, 3.0, 13.0, 10.0, sky, Stroke::NONE);
            line(p, r, &[(3.0, 12.5), (13.0, 12.5)], s1);
        }
        Icon::Star => {
            let c = sc(r, 8.0, 8.5);
            let pts: Vec<Pos2> = (0..10)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                    let rad = if i % 2 == 0 { 7.0 } else { 3.0 } * r.width() / 16.0;
                    c + egui::vec2(a.cos(), a.sin()) * rad
                })
                .collect();
            for i in 0..5 {
                let a = pts[i * 2];
                let b = pts[(i * 2 + 1) % 10];
                let d = pts[(i * 2 + 9) % 10];
                p.add(Shape::convex_polygon(vec![d, a, b, c], yellow, Stroke::NONE));
            }
            let mut cl = pts.clone();
            cl.push(pts[0]);
            p.add(Shape::line(cl, s1));
        }
        Icon::Convert => {
            rectf(p, r, 1.0, 1.0, 8.0, 8.0, sky, s1);
            rectf(p, r, 8.0, 8.0, 15.0, 15.0, yellow, s1);
            line(p, r, &[(10.0, 2.5), (13.5, 2.5), (13.5, 6.0)], Stroke::new(r.width() / 9.0, green));
            line(p, r, &[(6.0, 13.5), (2.5, 13.5), (2.5, 10.0)], Stroke::new(r.width() / 9.0, green));
        }
        Icon::Resize => {
            rectf(p, r, 1.0, 5.0, 11.0, 15.0, sky, s1);
            rectf(p, r, 1.0, 1.0, 15.0, 15.0, Color32::TRANSPARENT, Stroke::new(1.0, blue));
            line(p, r, &[(9.0, 7.0), (14.0, 2.0)], s);
            line(p, r, &[(10.5, 2.0), (14.0, 2.0), (14.0, 5.5)], s);
        }
        Icon::Crop => {
            line(p, r, &[(4.0, 1.0), (4.0, 12.0), (15.0, 12.0)], Stroke::new(r.width() / 7.0, k));
            line(p, r, &[(1.0, 4.0), (12.0, 4.0), (12.0, 15.0)], Stroke::new(r.width() / 7.0, blue));
        }
        Icon::Adjust => {
            p.circle(sc(r, 8.0, 8.0), r.width() * 6.5 / 16.0, white, s1);
            let c = sc(r, 8.0, 8.0);
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 16.0;
                    c + egui::vec2(a.cos(), a.sin()) * r.width() * 6.5 / 16.0
                })
                .collect();
            p.add(Shape::convex_polygon(pts, k, Stroke::NONE));
        }
        Icon::Undo => {
            let c = sc(r, 9.0, 9.0);
            let rad = r.width() * 5.0 / 16.0;
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::PI + i as f32 / 16.0 * 4.0;
                    c + egui::vec2(a.cos(), a.sin()) * rad
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(r.width() / 8.0, blue)));
            poly(p, r, &[(1.0, 9.0), (7.0, 9.0), (4.0, 13.0)], blue, Stroke::NONE);
        }
        Icon::Edit => {
            picture(p, r);
            line(p, r, &[(14.0, 2.0), (6.0, 10.0)], Stroke::new(r.width() / 5.0, red));
            line(p, r, &[(6.0, 10.0), (4.5, 12.0)], Stroke::new(r.width() / 6.0, k));
        }
        Icon::Help | Icon::Info => {
            p.circle(sc(r, 8.0, 8.0), r.width() * 7.0 / 16.0, blue, s1);
            let t = if icon == Icon::Help { "?" } else { "i" };
            p.text(sc(r, 8.0, 8.3), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(r.height() * 0.7), Color32::WHITE);
        }
        Icon::Drive => {
            rectf(p, r, 1.0, 5.0, 15.0, 12.0, Color32::from_gray(190), s1);
            p.circle_filled(sc(r, 12.5, 9.5), r.width() / 12.0, green);
            line(p, r, &[(3.0, 9.5), (8.0, 9.5)], s1);
        }
        Icon::Filter => {
            poly(p, r, &[(1.0, 2.0), (15.0, 2.0), (9.5, 8.5), (6.5, 8.5)], sky, s1);
            rectf(p, r, 6.5, 8.5, 9.5, 14.5, sky, s1);
        }
    }
}

/// Botón de barra de herramientas (plano, resaltado al pasar el ratón).
pub fn tool_button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool, checked: bool) -> Response {
    let pal = pal(ui.ctx());
    let size = match pal.style {
        UiStyle::Classic => egui::vec2(26.0, 24.0),
        UiStyle::Win10 => egui::vec2(28.0, 26.0),
        UiStyle::Win11 => egui::vec2(34.0, 32.0),
    };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let down = resp.is_pointer_button_down_on();
        let hov = resp.hovered() && enabled;
        let isz = if pal.style == UiStyle::Win11 { 18.0 } else { 16.0 };
        match pal.style {
            UiStyle::Classic => {
                if checked && !down {
                    p.rect_filled(rect.shrink(1.0), 0.0, if pal.dark { pal.light } else { rgb(0xE0, 0xE0, 0xE0) });
                    bevel(p, rect, &pal, false, false);
                } else if down {
                    bevel(p, rect, &pal, false, false);
                } else if hov {
                    bevel(p, rect, &pal, true, false);
                }
            }
            UiStyle::Win10 => {
                if down {
                    p.rect(rect, 0.0, pal.pressed, Stroke::new(1.0, pal.sel_border), StrokeKind::Inside);
                } else if checked {
                    p.rect(rect, 0.0, pal.sel, Stroke::new(1.0, pal.sel_border), StrokeKind::Inside);
                } else if hov {
                    p.rect(rect, 0.0, pal.hover, Stroke::new(1.0, pal.sel_border), StrokeKind::Inside);
                }
            }
            UiStyle::Win11 => {
                let r = rect.shrink(1.0);
                if down {
                    p.rect_filled(r, pal.radius, pal.pressed);
                } else if hov || checked {
                    p.rect_filled(r, pal.radius, pal.hover);
                }
                if checked {
                    let bar = Rect::from_center_size(Pos2::new(r.center().x, r.bottom() - 2.0), egui::vec2(12.0, 3.0));
                    p.rect_filled(bar, 1.5, pal.accent);
                }
            }
        }
        let off = if pal.style == UiStyle::Classic && (down || checked) { egui::vec2(1.0, 1.0) } else { Vec2::ZERO };
        let ir = Rect::from_center_size(rect.center() + off, egui::vec2(isz, isz));
        paint_icon(p, ir, icon, pal.dark, enabled);
    }
    resp.on_hover_text(tip)
}

pub fn toolbar_separator(ui: &mut Ui) {
    let pal = pal(ui.ctx());
    if pal.style != UiStyle::Classic {
        let h = if pal.style == UiStyle::Win11 { 20.0 } else { 18.0 };
        let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, h + 8.0), Sense::hover());
        let x = rect.center().x.round() + 0.5;
        ui.painter().line_segment([Pos2::new(x, rect.center().y - h / 2.0), Pos2::new(x, rect.center().y + h / 2.0)], Stroke::new(1.0, pal.border));
        return;
    }
    let (rect, _) = ui.allocate_exact_size(egui::vec2(6.0, 22.0), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment([Pos2::new(x - 0.5, rect.top()), Pos2::new(x - 0.5, rect.bottom())], Stroke::new(1.0, pal.shadow));
    ui.painter().line_segment([Pos2::new(x + 0.5, rect.top()), Pos2::new(x + 0.5, rect.bottom())], Stroke::new(1.0, pal.hilight));
}

/// Celda de la barra de estado.
pub fn status_cell(ui: &mut Ui, text: &str, width: f32) {
    let pal = pal(ui.ctx());
    let w = if width <= 0.0 { ui.available_width() } else { width };
    let h = if pal.style == UiStyle::Win11 { 24.0 } else { 20.0 };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
    if pal.style == UiStyle::Classic {
        bevel(ui.painter(), rect, &pal, false, false);
    } else if width > 0.0 {
        let x = rect.right().round() - 0.5;
        ui.painter().line_segment([Pos2::new(x, rect.top() + 4.0), Pos2::new(x, rect.bottom() - 4.0)], Stroke::new(1.0, pal.border));
    }
    let clip = ui.painter().with_clip_rect(rect.shrink(2.0));
    let (fs, c, dx) = if pal.style == UiStyle::Classic { (12.0, pal.text, 4.0) } else { (12.5, pal.gray_text, 8.0) };
    clip.text(rect.left_center() + egui::vec2(dx, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(fs), c);
}

/// Elemento de menú con icono, texto y atajo.
pub fn menu_item(ui: &mut Ui, icon: Option<Icon>, text: &str, shortcut: &str, enabled: bool) -> Response {
    let pal = pal(ui.ctx());
    let font = egui::FontId::proportional(if pal.style == UiStyle::Classic { 13.0 } else { 13.5 });
    let h = match pal.style {
        UiStyle::Classic => 21.0,
        UiStyle::Win10 => 24.0,
        UiStyle::Win11 => 30.0,
    };
    let w = ui.available_width().max(if pal.style == UiStyle::Win11 { 280.0 } else { 250.0 });
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hot = resp.hovered() && enabled;
        let classic_hot = hot && pal.style == UiStyle::Classic;
        if hot {
            match pal.style {
                UiStyle::Classic => p.rect_filled(rect, 0.0, pal.sel),
                UiStyle::Win10 => p.rect_filled(rect, 0.0, if pal.dark { pal.hover } else { pal.sel }),
                UiStyle::Win11 => p.rect_filled(rect.shrink2(egui::vec2(2.0, 1.0)), pal.radius, pal.hover),
            };
        }
        let c = if !enabled {
            pal.gray_text
        } else if classic_hot {
            pal.sel_text
        } else {
            pal.text
        };
        let left = if pal.style == UiStyle::Win11 { 10.0 } else { 4.0 };
        if let Some(ic) = icon {
            let ir = Rect::from_min_size(Pos2::new(rect.left() + left, rect.center().y - 8.0), egui::vec2(16.0, 16.0));
            paint_icon(p, ir, ic, pal.dark || classic_hot, enabled);
        }
        p.text(rect.left_center() + egui::vec2(left + 24.0, 0.0), egui::Align2::LEFT_CENTER, text, font.clone(), c);
        if !shortcut.is_empty() {
            let sc_c = if pal.style == UiStyle::Classic { c } else { pal.gray_text };
            p.text(rect.right_center() - egui::vec2(12.0, 0.0), egui::Align2::RIGHT_CENTER, shortcut, egui::FontId::proportional(12.5), sc_c);
        }
    }
    resp
}

fn mark_pos(pal: &Pal, r: &Response) -> Pos2 {
    let left = if pal.style == UiStyle::Win11 { 10.0 } else { 4.0 };
    r.rect.left_center() + egui::vec2(left + 8.0, 0.0)
}

pub fn menu_check(ui: &mut Ui, checked: bool, text: &str, shortcut: &str) -> Response {
    let pal = pal(ui.ctx());
    let r = menu_item(ui, None, text, shortcut, true);
    if checked {
        let c = if r.hovered() && pal.style == UiStyle::Classic { pal.sel_text } else { pal.text };
        let m = mark_pos(&pal, &r);
        ui.painter().add(Shape::line(
            vec![m + egui::vec2(-4.0, 0.0), m + egui::vec2(-1.5, 3.0), m + egui::vec2(4.0, -3.5)],
            Stroke::new(if pal.style == UiStyle::Classic { 2.0 } else { 1.5 }, c),
        ));
    }
    r
}

pub fn menu_radio(ui: &mut Ui, selected: bool, text: &str, shortcut: &str) -> Response {
    let pal = pal(ui.ctx());
    let r = menu_item(ui, None, text, shortcut, true);
    if selected {
        let c = if r.hovered() && pal.style == UiStyle::Classic { pal.sel_text } else { pal.text };
        ui.painter().circle_filled(mark_pos(&pal, &r), 3.0, c);
    }
    r
}

/// Submenú alineado con los elementos de `menu_item` (deja sitio a la columna de iconos).
pub fn submenu<R>(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<Option<R>> {
    let pad = match style() {
        UiStyle::Classic => 22.0,
        UiStyle::Win10 => 22.0,
        UiStyle::Win11 => 28.0,
    };
    let mut job = egui::text::LayoutJob::default();
    job.append(text, pad, egui::TextFormat { font_id: egui::FontId::proportional(if classic() { 13.0 } else { 13.5 }), color: pal(ui.ctx()).text, ..Default::default() });
    ui.menu_button(job, add)
}
