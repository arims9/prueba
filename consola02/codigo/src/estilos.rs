//! Tablas de estilos, paletas y fuentes. Para agregar un estilo o un color
//! alcanza con sumar una entrada acá: el menú se arma solo.

pub struct Paleta {
    pub nombre: &'static str,
    pub fondo: u32,
    pub texto: u32,
    pub titulo: u32,
    pub barra: u32,
    pub tenue: u32,
    pub alerta: u32,
}

const fn p(
    nombre: &'static str,
    fondo: u32,
    texto: u32,
    titulo: u32,
    barra: u32,
    tenue: u32,
    alerta: u32,
) -> Paleta {
    Paleta { nombre, fondo, texto, titulo, barra, tenue, alerta }
}

pub const PALETAS: &[Paleta] = &[
    p("Menta original", 0x000000, 0x66FFCC, 0x00FFAA, 0x00CC88, 0x1F6B55, 0xFF5577),
    p("Verde fósforo P1", 0x020A03, 0x4DFF6A, 0xA6FFB4, 0x2FD94C, 0x1C6B2B, 0xE8FF70),
    p("Ámbar P3", 0x0C0600, 0xFFB000, 0xFFD673, 0xE89200, 0x7A4E00, 0xFF5A2A),
    p("Naranja plasma", 0x0F0300, 0xFF7A1F, 0xFFB47A, 0xF25A00, 0x7D3208, 0xFFE24A),
    p("Azul terminal", 0x00030F, 0x5CB8FF, 0xB8E2FF, 0x2B8CF0, 0x1E4B85, 0xFF7A5C),
    p("Cian hielo", 0x000A0D, 0x7DF3FF, 0xDCFCFF, 0x22C7DD, 0x1D6470, 0xFF6B8A),
    p("Rojo alerta", 0x0B0000, 0xFF5A4D, 0xFFA8A0, 0xE0261A, 0x7A1F18, 0xFFE14D),
    p("Violeta", 0x07020F, 0xC79BFF, 0xE9D8FF, 0x9A52F5, 0x553583, 0xFF6FA8),
    p("Rosa neón", 0x0D0009, 0xFF7AD1, 0xFFC4EB, 0xF52BAA, 0x7D2560, 0x5CF2FF),
    p("Blanco P4", 0x050607, 0xD9E1E6, 0xFFFFFF, 0xAEBBC4, 0x5D676E, 0xFF7061),
    p("Matrix", 0x000300, 0x5CFF7E, 0xD6FFDE, 0x00D935, 0x0C6B24, 0xF0FF8C),
    p("Cyberpunk", 0x08060E, 0x5FF0F5, 0xFCEE0A, 0xFF2A6D, 0x4C4A78, 0xFF4433),
    p("Synthwave", 0x140624, 0xF3D3FF, 0xFF5FD2, 0x2DE2E6, 0x7C4FA3, 0xFFB13D),
    p("Azul DOS", 0x0000A0, 0xE6E6E6, 0xFFFF55, 0x55FFFF, 0x7C7CE0, 0xFF7777),
    p("Micro 8 bits", 0x40318D, 0xA9A0F0, 0xFFFFFF, 0x8FD9D0, 0x7567C7, 0xF2A08C),
    p("Consola portátil", 0x9BBC0F, 0x0F380F, 0x0F380F, 0x306230, 0x55782A, 0x7A1C0C),
    p("Papel continuo", 0xF4F1E4, 0x2B2F3A, 0x1C3F78, 0x35568C, 0x8C8E88, 0xB3261E),
    p("Sepia", 0xEADBB8, 0x4A3218, 0x7A2E0E, 0x8A5A2B, 0x9D8660, 0xB0261A),
    p("Nave estelar", 0x000000, 0xFFCC99, 0xFF9933, 0x9999FF, 0x8A6A7F, 0xE0504C),
    p("Holograma", 0x01080F, 0x9FE8FF, 0x35D0FF, 0x1AF0C4, 0x27597A, 0xFF9F1C),
    p("Militar", 0x0A0D06, 0xB9C98A, 0xE3EBC0, 0x87A33C, 0x505D34, 0xFF8A3C),
    p("Nórdico", 0x232933, 0xD8DEE9, 0x88C0D0, 0x81A1C1, 0x5E6B82, 0xE07A84),
    p("Noche violeta", 0x21222C, 0xF2F2EC, 0xBD93F9, 0x50FA7B, 0x6D7AA8, 0xFF5F5F),
    p("Atardecer", 0x160A12, 0xFFD9B0, 0xFF8552, 0xE8476A, 0x7C4A55, 0xFFE066),
    p("Madre 6000", 0x010604, 0x86EFA6, 0xEAFFDC, 0x46C97C, 0x2B6B48, 0xFFB03A),
];

pub struct DefFuente {
    pub nombre: &'static str,
    pub datos: &'static [u8],
    /// Alto de línea en múltiplos del ancho de celda.
    pub alto: f32,
}

pub const F_CLASICA: usize = 0;
pub const F_VIDEO: usize = 1;
pub const F_MAINFRAME: usize = 2;
pub const F_TECNO: usize = 3;
pub const F_ARCADE: usize = 4;
pub const F_JAPON: usize = 5;

pub const FUENTES: &[DefFuente] = &[
    DefFuente { nombre: "Clásica", datos: include_bytes!("../fuentes/Cousine-Bold.ttf"), alto: 1.85 },
    DefFuente { nombre: "Videoterminal", datos: include_bytes!("../fuentes/VT323-Regular.ttf"), alto: 1.95 },
    DefFuente { nombre: "Mainframe", datos: include_bytes!("../fuentes/IBMPlexMono-Medium.ttf"), alto: 1.9 },
    DefFuente { nombre: "Tecno", datos: include_bytes!("../fuentes/ShareTechMono-Regular.ttf"), alto: 1.95 },
    DefFuente { nombre: "Arcade 8 bits", datos: include_bytes!("../fuentes/PressStart2P-Regular.ttf"), alto: 1.7 },
    DefFuente { nombre: "Gótica pixel", datos: include_bytes!("../fuentes/DotGothic16-Regular.ttf"), alto: 1.95 },
];

#[derive(Clone, Copy, PartialEq)]
pub enum Fondo {
    Liso,
    Lluvia,
    Binario,
    Estrellas,
    Rejilla,
    Hud,
    Papel,
    Ruido,
    Ondas,
    Terreno,
}

pub const FONDOS: &[(&str, Fondo)] = &[
    ("Liso", Fondo::Liso),
    ("Lluvia matrix", Fondo::Lluvia),
    ("Lluvia binaria", Fondo::Binario),
    ("Estrellas", Fondo::Estrellas),
    ("Horizonte neón", Fondo::Rejilla),
    ("Cuadrícula HUD", Fondo::Hud),
    ("Papel continuo", Fondo::Papel),
    ("Estática CRT", Fondo::Ruido),
    ("Osciloscopio", Fondo::Ondas),
    ("Terreno 3D", Fondo::Terreno),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Marco {
    Igual,
    Guiones,
    Simple,
    Doble,
    Invertido,
    Arcade,
    Consola,
    Hud,
    Nave,
    Minimo,
    Codigo,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Barra {
    /// Caracteres: lleno, vacío, apertura, cierre.
    Letras(char, char, char, char),
    Segmentos,
    Suave,
    Pastilla,
}

pub struct Estilo {
    pub nombre: &'static str,
    pub paleta: &'static str,
    pub fuente: usize,
    pub fondo: Fondo,
    pub marco: Marco,
    pub barra: Barra,
    pub lineas: bool,
    pub brillo: bool,
    pub curva: bool,
    pub mayus: bool,
    pub radar: bool,
    pub cabecera: &'static str,
    /// Computadora de a bordo: sección propia, texto que se escribe y sonidos.
    pub madre: bool,
}

const BASE: Estilo = Estilo {
    nombre: "",
    paleta: "",
    fuente: F_CLASICA,
    fondo: Fondo::Liso,
    marco: Marco::Igual,
    barra: Barra::Letras('█', '-', '|', '|'),
    lineas: false,
    brillo: false,
    curva: false,
    mayus: false,
    radar: false,
    cabecera: "CYBERPUNK SYSTEM MONITOR",
    madre: false,
};

pub const ESTILOS: &[Estilo] = &[
    Estilo { nombre: "Cyberpunk original", paleta: "Menta original", radar: true, ..BASE },
    Estilo {
        nombre: "Terminal años 70",
        paleta: "Verde fósforo P1",
        fuente: F_VIDEO,
        fondo: Fondo::Ruido,
        marco: Marco::Guiones,
        barra: Barra::Letras('#', '.', '[', ']'),
        lineas: true,
        brillo: true,
        curva: true,
        mayus: true,
        ..BASE
    },
    Estilo {
        nombre: "Teletipo en papel",
        paleta: "Papel continuo",
        fondo: Fondo::Papel,
        marco: Marco::Guiones,
        barra: Barra::Letras('X', '.', '(', ')'),
        mayus: true,
        ..BASE
    },
    Estilo {
        nombre: "Mainframe",
        paleta: "Ámbar P3",
        fuente: F_MAINFRAME,
        marco: Marco::Invertido,
        barra: Barra::Segmentos,
        lineas: true,
        brillo: true,
        ..BASE
    },
    Estilo {
        nombre: "PC años 80 (DOS)",
        paleta: "Azul DOS",
        fuente: F_VIDEO,
        marco: Marco::Doble,
        barra: Barra::Letras('█', '░', ' ', ' '),
        ..BASE
    },
    Estilo {
        nombre: "Micro hogareña",
        paleta: "Micro 8 bits",
        fuente: F_ARCADE,
        cabecera: "**** CYBERPUNK SYSTEM MONITOR ****",
        marco: Marco::Consola,
        barra: Barra::Letras('█', '·', ' ', ' '),
        lineas: true,
        mayus: true,
        ..BASE
    },
    Estilo {
        nombre: "Arcade 8 bits",
        paleta: "Rosa neón",
        fuente: F_ARCADE,
        fondo: Fondo::Estrellas,
        marco: Marco::Arcade,
        barra: Barra::Segmentos,
        lineas: true,
        mayus: true,
        ..BASE
    },
    Estilo {
        nombre: "Matrix",
        paleta: "Matrix",
        fuente: F_JAPON,
        fondo: Fondo::Lluvia,
        marco: Marco::Consola,
        barra: Barra::Letras('█', '░', ' ', ' '),
        brillo: true,
        ..BASE
    },
    Estilo {
        nombre: "Consola hacker",
        paleta: "Cyberpunk",
        fuente: F_MAINFRAME,
        fondo: Fondo::Binario,
        marco: Marco::Simple,
        barra: Barra::Letras('■', '·', '[', ']'),
        brillo: true,
        ..BASE
    },
    Estilo {
        nombre: "Futurista HUD",
        paleta: "Holograma",
        fuente: F_TECNO,
        fondo: Fondo::Hud,
        marco: Marco::Hud,
        barra: Barra::Suave,
        brillo: true,
        ..BASE
    },
    Estilo {
        nombre: "Synthwave",
        paleta: "Synthwave",
        fuente: F_TECNO,
        fondo: Fondo::Rejilla,
        marco: Marco::Hud,
        barra: Barra::Segmentos,
        lineas: true,
        brillo: true,
        ..BASE
    },
    Estilo {
        nombre: "Nave estelar",
        paleta: "Nave estelar",
        fuente: F_TECNO,
        fondo: Fondo::Estrellas,
        marco: Marco::Nave,
        barra: Barra::Pastilla,
        mayus: true,
        ..BASE
    },
    Estilo {
        nombre: "Laboratorio",
        paleta: "Cian hielo",
        fuente: F_MAINFRAME,
        fondo: Fondo::Ondas,
        marco: Marco::Simple,
        barra: Barra::Segmentos,
        brillo: true,
        curva: true,
        ..BASE
    },
    Estilo {
        nombre: "Minimalista",
        paleta: "Nórdico",
        fuente: F_MAINFRAME,
        marco: Marco::Minimo,
        barra: Barra::Suave,
        ..BASE
    },
    Estilo {
        nombre: "Nostromo (Madre)",
        paleta: "Madre 6000",
        fuente: F_TECNO,
        fondo: Fondo::Terreno,
        marco: Marco::Codigo,
        barra: Barra::Segmentos,
        lineas: true,
        brillo: true,
        curva: true,
        mayus: true,
        cabecera: "MU-TH-UR 6000 - INTERFAZ 2037",
        madre: true,
        ..BASE
    },
];

pub fn paleta_de(e: &Estilo) -> &'static Paleta {
    PALETAS
        .iter()
        .find(|p| p.nombre == e.paleta)
        .unwrap_or(&PALETAS[0])
}

/// Animación tipo radar de la versión original en Python.
pub const RADAR: [[&str; 6]; 5] = [
    [
        " 0 1   0 1 0   1 0 1   0 1 ",
        " 1   0     1   0     1 0  ",
        " 0  1 0    0   1 0    0 1 ",
        "     0    1       0    1  ",
        " 1 0     0 1   1 0     0  ",
        "      0 1       0 1       ",
    ],
    [
        "   1 0 1  0     1 0 1   0 ",
        " 0     1   0 1     1   0 1",
        "   0  1    1       0  1   ",
        " 1 0     0    1 0     0   ",
        "     1 0  1 0       1 0   ",
        " 0    1     0 1    1     0",
    ],
    [
        "  0    1 0 1    0 1   0 1  ",
        "    0  1    0    1   0    ",
        " 1 0     0  1    0     0 1",
        "   0   1     0 1    0   1 ",
        " 0 1   0 1       0 1   0  ",
        "     1     0 1       1    ",
    ],
    [
        "   1 0     1 0  0 1 0     1",
        " 0    1  0    1    0  1    ",
        "   0   1  0 1    1   0  1  ",
        " 1 0     0       0 1     0 ",
        "     1  0   1      1  0    ",
        " 0 1     1 0     0 1     1 ",
    ],
    [
        "  0 1   0    1  1 0  1 0    ",
        "   1  0 1 0      1  0 1 0   ",
        " 0    1     0 1      1     0",
        "    0 1   1      0 1   1    ",
        " 1    0  1   0     1  0  1  ",
        "    1     0 1        1      ",
    ],
];
