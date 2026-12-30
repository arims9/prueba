//! Cyberpunk System Monitor - versión liviana en Rust.
//! Basado en el monitor original en Python de Ariel M.S. (2025).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod config;
mod datos;
mod dibujo;
mod estilos;
mod panel;
mod sonido;

use config::{Config, REFRESCOS};
use datos::{Datos, Recolector};
use dibujo::{mezcla, Azar, Capa, Escena, Fuentes, Letra, Tubo};
use estilos::*;
use sonido::{Parlante, Son};
use minifb::{InputCallback, Key, MouseButton, MouseMode, ScaleMode, Window, WindowOptions};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

const HISTORIA: usize = 60;
const TITULO: &str = "CYBERPUNK SYSTEM MONITOR by Ariel M.S. 2025";
const UI_ALTO: f32 = 1.85;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Item {
    Estilo(usize),
    Opcion(usize),
    Color(usize),
}

const OPCIONES: usize = 13;

struct App {
    cfg: Config,
    fuentes: Fuentes,
    letra: Option<Letra>,
    ui: Option<Letra>,
    capa: Capa,
    capa_ui: Capa,
    velos: Vec<(i32, i32, i32, i32)>,
    escena: Escena,
    tubo: Tubo,
    out: Vec<u32>,
    datos: Option<Datos>,
    hist_cpu: Vec<f32>,
    hist_red: Vec<f32>,
    inicio: Instant,
    giro: usize,
    pulso: usize,
    menu: bool,
    sel: Item,
    scroll: i32,
    max_scroll: i32,
    lh: i32,
    /// Zonas clicables: x, y, ancho, alto, acción.
    zonas_pie: Vec<(i32, i32, i32, i32, char)>,
    zonas_menu: Vec<(i32, i32, i32, i32, Item)>,
    caja_menu: (i32, i32, i32, i32),
    azar: Azar,
    /// Inicio del efecto de texto que se escribe solo.
    escritura: Option<Instant>,
    /// Sonidos pedidos desde el último ciclo.
    sones: Vec<Son>,
    /// Lecturas seguidas con la CPU al límite.
    exigida: u32,
    /// Hay que rehacer la capa de texto.
    sucio: bool,
}

impl App {
    fn nueva(cfg: Config) -> Self {
        let semilla = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.subsec_nanos() | 1);
        App {
            sel: Item::Estilo(cfg.estilo),
            cfg,
            fuentes: Fuentes::nueva(),
            letra: None,
            ui: None,
            capa: Capa::nueva(),
            capa_ui: Capa::nueva(),
            velos: vec![],
            escena: Escena::nueva(),
            tubo: Tubo::nuevo(),
            out: vec![],
            datos: None,
            hist_cpu: vec![],
            hist_red: vec![],
            inicio: Instant::now(),
            giro: 0,
            pulso: 0,
            menu: false,
            scroll: 0,
            max_scroll: 0,
            lh: 16,
            zonas_pie: vec![],
            zonas_menu: vec![],
            caja_menu: (0, 0, 0, 0),
            azar: Azar(semilla),
            escritura: None,
            sones: vec![],
            exigida: 0,
            sucio: true,
        }
    }

    // --- Lo que resulta de combinar estilo + preferencias ---
    fn estilo(&self) -> &'static Estilo {
        &ESTILOS[self.cfg.estilo]
    }
    fn paleta(&self) -> &'static Paleta {
        match self.cfg.color {
            0 => paleta_de(self.estilo()),
            n => &PALETAS[n - 1],
        }
    }
    fn fondo(&self) -> Fondo {
        match self.cfg.fondo {
            0 => self.estilo().fondo,
            n => FONDOS[n - 1].1,
        }
    }
    fn fuente(&self) -> usize {
        match self.cfg.fuente {
            0 => self.estilo().fuente,
            n => n - 1,
        }
    }
    fn animado(&self) -> bool {
        !self.cfg.quieto && Escena::animado(self.fondo())
    }

    fn suena(&self) -> bool {
        activo(self.cfg.sonido, self.estilo().madre)
    }
    /// Arranca el efecto de escritura, si el estilo lo tiene.
    fn escribir(&mut self) {
        self.escritura = None;
        if self.estilo().madre {
            if !self.cfg.quieto {
                self.escritura = Some(Instant::now());
            }
            self.sones.push(Son::Escritura);
        }
    }

    fn recibir(&mut self, d: Datos) {
        self.hist_cpu.push(d.cpu);
        self.hist_red
            .push(d.redes.iter().map(|r| (r.subida + r.bajada) as f32).sum());
        for h in [&mut self.hist_cpu, &mut self.hist_red] {
            if h.len() > HISTORIA {
                h.remove(0);
            }
        }
        // Alarma: una vez por episodio de carga alta sostenida.
        if d.cpu >= 85.0 {
            self.exigida += 1;
        } else if d.cpu < 70.0 {
            self.exigida = 0;
        }
        self.sones.push(if self.exigida == 3 { Son::Alerta } else { Son::Refresco });
        self.datos = Some(d);
        self.giro += 1;
        self.sucio = true;
    }

    // --- Dibujo ---
    fn pintar(&mut self, w: i32, h: i32, dt: f32) {
        let pal = self.paleta();
        let e = self.estilo();
        let claro = dibujo::es_claro(pal.fondo);
        let pie = self.alto_pie(w);
        let hc = h - pie;
        let curva = activo(self.cfg.curva, e.curva);
        if self.capa.w != w || self.capa.h != hc {
            self.sucio = true;
        }
        if self.sucio {
            self.pintar_texto(w, hc, curva, claro);
            self.sucio = false;
        }
        self.out.resize((w * hc) as usize, 0);
        let fondo = self.fondo();
        let cpu = self.datos.as_ref().map_or(0.0, |d| d.cpu);
        self.escena.pintar(
            &mut self.out, w, hc, fondo, pal, dt, self.lh, cpu, &mut self.fuentes,
        );
        let velos: &[_] = if Escena::animado(fondo) && fondo != Fondo::Ruido { &self.velos } else { &[] };
        let lineas = activo(self.cfg.lineas, e.lineas);
        self.tubo
            .componer(&mut self.out, &self.capa, velos, pal, lineas, curva);
        self.out.resize((w * h) as usize, pal.fondo);

        // El pie y el menú van encima de los efectos, siempre nítidos.
        self.pintar_ui(w, h, pie);
    }

    fn alto_pie(&self, w: i32) -> i32 {
        (ancho_ui(w) as f32 * UI_ALTO) as i32 + 4
    }

    fn pintar_texto(&mut self, w: i32, h: i32, curva: bool, claro: bool) {
        let (e, pal, id) = (self.estilo(), self.paleta(), self.fuente());
        self.capa.limpiar(w, h);
        self.velos.clear();
        let vacio = Datos { modelo: "Leyendo sensores...".into(), ..Default::default() };
        let d = self.datos.as_ref().unwrap_or(&vacio);
        let max = self.hist_red.iter().cloned().fold(1024.0, f32::max);
        let red: Vec<f32> = self.hist_red.iter().map(|v| v / max).collect();
        let secs = panel::secciones(
            &panel::Contexto {
                d,
                hist_cpu: &self.hist_cpu,
                hist_red: &red,
                hora: hora_local(),
                ejecucion: self.inicio.elapsed().as_secs(),
                giro: self.giro,
            },
            e,
        );
        // Con curvatura (o papel perforado) se deja aire en los bordes.
        let (mx, my) = if curva { (w / 22, h / 26) } else { (0, 0) };
        let mx = if self.fondo() == Fondo::Papel { mx.max(20) } else { mx };
        let pl = panel::planear(&secs, w - 2 * mx, h - 2 * my, FUENTES[id].alto, self.cfg.tam as i32);
        self.lh = pl.lh;
        self.max_scroll = (pl.filas as i32 * pl.lh - (h - 2 * my)).max(0);
        self.scroll = self.scroll.clamp(0, self.max_scroll);
        if self
            .letra
            .as_ref()
            .map_or(true, |l| l.id != id || l.cw != pl.cw || l.lh != pl.lh)
        {
            self.letra = Some(self.fuentes.letra(id, pl.cw, pl.lh));
        }
        // Títulos que laten entre cuatro tonos, como en la versión original.
        let titulo = if self.pulsa() {
            [
                mezcla(pal.titulo, 0xFFFFFF, 110),
                pal.titulo,
                mezcla(pal.titulo, pal.barra, 128),
                mezcla(pal.titulo, pal.barra, 220),
            ][self.pulso % 4]
        } else {
            pal.titulo
        };
        let mut p = panel::Pintor {
            capa: &mut self.capa,
            f: self.letra.as_mut().unwrap(),
            e,
            pal,
            titulo,
            velos: vec![],
            resto: match self.escritura {
                Some(t) => 1 + (t.elapsed().as_secs_f32() / sonido::SEG_ESCRITURA * 1500.0) as i32,
                None => i32::MAX,
            },
        };
        let desplaza = self.scroll - my;
        p.todo(&secs, &pl, w, h - 2 * my, desplaza);
        self.velos = p.velos;
        // El resplandor suma luz: sobre fondos claros no tiene sentido.
        if activo(self.cfg.brillo, e.brillo) && !claro {
            self.capa.calcular_brillo(pl.cw);
        }
    }

    fn pulsa(&self) -> bool {
        !self.cfg.quieto && self.estilo().radar
    }

    fn pintar_ui(&mut self, w: i32, h: i32, pie: i32) {
        let pal = self.paleta();
        let cw = ancho_ui(w);
        let lh = (cw as f32 * UI_ALTO) as i32;
        if self.ui.as_ref().map_or(true, |l| l.cw != cw || l.lh != lh) {
            self.ui = Some(self.fuentes.letra(F_CLASICA, cw, lh));
        }
        // Pie
        self.capa_ui.limpiar(w, pie);
        let f = self.ui.as_mut().unwrap();
        let c = &mut self.capa_ui;
        c.rect(0, 0, w, pie, mezcla(pal.fondo, pal.tenue, 70), 255);
        c.rect(0, 0, w, 1, pal.tenue, 255);
        self.zonas_pie.clear();
        let color = if self.cfg.color == 0 { "Auto".into() } else { pal.nombre.to_string() };
        let mut x = cw;
        for (k, t) in [
            ('M', "enú".to_string()),
            ('E', format!("stilo: {}", ESTILOS[self.cfg.estilo].nombre)),
            ('C', format!("olor: {color}")),
            ('R', " Azar".to_string()),
            ('P', if self.cfg.completa { " Ventana" } else { " Completa" }.to_string()),
        ] {
            let x0 = x;
            x = c.texto(f, &if k == 'P' { "[F11]".into() } else { format!("[{k}]") }, x, 2, pal.titulo);
            x = c.texto(f, &t, x, 2, pal.texto);
            self.zonas_pie.push((x0, h - pie, x - x0, pie, k));
            x += cw * 3 / 2;
        }
        volcar(&mut self.out, w, &self.capa_ui, 0, h - pie);

        if self.menu {
            self.pintar_menu(w, h - pie);
        }
    }

    fn valor_opcion(&self, i: usize) -> (&'static str, String) {
        let efecto = |v: usize, auto: bool| match v {
            0 => format!("Auto ({})", if auto { "sí" } else { "no" }),
            1 => "Sí".into(),
            _ => "No".into(),
        };
        let si = |b: bool| if b { "Sí" } else { "No" }.to_string();
        let lista = |v: usize, n: &'static str| if v == 0 { "Auto".into() } else { n.to_string() };
        let (c, e) = (&self.cfg, self.estilo());
        match i {
            0 => ("Fondo", lista(c.fondo, FONDOS[c.fondo.max(1) - 1].0)),
            1 => ("Letra", lista(c.fuente, FUENTES[c.fuente.max(1) - 1].nombre)),
            2 => ("Tamaño", if c.tam == 0 { "Auto".into() } else { c.tam.to_string() }),
            3 => ("Refresco", format!("{:.1} s", REFRESCOS[c.refresco] as f32 / 1000.0)),
            4 => ("Líneas CRT", efecto(c.lineas, e.lineas)),
            5 => ("Brillo", efecto(c.brillo, e.brillo)),
            6 => ("Curvatura", efecto(c.curva, e.curva)),
            7 => ("Animación", si(!c.quieto)),
            8 => ("Encima", si(c.encima)),
            9 => ("Pantalla", if c.completa { "Completa" } else { "Ventana" }.into()),
            10 => ("Sonido", efecto(c.sonido, e.madre)),
            11 => ("Volumen", format!("{} %", (c.volumen + 1) * 25)),
            _ => ("Todo en auto", String::new()),
        }
    }

    fn pintar_menu(&mut self, w: i32, h: i32) {
        let pal = self.paleta();
        let izq = ESTILOS.len() + 2 + OPCIONES;
        let filas = izq.max(PALETAS.len() + 1) as i32 + 4;
        const COLS: i32 = 62;
        let cw = (w / (COLS + 1)).min((h as f32 / (filas as f32 * 1.7)) as i32).clamp(5, 14.max(h / 60));
        let lh = ((cw as f32 * UI_ALTO) as i32).min(h / filas).max(cw + 3);
        let mut f = self.fuentes.letra(F_CLASICA, cw, lh);
        let (mw, mh) = (COLS * cw, filas * lh + cw);
        let (mx, my) = (((w - mw) / 2).max(0), ((h - mh) / 2).max(0));
        self.caja_menu = (mx, my, mw, mh);
        self.zonas_menu.clear();

        let mut zonas = vec![];
        let valores: Vec<_> = (0..OPCIONES).map(|i| self.valor_opcion(i)).collect();
        let (sel, cfg) = (self.sel, self.cfg.clone());
        let c = &mut self.capa_ui;
        c.limpiar(mw, mh);
        c.rect(0, 0, mw, mh, pal.titulo, 255);
        c.rect(1, 1, mw - 2, mh - 2, mezcla(pal.fondo, pal.tenue, 36), 255);
        let ancho_col = (COLS / 2 - 2) * cw;
        let (x1, x2) = (cw, cw * (COLS / 2 + 1));
        let y0 = cw / 2;
        c.texto(&mut f, "ESTILO", x1 + cw, y0, pal.titulo);
        c.texto(&mut f, "COLORES", x2 + cw, y0, pal.titulo);
        c.texto(&mut f, "OPCIONES", x1 + cw, y0 + lh * (ESTILOS.len() as i32 + 2), pal.titulo);

        let mut fila = |c: &mut Capa, f: &mut Letra, it: Item, x: i32, y: i32, t: &str, marca: bool| {
            let elegido = it == sel;
            if elegido {
                c.rect(x, y, ancho_col, lh, pal.barra, 255);
            }
            let color = if elegido {
                pal.fondo
            } else if marca {
                pal.titulo
            } else {
                pal.texto
            };
            c.texto(f, if marca { "▶" } else { " " }, x, y, color);
            c.texto(f, t, x + 2 * cw, y, color);
            zonas.push((mx + x, my + y, ancho_col, lh, it));
        };
        for (i, e) in ESTILOS.iter().enumerate() {
            fila(c, &mut f, Item::Estilo(i), x1, y0 + lh * (i as i32 + 1), e.nombre, cfg.estilo == i);
        }
        for (i, (n, v)) in valores.iter().enumerate() {
            let y = y0 + lh * (ESTILOS.len() + 3 + i) as i32;
            let t = if v.is_empty() { n.to_string() } else { format!("{n:<11}◀{v:^13}▶") };
            fila(c, &mut f, Item::Opcion(i), x1, y, &t, false);
        }
        for i in 0..=PALETAS.len() {
            let y = y0 + lh * (i as i32 + 1);
            let (n, q) = if i == 0 {
                ("Auto (del estilo)", paleta_de(&ESTILOS[cfg.estilo]))
            } else {
                (PALETAS[i - 1].nombre, &PALETAS[i - 1])
            };
            fila(c, &mut f, Item::Color(i), x2, y, n, cfg.color == i);
            // Muestra de la paleta
            let xm = x2 + ancho_col - 15 * cw / 2;
            c.rect(xm, y + 1, 7 * cw + cw / 2, lh - 2, q.fondo, 255);
            for (k, co) in [q.titulo, q.texto, q.barra, q.alerta].into_iter().enumerate() {
                c.rect(xm + cw / 2 + k as i32 * (cw * 7 / 4), y + lh / 4, cw * 5 / 4, lh / 2, co, 255);
            }
        }
        let ayuda = "Flechas o mouse: elegir   Tab: columna   Esc: cerrar";
        c.texto(&mut f, ayuda, 2 * cw, mh - lh - cw / 2, mezcla(pal.tenue, pal.texto, 128));
        self.zonas_menu = zonas;
        volcar(&mut self.out, w, &self.capa_ui, mx, my);
    }

    // --- Acciones ---
    fn opcion(&mut self, i: usize, d: i32) {
        let gira = |v: &mut usize, n: usize| *v = (*v as i32 + d).rem_euclid(n as i32) as usize;
        let c = &mut self.cfg;
        match i {
            0 => gira(&mut c.fondo, FONDOS.len() + 1),
            1 => gira(&mut c.fuente, FUENTES.len() + 1),
            2 => return self.tamano(d),
            3 => c.refresco = (c.refresco as i32 + d).clamp(0, REFRESCOS.len() as i32 - 1) as usize,
            4 => gira(&mut c.lineas, 3),
            5 => gira(&mut c.brillo, 3),
            6 => gira(&mut c.curva, 3),
            7 => c.quieto = !c.quieto,
            8 => c.encima = !c.encima,
            9 => c.completa = !c.completa,
            10 => gira(&mut c.sonido, 3),
            11 => c.volumen = (c.volumen as i32 + d).clamp(0, 3) as usize,
            _ => {
                (c.color, c.fondo, c.fuente, c.tam) = (0, 0, 0, 0);
                (c.lineas, c.brillo, c.curva, c.sonido) = (0, 0, 0, 0);
            }
        }
    }

    fn tamano(&mut self, d: i32) {
        let act = if self.cfg.tam > 0 {
            self.cfg.tam as i32
        } else {
            self.letra.as_ref().map_or(9, |l| l.cw)
        };
        self.cfg.tam = (act + d).clamp(5, 30) as usize;
    }

    fn elegir_estilo(&mut self, i: usize) {
        self.cfg.estilo = i % ESTILOS.len();
        self.sel = Item::Estilo(self.cfg.estilo);
        self.scroll = 0;
        self.escribir();
    }

    fn elegir_color(&mut self, i: usize) {
        self.cfg.color = i % (PALETAS.len() + 1);
        self.sel = Item::Color(self.cfg.color);
    }

    fn accion(&mut self, k: char, atras: bool) {
        let d = |n: usize| if atras { n - 1 } else { 1 };
        match k {
            'M' => {
                self.menu = !self.menu;
                self.sel = Item::Estilo(self.cfg.estilo);
            }
            'E' => self.elegir_estilo(self.cfg.estilo + d(ESTILOS.len())),
            'C' => self.elegir_color(self.cfg.color + d(PALETAS.len() + 1)),
            'R' => {
                let (a, b) = (self.azar.hasta(ESTILOS.len()), self.azar.hasta(PALETAS.len()));
                self.elegir_color(b + 1);
                self.elegir_estilo(a);
            }
            'F' => self.opcion(0, if atras { -1 } else { 1 }),
            'L' => self.opcion(1, if atras { -1 } else { 1 }),
            'A' => self.opcion(7, 1),
            'T' => self.opcion(8, 1),
            'P' => self.opcion(9, 1),
            // S silencia o activa, según lo que esté pasando ahora.
            'S' => {
                self.cfg.sonido = match (self.suena(), self.estilo().madre) {
                    (true, _) => 2,
                    (false, true) => 0, // vuelve a "Auto": sólo suena este estilo
                    (false, false) => 1,
                }
            }
            _ => {}
        }
    }

    fn navegar(&mut self, k: Key) {
        let (ne, nc) = (ESTILOS.len(), PALETAS.len() + 1);
        let paso = match k {
            Key::Up => -1,
            Key::Down => 1,
            _ => 0,
        };
        if paso != 0 {
            match self.sel {
                Item::Color(i) => self.elegir_color((i as i32 + paso).rem_euclid(nc as i32) as usize),
                Item::Estilo(_) | Item::Opcion(_) => {
                    let i = match self.sel {
                        Item::Estilo(i) => i,
                        Item::Opcion(i) => ne + i,
                        _ => 0,
                    };
                    let j = (i as i32 + paso).rem_euclid((ne + OPCIONES) as i32) as usize;
                    if j < ne {
                        self.elegir_estilo(j)
                    } else {
                        self.sel = Item::Opcion(j - ne)
                    }
                }
            }
            return;
        }
        match (k, self.sel) {
            (Key::Left, Item::Opcion(i)) if i < OPCIONES - 1 => self.opcion(i, -1),
            (Key::Right, Item::Opcion(i)) if i < OPCIONES - 1 => self.opcion(i, 1),
            (Key::Enter | Key::Space, Item::Opcion(i)) => self.opcion(i, 1),
            (Key::Enter | Key::Space, _) => self.menu = false,
            (Key::Left | Key::Right | Key::Tab, Item::Color(_)) => {
                self.sel = Item::Estilo(self.cfg.estilo)
            }
            (Key::Left | Key::Right | Key::Tab, _) => self.sel = Item::Color(self.cfg.color),
            _ => {}
        }
    }

    fn tecla(&mut self, k: Key, mayus: bool) {
        if matches!(k, Key::LeftShift | Key::RightShift | Key::LeftCtrl | Key::RightCtrl) {
            return;
        }
        self.sones.push(Son::Seleccion);
        match k {
            // Esc cierra el menú; sin menú, sale de pantalla completa.
            Key::Escape if self.menu => self.menu = false,
            Key::Escape => self.cfg.completa = false,
            Key::S => self.accion('S', false),
            Key::F11 => self.accion('P', false),
            Key::M | Key::F1 => self.accion('M', false),
            Key::E => self.accion('E', mayus),
            Key::C => self.accion('C', mayus),
            Key::F => self.accion('F', mayus),
            Key::L => self.accion('L', mayus),
            Key::R => self.accion('R', false),
            Key::A => self.accion('A', false),
            Key::T => self.accion('T', false),
            Key::Equal | Key::NumPadPlus => self.tamano(1),
            Key::Minus | Key::NumPadMinus => self.tamano(-1),
            Key::Key0 | Key::NumPad0 => self.cfg.tam = 0,
            Key::PageDown => self.scroll += 200,
            Key::PageUp => self.scroll -= 200,
            _ if self.menu => self.navegar(k),
            Key::Tab => self.accion('M', false),
            Key::Down => self.scroll += 40,
            Key::Up => self.scroll -= 40,
            _ => {}
        }
        self.sucio = true;
    }

    fn clic(&mut self, x: i32, y: i32, derecho: bool) {
        self.sones.push(Son::Seleccion);
        self.sucio = true;
        let dentro = |z: (i32, i32, i32, i32)| x >= z.0 && x < z.0 + z.2 && y >= z.1 && y < z.1 + z.3;
        if let Some(z) = self.zonas_pie.iter().find(|z| dentro((z.0, z.1, z.2, z.3))) {
            let k = z.4;
            return self.accion(k, derecho);
        }
        if derecho {
            return self.accion('M', false);
        }
        if !self.menu {
            return;
        }
        if !dentro(self.caja_menu) {
            self.menu = false;
            return;
        }
        let Some(&(zx, _, zw, _, it)) =
            self.zonas_menu.iter().find(|z| dentro((z.0, z.1, z.2, z.3)))
        else {
            return;
        };
        match it {
            Item::Estilo(i) => self.elegir_estilo(i),
            Item::Color(i) => self.elegir_color(i),
            Item::Opcion(i) => {
                self.sel = it;
                // Mitad izquierda del valor: anterior; mitad derecha: siguiente.
                // El valor va de la celda 13 a la 28, de las 29 de la fila.
                let atras = x < zx + zw * 21 / 29;
                self.opcion(i, if atras && i < OPCIONES - 1 { -1 } else { 1 });
            }
        }
    }
}

/// Entrada recibida por eventos: no se pierde ninguna pulsación, por más
/// breve que sea.
enum Entrada {
    Tecla(Key),
    Clic(bool),
}

struct Oyente(mpsc::Sender<Entrada>);

impl InputCallback for Oyente {
    fn add_char(&mut self, _: u32) {}
    fn set_key_state(&mut self, k: Key, baja: bool) {
        if baja {
            let _ = self.0.send(Entrada::Tecla(k));
        }
    }
    fn mouse_pressed(&mut self, boton: usize) {
        if boton != 1 {
            let _ = self.0.send(Entrada::Clic(boton == 2));
        }
    }
}

fn activo(v: usize, auto: bool) -> bool {
    match v {
        0 => auto,
        1 => true,
        _ => false,
    }
}

fn ancho_ui(w: i32) -> i32 {
    // El pie completo ocupa unos 90 caracteres. En pantallas grandes crece.
    (w / 90).clamp(5, 10.max(w / 145))
}

fn volcar(out: &mut [u32], w: i32, c: &Capa, x: i32, y: i32) {
    let alto = out.len() as i32 / w.max(1);
    for j in 0..c.h {
        for i in 0..c.w {
            let (px, py) = (x + i, y + j);
            if px >= 0 && px < w && py >= 0 && py < alto {
                out[(py * w + px) as usize] = c.px[(j * c.w + i) as usize] & 0xFFFFFF;
            }
        }
    }
}

#[cfg(unix)]
fn hora_local() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        format!("{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec)
    }
}

#[cfg(windows)]
fn hora_local() -> String {
    unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
    }
}

/// minifb no implementa "siempre encima" en X11 ni pantalla completa: se le
/// piden al gestor de ventanas con el mensaje estándar _NET_WM_STATE.
#[cfg(target_os = "linux")]
fn fijar_encima(v: &Window, si: bool) {
    estado_x11(v, false, si)
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct PantallaCompleta;

#[cfg(target_os = "linux")]
impl PantallaCompleta {
    fn poner(&mut self, v: &Window, si: bool) {
        estado_x11(v, true, si)
    }
}

/// Quita el marco y cubre el monitor donde está la ventana; al salir
/// restaura el estilo y la posición anteriores.
#[cfg(windows)]
#[derive(Default)]
struct PantallaCompleta(Option<(isize, windows_sys::Win32::UI::WindowsAndMessaging::WINDOWPLACEMENT)>);

#[cfg(windows)]
impl PantallaCompleta {
    fn poner(&mut self, v: &Window, si: bool) {
        use windows_sys::Win32::Graphics::Gdi::*;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let h = v.get_window_handle().cast();
        let comun = SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED;
        unsafe {
            if si && self.0.is_none() {
                let mut antes: WINDOWPLACEMENT = std::mem::zeroed();
                antes.length = size_of::<WINDOWPLACEMENT>() as u32;
                let mut mon: MONITORINFO = std::mem::zeroed();
                mon.cbSize = size_of::<MONITORINFO>() as u32;
                if GetWindowPlacement(h, &mut antes) == 0
                    || GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mon) == 0
                {
                    return;
                }
                let estilo = GetWindowLongPtrW(h, GWL_STYLE);
                self.0 = Some((estilo, antes));
                SetWindowLongPtrW(h, GWL_STYLE, estilo & !(WS_OVERLAPPEDWINDOW as isize));
                let r = mon.rcMonitor;
                SetWindowPos(
                    h, std::ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, comun,
                );
            } else if !si {
                if let Some((estilo, antes)) = self.0.take() {
                    SetWindowLongPtrW(h, GWL_STYLE, estilo);
                    SetWindowPlacement(h, &antes);
                    SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, comun | SWP_NOMOVE | SWP_NOSIZE);
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn estado_x11(v: &Window, completa: bool, si: bool) {
    use x11_dl::xlib;
    unsafe {
        let Ok(x) = xlib::Xlib::open() else { return };
        let d = (x.XOpenDisplay)(std::ptr::null());
        if d.is_null() {
            return;
        }
        let nombre = if completa { c"_NET_WM_STATE_FULLSCREEN" } else { c"_NET_WM_STATE_ABOVE" };
        let atomo = |s: &std::ffi::CStr| (x.XInternAtom)(d, s.as_ptr(), 0);
        let mut ev: xlib::XClientMessageEvent = std::mem::zeroed();
        ev.type_ = xlib::ClientMessage;
        ev.window = v.get_window_handle() as xlib::Window;
        ev.message_type = atomo(c"_NET_WM_STATE");
        ev.format = 32;
        ev.data.set_long(0, si as _);
        ev.data.set_long(1, atomo(nombre) as _);
        ev.data.set_long(3, 1);
        let mut ev = xlib::XEvent { client_message: ev };
        let raiz = (x.XDefaultRootWindow)(d);
        let masc = xlib::SubstructureRedirectMask | xlib::SubstructureNotifyMask;
        (x.XSendEvent)(d, raiz, 0, masc, &mut ev);
        (x.XCloseDisplay)(d);
    }
}

#[cfg(windows)]
fn fijar_encima(v: &Window, si: bool) {
    v.topmost(si);
}

#[cfg(target_os = "linux")]
fn icono(v: &mut Window) {
    // Mismo dibujo que recursos/icono.ico: 48x48 en ARGB crudo.
    let b = include_bytes!("../recursos/icono48.argb");
    let mut d: Vec<u64> = vec![48, 48];
    d.extend(b.chunks_exact(4).map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]]) as u64));
    v.set_icon(minifb::Icon::Buffer(d.as_ptr(), d.len() as u32));
}

#[cfg(windows)]
fn icono(v: &mut Window) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let h = LoadIconW(GetModuleHandleW(std::ptr::null()), 1 as _);
        if !h.is_null() {
            for t in [ICON_SMALL, ICON_BIG] {
                SendMessageW(v.get_window_handle().cast(), WM_SETICON, t as usize, h as isize);
            }
        }
    }
}

fn salir_con_error(m: &str) -> ! {
    eprintln!("cyber-monitor: {m}");
    std::process::exit(1)
}

const AYUDA: &str = "Uso: cyber-monitor [opciones]
  --estilo N --color N --fondo N --fuente N --tam N --refresco N
  --lineas N --brillo N --curva N --quieto 1 --sonido N --volumen N --encima 1 --completa 1 --ancho PX --alto PX
  --captura ARCHIVO.ppm   guarda una imagen y termina (sin abrir ventana)
  --sonidos CARPETA       guarda los sonidos como archivos .wav
  --menu                  abre con el menú desplegado
  --lista                 muestra los estilos, colores, fondos y fuentes";

fn main() {
    let mut cfg = Config::cargar();
    let (mut captura, mut menu) = (None, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--menu" => menu = true,
            "--captura" => captura = args.next(),
            "--lista" => return listar(),
            "--sonidos" => {
                let dir = args.next().unwrap_or_else(|| ".".into());
                if let Err(e) = sonido::exportar(&dir) {
                    salir_con_error(&format!("no se pudo escribir en {dir}: {e}"));
                }
                return;
            }
            "--help" | "-h" => return println!("{AYUDA}"),
            _ => {
                let v = args.next().and_then(|v| v.parse().ok());
                match (a.strip_prefix("--"), v) {
                    (Some(k), Some(v)) if cfg.poner(k, v) => {}
                    _ => salir_con_error(&format!("opción inválida: {a}\n{AYUDA}")),
                }
            }
        }
    }
    let mut rec = Recolector::nuevo().unwrap_or_else(|e| salir_con_error(&e));
    if let Some(r) = captura {
        return capturar(cfg, rec, &r, menu);
    }

    let intervalo = Arc::new(AtomicU64::new(REFRESCOS[cfg.refresco]));
    let (tx, rx) = mpsc::channel();
    {
        let intervalo = intervalo.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            while tx.send(rec.leer()).is_ok() {
                // Dormir de a tramos: un cambio de intervalo se nota enseguida.
                let t = Instant::now();
                while t.elapsed() < Duration::from_millis(intervalo.load(Ordering::Relaxed)) {
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        });
    }

    let mut ventana = Window::new(
        TITULO,
        cfg.ancho,
        cfg.alto,
        WindowOptions { resize: true, scale_mode: ScaleMode::UpperLeft, ..Default::default() },
    )
    .unwrap_or_else(|e| salir_con_error(&format!("no se pudo abrir la ventana: {e}")));
    icono(&mut ventana);
    let (tx, eventos) = mpsc::channel();
    ventana.set_input_callback(Box::new(Oyente(tx)));
    let mut encima = false;
    let mut completa = false;
    let mut pantalla = PantallaCompleta::default();
    let mut cambio = Instant::now();
    let mut app = App::nueva(cfg);
    app.menu = menu;
    app.escribir();
    let parlante = Parlante::nuevo();
    let mut guardada = app.cfg.clone();
    let mut cuadro = Instant::now();
    let mut latido = Instant::now();
    let mut medida = (0, 0);

    while ventana.is_open() {
        while let Ok(d) = rx.try_recv() {
            app.recibir(d);
        }
        let mayus = ventana.is_key_down(Key::LeftShift) || ventana.is_key_down(Key::RightShift);
        while let Ok(e) = eventos.try_recv() {
            match e {
                Entrada::Tecla(k) => app.tecla(k, mayus),
                Entrada::Clic(derecho) => {
                    if let Some((x, y)) = ventana.get_mouse_pos(MouseMode::Discard) {
                        app.clic(x as i32, y as i32, derecho);
                    }
                }
            }
        }
        if let Some((_, dy)) = ventana.get_scroll_wheel() {
            let ctrl = ventana.is_key_down(Key::LeftCtrl) || ventana.is_key_down(Key::RightCtrl);
            if ctrl {
                app.tamano(if dy > 0.0 { 1 } else { -1 });
            } else {
                app.scroll -= if dy > 0.0 { 60 } else { -60 };
            }
            app.sucio = true;
        }
        if let Some(t) = app.escritura {
            if t.elapsed().as_secs_f32() > sonido::SEG_ESCRITURA {
                app.escritura = None;
            }
            app.sucio = true;
        }
        // Un sonido por ciclo: gana el más importante.
        let sones = std::mem::take(&mut app.sones);
        if app.suena() {
            let orden = [Son::Alerta, Son::Escritura, Son::Seleccion, Son::Refresco];
            if let Some(&s) = orden.iter().find(|s| sones.contains(s)) {
                if s != Son::Refresco || app.escritura.is_none() {
                    parlante.tocar(s, (app.cfg.volumen + 1) as f32 * 0.25);
                }
            }
        }
        if app.pulsa() && latido.elapsed() > Duration::from_millis(250) {
            latido = Instant::now();
            app.pulso += 1;
            app.sucio = true;
        }
        if app.cfg.encima != encima {
            encima = app.cfg.encima;
            fijar_encima(&ventana, encima);
        }
        if app.cfg.completa != completa {
            completa = app.cfg.completa;
            cambio = Instant::now();
            pantalla.poner(&ventana, completa);
        }
        intervalo.store(REFRESCOS[app.cfg.refresco], Ordering::Relaxed);

        let (w, h) = ventana.get_size();
        let visible = w >= 80 && h >= 80; // minimizada en Windows informa 0x0
        if (w, h) != medida {
            medida = (w, h);
            app.sucio = true;
        }
        // En pantallas grandes hay más para dibujar: menos cuadros, igual consumo.
        let espera = if w * h > 1_200_000 { 125 } else { 90 };
        let toca = app.animado() && cuadro.elapsed() >= Duration::from_millis(espera);
        if visible && (app.sucio || toca) {
            let dt = if app.animado() { cuadro.elapsed().as_secs_f32().min(0.25) } else { 0.0 };
            cuadro = Instant::now();
            app.pintar(w as i32, h as i32, dt);
            if ventana.update_with_buffer(&app.out, w, h).is_err() {
                break;
            }
            // Se recuerda el tamaño de ventana, no el de pantalla completa.
            if !completa && cambio.elapsed() > Duration::from_millis(700) {
                (app.cfg.ancho, app.cfg.alto) = (w, h);
            }
        } else {
            ventana.update();
        }
        if app.cfg != guardada && !ventana.get_mouse_down(MouseButton::Left) {
            // El tamaño de la ventana se guarda recién al salir.
            let mut a = guardada.clone();
            (a.ancho, a.alto) = (app.cfg.ancho, app.cfg.alto);
            if a != app.cfg {
                app.cfg.guardar();
                guardada = app.cfg.clone();
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    app.cfg.guardar();
}

fn listar() {
    let muestra = |t: &str, base: usize, v: Vec<&str>| {
        println!("{t}:");
        for (i, n) in v.iter().enumerate() {
            println!("  {:2}  {n}", i + base);
        }
    };
    muestra("--estilo", 0, ESTILOS.iter().map(|e| e.nombre).collect());
    muestra("--color (0 = auto)", 1, PALETAS.iter().map(|e| e.nombre).collect());
    muestra("--fondo (0 = auto)", 1, FONDOS.iter().map(|e| e.0).collect());
    muestra("--fuente (0 = auto)", 1, FUENTES.iter().map(|e| e.nombre).collect());
}

fn capturar(cfg: Config, mut rec: Recolector, ruta: &str, menu: bool) {
    let (w, h) = (cfg.ancho as i32, cfg.alto as i32);
    let mut app = App::nueva(cfg);
    app.menu = menu;
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(220));
        app.recibir(rec.leer());
    }
    for _ in 0..60 {
        app.pintar(w, h, 0.1);
    }
    let mut b = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in &app.out {
        b.extend_from_slice(&p.to_be_bytes()[1..]);
    }
    if let Err(e) = std::fs::write(ruta, b) {
        salir_con_error(&format!("no se pudo escribir {ruta}: {e}"));
    }
}
