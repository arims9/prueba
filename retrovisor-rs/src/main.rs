//! RetroVisor: visor y explorador de imágenes con interfaz clásica.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod browser;
mod dialogs;
mod edit;
mod fileops;
mod imaging;
mod jpegtran;
mod settings;
mod theme;
mod thumbs;
mod viewer;

use std::path::PathBuf;

fn usage() -> String {
    format!(
        "{} {}\n\nUso: retrovisor [opciones] [carpeta | imágenes...]\n\n  -s, --slideshow     iniciar una presentación\n  -f, --fullscreen    pantalla completa\n  --convert-moz Q ENTRADA SALIDA\n                      convierte una imagen a JPEG MozJPEG (calidad Q) sin abrir la ventana\n  --optimize ARCHIVO.jpg\n                      optimiza un JPEG sin pérdida con MozJPEG\n  --rotate 90|180|270 ARCHIVO.jpg\n                      rota un JPEG sin pérdida\n  -h, --help          esta ayuda\n  -v, --version       versión\n",
        app::APP_NAME,
        app::VERSION
    )
}

/// Órdenes sin interfaz (útiles para guiones y pruebas).
fn cli(args: &[String]) -> Option<i32> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.first().copied() {
        Some("-h") | Some("--help") => {
            println!("{}", usage());
            Some(0)
        }
        Some("-v") | Some("--version") => {
            println!("{} {}", app::APP_NAME, app::VERSION);
            Some(0)
        }
        Some("--convert-moz") if a.len() == 4 => {
            let q: u8 = a[1].parse().unwrap_or(80);
            let r = imaging::load_image(std::path::Path::new(a[2]), false).and_then(|l| {
                let o = imaging::SaveOpts { quality: q, subsampling: settings::Subsampling::S420, keep_exif: true, png_compress: 6 };
                imaging::save_image(&l.image, std::path::Path::new(a[3]), imaging::SaveFormat::MozJpeg, &o, l.exif.as_deref(), l.icc.as_deref())
            });
            Some(match r {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            })
        }
        Some("--optimize") if a.len() == 2 => Some(match imaging::mozjpeg_optimize(std::path::Path::new(a[1])) {
            Ok((b, af)) => {
                println!("{b} -> {af}");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        }),
        Some("--selftest") => {
            let (ok, rep) = imaging::mozjpeg_selftest();
            println!("{rep}");
            Some(if ok { 0 } else { 1 })
        }
        Some("--rotate") if a.len() == 3 => {
            let op = match a[1] {
                "90" => jpegtran::Op::Rot90,
                "180" => jpegtran::Op::Rot180,
                "270" => jpegtran::Op::Rot270,
                _ => return Some(2),
            };
            Some(match imaging::rotate_file(std::path::Path::new(a[2]), op, true) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            })
        }
        _ => None,
    }
}

fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = cli(&raw) {
        std::process::exit(code);
    }
    let mut args = app::StartArgs { paths: vec![], slideshow: false, fullscreen: false };
    for a in &raw {
        match a.as_str() {
            "-s" | "--slideshow" => args.slideshow = true,
            "-f" | "--fullscreen" => args.fullscreen = true,
            s if s.starts_with("file://") => args.paths.push(PathBuf::from(percent_decode(&s[7..]))),
            s if s.starts_with('-') => {}
            s => args.paths.push(PathBuf::from(s)),
        }
    }
    let s = settings::Settings::load();
    let icon = image::load_from_memory(app::ICON_PNG).ok().map(|i| {
        let i = i.thumbnail(256, 256).to_rgba8();
        eframe::egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
    });
    let mut vp = eframe::egui::ViewportBuilder::default()
        .with_title(app::APP_NAME)
        .with_app_id("retrovisor")
        .with_inner_size([s.window_size[0].max(640.0), s.window_size[1].max(480.0)])
        .with_min_inner_size([480.0, 360.0])
        .with_maximized(s.window_maximized)
        .with_drag_and_drop(true);
    if let Some(i) = icon {
        vp = vp.with_icon(i);
    }
    let opts = eframe::NativeOptions { viewport: vp, vsync: true, multisampling: 0, depth_buffer: 0, persist_window: false, ..Default::default() };
    let r = eframe::run_native(app::APP_NAME, opts, Box::new(move |cc| Ok(Box::new(app::App::new(cc, args)))));
    if let Err(e) = r {
        eprintln!("RetroVisor: no se pudo iniciar la interfaz gráfica: {e}");
        #[cfg(windows)]
        {
            let msg: Vec<u16> = format!("No se pudo iniciar la interfaz gráfica (OpenGL 2.0 o superior necesario):\n{e}").encode_utf16().chain(Some(0)).collect();
            let title: Vec<u16> = "RetroVisor".encode_utf16().chain(Some(0)).collect();
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(), msg.as_ptr(), title.as_ptr(), 0x10);
            }
        }
        std::process::exit(1);
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}
