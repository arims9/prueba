//! Retoques de imagen: ajustes de color, filtros y redimensionado.

use image::{imageops::FilterType, DynamicImage, GenericImageView, RgbaImage};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adjust {
    pub brightness: f32, // -100..100
    pub contrast: f32,   // -100..100
    pub gamma: f32,      // 0.1..5
    pub saturation: f32, // -100..100
    pub sharpness: f32,  // -100..100 (negativo = desenfocar)
    pub r: f32,          // -100..100 balance de color
    pub g: f32,
    pub b: f32,
}

impl Default for Adjust {
    fn default() -> Self {
        Adjust { brightness: 0.0, contrast: 0.0, gamma: 1.0, saturation: 0.0, sharpness: 0.0, r: 0.0, g: 0.0, b: 0.0 }
    }
}

impl Adjust {
    pub fn is_identity(&self) -> bool {
        *self == Adjust::default()
    }
}

fn lut(a: &Adjust, chan_shift: f32) -> [u8; 256] {
    let mut t = [0u8; 256];
    let c = (a.contrast / 100.0 + 1.0).max(0.0);
    let c = c * c; // respuesta más natural
    for (i, v) in t.iter_mut().enumerate() {
        let mut x = i as f32 / 255.0;
        x += a.brightness / 100.0 * 0.6 + chan_shift / 100.0 * 0.4;
        x = (x - 0.5) * c + 0.5;
        x = x.clamp(0.0, 1.0);
        if (a.gamma - 1.0).abs() > 1e-3 {
            x = x.powf(1.0 / a.gamma.max(0.05));
        }
        *v = (x * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    }
    t
}

pub fn apply_adjust(img: &DynamicImage, a: &Adjust) -> DynamicImage {
    if a.is_identity() {
        return img.clone();
    }
    let gray = matches!(img, DynamicImage::ImageLuma8(_)) && a.r == 0.0 && a.g == 0.0 && a.b == 0.0;
    let had_alpha = img.color().has_alpha();
    let mut px: RgbaImage = img.to_rgba8();
    let (lr, lg, lb) = (lut(a, a.r), lut(a, a.g), lut(a, a.b));
    let s = (a.saturation / 100.0 + 1.0).max(0.0);
    for p in px.pixels_mut() {
        let [r, g, b, al] = p.0;
        let (mut r, mut g, mut b) = (lr[r as usize] as f32, lg[g as usize] as f32, lb[b as usize] as f32);
        if (s - 1.0).abs() > 1e-3 {
            let l = 0.299 * r + 0.587 * g + 0.114 * b;
            r = l + (r - l) * s;
            g = l + (g - l) * s;
            b = l + (b - l) * s;
        }
        p.0 = [r.clamp(0.0, 255.0) as u8, g.clamp(0.0, 255.0) as u8, b.clamp(0.0, 255.0) as u8, al];
    }
    let mut out = DynamicImage::ImageRgba8(px);
    if a.sharpness > 0.5 {
        out = out.unsharpen(1.2, (12.0 - a.sharpness / 10.0).max(0.0) as i32);
        if a.sharpness > 50.0 {
            out = out.unsharpen(0.8, 2);
        }
    } else if a.sharpness < -0.5 {
        out = out.blur(-a.sharpness / 25.0);
    }
    restore_kind(out, gray, had_alpha)
}

fn restore_kind(img: DynamicImage, gray: bool, had_alpha: bool) -> DynamicImage {
    if gray {
        DynamicImage::ImageLuma8(img.to_luma8())
    } else if had_alpha {
        DynamicImage::ImageRgba8(img.to_rgba8())
    } else {
        DynamicImage::ImageRgb8(img.to_rgb8())
    }
}

pub fn grayscale(img: &DynamicImage) -> DynamicImage {
    if img.color().has_alpha() {
        DynamicImage::ImageRgba8(DynamicImage::ImageLumaA8(img.to_luma_alpha8()).to_rgba8())
    } else {
        DynamicImage::ImageLuma8(img.to_luma8())
    }
}

pub fn negative(img: &DynamicImage) -> DynamicImage {
    let mut i = img.clone();
    i.invert();
    i
}

pub fn sharpen(img: &DynamicImage) -> DynamicImage {
    let k = matches!(img, DynamicImage::ImageLuma8(_));
    let a = img.color().has_alpha();
    restore_kind(img.unsharpen(1.0, 3), k, a)
}

pub fn blur(img: &DynamicImage) -> DynamicImage {
    let k = matches!(img, DynamicImage::ImageLuma8(_));
    let a = img.color().has_alpha();
    restore_kind(img.blur(1.2), k, a)
}

/// Estira el histograma de cada canal descartando el 0,5 % de los extremos.
pub fn autocontrast(img: &DynamicImage) -> DynamicImage {
    let gray = matches!(img, DynamicImage::ImageLuma8(_));
    let alpha = img.color().has_alpha();
    let mut px = img.to_rgba8();
    let n = (px.width() as u64 * px.height() as u64).max(1);
    let cut = n / 200;
    let mut luts = [[0u8; 256]; 3];
    for c in 0..3 {
        let mut h = [0u64; 256];
        for p in px.pixels() {
            h[p.0[c] as usize] += 1;
        }
        let (mut lo, mut acc) = (0usize, 0u64);
        while lo < 255 && acc + h[lo] <= cut {
            acc += h[lo];
            lo += 1;
        }
        let (mut hi, mut acc2) = (255usize, 0u64);
        while hi > 0 && acc2 + h[hi] <= cut {
            acc2 += h[hi];
            hi -= 1;
        }
        for (i, v) in luts[c].iter_mut().enumerate() {
            *v = if hi <= lo { i as u8 } else { (((i as f32 - lo as f32) * 255.0 / (hi - lo) as f32).clamp(0.0, 255.0)) as u8 };
        }
    }
    for p in px.pixels_mut() {
        for c in 0..3 {
            p.0[c] = luts[c][p.0[c] as usize];
        }
    }
    restore_kind(DynamicImage::ImageRgba8(px), gray, alpha)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resample {
    Lanczos,
    Bicubic,
    Bilinear,
    Nearest,
}

impl Resample {
    pub fn label(self) -> &'static str {
        match self {
            Resample::Lanczos => "Lanczos (máxima calidad)",
            Resample::Bicubic => "Bicúbico",
            Resample::Bilinear => "Bilineal",
            Resample::Nearest => "Vecino más próximo (píxeles)",
        }
    }
    pub fn filter(self) -> FilterType {
        match self {
            Resample::Lanczos => FilterType::Lanczos3,
            Resample::Bicubic => FilterType::CatmullRom,
            Resample::Bilinear => FilterType::Triangle,
            Resample::Nearest => FilterType::Nearest,
        }
    }
}

pub fn resize(img: &DynamicImage, w: u32, h: u32, f: Resample) -> DynamicImage {
    img.resize_exact(w.max(1), h.max(1), f.filter())
}

pub fn crop(img: &DynamicImage, x: u32, y: u32, w: u32, h: u32) -> DynamicImage {
    let (iw, ih) = img.dimensions();
    let x = x.min(iw.saturating_sub(1));
    let y = y.min(ih.saturating_sub(1));
    img.crop_imm(x, y, w.min(iw - x).max(1), h.min(ih - y).max(1))
}

/// Estimación de la calidad JPEG a partir de la tabla de cuantización de luminancia.
pub fn estimate_jpeg_quality(data: &[u8]) -> Option<u32> {
    // tabla estándar de luminancia (anexo K)
    const STD: [u32; 64] = [
        16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56,
        68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
    ];
    let mut i = 2;
    while i + 4 < data.len() {
        if data[i] != 0xFF {
            return None;
        }
        let m = data[i + 1];
        let len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        if m == 0xDB && i + 4 + 65 <= data.len() {
            let pq = data[i + 4] >> 4;
            if pq != 0 {
                return None;
            }
            let q = &data[i + 5..i + 5 + 64];
            // q está en orden zigzag; la suma no depende del orden
            let sum_q: u32 = q.iter().map(|&v| v as u32).sum();
            let sum_s: u32 = STD.iter().sum();
            let scale = sum_q as f32 * 100.0 / sum_s as f32;
            let qual = if scale <= 100.0 { (200.0 - scale) / 2.0 } else { 5000.0 / scale };
            return Some(qual.round().clamp(1.0, 100.0) as u32);
        }
        if m == 0xDA {
            return None;
        }
        i += 2 + len;
    }
    None
}
