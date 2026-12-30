//! Cambia la fecha de modificación de las imágenes de una carpeta.
mod fechas;

use chrono::NaiveDateTime;
use eframe::egui::{self, Color32, RichText};
use egui_extras::{Column, TableBuilder};
use fechas::{Fechas, Modo};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

enum Estado {
    Pendiente,
    SinFecha,
    Cambiado,
    Error(String),
}

struct Fila {
    ruta: PathBuf,
    nombre: String,
    actual: Option<NaiveDateTime>,
    nueva: Option<NaiveDateTime>,
    estado: Estado,
}

/// Lo que los hilos de trabajo le avisan a la ventana.
enum Aviso {
    Lista(u64, Result<Vec<Fila>, String>),
    Cambio(usize, Result<Fechas, String>, Option<Fechas>),
    FinCambio,
    FinDeshacer(usize, Vec<(PathBuf, Fechas)>),
    Carpeta(Option<PathBuf>),
}

#[derive(PartialEq)]
enum Tarea {
    Ninguna,
    Leyendo,
    Cambiando,
    Deshaciendo,
    Eligiendo,
}

struct App {
    carpeta: String,
    modo: Modo,
    fija: String,
    subcarpetas: bool,
    videos: bool,
    oscuro: bool,
    filas: Vec<Fila>,
    anteriores: Vec<(PathBuf, Fechas)>,
    mensaje: String,
    tarea: Tarea,
    confirmar: bool,
    /// Número de la última lectura pedida; las respuestas viejas se descartan.
    pedido: u64,
    /// Mensaje a mostrar cuando termine la próxima lectura.
    mensaje_luego: Option<String>,
    tx: Sender<Aviso>,
    rx: Receiver<Aviso>,
}

fn archivo_tema() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(base.join("CambiarFecha/tema.txt"))
}

fn leer_oscuro() -> bool {
    archivo_tema()
        .and_then(|r| std::fs::read_to_string(r).ok())
        .is_some_and(|t| t.trim() == "oscuro")
}

fn guardar_oscuro(oscuro: bool) {
    // Si falla, sólo se pierde la preferencia para la próxima vez.
    if let Some(ruta) = archivo_tema() {
        let _ = std::fs::create_dir_all(ruta.parent().unwrap());
        let _ = std::fs::write(ruta, if oscuro { "oscuro" } else { "claro" });
    }
}

fn expandir(texto: &str) -> PathBuf {
    let t = texto.trim();
    match (t.strip_prefix('~'), std::env::var_os("HOME")) {
        (Some(resto), Some(casa)) if resto.is_empty() || resto.starts_with('/') => {
            PathBuf::from(casa).join(resto.trim_start_matches('/'))
        }
        _ => PathBuf::from(t),
    }
}

fn leer_lista(
    carpeta: &Path, sub: bool, videos: bool, modo: Modo, fija: Option<NaiveDateTime>,
) -> Result<Vec<Fila>, String> {
    if !carpeta.is_dir() {
        return Err("La carpeta no existe.".into());
    }
    let rutas = fechas::buscar_archivos(carpeta, sub, videos)
        .map_err(|e| format!("No se puede leer la carpeta: {e}"))?;
    Ok(rutas
        .into_iter()
        .map(|ruta| {
            let archivo = ruta.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let nueva = fija.or_else(|| fechas::fecha_del_nombre(&archivo, modo));
            Fila {
                nombre: ruta.strip_prefix(carpeta).unwrap_or(&ruta).to_string_lossy().into_owned(),
                actual: fechas::fechas_actuales(&ruta).ok().and_then(|f| fechas::a_local(f.1)),
                estado: if nueva.is_some() { Estado::Pendiente } else { Estado::SinFecha },
                nueva,
                ruta,
            }
        })
        .collect())
}

impl App {
    fn new(cc: &eframe::CreationContext, carpeta: String) -> Self {
        let (tx, rx) = channel();
        let mut app = App {
            carpeta,
            modo: Modo::Auto,
            fija: "2001-01-01 00:00:00".into(),
            subcarpetas: false,
            videos: false,
            oscuro: leer_oscuro(),
            filas: Vec::new(),
            anteriores: Vec::new(),
            mensaje: String::new(),
            tarea: Tarea::Ninguna,
            confirmar: false,
            pedido: 0,
            mensaje_luego: None,
            tx,
            rx,
        };
        app.aplicar_tema(&cc.egui_ctx);
        app.actualizar(&cc.egui_ctx);
        app
    }

    fn aplicar_tema(&self, ctx: &egui::Context) {
        ctx.set_theme(if self.oscuro { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.all_styles_mut(|s| {
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
            s.spacing.item_spacing = egui::vec2(8.0, 8.0);
            s.spacing.interact_size.y = 26.0;
        });
        // Más contraste que el tema claro de fábrica.
        ctx.style_mut_of(egui::Theme::Light, |s| {
            let v = &mut s.visuals;
            let borde = egui::Stroke::new(1.0_f32, Color32::from_gray(0xa8));
            v.widgets.noninteractive.fg_stroke.color = Color32::from_gray(0x20);
            v.widgets.inactive.fg_stroke.color = Color32::from_gray(0x20);
            v.widgets.inactive.bg_stroke = borde;
            v.widgets.inactive.weak_bg_fill = Color32::from_gray(0xe4);
            v.widgets.inactive.bg_fill = Color32::WHITE;
        });
        ctx.style_mut_of(egui::Theme::Dark, |s| {
            let v = &mut s.visuals;
            v.widgets.noninteractive.fg_stroke.color = Color32::from_gray(0xdc);
            v.widgets.inactive.fg_stroke.color = Color32::from_gray(0xe4);
            v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_gray(0x58));
        });
    }

    /// Ejecuta `f` en otro hilo para que la ventana no se congele.
    fn en_hilo(&self, ctx: &egui::Context, f: impl FnOnce(&dyn Fn(Aviso)) + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            f(&|aviso| {
                let _ = tx.send(aviso);
                ctx.request_repaint();
            })
        });
    }

    fn actualizar(&mut self, ctx: &egui::Context) {
        self.pedido += 1; // invalida cualquier lectura en curso
        self.filas.clear();
        self.tarea = Tarea::Ninguna;
        if self.carpeta.trim().is_empty() {
            self.mensaje = "Elegí una carpeta para empezar.".into();
            return;
        }
        let fija = match self.modo {
            Modo::Fija => match fechas::leer_fecha(&self.fija) {
                Some(f) => Some(f),
                None => {
                    self.mensaje = "Escribí la fecha como AAAA-MM-DD o AAAA-MM-DD HH:MM:SS.".into();
                    return;
                }
            },
            _ => None,
        };
        self.mensaje = "Leyendo la carpeta…".into();
        self.tarea = Tarea::Leyendo;
        let (carpeta, id) = (expandir(&self.carpeta), self.pedido);
        let (sub, videos, modo) = (self.subcarpetas, self.videos, self.modo);
        self.en_hilo(ctx, move |avisar| {
            avisar(Aviso::Lista(id, leer_lista(&carpeta, sub, videos, modo, fija)))
        });
    }

    fn elegir(&mut self, ctx: &egui::Context) {
        self.pedido += 1;
        self.tarea = Tarea::Eligiendo;
        let actual = expandir(&self.carpeta);
        self.en_hilo(ctx, move |avisar| {
            let mut d = rfd::FileDialog::new().set_title("Elegí la carpeta");
            if actual.is_dir() {
                d = d.set_directory(actual);
            }
            avisar(Aviso::Carpeta(d.pick_folder()))
        });
    }

    fn cambiar(&mut self, ctx: &egui::Context) {
        self.tarea = Tarea::Cambiando;
        self.anteriores.clear();
        let plan: Vec<_> = self
            .filas
            .iter()
            .enumerate()
            .filter_map(|(i, f)| Some((i, f.ruta.clone(), f.nueva?)))
            .collect();
        self.en_hilo(ctx, move |avisar| {
            for (i, ruta, fecha) in plan {
                let previas = fechas::fechas_actuales(&ruta).ok();
                let r = fechas::cambiar_fecha(&ruta, fecha)
                    .and_then(|_| fechas::fechas_actuales(&ruta))
                    .map_err(|e| e.to_string());
                avisar(Aviso::Cambio(i, r, previas));
            }
            avisar(Aviso::FinCambio)
        });
    }

    fn deshacer(&mut self, ctx: &egui::Context) {
        self.tarea = Tarea::Deshaciendo;
        self.mensaje = "Restaurando fechas…".into();
        let anteriores = std::mem::take(&mut self.anteriores);
        self.en_hilo(ctx, move |avisar| {
            let total = anteriores.len();
            let fallidos: Vec<_> = anteriores
                .into_iter()
                .filter(|(ruta, f)| fechas::poner_fechas(ruta, *f).is_err())
                .collect();
            avisar(Aviso::FinDeshacer(total - fallidos.len(), fallidos))
        });
    }

    fn para_cambiar(&self) -> usize {
        self.filas.iter().filter(|f| f.nueva.is_some()).count()
    }

    fn recibir(&mut self, ctx: &egui::Context) {
        while let Ok(aviso) = self.rx.try_recv() {
            match aviso {
                Aviso::Lista(id, _) if id != self.pedido => {}
                Aviso::Lista(_, resultado) => {
                    self.tarea = Tarea::Ninguna;
                    self.mensaje = match resultado {
                        Err(e) => e,
                        Ok(filas) => {
                            self.filas = filas;
                            let n = self.para_cambiar();
                            if self.filas.is_empty() {
                                "No hay imágenes en esta carpeta.".into()
                            } else {
                                format!("{n} para cambiar, {} sin fecha en el nombre.", self.filas.len() - n)
                            }
                        }
                    };
                    if let Some(m) = self.mensaje_luego.take() {
                        self.mensaje = m;
                    }
                }
                Aviso::Cambio(i, resultado, previas) => {
                    let fila = &mut self.filas[i];
                    if let Some(p) = previas {
                        self.anteriores.push((fila.ruta.clone(), p));
                    }
                    fila.estado = match resultado {
                        Ok(f) => {
                            fila.actual = fechas::a_local(f.1);
                            Estado::Cambiado
                        }
                        Err(e) => Estado::Error(e),
                    };
                    self.mensaje = format!("Procesando: {}", self.filas[i].nombre);
                }
                Aviso::FinCambio => {
                    self.tarea = Tarea::Ninguna;
                    let cuenta = |f: fn(&Estado) -> bool| self.filas.iter().filter(|x| f(&x.estado)).count();
                    self.mensaje = format!(
                        "Listo: {} cambiados, {} con error.",
                        cuenta(|e| matches!(e, Estado::Cambiado)),
                        cuenta(|e| matches!(e, Estado::Error(_)))
                    );
                }
                Aviso::FinDeshacer(bien, fallidos) => {
                    self.mensaje_luego =
                        Some(format!("Deshecho: {bien} restaurados, {} con error.", fallidos.len()));
                    self.anteriores = fallidos;
                    self.actualizar(ctx);
                }
                Aviso::Carpeta(elegida) => {
                    self.tarea = Tarea::Ninguna;
                    if let Some(c) = elegida {
                        self.carpeta = c.to_string_lossy().into_owned();
                    }
                    self.actualizar(ctx);
                }
            }
        }
    }

    fn controles(&mut self, ui: &mut egui::Ui) -> bool {
        let mut cambio = false;
        ui.horizontal(|ui| {
            ui.label("Carpeta:");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Elegir…").clicked() {
                    self.elegir(ui.ctx());
                }
                let campo = egui::TextEdit::singleline(&mut self.carpeta)
                    .desired_width(f32::INFINITY)
                    .margin(egui::vec2(6.0, 5.0));
                cambio |= ui.add(campo).changed();
            });
        });
        ui.horizontal(|ui| {
            ui.label("Fecha:   ");
            egui::ComboBox::from_id_salt("modo")
                .width(270.0)
                .height(320.0)
                .selected_text(self.modo.nombre())
                .show_ui(ui, |ui| {
                    for m in Modo::todos() {
                        cambio |= ui.selectable_value(&mut self.modo, m, m.nombre()).changed();
                    }
                });
            let campo = egui::TextEdit::singleline(&mut self.fija)
                .desired_width(150.0)
                .margin(egui::vec2(6.0, 5.0));
            cambio |= ui.add_enabled(self.modo == Modo::Fija, campo).changed();
        });
        ui.horizontal(|ui| {
            cambio |= ui.checkbox(&mut self.subcarpetas, "Incluir subcarpetas").changed();
            cambio |= ui.checkbox(&mut self.videos, "Incluir videos").changed();
        });
        cambio
    }

    fn tabla(&self, ui: &mut egui::Ui) {
        let (verde, rojo) = if self.oscuro {
            (Color32::from_rgb(0x7b, 0xd8, 0x8f), Color32::from_rgb(0xff, 0x8a, 0x80))
        } else {
            (Color32::from_rgb(0x1b, 0x7a, 0x34), Color32::from_rgb(0xb3, 0x26, 0x1e))
        };
        let (normal, apagado) = (ui.visuals().text_color(), ui.visuals().weak_text_color());
        TableBuilder::new(ui)
            .striped(true)
            .auto_shrink(false)
            .column(Column::remainder().at_least(200.0).clip(true))
            .columns(Column::exact(150.0), 2)
            .column(Column::exact(210.0).clip(true))
            .header(26.0, |mut h| {
                for t in ["Archivo", "Fecha actual", "Fecha nueva", "Estado"] {
                    h.col(|ui| {
                        ui.strong(t);
                    });
                }
            })
            .body(|b| {
                b.rows(24.0, self.filas.len(), |mut r| {
                    let f = &self.filas[r.index()];
                    let (color, estado) = match &f.estado {
                        Estado::Pendiente => (normal, String::new()),
                        Estado::SinFecha => (apagado, "Sin fecha en el nombre".into()),
                        Estado::Cambiado => (verde, "Cambiado".into()),
                        Estado::Error(e) => (rojo, format!("Error: {e}")),
                    };
                    let textos = [
                        f.nombre.clone(),
                        f.actual.map_or("?".into(), fechas::texto),
                        f.nueva.map_or("—".into(), fechas::texto),
                        estado,
                    ];
                    for t in textos {
                        r.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(t).color(color)).truncate());
                        });
                    }
                });
            });
    }

    fn dialogo(&mut self, ctx: &egui::Context) {
        let mut respuesta = None;
        let modal = egui::Modal::new("confirmar".into()).show(ctx, |ui| {
            ui.set_width(330.0);
            ui.heading("Confirmar");
            ui.label(format!("¿Cambiar la fecha de {} archivos?", self.para_cambiar()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Cambiar").clicked() {
                    respuesta = Some(true);
                }
                if ui.button("Cancelar").clicked() {
                    respuesta = Some(false);
                }
            });
        });
        if modal.should_close() {
            respuesta = respuesta.or(Some(false));
        }
        if let Some(si) = respuesta {
            self.confirmar = false;
            if si {
                self.cambiar(ctx);
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.recibir(ctx);
        let escribiendo = matches!(self.tarea, Tarea::Cambiando | Tarea::Deshaciendo);
        if escribiendo && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); // no cortar a mitad de camino
        }
        let libre = !escribiendo && self.tarea != Tarea::Eligiendo;

        egui::TopBottomPanel::top("arriba").show(ctx, |ui| {
            ui.add_space(6.0);
            if ui.add_enabled_ui(libre, |ui| self.controles(ui)).inner && libre {
                self.actualizar(ctx);
            }
            ui.add_space(4.0);
        });
        egui::TopBottomPanel::bottom("abajo").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut self.oscuro, "Modo oscuro").changed() {
                    self.aplicar_tema(ctx);
                    guardar_oscuro(self.oscuro);
                }
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let listo = self.tarea == Tarea::Ninguna;
                    if ui.add_enabled(listo && self.para_cambiar() > 0, egui::Button::new("Cambiar fechas")).clicked() {
                        self.confirmar = true;
                    }
                    if ui.add_enabled(listo && !self.anteriores.is_empty(), egui::Button::new("Deshacer")).clicked() {
                        self.deshacer(ctx);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(&self.mensaje).truncate());
                    });
                });
            });
            ui.add_space(6.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| self.tabla(ui));
        if self.confirmar {
            self.dialogo(ctx);
        }
    }
}

fn main() -> eframe::Result {
    let carpeta = std::env::args_os().nth(1).map(|a| a.to_string_lossy().into_owned()).unwrap_or_default();
    let icono = eframe::icon_data::from_png_bytes(include_bytes!("../recursos/cambiar-fecha.png"))
        .expect("ícono incluido en el programa");
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("cambiar-fecha")
            .with_inner_size([920.0, 600.0])
            .with_min_inner_size([760.0, 420.0])
            .with_icon(icono),
        ..Default::default()
    };
    eframe::run_native(
        "Cambiar fecha de imágenes",
        opciones,
        Box::new(|cc| Ok(Box::new(App::new(cc, carpeta)))),
    )
}
