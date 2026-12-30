//! Aspecto clásico (gris 3D de los 90) y modo oscuro; iconos vectoriales propios.

use eframe::egui::{
    self, epaint::CornerRadius, Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    Widget,
};

#[derive(Clone, Copy)]
pub struct Pal {
    pub dark: bool,
    pub face: Color32,     // gris de los controles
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
}

pub const LIGHT: Pal = Pal {
    dark: false,
    face: Color32::from_rgb(0xC0, 0xC0, 0xC0),
    light: Color32::from_rgb(0xDF, 0xDF, 0xDF),
    hilight: Color32::WHITE,
    shadow: Color32::from_rgb(0x80, 0x80, 0x80),
    dkshadow: Color32::BLACK,
    window: Color32::WHITE,
    text: Color32::BLACK,
    gray_text: Color32::from_rgb(0x80, 0x80, 0x80),
    sel: Color32::from_rgb(0x00, 0x00, 0x80),
    sel_text: Color32::WHITE,
    title_a: Color32::from_rgb(0x00, 0x00, 0x80),
    title_b: Color32::from_rgb(0x10, 0x84, 0xD0),
};

pub const DARK: Pal = Pal {
    dark: true,
    face: Color32::from_rgb(0x35, 0x37, 0x3B),
    light: Color32::from_rgb(0x4A, 0x4D, 0x52),
    hilight: Color32::from_rgb(0x5E, 0x62, 0x68),
    shadow: Color32::from_rgb(0x22, 0x23, 0x26),
    dkshadow: Color32::from_rgb(0x10, 0x10, 0x12),
    window: Color32::from_rgb(0x1F, 0x20, 0x23),
    text: Color32::from_rgb(0xE4, 0xE4, 0xE4),
    gray_text: Color32::from_rgb(0x8A, 0x8D, 0x92),
    sel: Color32::from_rgb(0x2A, 0x5A, 0x9C),
    sel_text: Color32::WHITE,
    title_a: Color32::from_rgb(0x1C, 0x2E, 0x52),
    title_b: Color32::from_rgb(0x2E, 0x55, 0x8E),
};

pub fn pal(ctx: &egui::Context) -> Pal {
    if ctx.style().visuals.dark_mode {
        DARK
    } else {
        LIGHT
    }
}

pub fn apply(ctx: &egui::Context, dark: bool, scale: f32) {
    let p = if dark { DARK } else { LIGHT };
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let r0 = CornerRadius::ZERO;
    v.window_corner_radius = r0;
    v.menu_corner_radius = r0;
    v.panel_fill = p.face;
    v.window_fill = p.face;
    v.faint_bg_color = if dark { Color32::from_rgb(0x26, 0x27, 0x2A) } else { Color32::from_rgb(0xF2, 0xF2, 0xF2) };
    v.extreme_bg_color = p.window;
    v.code_bg_color = p.window;
    v.window_stroke = Stroke::new(1.0, p.dkshadow);
    v.window_shadow = egui::epaint::Shadow { offset: [2, 2], blur: 0, spread: 0, color: Color32::from_black_alpha(90) };
    v.popup_shadow = egui::epaint::Shadow { offset: [2, 2], blur: 0, spread: 0, color: Color32::from_black_alpha(90) };
    v.selection.bg_fill = p.sel;
    v.selection.stroke = Stroke::new(1.0, p.sel_text);
    v.hyperlink_color = if dark { Color32::from_rgb(0x7A, 0xB4, 0xFF) } else { Color32::from_rgb(0, 0, 0xEE) };
    v.override_text_color = Some(p.text);
    v.striped = false;
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.5 };
    v.indent_has_left_vline = true;
    v.collapsing_header_frame = false;
    let w = &mut v.widgets;
    for (ws, fill, stroke) in [
        (&mut w.noninteractive, p.face, p.shadow),
        (&mut w.inactive, p.face, p.shadow),
        (&mut w.hovered, if dark { p.light } else { Color32::from_rgb(0xD4, 0xD0, 0xC8) }, p.dkshadow),
        (&mut w.active, p.shadow, p.dkshadow),
        (&mut w.open, p.face, p.dkshadow),
    ] {
        ws.corner_radius = r0;
        ws.bg_fill = fill;
        ws.weak_bg_fill = fill;
        ws.bg_stroke = Stroke::new(1.0, stroke);
        ws.fg_stroke = Stroke::new(1.0, p.text);
        ws.expansion = 0.0;
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.shadow);
    w.active.fg_stroke = Stroke::new(1.0, p.text);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.menu_margin = egui::Margin::same(3);
        s.spacing.window_margin = egui::Margin::same(8);
        s.spacing.interact_size.y = 20.0;
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 14.0;
        s.spacing.scroll.floating = false;
        s.interaction.tooltip_delay = 0.5;
        use egui::{FontFamily::Proportional, FontId, TextStyle};
        s.text_styles = [
            (TextStyle::Small, FontId::new(10.5, Proportional)),
            (TextStyle::Body, FontId::new(13.0, Proportional)),
            (TextStyle::Button, FontId::new(13.0, Proportional)),
            (TextStyle::Heading, FontId::new(17.0, Proportional)),
            (TextStyle::Monospace, FontId::new(12.5, egui::FontFamily::Monospace)),
        ]
        .into();
    });
    ctx.set_zoom_factor(scale.clamp(0.75, 2.5));
}

/// Bisel 3D: `raised` = relieve; si no, hundido.
pub fn bevel(p: &Painter, r: Rect, pal: &Pal, raised: bool, double: bool) {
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

/// Botón clásico con bisel.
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
        let color = if self.enabled { pal.text } else { pal.gray_text };
        let galley = ui.painter().layout_no_wrap(self.text.to_string(), font, color);
        let size = egui::vec2((galley.size().x + 20.0).max(self.min_w), 23.0);
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(size, sense);
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            p.rect_filled(rect, 0.0, pal.face);
            let down = resp.is_pointer_button_down_on();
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
    let s = Stroke::new(1.0, c);
    let mut shapes = vec![];
    shapes.extend(Shape::dotted_line(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], c, 2.0, 0.5));
    let _ = s;
    p.extend(shapes);
}

/// Marco hundido (para listas, vistas previas, etc.).
pub fn sunken_frame(ui: &mut Ui, fill: Color32, add: impl FnOnce(&mut Ui)) -> Response {
    let pal = pal(ui.ctx());
    let fr = egui::Frame::new().fill(fill).inner_margin(egui::Margin::same(2));
    let r = fr.show(ui, add);
    bevel(ui.painter(), r.response.rect, &pal, false, true);
    r.response
}

/// Barra de título degradada para los paneles (como las ventanas clásicas).
pub fn caption_bar(ui: &mut Ui, text: &str, active: bool) -> Response {
    let pal = pal(ui.ctx());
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

/// Botón de barra de herramientas (plano, en relieve al pasar el ratón).
pub fn tool_button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool, checked: bool) -> Response {
    let pal = pal(ui.ctx());
    let size = egui::vec2(26.0, 24.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let down = resp.is_pointer_button_down_on();
        if checked && !down {
            p.rect_filled(rect.shrink(1.0), 0.0, if pal.dark { pal.light } else { Color32::from_rgb(0xE0, 0xE0, 0xE0) });
            bevel(p, rect, &pal, false, false);
        } else if down {
            bevel(p, rect, &pal, false, false);
        } else if resp.hovered() && enabled {
            bevel(p, rect, &pal, true, false);
        }
        let off = if down || checked { egui::vec2(1.0, 1.0) } else { Vec2::ZERO };
        let ir = Rect::from_center_size(rect.center() + off, egui::vec2(16.0, 16.0));
        paint_icon(p, ir, icon, pal.dark, enabled);
    }
    resp.on_hover_text(tip)
}

pub fn toolbar_separator(ui: &mut Ui) {
    let pal = pal(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(egui::vec2(6.0, 22.0), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment([Pos2::new(x - 0.5, rect.top()), Pos2::new(x - 0.5, rect.bottom())], Stroke::new(1.0, pal.shadow));
    ui.painter().line_segment([Pos2::new(x + 0.5, rect.top()), Pos2::new(x + 0.5, rect.bottom())], Stroke::new(1.0, pal.hilight));
}

/// Panel de la barra de estado (hundido).
pub fn status_cell(ui: &mut Ui, text: &str, width: f32) {
    let pal = pal(ui.ctx());
    let w = if width <= 0.0 { ui.available_width() } else { width };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 19.0), Sense::hover());
    bevel(ui.painter(), rect, &pal, false, false);
    let clip = ui.painter().with_clip_rect(rect.shrink(2.0));
    clip.text(rect.left_center() + egui::vec2(4.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(12.0), pal.text);
}

/// Icono pequeño junto a un texto, para los menús.
pub fn menu_item(ui: &mut Ui, icon: Option<Icon>, text: &str, shortcut: &str, enabled: bool) -> Response {
    let pal = pal(ui.ctx());
    let font = egui::FontId::proportional(13.0);
    let h = 21.0;
    let w = ui.available_width().max(250.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hot = resp.hovered() && enabled;
        if hot {
            p.rect_filled(rect, 0.0, pal.sel);
        }
        let c = if !enabled {
            pal.gray_text
        } else if hot {
            pal.sel_text
        } else {
            pal.text
        };
        if let Some(ic) = icon {
            paint_icon(p, Rect::from_min_size(rect.min + egui::vec2(4.0, 2.5), egui::vec2(16.0, 16.0)), ic, pal.dark || hot, enabled);
        }
        p.text(rect.left_center() + egui::vec2(28.0, 0.0), egui::Align2::LEFT_CENTER, text, font.clone(), c);
        if !shortcut.is_empty() {
            p.text(rect.right_center() - egui::vec2(10.0, 0.0), egui::Align2::RIGHT_CENTER, shortcut, font, c);
        }
    }
    resp
}

pub fn menu_check(ui: &mut Ui, checked: bool, text: &str, shortcut: &str) -> Response {
    let pal = pal(ui.ctx());
    let r = menu_item(ui, None, text, shortcut, true);
    if checked {
        let c = if r.hovered() { pal.sel_text } else { pal.text };
        let m = r.rect.left_center() + egui::vec2(12.0, 0.0);
        ui.painter().add(Shape::line(
            vec![m + egui::vec2(-4.0, 0.0), m + egui::vec2(-1.5, 3.0), m + egui::vec2(4.0, -3.5)],
            Stroke::new(2.0, c),
        ));
    }
    r
}

pub fn menu_radio(ui: &mut Ui, selected: bool, text: &str, shortcut: &str) -> Response {
    let pal = pal(ui.ctx());
    let r = menu_item(ui, None, text, shortcut, true);
    if selected {
        let c = if r.hovered() { pal.sel_text } else { pal.text };
        ui.painter().circle_filled(r.rect.left_center() + egui::vec2(12.0, 0.0), 3.0, c);
    }
    r
}
