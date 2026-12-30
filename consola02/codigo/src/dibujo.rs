//! Dibujo por software: glifos, capa de texto, fondos animados y efectos CRT.

use crate::estilos::{DefFuente, Fondo, Paleta, FUENTES, F_JAPON};
use std::collections::HashMap;
use std::rc::Rc;

// --- Colores ---
#[inline]
pub fn mezcla(a: u32, b: u32, t: u32) -> u32 {
    // t en 0..=256
    let rb = ((a & 0xFF00FF) * (256 - t) + (b & 0xFF00FF) * t) >> 8;
    let g = ((a & 0x00FF00) * (256 - t) + (b & 0x00FF00) * t) >> 8;
    (rb & 0xFF00FF) | (g & 0x00FF00)
}
#[inline]
fn escala(a: u32, t: u32) -> u32 {
    let rb = ((a & 0xFF00FF) * t) >> 8;
    let g = ((a & 0x00FF00) * t) >> 8;
    (rb & 0xFF00FF) | (g & 0x00FF00)
}
#[inline]
fn suma(a: u32, b: u32) -> u32 {
    let r = ((a >> 16) & 255) + ((b >> 16) & 255);
    let g = ((a >> 8) & 255) + ((b >> 8) & 255);
    let c = (a & 255) + (b & 255);
    (r.min(255) << 16) | (g.min(255) << 8) | c.min(255)
}
pub fn es_claro(c: u32) -> bool {
    ((c >> 16) & 255) * 3 + ((c >> 8) & 255) * 6 + (c & 255) > 1100
}

// --- Azar ---
pub struct Azar(pub u32);
impl Azar {
    pub fn sig(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    pub fn hasta(&mut self, n: usize) -> usize {
        (self.sig() >> 4) as usize % n.max(1)
    }
}

// --- Fuentes ---
pub struct Glifo {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    m: Vec<u8>,
}

pub struct Letra {
    font: Rc<fontdue::Font>,
    pub id: usize,
    pub cw: i32,
    pub lh: i32,
    px: f32,
    base: i32,
    cache: HashMap<char, Rc<Glifo>>,
}

pub struct Fuentes(Vec<Option<(Rc<fontdue::Font>, f32)>>);

impl Fuentes {
    pub fn nueva() -> Self {
        Fuentes(FUENTES.iter().map(|_| None).collect())
    }
    /// Carga la fuente recién cuando hace falta.
    pub fn letra(&mut self, id: usize, cw: i32, lh: i32) -> Letra {
        let (font, avance) = self.0[id]
            .get_or_insert_with(|| {
                let d: &DefFuente = &FUENTES[id];
                let f = fontdue::Font::from_bytes(d.datos, fontdue::FontSettings::default())
                    .expect("fuente embebida inválida");
                let a = f.metrics('A', 100.0).advance_width / 100.0;
                (Rc::new(f), a)
            })
            .clone();
        let px = cw as f32 / avance;
        let (asc, desc) = font
            .horizontal_line_metrics(px)
            .map_or((px * 0.8, -px * 0.2), |m| (m.ascent, m.descent));
        let base = ((lh as f32 - (asc - desc)) / 2.0 + asc).round() as i32;
        Letra { font, id, cw, lh, px, base, cache: HashMap::new() }
    }
}

impl Letra {
    fn glifo(&mut self, c: char) -> Rc<Glifo> {
        if let Some(g) = self.cache.get(&c) {
            return g.clone();
        }
        let g = Rc::new(match simbolo(c, self.cw, self.lh) {
            Some(m) => Glifo { x: 0, y: 0, w: self.cw, h: self.lh, m },
            None => {
                let c = if self.font.lookup_glyph_index(c) == 0 && c != ' ' { '?' } else { c };
                let (m, b) = self.font.rasterize(c, self.px);
                Glifo {
                    x: m.xmin,
                    y: self.base - m.height as i32 - m.ymin,
                    w: m.width as i32,
                    h: m.height as i32,
                    m: b,
                }
            }
        });
        self.cache.insert(c, g.clone());
        g
    }
}

/// Símbolos gráficos generados a mano: así las líneas y los bloques empalman
/// perfecto con cualquier fuente y a cualquier tamaño.
fn simbolo(c: char, w: i32, h: i32) -> Option<Vec<u8>> {
    let mut m = vec![0u8; (w * h) as usize];
    let mut rect = |x0: i32, y0: i32, x1: i32, y1: i32, v: u8| {
        for y in y0.max(0)..y1.min(h) {
            for x in x0.max(0)..x1.min(w) {
                m[(y * w + x) as usize] = v;
            }
        }
    };
    let t = (w / 8).max(1);
    let (cx, cy) = ((w - t) / 2, (h - t) / 2);
    let bh = (w * 3 / 2).min(h - 2).max(4); // alto de bloque
    let by = (h - bh) / 2;
    let d = (t + 1).max(w / 5);
    match c {
        '█' => rect(0, by, w, by + bh, 255),
        '░' => rect(0, by, w, by + bh, 60),
        '■' => rect(w / 8, by + bh / 8, w - w / 8, by + bh - bh / 8, 255),
        '·' => rect(cx, cy, cx + t.max(2), cy + t.max(2), 255),
        '─' => rect(0, cy, w, cy + t, 255),
        '│' => rect(cx, 0, cx + t, h, 255),
        '┌' | '┐' | '└' | '┘' => {
            let der = c == '┌' || c == '└';
            let abajo = c == '┌' || c == '┐';
            if der { rect(cx, cy, w, cy + t, 255) } else { rect(0, cy, cx + t, cy + t, 255) }
            if abajo { rect(cx, cy, cx + t, h, 255) } else { rect(cx, 0, cx + t, cy + t, 255) }
        }
        '═' => {
            rect(0, cy - d, w, cy - d + t, 255);
            rect(0, cy + d, w, cy + d + t, 255);
        }
        '║' => {
            rect(cx - d, 0, cx - d + t, h, 255);
            rect(cx + d, 0, cx + d + t, h, 255);
        }
        '╔' | '╗' | '╚' | '╝' => {
            let der = c == '╔' || c == '╚';
            let abajo = c == '╔' || c == '╗';
            for o in [d, -d] {
                // o = d: trazo exterior; o = -d: trazo interior
                let x = if der { cx - o } else { cx + o };
                let y = if abajo { cy - o } else { cy + o };
                if der { rect(x, y, w, y + t, 255) } else { rect(0, y, x + t, y + t, 255) }
                if abajo { rect(x, y, x + t, h, 255) } else { rect(x, 0, x + t, y + t, 255) }
            }
        }
        '▲' | '▼' => {
            for i in 0..bh {
                let k = if c == '▲' { i } else { bh - 1 - i };
                let a = ((k + 1) * w / bh).max(1);
                rect((w - a) / 2, by + i, (w - a) / 2 + a, by + i + 1, 255);
            }
        }
        '◀' | '▶' => {
            for i in 0..w {
                let k = if c == '◀' { i } else { w - 1 - i };
                let a = ((k + 1) * bh / w).max(1);
                rect(i, (h - a) / 2, i + 1, (h - a) / 2 + a, 255);
            }
        }
        _ => return None,
    }
    Some(m)
}

// --- Capa con transparencia donde va el texto ---
pub struct Capa {
    pub w: i32,
    pub h: i32,
    /// 0xAARRGGBB, sin premultiplicar.
    pub px: Vec<u32>,
    brillo: Vec<u32>,
    con_brillo: bool,
}

impl Capa {
    pub fn nueva() -> Self {
        Capa { w: 0, h: 0, px: vec![], brillo: vec![], con_brillo: false }
    }
    pub fn limpiar(&mut self, w: i32, h: i32) {
        self.w = w;
        self.h = h;
        self.px.clear();
        self.px.resize((w * h) as usize, 0);
        self.con_brillo = false;
    }
    #[inline]
    fn punto(&mut self, x: i32, y: i32, color: u32, a: u32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a == 0 {
            return;
        }
        let p = &mut self.px[(y * self.w + x) as usize];
        let ab = *p >> 24;
        if a >= 255 || ab == 0 {
            *p = (a.min(255) << 24) | color;
            return;
        }
        let ao = a + ab * (255 - a) / 255;
        *p = (ao << 24) | mezcla(*p & 0xFFFFFF, color, a * 256 / ao);
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, a: u32) {
        for j in y.max(0)..(y + h).min(self.h) {
            for i in x.max(0)..(x + w).min(self.w) {
                self.punto(i, j, color, a);
            }
        }
    }
    /// Rectángulo con puntas redondeadas (radio r).
    pub fn redondo(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, color: u32) {
        let r = r.min(h / 2).min(w / 2).max(0);
        let rf = r as f32;
        for j in 0..h {
            for i in 0..w {
                let dx = (r - i).max(i - (w - 1 - r)).max(0) as f32;
                let dy = (r - j).max(j - (h - 1 - r)).max(0) as f32;
                let a = if dx > 0.0 && dy > 0.0 {
                    ((rf + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0) * 255.0) as u32
                } else {
                    255
                };
                self.punto(x + i, y + j, color, a);
            }
        }
    }
    pub fn letra(&mut self, f: &mut Letra, c: char, x: i32, y: i32, color: u32) {
        if c == ' ' {
            return;
        }
        let g = f.glifo(c);
        for j in 0..g.h {
            for i in 0..g.w {
                let a = g.m[(j * g.w + i) as usize] as u32;
                if a > 0 {
                    self.punto(x + g.x + i, y + g.y + j, color, a);
                }
            }
        }
    }
    pub fn texto(&mut self, f: &mut Letra, s: &str, x: i32, y: i32, color: u32) -> i32 {
        let mut x = x;
        for c in s.chars() {
            self.letra(f, c, x, y, color);
            x += f.cw;
        }
        x
    }

    /// Resplandor de fósforo: desenfoque a 1/3 de resolución, ampliado una
    /// sola vez por cambio de texto (después cada cuadro sólo lo suma).
    pub fn calcular_brillo(&mut self, radio: i32) {
        const K: i32 = 3;
        let (w, h) = ((self.w + K - 1) / K, (self.h + K - 1) / K);
        let mut b = vec![[0u32; 3]; (w * h) as usize];
        for y in 0..self.h {
            for x in 0..self.w {
                let p = self.px[(y * self.w + x) as usize];
                let a = p >> 24;
                if a > 0 {
                    let d = &mut b[((y / K) * w + x / K) as usize];
                    d[0] += ((p >> 16) & 255) * a / 255;
                    d[1] += ((p >> 8) & 255) * a / 255;
                    d[2] += (p & 255) * a / 255;
                }
            }
        }
        let r = (radio / K).max(1);
        for _ in 0..2 {
            b = pasada(&b, w, h, r, true);
            b = pasada(&b, w, h, r, false);
        }
        self.brillo.clear();
        self.brillo.resize((self.w * self.h) as usize, 0);
        let mut i = 0;
        for y in 0..self.h {
            let (y0, fy) = ejes(y, K, h);
            let y1 = (y0 + 1).min(h - 1);
            for x in 0..self.w {
                let (x0, fx) = ejes(x, K, w);
                let x1 = (x0 + 1).min(w - 1);
                let (a, bb, c, d) = (
                    &b[(y0 * w + x0) as usize],
                    &b[(y0 * w + x1) as usize],
                    &b[(y1 * w + x0) as usize],
                    &b[(y1 * w + x1) as usize],
                );
                let mut v = 0;
                for k in 0..3 {
                    let s = (a[k] * (6 - fx) + bb[k] * fx) * (6 - fy)
                        + (c[k] * (6 - fx) + d[k] * fx) * fy;
                    // /36 interpolación, /9 promedio, x ~0.7 de intensidad
                    v = (v << 8) | (s * 7 / 10 / 324).min(255);
                }
                self.brillo[i] = v;
                i += 1;
            }
        }
        self.con_brillo = true;
    }
}

fn ejes(v: i32, k: i32, n: i32) -> (i32, u32) {
    // posición en sextos de celda chica, centrada
    let q = (v * 2 + 1 - k).max(0);
    ((q / (2 * k)).min(n - 1), (q % (2 * k)) as u32)
}

fn pasada(b: &[[u32; 3]], w: i32, h: i32, r: i32, horiz: bool) -> Vec<[u32; 3]> {
    let mut o = vec![[0u32; 3]; b.len()];
    let (n, m) = if horiz { (h, w) } else { (w, h) };
    let idx = |i: i32, j: i32| if horiz { (i * w + j) as usize } else { (j * w + i) as usize };
    let div = (2 * r + 1) as u32;
    for i in 0..n {
        let mut s = [0u32; 3];
        for j in 0..r.min(m) {
            for k in 0..3 {
                s[k] += b[idx(i, j)][k];
            }
        }
        for j in 0..m {
            for k in 0..3 {
                if j + r < m {
                    s[k] += b[idx(i, j + r)][k];
                }
                if j - r - 1 >= 0 {
                    s[k] -= b[idx(i, j - r - 1)][k];
                }
                o[idx(i, j)][k] = s[k] / div;
            }
        }
    }
    o
}

// --- Fondos animados ---
struct Gota {
    y: f32,
    vel: f32,
    largo: i32,
}

pub struct Escena {
    w: i32,
    h: i32,
    gotas: Vec<Gota>,
    simbolos: Vec<char>,
    estrellas: Vec<(f32, f32, f32)>,
    letra: Option<Letra>,
    azar: Azar,
    t: f32,
    tipo: Fondo,
}

impl Escena {
    pub fn nueva() -> Self {
        Escena {
            w: 0,
            h: 0,
            gotas: vec![],
            simbolos: vec![],
            estrellas: vec![],
            letra: None,
            azar: Azar(0x9E3779B9),
            t: 0.0,
            tipo: Fondo::Liso,
        }
    }

    pub fn animado(tipo: Fondo) -> bool {
        !matches!(tipo, Fondo::Liso | Fondo::Papel)
    }

    /// Dibuja el fondo. `dt` = segundos desde el cuadro anterior (0 = quieto).
    pub fn pintar(
        &mut self,
        out: &mut [u32],
        w: i32,
        h: i32,
        tipo: Fondo,
        pal: &Paleta,
        dt: f32,
        lh: i32,
        cpu: f32,
        fuentes: &mut Fuentes,
    ) {
        let nuevo = self.w != w || self.h != h || self.tipo != tipo;
        self.w = w;
        self.h = h;
        self.tipo = tipo;
        self.t += dt;
        out.fill(pal.fondo);
        match tipo {
            Fondo::Liso => {}
            Fondo::Lluvia | Fondo::Binario => self.lluvia(out, pal, dt, nuevo, tipo, fuentes),
            Fondo::Estrellas => self.cielo(out, pal, dt, nuevo),
            Fondo::Rejilla => self.horizonte(out, pal),
            Fondo::Hud => self.hud(out, pal),
            Fondo::Papel => papel(out, w, h, pal, lh),
            Fondo::Ruido => self.ruido(out, pal),
            Fondo::Ondas => self.ondas(out, pal, cpu),
            Fondo::Terreno => self.terreno(out, pal),
        }
    }

    fn lluvia(
        &mut self,
        out: &mut [u32],
        pal: &Paleta,
        dt: f32,
        nuevo: bool,
        tipo: Fondo,
        fuentes: &mut Fuentes,
    ) {
        let (cw, ch) = (11, 17);
        let (cols, filas) = (self.w / cw + 1, self.h / ch + 1);
        let binario = tipo == Fondo::Binario;
        let azar = &mut self.azar;
        let signo = move |a: &mut Azar| {
            if binario {
                if a.hasta(2) == 0 { '0' } else { '1' }
            } else if a.hasta(6) == 0 {
                char::from(b'0' + a.hasta(10) as u8)
            } else {
                char::from_u32(0xFF66 + a.hasta(56) as u32).unwrap()
            }
        };
        if nuevo || self.letra.is_none() {
            self.letra = Some(fuentes.letra(F_JAPON, cw, ch));
            self.simbolos = (0..cols * filas).map(|_| signo(azar)).collect();
            self.gotas = (0..cols)
                .map(|_| Gota {
                    y: azar.hasta((filas * 2) as usize) as f32 - filas as f32 * 0.5,
                    vel: 4.0 + azar.hasta(90) as f32 / 10.0,
                    largo: 8 + azar.hasta(18) as i32,
                })
                .collect();
        }
        if dt > 0.0 {
            for _ in 0..(cols * filas / 60 + 1) {
                let i = azar.hasta(self.simbolos.len());
                self.simbolos[i] = signo(azar);
            }
        }
        let f = self.letra.as_mut().unwrap();
        let k = if binario { 0.6 } else { 1.0 };
        for (c, g) in self.gotas.iter_mut().enumerate() {
            g.y += g.vel * k * dt;
            if (g.y as i32) - g.largo > filas {
                g.y = -(azar.hasta(12) as f32);
                g.vel = 4.0 + azar.hasta(90) as f32 / 10.0;
                g.largo = 8 + azar.hasta(18) as i32;
            }
            let cab = g.y.floor() as i32;
            for i in 0..g.largo {
                let fila = cab - i;
                if fila < 0 || fila >= filas {
                    continue;
                }
                let (color, a) = if i == 0 {
                    (pal.titulo, 215)
                } else {
                    (pal.barra, (190 * (g.largo - i) / g.largo) as u32)
                };
                let gl = f.glifo(self.simbolos[(fila * cols) as usize + c]);
                let (x0, y0) = (c as i32 * cw + gl.x, fila * ch + gl.y);
                for y in 0..gl.h {
                    for x in 0..gl.w {
                        let v = gl.m[(y * gl.w + x) as usize] as u32;
                        let (px, py) = (x0 + x, y0 + y);
                        if v > 0 && px >= 0 && px < self.w && py >= 0 && py < self.h {
                            let o = &mut out[(py * self.w + px) as usize];
                            *o = mezcla(*o, color, v * a / 255);
                        }
                    }
                }
            }
        }
    }

    fn cielo(&mut self, out: &mut [u32], pal: &Paleta, dt: f32, nuevo: bool) {
        if nuevo {
            let n = (self.w * self.h / 3500).clamp(40, 500);
            self.estrellas = (0..n)
                .map(|_| {
                    (
                        self.azar.hasta(self.w as usize) as f32,
                        self.azar.hasta(self.h as usize) as f32,
                        0.15 + self.azar.hasta(100) as f32 / 118.0,
                    )
                })
                .collect();
        }
        for e in &mut self.estrellas {
            e.1 += e.2 * e.2 * 60.0 * dt;
            if e.1 >= self.h as f32 {
                e.1 = 0.0;
                e.0 = self.azar.hasta(self.w as usize) as f32;
            }
            let color = mezcla(pal.fondo, pal.texto, (e.2 * 200.0) as u32);
            let s = if e.2 > 0.75 { 2 } else { 1 };
            for y in 0..s {
                for x in 0..s {
                    let (px, py) = (e.0 as i32 + x, e.1 as i32 + y);
                    if px < self.w && py < self.h {
                        out[(py * self.w + px) as usize] = color;
                    }
                }
            }
        }
    }

    fn horizonte(&mut self, out: &mut [u32], pal: &Paleta) {
        let (w, h) = (self.w, self.h);
        let hz = h * 68 / 100;
        // Cielo en degradé
        for y in 0..hz {
            let c = mezcla(pal.fondo, pal.titulo, (y * y / hz.max(1) * 70 / hz.max(1)) as u32);
            out[(y * w) as usize..((y + 1) * w) as usize].fill(c);
        }
        // Sol con franjas
        let r = (w.min(h) as f32 * 0.27) as i32;
        let (cx, cy) = (w / 2, hz - r / 3);
        for y in (cy - r).max(0)..hz {
            let v = (y - (cy - r)) as f32 / (r + r / 3) as f32;
            if v > 0.45 && (y - cy).rem_euclid(r / 6 + 2) < (v * r as f32 / 14.0) as i32 {
                continue;
            }
            let dy = y - cy;
            let mx = ((r * r - dy * dy).max(0) as f32).sqrt() as i32;
            let c = mezcla(pal.alerta, pal.titulo, (v * 256.0).min(256.0) as u32);
            for x in (cx - mx).max(0)..(cx + mx).min(w) {
                let o = &mut out[(y * w + x) as usize];
                *o = mezcla(*o, c, 110);
            }
        }
        // Piso en perspectiva
        let prof = (h - hz).max(1) as f32;
        let fase = (self.t * 0.6).fract();
        for y in hz..h {
            let v = (y - hz) as f32 / prof;
            let c = mezcla(pal.fondo, pal.barra, 20);
            out[(y * w) as usize..((y + 1) * w) as usize].fill(c);
            let sep = w as f32 * (0.03 + 0.24 * v);
            let color = mezcla(pal.fondo, pal.barra, 70 + (110.0 * v) as u32);
            let mut k = -(((w / 2) as f32 / sep) as i32) - 1;
            while (k as f32) * sep <= (w / 2) as f32 {
                let x = cx + (k as f32 * sep) as i32;
                if x >= 0 && x < w {
                    out[(y * w + x) as usize] = color;
                }
                k += 1;
            }
        }
        for i in 0..12 {
            let z = (i as f32 + fase) / 12.0;
            let y = hz + (z * z * prof) as i32;
            if y < h {
                let color = mezcla(pal.fondo, pal.barra, 70 + (110.0 * z) as u32);
                out[(y * w) as usize..((y + 1) * w) as usize].fill(color);
            }
        }
    }

    fn hud(&mut self, out: &mut [u32], pal: &Paleta) {
        let (w, h) = (self.w, self.h);
        let paso = 26;
        let fino = mezcla(pal.fondo, pal.tenue, 60);
        let punto = mezcla(pal.fondo, pal.tenue, 200);
        let barrido = (self.t * 90.0) as i32 % (h + 160);
        for y in 0..h {
            let d = barrido - y;
            let extra = if (0..90).contains(&d) { (90 - d) as u32 / 2 } else { 0 };
            for x in 0..w {
                let (gx, gy) = (x % paso == 0, y % paso == 0);
                let mut c = if gx && gy {
                    punto
                } else if gx || gy {
                    fino
                } else {
                    pal.fondo
                };
                if extra > 0 {
                    c = mezcla(c, pal.barra, extra);
                }
                out[(y * w + x) as usize] = c;
            }
        }
        // Anillos giratorios
        let (cx, cy) = (w as f32 * 0.72, h as f32 * 0.62);
        for (i, r) in [0.16f32, 0.23, 0.31].iter().enumerate() {
            let r = r * w.min(h) as f32;
            let giro = self.t * (0.35 - 0.25 * i as f32);
            let n = (r * 6.3) as i32;
            for k in 0..n {
                let a = k as f32 / n as f32 * std::f32::consts::TAU;
                if (a / std::f32::consts::TAU * (3 + i * 2) as f32).fract() > 0.72 {
                    continue;
                }
                for g in 0..2 {
                    let rr = r + g as f32;
                    let (s, c) = (a + giro).sin_cos();
                    let (x, y) = ((cx + rr * c) as i32, (cy + rr * s) as i32);
                    if x >= 0 && x < w && y >= 0 && y < h {
                        let o = &mut out[(y * w + x) as usize];
                        *o = mezcla(*o, pal.titulo, 75);
                    }
                }
            }
        }
    }

    fn ruido(&mut self, out: &mut [u32], pal: &Paleta) {
        let (w, h) = (self.w, self.h);
        let banda = (self.t * 70.0) as i32 % (h * 2);
        let a = &mut self.azar;
        for y in 0..h {
            let d = (y - banda).abs();
            let f = 14 + if d < 60 { (60 - d) as u32 / 4 } else { 0 };
            for p in &mut out[(y * w) as usize..((y + 1) * w) as usize] {
                *p = mezcla(pal.fondo, pal.barra, f + (a.sig() >> 28));
            }
        }
    }

    /// Relieve de alambre en perspectiva que avanza hacia el espectador.
    fn terreno(&mut self, out: &mut [u32], pal: &Paleta) {
        const FILAS: i32 = 26;
        let (w, h) = (self.w, self.h);
        let hz = h as f32 * 0.50;
        let avance = self.t * 0.9;
        // Altura mínima ya dibujada por columna: oculta lo que queda detrás.
        let mut tope = vec![h; w as usize];
        let mut previa: Vec<i32> = vec![];
        for i in 0..FILAS {
            // De adelante hacia atrás.
            let z = 1.0 + i as f32 - avance.fract();
            let mundo = i as f32 + avance.floor();
            let k = 1.0 / (0.55 + z * 0.16);
            let base = hz + (h as f32 - hz) * k * 0.62;
            let luz = (190.0 * k).clamp(26.0, 170.0) as u32;
            let color = mezcla(pal.fondo, pal.barra, luz);
            let mut fila = Vec::with_capacity(w as usize);
            for x in 0..w {
                let u = (x as f32 / w as f32 - 0.5) * 9.0 / k;
                let r = (u * 0.9 + mundo * 0.35).sin() * 0.5
                    + (u * 1.9 - mundo * 0.55).sin() * 0.3
                    + (u * 4.3 + mundo * 1.3).sin() * 0.13;
                // Valle al centro, por donde pasa la nave.
                let valle = (u.abs() / 5.0).min(1.0) * 0.8 + 0.2;
                fila.push((base - (r + 0.75).max(0.0) * valle * h as f32 * 0.17 * k) as i32);
            }
            for x in 0..w as usize {
                let y = fila[x];
                let y0 = if x > 0 { fila[x - 1] } else { y };
                for yy in y.min(y0)..=y.max(y0) {
                    if yy >= 0 && yy < tope[x] {
                        out[(yy * w) as usize + x] = color;
                    }
                }
            }
            // Líneas de profundidad entre esta fila y la anterior.
            if !previa.is_empty() {
                let sep = 0.75 * k * w as f32 / 9.0;
                let n = (w as f32 / 2.0 / sep) as i32;
                let k0 = 1.0 / (0.55 + (z - 1.0) * 0.16);
                for c in -n..=n {
                    let xa = w as f32 / 2.0 + c as f32 * sep;
                    let xb = w as f32 / 2.0 + c as f32 * sep * k0 / k;
                    if xb < 0.0 || xb >= w as f32 || xa < 0.0 || xa >= w as f32 {
                        continue;
                    }
                    let (ya, yb) = (fila[xa as usize], previa[xb as usize]);
                    for yy in ya..yb {
                        let t = (yy - ya) as f32 / (yb - ya) as f32;
                        let x = (xa + (xb - xa) * t) as usize;
                        if yy >= 0 && yy < tope[x] {
                            out[(yy * w) as usize + x] = mezcla(pal.fondo, color, 150);
                        }
                    }
                }
            }
            for x in 0..w as usize {
                tope[x] = tope[x].min(fila[x]);
            }
            previa = fila;
        }
    }

    fn ondas(&mut self, out: &mut [u32], pal: &Paleta, cpu: f32) {
        let (w, h) = (self.w, self.h);
        let fino = mezcla(pal.fondo, pal.tenue, 70);
        for y in 0..h {
            for x in 0..w {
                if (x % 40 == 0 && y % 4 == 0) || (y % 40 == 0 && x % 4 == 0) {
                    out[(y * w + x) as usize] = fino;
                }
            }
        }
        let amp = h as f32 * (0.05 + 0.13 * cpu / 100.0);
        for (i, (frec, vel, color)) in [
            (2.0, 1.6, pal.barra),
            (3.1, -1.1, pal.titulo),
            (5.3, 2.3, pal.alerta),
        ]
        .into_iter()
        .enumerate()
        {
            let mut ant = None;
            for x in 0..w {
                let u = x as f32 / w as f32 * std::f32::consts::TAU;
                let env = (x as f32 / w as f32 * std::f32::consts::PI).sin();
                let y = h as f32 * (0.3 + 0.24 * i as f32)
                    + amp * env * ((u * frec + self.t * vel).sin()
                        + 0.35 * (u * frec * 2.7 - self.t * vel * 1.7).sin());
                let y = (y as i32).clamp(0, h - 1);
                let y0 = ant.unwrap_or(y);
                for yy in y.min(y0)..=(y.max(y0) + 1).min(h - 1) {
                    let o = &mut out[(yy * w + x) as usize];
                    *o = mezcla(*o, color, 110);
                }
                ant = Some(y);
            }
        }
    }
}

fn papel(out: &mut [u32], w: i32, h: i32, pal: &Paleta, lh: i32) {
    let franja = mezcla(pal.fondo, pal.barra, 34);
    let hueco = mezcla(pal.fondo, 0x000000, 170);
    let borde = mezcla(pal.fondo, pal.tenue, 110);
    let alto = lh * 3;
    for y in 0..h {
        let fila = (y * w) as usize;
        if (y / alto) % 2 == 1 {
            out[fila..fila + w as usize].fill(franja);
        }
        for x in [16, w - 17] {
            if x > 0 && x < w && y % 4 < 2 {
                out[fila + x as usize] = borde;
            }
        }
        // Perforaciones laterales
        let dy = y % 24 - 12;
        for cx in [8, w - 9] {
            for x in cx - 4..=cx + 4 {
                if x >= 0 && x < w && (x - cx) * (x - cx) + dy * dy <= 17 {
                    out[fila + x as usize] = hueco;
                }
            }
        }
    }
}

// --- Composición final ---
pub struct Tubo {
    w: i32,
    h: i32,
    /// Por píxel: índice de origen, fracciones x/y (0..=256) y sombra.
    mapa: Vec<(u32, u16, u16, u16)>,
    aux: Vec<u32>,
}

impl Tubo {
    pub fn nuevo() -> Self {
        Tubo { w: 0, h: 0, mapa: vec![], aux: vec![] }
    }

    pub fn componer(
        &mut self,
        out: &mut Vec<u32>,
        capa: &Capa,
        velos: &[(i32, i32, i32, i32)],
        pal: &Paleta,
        lineas: bool,
        curva: bool,
    ) {
        let (w, h) = (capa.w, capa.h);
        // Velo: apaga el fondo animado detrás del texto para que se lea.
        for &(x, y, vw, vh) in velos {
            for j in y.max(0)..(y + vh).min(h) {
                let (a, b) = (x.max(0), (x + vw).min(w));
                if a < b {
                    for p in &mut out[(j * w + a) as usize..(j * w + b) as usize] {
                        *p = mezcla(*p, pal.fondo, 176);
                    }
                }
            }
        }
        for (p, &c) in out.iter_mut().zip(&capa.px) {
            let a = c >> 24;
            if a > 0 {
                *p = mezcla(*p, c & 0xFFFFFF, a + (a >> 7));
            }
        }
        if capa.con_brillo {
            for ((p, &b), &c) in out.iter_mut().zip(&capa.brillo).zip(&capa.px) {
                if b > 0 {
                    // Sobre lo ya pintado suma menos: el texto queda nítido.
                    *p = suma(*p, escala(b, 256 - (c >> 24) * 9 / 10));
                }
            }
        }
        if lineas {
            let oscuro = if es_claro(pal.fondo) { 236 } else { 178 };
            for y in (0..h).filter(|y| y % 3 == 2) {
                for p in &mut out[(y * w) as usize..((y + 1) * w) as usize] {
                    *p = escala(*p, oscuro);
                }
            }
        }
        if curva {
            self.preparar(w, h);
            self.aux.clear();
            self.aux.extend(self.mapa.iter().map(|&(i, fx, fy, s)| {
                if s == 0 {
                    return 0;
                }
                let (i, w, fx) = (i as usize, w as usize, fx as u32);
                let arriba = mezcla(out[i], out[i + 1], fx);
                let abajo = mezcla(out[i + w], out[i + w + 1], fx);
                escala(mezcla(arriba, abajo, fy as u32), s as u32)
            }));
            std::mem::swap(out, &mut self.aux);
        }
    }

    fn preparar(&mut self, w: i32, h: i32) {
        if self.w == w && self.h == h {
            return;
        }
        self.w = w;
        self.h = h;
        self.mapa.clear();
        let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
        for y in 0..h {
            let ny = (y as f32 + 0.5 - hh) / hh;
            for x in 0..w {
                let nx = (x as f32 + 0.5 - hw) / hw;
                let sx = nx * (1.0 + 0.035 * ny * ny);
                let sy = ny * (1.0 + 0.03 * nx * nx);
                let borde = ((1.0 - sx.abs()) * hw).min((1.0 - sy.abs()) * hh);
                if borde <= 0.0 {
                    self.mapa.push((0, 0, 0, 0));
                    continue;
                }
                let px = ((sx + 1.0) * hw - 0.5).clamp(0.0, w as f32 - 1.01);
                let py = ((sy + 1.0) * hh - 0.5).clamp(0.0, h as f32 - 1.01);
                let vin = 1.0 - 0.33 * (nx * nx * ny * ny).sqrt() - 0.10 * (nx * nx + ny * ny) / 2.0;
                let s = (256.0 * vin * (borde / 3.0).min(1.0)) as u32;
                let i = py as i32 * w + (px as i32).min(w - 2);
                let (fx, fy) = ((px.fract() * 256.0) as u16, (py.fract() * 256.0) as u16);
                self.mapa.push((i as u32, fx, fy, s.max(1) as u16));
            }
        }
    }
}
