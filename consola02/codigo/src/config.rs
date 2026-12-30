//! Preferencias del usuario. Se guardan en un archivo de texto simple.

use crate::estilos::{ESTILOS, FONDOS, FUENTES, PALETAS};
use std::path::PathBuf;

pub const REFRESCOS: &[u64] = &[500, 1000, 1500, 2000, 3000, 5000];

#[derive(Clone, PartialEq)]
pub struct Config {
    pub estilo: usize,
    /// En estas tres, 0 = automático (lo que propone el estilo).
    pub color: usize,
    pub fondo: usize,
    pub fuente: usize,
    /// Ancho de celda en píxeles; 0 = se ajusta a la ventana.
    pub tam: usize,
    pub refresco: usize,
    /// Efectos: 0 = automático, 1 = sí, 2 = no.
    pub lineas: usize,
    pub brillo: usize,
    pub curva: usize,
    pub sonido: usize,
    /// 0 a 3: 25 %, 50 %, 75 %, 100 %.
    pub volumen: usize,
    pub quieto: bool,
    pub encima: bool,
    pub completa: bool,
    pub ancho: usize,
    pub alto: usize,
}

impl Default for Config {
    fn default() -> Self {
        // Con pantallas escaladas (125 %, 150 %...) la ventana inicial crece igual.
        #[cfg(windows)]
        let dpi = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForSystem() } as usize;
        #[cfg(not(windows))]
        let dpi = 96;
        Config {
            estilo: 0,
            color: 0,
            fondo: 0,
            fuente: 0,
            tam: 0,
            refresco: 2,
            lineas: 0,
            brillo: 0,
            curva: 0,
            sonido: 0,
            volumen: 1,
            quieto: false,
            encima: false,
            completa: false,
            ancho: 980 * dpi / 96,
            alto: 640 * dpi / 96,
        }
    }
}

fn ruta() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else {
        match std::env::var_os("XDG_CONFIG_HOME") {
            Some(x) if !x.is_empty() => PathBuf::from(x),
            _ => PathBuf::from(std::env::var_os("HOME")?).join(".config"),
        }
    };
    Some(base.join("cyber-monitor").join("config.txt"))
}

impl Config {
    fn campos(&mut self) -> [(&'static str, &mut usize, usize); 11] {
        [
            ("estilo", &mut self.estilo, ESTILOS.len()),
            ("color", &mut self.color, PALETAS.len() + 1),
            ("fondo", &mut self.fondo, FONDOS.len() + 1),
            ("fuente", &mut self.fuente, FUENTES.len() + 1),
            ("tam", &mut self.tam, 31),
            ("refresco", &mut self.refresco, REFRESCOS.len()),
            ("lineas", &mut self.lineas, 3),
            ("brillo", &mut self.brillo, 3),
            ("curva", &mut self.curva, 3),
            ("sonido", &mut self.sonido, 3),
            ("volumen", &mut self.volumen, 4),
        ]
    }

    pub fn cargar() -> Self {
        let mut c = Config::default();
        if let Some(t) = ruta().and_then(|r| std::fs::read_to_string(r).ok()) {
            for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
                if let Ok(v) = v.trim().parse() {
                    c.poner(k.trim(), v);
                }
            }
        }
        c
    }

    /// Asigna un valor por nombre; ignora lo que esté fuera de rango.
    pub fn poner(&mut self, k: &str, v: usize) -> bool {
        match k {
            "quieto" => self.quieto = v == 1,
            "encima" => self.encima = v == 1,
            "completa" => self.completa = v == 1,
            "ancho" => self.ancho = v.clamp(300, 8000),
            "alto" => self.alto = v.clamp(200, 8000),
            _ => {
                for (n, campo, max) in self.campos() {
                    if n == k && v < max {
                        *campo = v;
                        return true;
                    }
                }
                return false;
            }
        }
        true
    }

    pub fn guardar(&self) {
        let Some(r) = ruta() else { return };
        if let Some(d) = r.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let mut c = self.clone();
        let mut t = String::new();
        for (n, v, _) in c.campos() {
            t += &format!("{n}={v}\n");
        }
        t += &format!(
            "quieto={}\nencima={}\ncompleta={}\nancho={}\nalto={}\n",
            self.quieto as u8, self.encima as u8, self.completa as u8, self.ancho, self.alto
        );
        let _ = std::fs::write(r, t);
    }
}
