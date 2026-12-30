//! Lógica sin interfaz: reconocer fechas, buscar archivos y cambiarles la fecha.
use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, TimeZone};
use filetime::FileTime;
use regex::Regex;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const IMAGENES: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "bmp", "tif", "tiff", "webp", "heic", "heif", "avif", "dng",
    "cr2", "nef", "arw", "raw",
];
const VIDEOS: &[&str] = &[
    "mp4", "mov", "avi", "mkv", "3gp", "mpg", "mpeg", "wmv", "m4v", "webm",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modo {
    Auto,
    Formato(usize),
    Fija,
}

/// Formatos reconocidos, del más específico al más general: el modo automático
/// los prueba en este orden. El grupo 1 es la fecha; delante no puede haber
/// otro dígito (la biblioteca `regex` no tiene "lookbehind").
const FORMATOS: [(&str, &str); 5] = [
    ("2014-08-30 22.07.38", r"(?:^|\D)(\d{4}-\d{2}-\d{2} \d{2}\.\d{2}\.\d{2})"),
    ("2014-08-30 22-07-38", r"(?:^|\D)(\d{4}-\d{2}-\d{2} \d{2}-\d{2}-\d{2})"),
    ("20140830_220738", r"(?:^|\D)(\d{8}_\d{6})"),
    ("20140830220738", r"(?:^|\D)(\d{14})"),
    ("20140830 (solo día, WhatsApp)", r"(?:^|\D)(\d{8})(?:\D|$)"),
];

static PATRONES: LazyLock<Vec<Regex>> =
    LazyLock::new(|| FORMATOS.iter().map(|(_, p)| Regex::new(p).unwrap()).collect());

impl Modo {
    pub fn todos() -> impl Iterator<Item = Modo> {
        std::iter::once(Modo::Auto)
            .chain((0..FORMATOS.len()).map(Modo::Formato))
            .chain(std::iter::once(Modo::Fija))
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Modo::Auto => "Automático (detectar en el nombre)",
            Modo::Formato(i) => FORMATOS[i].0,
            Modo::Fija => "Fecha fija para todos",
        }
    }
}

fn buscar(patron: &Regex, nombre: &str) -> Option<NaiveDateTime> {
    let mut desde = 0;
    while let Some(m) = patron.captures_at(nombre, desde).and_then(|c| c.get(1)) {
        let digitos: String = m.as_str().chars().filter(char::is_ascii_digit).collect();
        if let Some(fecha) = de_digitos(&digitos) {
            return Some(fecha);
        }
        desde = m.end(); // esos dígitos no eran una fecha: seguir buscando
    }
    None
}

fn de_digitos(d: &str) -> Option<NaiveDateTime> {
    let n = |a: usize, b: usize| d.get(a..b).map_or(Some(0), |s| s.parse::<u32>().ok());
    let anio = n(0, 4)? as i32;
    if !(1900..=Local::now().year() + 1).contains(&anio) {
        return None;
    }
    NaiveDate::from_ymd_opt(anio, n(4, 6)?, n(6, 8)?)?.and_hms_opt(n(8, 10)?, n(10, 12)?, n(12, 14)?)
}

/// La fecha escrita en el nombre, o `None` si no hay una válida.
pub fn fecha_del_nombre(nombre: &str, modo: Modo) -> Option<NaiveDateTime> {
    match modo {
        Modo::Auto => PATRONES.iter().find_map(|p| buscar(p, nombre)),
        Modo::Formato(i) => buscar(&PATRONES[i], nombre),
        Modo::Fija => None,
    }
}

/// Interpreta `2001-01-01`, `2001-01-01 15:30` o `2001-01-01 15.30.00`.
pub fn leer_fecha(texto: &str) -> Option<NaiveDateTime> {
    let t = texto.replace('.', ":");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    NaiveDateTime::parse_from_str(&t, "%Y-%m-%d %H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(&t, "%Y-%m-%d %H:%M"))
        .ok()
        .or_else(|| NaiveDate::parse_from_str(&t, "%Y-%m-%d").ok()?.and_hms_opt(0, 0, 0))
        .filter(|f| (1..=9999).contains(&f.year()))
}

pub fn texto(fecha: NaiveDateTime) -> String {
    fecha.format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn buscar_archivos(carpeta: &Path, subcarpetas: bool, videos: bool) -> io::Result<Vec<PathBuf>> {
    let mut archivos = Vec::new();
    let mut dirs = Vec::new();
    for e in std::fs::read_dir(carpeta)?.flatten() {
        let ruta = e.path();
        let Ok(tipo) = e.file_type() else { continue };
        if tipo.is_dir() {
            dirs.push(ruta);
        } else if ruta.is_file() && es_foto(&ruta, videos) {
            archivos.push(ruta);
        }
    }
    archivos.sort();
    if subcarpetas {
        dirs.sort();
        for d in dirs {
            // Una subcarpeta ilegible no impide procesar el resto.
            archivos.extend(buscar_archivos(&d, true, videos).unwrap_or_default());
        }
    }
    Ok(archivos)
}

fn es_foto(ruta: &Path, videos: bool) -> bool {
    let Some(ext) = ruta.extension() else { return false };
    let ext = ext.to_string_lossy().to_lowercase();
    let oculto_mac = ruta.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._"));
    !oculto_mac && (IMAGENES.contains(&&*ext) || videos && VIDEOS.contains(&&*ext))
}

/// (acceso, modificación)
pub type Fechas = (FileTime, FileTime);

pub fn fechas_actuales(ruta: &Path) -> io::Result<Fechas> {
    let m = std::fs::metadata(ruta)?;
    Ok((FileTime::from_last_access_time(&m), FileTime::from_last_modification_time(&m)))
}

pub fn a_local(t: FileTime) -> Option<NaiveDateTime> {
    Some(DateTime::from_timestamp(t.unix_seconds(), 0)?.with_timezone(&Local).naive_local())
}

pub fn poner_fechas(ruta: &Path, (acceso, modificacion): Fechas) -> io::Result<()> {
    filetime::set_file_times(ruta, acceso, modificacion)?;
    // Algunas unidades en la nube aceptan el cambio pero lo ignoran.
    let quedo = fechas_actuales(ruta)?.1.unix_seconds();
    if (quedo - modificacion.unix_seconds()).abs() > 2 {
        return Err(io::Error::other("la unidad ignoró el cambio de fecha"));
    }
    Ok(())
}

pub fn cambiar_fecha(ruta: &Path, fecha: NaiveDateTime) -> io::Result<()> {
    // Una hora que no existió (salto de horario de verano) se corre una hora.
    let local = Local
        .from_local_datetime(&fecha)
        .earliest()
        .or_else(|| Local.from_local_datetime(&(fecha + chrono::Duration::hours(1))).earliest())
        .ok_or_else(|| io::Error::other("fecha inválida"))?;
    let t = FileTime::from_unix_time(local.timestamp(), 0);
    poner_fechas(ruta, (t, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto(nombre: &str) -> Option<String> {
        fecha_del_nombre(nombre, Modo::Auto).map(texto)
    }

    #[test]
    fn reconoce_los_cinco_formatos() {
        for (nombre, fecha) in [
            ("2014-08-30 22.07.38.jpg", "2014-08-30 22:07:38"),
            ("2014-08-30 22-07-39.JPG", "2014-08-30 22:07:39"),
            ("IMG_20140830_220738.jpg", "2014-08-30 22:07:38"),
            ("IMG_20140830220740.png", "2014-08-30 22:07:40"),
            ("PXL_20210102_030405678.jpg", "2021-01-02 03:04:05"),
            ("IMG-20190428-WA0020.jpg", "2019-04-28 00:00:00"),
            ("99999999-20190428.jpg", "2019-04-28 00:00:00"),
            ("ñandú 20190428.jpg", "2019-04-28 00:00:00"),
        ] {
            assert_eq!(auto(nombre).as_deref(), Some(fecha), "{nombre}");
        }
    }

    #[test]
    fn descarta_lo_que_no_es_fecha() {
        for n in ["DSC_99999999.jpg", "foto.jpg", "20141330.jpg", "120190428.jpg", "20190230.jpg"] {
            assert_eq!(auto(n), None, "{n}");
        }
        assert_eq!(fecha_del_nombre("IMG-20190428-WA1.jpg", Modo::Formato(2)), None);
    }

    #[test]
    fn lee_la_fecha_fija() {
        for t in ["2001-01-02", " 2001-01-02  00:00 ", "2001-01-02 00.00.00"] {
            assert_eq!(leer_fecha(t).map(texto).as_deref(), Some("2001-01-02 00:00:00"), "{t}");
        }
        assert!(leer_fecha("2001-13-01").is_none() && leer_fecha("").is_none());
    }

    #[test]
    fn cambia_y_restaura() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("[Fotos ñ");
        std::fs::create_dir_all(base.join("sub")).unwrap();
        for n in ["a.JPG", "b.mp4", "c.txt", "._a.jpg", "sub/d.png"] {
            std::fs::write(base.join(n), "").unwrap();
        }
        let cuantos = |s, v| buscar_archivos(&base, s, v).unwrap().len();
        assert_eq!((cuantos(false, false), cuantos(true, false), cuantos(true, true)), (1, 2, 3));
        let foto = base.join("a.JPG");
        let antes = fechas_actuales(&foto).unwrap();
        for t in ["2001-01-01 12:30:15", "1965-05-04 00:00:00"] {
            cambiar_fecha(&foto, leer_fecha(t).unwrap()).unwrap();
            assert_eq!(texto(a_local(fechas_actuales(&foto).unwrap().1).unwrap()), t);
        }
        poner_fechas(&foto, antes).unwrap();
        assert_eq!(fechas_actuales(&foto).unwrap().1, antes.1);
        assert!(cambiar_fecha(&base.join("no.jpg"), leer_fecha("2001-01-01").unwrap()).is_err());
    }
}
