//! Contenido del monitor (secciones y líneas) y su maquetación en columnas.

use crate::datos::Datos;
use crate::dibujo::{mezcla, Capa, Letra};
use crate::estilos::{Barra, Estilo, Marco, Paleta, RADAR};

/// Ancho útil de una sección, en caracteres, y ancho total con márgenes.
pub const ANCHO: usize = 54;
pub const TOTAL: usize = ANCHO + 4;

#[derive(Clone, Copy)]
pub enum Rol {
    Texto,
    Titulo,
    Barra,
    Tenue,
}

pub struct Medidor {
    etiqueta: String,
    pct: f32,
    celdas: usize,
}

pub enum Linea {
    Texto(Vec<(String, Rol)>),
    Medidores(Vec<Medidor>),
    /// Historial (0..1) que ocupa varias filas.
    Grafico(Vec<f32>, usize),
}

pub struct Seccion {
    titulo: &'static str,
    lineas: Vec<Linea>,
}

impl Seccion {
    fn alto(&self) -> usize {
        2 + self
            .lineas
            .iter()
            .map(|l| if let Linea::Grafico(_, n) = l { *n } else { 1 })
            .sum::<usize>()
    }
}

pub struct Contexto<'a> {
    pub d: &'a Datos,
    pub hist_cpu: &'a [f32],
    pub hist_red: &'a [f32],
    pub hora: String,
    pub ejecucion: u64,
    pub giro: usize,
}

fn bytes(b: f64) -> String {
    if b < 1024.0 {
        format!("{b:.0} B")
    } else if b < 1048576.0 {
        format!("{:.1} KB", b / 1024.0)
    } else if b < 1073741824.0 {
        format!("{:.1} MB", b / 1048576.0)
    } else if b < 1099511627776.0 {
        format!("{:.2} GB", b / 1073741824.0)
    } else {
        format!("{:.2} TB", b / 1099511627776.0)
    }
}

fn miles(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    o
}

fn corta(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.into()
    } else {
        let mut o: String = s.chars().take(n.saturating_sub(1)).collect();
        o.push('~');
        o
    }
}

fn par(a: impl Into<String>, b: impl Into<String>) -> Linea {
    Linea::Texto(vec![(a.into(), Rol::Tenue), (b.into(), Rol::Texto)])
}

fn medidor(etiqueta: String, pct: f32, ancho: usize) -> Medidor {
    let celdas = ancho.saturating_sub(etiqueta.chars().count() + 2);
    Medidor { etiqueta, pct: pct.clamp(0.0, 100.0), celdas }
}

fn duracion(s: u64) -> String {
    let (d, h, m, s) = (s / 86400, s / 3600 % 24, s / 60 % 60, s % 60);
    if d > 0 { format!("{d}d {h}h {m}m {s}s") } else { format!("{h}h {m}m {s}s") }
}

pub fn secciones(c: &Contexto, e: &Estilo) -> Vec<Seccion> {
    let d = c.d;
    let mut v = Vec::new();

    // --- CPU ---
    let mut l = vec![par("Modelo: ", corta(&d.modelo, ANCHO - 8))];
    let mut f = format!("{:.0} MHz", d.frec);
    match (d.frec_min > 0.0, d.frec_max > 0.0) {
        (true, true) => f += &format!(" (mín {:.0}, máx {:.0})", d.frec_min, d.frec_max),
        (false, true) => f += &format!(" (máx {:.0})", d.frec_max),
        _ => {}
    }
    if let Some(t) = d.temp {
        f += &format!("  {t:.0}°C");
    }
    l.push(par("Frecuencia: ", f));
    let n = d.nucleos.len();
    // Muchos núcleos: se agrupan de a 2 o de a 3 por renglón.
    let por_fila = if n <= 8 { 1 } else if n <= 32 { 2 } else { 3 };
    let ancho = (ANCHO - (por_fila - 1) * 2) / por_fila;
    let filas = n.div_ceil(por_fila);
    for i in 0..filas {
        let fila = (0..por_fila)
            .filter_map(|k| {
                let j = i + k * filas;
                let u = *d.nucleos.get(j)?;
                let et = match por_fila {
                    1 => format!("NÚCLEO {j:02}: {u:5.1}% "),
                    2 => format!("N{j:02} {u:5.1}% "),
                    _ => format!("{j:03}{u:4.0}% "),
                };
                Some(medidor(et, u, ancho))
            })
            .collect();
        l.push(Linea::Medidores(fila));
    }
    l.push(Linea::Medidores(vec![medidor(format!("CPU TOTAL: {:5.1}% ", d.cpu), d.cpu, ANCHO)]));
    l.push(Linea::Grafico(c.hist_cpu.iter().map(|x| x / 100.0).collect(), 2));
    v.push(Seccion { titulo: "CPU", lineas: l });

    // --- RAM ---
    let mb = |b: u64| miles(b / 1048576);
    let pct = |a: u64, b: u64| a as f32 * 100.0 / b.max(1) as f32;
    let u = pct(d.ram_usada, d.ram_total);
    let mut l = vec![
        par("En uso: ", format!("{} MB / {} MB", mb(d.ram_usada), mb(d.ram_total))),
        Linea::Medidores(vec![medidor(format!("RAM:       {u:5.1}% "), u, ANCHO)]),
    ];
    if d.swap_total > 0 {
        let u = pct(d.swap_usada, d.swap_total);
        l.push(Linea::Medidores(vec![medidor(format!("SWAP:      {u:5.1}% "), u, ANCHO)]));
    }
    v.push(Seccion { titulo: "RAM", lineas: l });

    // --- Discos ---
    if !d.discos.is_empty() {
        let l = d
            .discos
            .iter()
            .map(|k| {
                let u = pct(k.usado, k.total);
                let tam = format!("{} / {}", bytes(k.usado as f64), bytes(k.total as f64));
                let et = format!("{:<9} {tam:>21} {u:3.0}% ", corta(&k.nombre, 9));
                Linea::Medidores(vec![medidor(et, u, ANCHO)])
            })
            .collect();
        v.push(Seccion { titulo: "DISCOS", lineas: l });
    }

    // --- Red ---
    let mut l = Vec::new();
    for r in &d.redes {
        l.push(Linea::Texto(vec![
            (format!("{:<20}", corta(&r.nombre, 19)), Rol::Texto),
            (if r.activa { "[UP]   " } else { "[DOWN] " }.into(), Rol::Titulo),
            (r.ip.clone(), Rol::Tenue),
        ]));
        if r.activa {
            let anima = |hay: bool, s: &str| if !hay || c.giro % 3 < 2 { s.to_string() } else { " ".into() };
            for (s, nom, vel, tot) in [
                ("▲", "SUBIDA", r.subida, r.total_subida),
                ("▼", "BAJADA", r.bajada, r.total_bajada),
            ] {
                l.push(Linea::Texto(vec![
                    (anima(vel > 0.0, s), Rol::Titulo),
                    (format!(" {nom} {:>14}", bytes(vel) + "/s"), Rol::Texto),
                    (format!("   Total: {}", bytes(tot as f64)), Rol::Tenue),
                ]));
            }
        }
    }
    if d.redes.is_empty() {
        l.push(par("Sin interfaces de red", ""));
    } else {
        l.push(Linea::Grafico(c.hist_red.to_vec(), 1));
    }
    l.push(par("Conexiones activas: ", d.conexiones.to_string()));
    v.push(Seccion { titulo: "RED", lineas: l });

    // --- Procesos ---
    for (titulo, ps) in [("TOP PROCESOS CPU", &d.top_cpu), ("TOP PROCESOS RAM", &d.top_ram)] {
        let l = ps
            .iter()
            .map(|p| {
                Linea::Texto(vec![
                    (format!("{:<28}", corta(&p.nombre, 27)), Rol::Texto),
                    (format!(" PID {:<8}", p.pid), Rol::Tenue),
                    (format!("{:>6.1}%", p.pct), Rol::Barra),
                ])
            })
            .collect();
        v.push(Seccion { titulo, lineas: l });
    }

    // --- Reloj ---
    let giro = ["|", "/", "-", "\\"][c.giro % 4];
    let t = c.ejecucion;
    let ejec = format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60);
    v.push(Seccion {
        titulo: "RELOJ",
        lineas: vec![
            Linea::Texto(vec![
                (format!("{} {giro}", c.hora), Rol::Titulo),
                ("   Tiempo de ejecución: ".into(), Rol::Tenue),
                (ejec, Rol::Texto),
            ]),
            par(format!("{} encendido hace: ", corta(&d.so, 16)), duracion(d.encendido)),
        ],
    });
    if e.madre {
        let ram = pct(d.ram_usada, d.ram_total);
        let (estado, rol) = if d.cpu >= 85.0 || ram >= 92.0 {
            ("ALERTA: REDUCIR CARGA", Rol::Barra)
        } else if d.cpu >= 60.0 || ram >= 80.0 {
            ("CARGA ELEVADA, BAJO CONTROL", Rol::Titulo)
        } else {
            ("TODOS LOS SISTEMAS NOMINALES", Rol::Titulo)
        };
        let cursor = if c.giro % 2 == 0 { "█" } else { " " };
        v.push(Seccion {
            titulo: "MADRE",
            lineas: vec![
                par("Nave: ", "USCSS NOSTROMO"),
                par("Consulta: ", "¿estado de la nave?"),
                Linea::Texto(vec![("> ".into(), Rol::Tenue), (estado.into(), rol)]),
                par("Listo para consulta ", cursor),
            ],
        });
    }
    if e.radar {
        let l = RADAR[c.giro % RADAR.len()]
            .iter()
            .map(|s| Linea::Texto(vec![(" ".repeat(12) + s, Rol::Texto)]))
            .collect();
        v.push(Seccion { titulo: "", lineas: l });
    }
    v
}

// --- Maquetación ---
pub struct Plano {
    pub cw: i32,
    pub lh: i32,
    pub columnas: usize,
    pub filas: usize,
    cortes: Vec<usize>,
}

/// Reparte las secciones en `n` columnas minimizando la más alta.
fn repartir(altos: &[usize], n: usize) -> (usize, Vec<usize>) {
    if n <= 1 || altos.len() <= 1 {
        return (altos.iter().sum(), vec![altos.len()]);
    }
    let mut mejor = (usize::MAX, vec![]);
    for k in 1..altos.len() {
        let a: usize = altos[..k].iter().sum();
        let (b, c) = repartir(&altos[k..], n - 1);
        if a.max(b) < mejor.0 {
            let mut v = vec![k];
            v.extend(c.iter().map(|x| x + k));
            mejor = (a.max(b), v);
        }
    }
    mejor
}

/// Elige columnas y tamaño de letra. `fijo` = ancho de celda manual (0 = auto).
pub fn planear(secs: &[Seccion], w: i32, h: i32, alto: f32, fijo: i32) -> Plano {
    let altos: Vec<usize> = secs.iter().map(Seccion::alto).collect();
    let mut mejor: Option<Plano> = None;
    for n in 1..=4usize {
        let (filas, cortes) = repartir(&altos, n);
        let filas = filas + 2; // encabezado
        let por_ancho = w / (TOTAL * n) as i32;
        let por_alto = (h as f32 / (filas as f32 * alto)).floor() as i32;
        let cw = if fijo > 0 { fijo } else { por_ancho.min(por_alto).clamp(5, 30) };
        if fijo > 0 && n > 1 && por_ancho < fijo {
            break;
        }
        let entra = por_alto >= cw;
        if mejor.as_ref().map_or(true, |m| cw > m.cw || (fijo > 0 && !(m.filas as i32 * m.lh <= h))) {
            let base = (cw as f32 * alto).round() as i32;
            let lh = if entra {
                (h / filas as i32).clamp(base, (base as f32 * 1.18) as i32)
            } else {
                base
            };
            mejor = Some(Plano { cw, lh, columnas: n, filas, cortes });
        }
    }
    mejor.unwrap()
}

pub struct Pintor<'a> {
    pub capa: &'a mut Capa,
    pub f: &'a mut Letra,
    pub e: &'a Estilo,
    pub pal: &'a Paleta,
    pub titulo: u32,
    /// Rectángulos donde hay contenido (para atenuar el fondo).
    pub velos: Vec<(i32, i32, i32, i32)>,
    /// Caracteres que faltan escribir (efecto teletipo); i32::MAX = todo.
    pub resto: i32,
}

impl Pintor<'_> {
    pub fn todo(&mut self, secs: &[Seccion], pl: &Plano, w: i32, h: i32, desplaza: i32) {
        let cw = pl.cw;
        let ancho = TOTAL as i32 * cw;
        // Columnas separadas en forma pareja y todo centrado.
        let hueco = ((w - ancho * pl.columnas as i32) / (pl.columnas as i32 + 1)).max(0);
        let alto = pl.filas as i32 * pl.lh;
        let y0 = ((h - alto) / 2).max(0) - desplaza;

        let cab = self.e.cabecera;
        let firma = "Ariel M.S. 2025";
        let largo = (cab.chars().count() + firma.len() + 3) as i32 * cw;
        let x = ((w - largo) / 2).max(cw);
        self.velos.push((x - cw, y0, largo + 2 * cw, pl.lh * 3 / 2));
        let y = y0 + pl.lh / 4;
        let x = self.cadena(cab, x, y, self.titulo);
        self.cadena(firma, x + 3 * cw, y, self.pal.tenue);

        let mut i = 0;
        for (c, &fin) in pl.cortes.iter().enumerate() {
            let x = hueco + c as i32 * (ancho + hueco);
            let mut y = y0 + 2 * pl.lh;
            while i < fin {
                self.seccion(&secs[i], i, x, y);
                y += secs[i].alto() as i32 * pl.lh;
                i += 1;
            }
        }
    }

    fn cadena(&mut self, s: &str, x: i32, y: i32, color: u32) -> i32 {
        let n = s.chars().count() as i32;
        if self.resto < n {
            // Último tramo visible: termina en un cursor.
            if self.resto > 0 {
                let t: String = s.chars().take(self.resto as usize).collect();
                self.resto = 0;
                let t = if self.e.mayus { t.to_uppercase() } else { t };
                let x2 = self.capa.texto(self.f, &t, x, y, color);
                self.capa.letra(self.f, '█', x2, y, self.titulo);
            }
            return x + n * self.f.cw;
        }
        if self.resto != i32::MAX {
            self.resto -= n;
        }
        if self.e.mayus {
            self.capa.texto(self.f, &s.to_uppercase(), x, y, color)
        } else {
            self.capa.texto(self.f, s, x, y, color)
        }
    }

    fn seccion(&mut self, s: &Seccion, n: usize, x: i32, y: i32) {
        if self.resto <= 0 {
            return;
        }
        let (cw, lh) = (self.f.cw, self.f.lh);
        let ancho = TOTAL as i32 * cw;
        let alto = s.alto() as i32 * lh;
        let ti = s.titulo;
        let tl = ti.chars().count();
        let (ct, tenue, barra) = (self.titulo, self.pal.tenue, self.pal.barra);
        let xi = x + 2 * cw;
        self.velos.push((x + cw / 2, y, ancho - cw, alto - lh / 2));

        match self.e.marco {
            _ if ti.is_empty() => {}
            Marco::Igual => {
                self.cadena(&format!("=== {ti} ==="), xi, y, ct);
            }
            Marco::Guiones => {
                self.cadena(&format!("--- {ti} {}", "-".repeat(ANCHO - tl - 5)), xi, y, ct);
            }
            Marco::Consola => {
                let x2 = self.cadena("> ", xi, y, tenue);
                let x2 = self.cadena(ti, x2, y, ct);
                self.capa.letra(self.f, '█', x2 + cw / 3, y, barra);
            }
            Marco::Minimo => {
                self.cadena(ti, xi, y, ct);
                self.capa.rect(xi, y + lh - 2, ANCHO as i32 * cw, 1, tenue, 160);
            }
            Marco::Arcade => {
                let t = format!("▶ {ti} ◀");
                let l = t.chars().count() as i32 * cw;
                let c = [ct, barra, self.pal.alerta][n % 3];
                self.cadena(&t, x + (ancho - l) / 2, y, c);
            }
            Marco::Invertido => {
                self.capa.rect(xi - cw / 2, y + 1, (ANCHO as i32 + 1) * cw, lh - 3, barra, 255);
                self.cadena(ti, xi, y, self.pal.fondo);
            }
            Marco::Simple | Marco::Doble => {
                let g = if self.e.marco == Marco::Simple {
                    ['┌', '┐', '└', '┘', '─', '│']
                } else {
                    ['╔', '╗', '╚', '╝', '═', '║']
                };
                let c = if self.e.marco == Marco::Doble { self.pal.texto } else { barra };
                let horiz: String = std::iter::repeat(g[4]).take(TOTAL - 2).collect();
                let abajo = y + alto - lh;
                self.capa.texto(self.f, &format!("{}{horiz}{}", g[2], g[3]), x, abajo, c);
                let resto: String = std::iter::repeat(g[4]).take(TOTAL - tl - 5).collect();
                let x2 = self.capa.texto(self.f, &format!("{}{}", g[0], g[4]), x, y, c);
                let x2 = self.cadena(&format!(" {ti} "), x2, y, ct);
                self.capa.texto(self.f, &format!("{resto}{}", g[1]), x2, y, c);
                let mut yy = y + lh;
                while yy < abajo {
                    self.capa.letra(self.f, g[5], x, yy, c);
                    self.capa.letra(self.f, g[5], x + ancho - cw, yy, c);
                    yy += lh;
                }
            }
            Marco::Codigo => {
                // Etiqueta en bloque, regla con marcas y código de pantalla.
                let l = tl as i32 * cw;
                self.capa.rect(xi - cw / 2, y + 1, l + cw, lh - 3, barra, 255);
                self.cadena(ti, xi, y, self.pal.fondo);
                let cod = format!("{:02}-{}", n + 1, 2037 + n * 113);
                let xc = xi + (ANCHO - cod.len()) as i32 * cw;
                self.capa.texto(self.f, &cod, xc, y, tenue);
                let (a, b, m) = (xi + l + cw, xc - cw, y + lh / 2);
                self.capa.rect(a, m, b - a, 1, tenue, 255);
                let mut k = a;
                while k < b {
                    self.capa.rect(k, m - lh / 6, 1, lh / 3, tenue, 255);
                    k += cw * 4;
                }
            }
            Marco::Hud => {
                let m = lh / 3;
                let (bx, by, bw, bh) = (x + cw / 2, y + m, ancho - cw, alto - lh / 2 - m);
                self.capa.rect(bx, by, bw, bh, barra, 14);
                let t = (cw / 5).max(1);
                let l = cw * 2;
                for (ex, ey) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (px, py) = (bx + ex * bw, by + ey * bh);
                    self.capa.rect(px - ex * l, py - ey * t, l, t, barra, 255);
                    self.capa.rect(px - ex * t, py - ey * l, t, l, barra, 255);
                }
                let ini = xi + cw;
                let fin = self.cadena(ti, ini, y, ct);
                self.capa.rect(fin + cw, y + lh / 2, bx + bw - l - fin - 2 * cw, 1, tenue, 255);
            }
            Marco::Nave => {
                let c = [ct, barra, self.pal.texto, self.pal.alerta][n % 4];
                let g = lh - 3;
                self.capa.redondo(x + cw / 3, y + 1, ancho - cw * 2 / 3, g, g / 2, c);
                self.capa.rect(x + cw / 3, y + 1 + g / 2, cw, alto - lh / 2 - g / 2, c, 255);
                let l = tl as i32 * cw;
                let tx = x + ancho - l - 4 * cw;
                self.capa.rect(tx - cw / 2, y, l + cw, lh, self.pal.fondo, 255);
                self.cadena(ti, tx, y, c);
            }
        }

        let mut yy = y + lh;
        if ti.is_empty() {
            yy = y;
        }
        for l in &s.lineas {
            match l {
                Linea::Texto(t) => {
                    let mut xx = xi;
                    for (s, r) in t {
                        let c = match r {
                            Rol::Texto => self.pal.texto,
                            Rol::Titulo => ct,
                            Rol::Barra => barra,
                            // Algo más claro que el tenue puro, por legibilidad.
                            Rol::Tenue => mezcla(tenue, self.pal.texto, 110),
                        };
                        xx = self.cadena(s, xx, yy, c);
                    }
                }
                Linea::Medidores(ms) => {
                    let mut xx = xi;
                    for m in ms {
                        self.medidor(m, xx, yy);
                        let l = m.etiqueta.chars().count() + m.celdas + 2;
                        xx += (l as i32 + 2) * cw;
                    }
                }
                Linea::Grafico(h, filas) => {
                    self.grafico(h, *filas as i32, xi, yy);
                    yy += (*filas as i32 - 1) * lh;
                }
            }
            yy += lh;
        }
    }

    fn medidor(&mut self, m: &Medidor, x: i32, y: i32) {
        if self.resto <= 0 {
            return;
        }
        let (cw, lh) = (self.f.cw, self.f.lh);
        let color = if m.pct >= 85.0 {
            self.pal.alerta
        } else {
            self.pal.barra
        };
        let x = self.cadena(&m.etiqueta, x, y, self.pal.texto);
        let n = m.celdas as i32;
        // Cualquier carga visible (>=1%) enciende al menos una celda.
        let lleno = ((m.pct / 100.0 * n as f32).round() as i32).max((m.pct >= 1.0) as i32);
        let bh = (cw * 5 / 4).max(5);
        let by = y + (lh - bh) / 2;
        match self.e.barra {
            Barra::Letras(a, v, i, d) => {
                self.capa.letra(self.f, i, x, y, self.pal.tenue);
                for k in 0..n {
                    let (c, co) = if k < lleno { (a, color) } else { (v, self.pal.tenue) };
                    self.capa.letra(self.f, c, x + (k + 1) * cw, y, co);
                }
                self.capa.letra(self.f, d, x + (n + 1) * cw, y, self.pal.tenue);
            }
            Barra::Segmentos => {
                for k in 0..n + 1 {
                    let (co, a) = if k < lleno { (color, 255) } else { (self.pal.tenue, 95) };
                    self.capa.rect(x + cw / 2 + k * cw, by, (cw * 7 / 10).max(2), bh, co, a);
                }
            }
            Barra::Suave => {
                let w = (n + 1) * cw;
                let l = (m.pct / 100.0 * w as f32) as i32;
                let g = (bh / 2).max(3);
                let by = y + (lh - g) / 2;
                let x = x + cw / 2;
                self.capa.rect(x, by, w, g, self.pal.tenue, 90);
                for i in 0..l {
                    let c = mezcla(mezcla(self.pal.tenue, color, 120), color, (i * 256 / l.max(1)) as u32);
                    self.capa.rect(x + i, by, 1, g, c, 255);
                }
                if l > 0 {
                    self.capa.rect(x + l - 2, by - 2, 3, g + 4, self.pal.titulo, 255);
                }
            }
            Barra::Pastilla => {
                let w = (n + 1) * cw;
                let x = x + cw / 2;
                self.capa.redondo(x, by, w, bh, bh / 2, mezcla(self.pal.fondo, self.pal.tenue, 110));
                let l = (m.pct / 100.0 * w as f32) as i32;
                if m.pct >= 1.0 {
                    self.capa.redondo(x, by, l.max(bh), bh, bh / 2, color);
                }
            }
        }
    }

    fn grafico(&mut self, h: &[f32], filas: i32, x: i32, y: i32) {
        if self.resto <= 0 {
            return;
        }
        let (cw, lh) = (self.f.cw, self.f.lh);
        let n = ANCHO as i32;
        let alto = lh * filas - lh / 3;
        let base = y + lh * filas - lh / 6;
        // Los estilos de consola escalonan la altura, como si fueran caracteres.
        let paso = if self.e.barra == Barra::Suave { 1 } else { (lh / 6).max(2) };
        self.capa.rect(x, base, n * cw, 1, self.pal.tenue, 200);
        for k in 0..n {
            let i = h.len() as i32 - n + k;
            if i < 0 {
                continue;
            }
            let v = h[i as usize].clamp(0.0, 1.0);
            let a = ((v * alto as f32) as i32 + paso - 1) / paso * paso;
            let c = mezcla(self.pal.barra, self.pal.alerta, if v >= 0.85 { 256 } else { 0 });
            self.capa.rect(x + k * cw, base - a, (cw - 1).max(1), a, c, 215);
        }
    }
}
