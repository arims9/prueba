//! Carga, información, miniaturas y guardado de imágenes (image + MozJPEG).

use crate::jpegtran;
use crate::settings::Subsampling;
use image::codecs::gif::GifDecoder;
use image::codecs::png::PngDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage, RgbaImage};
use std::io::{BufReader, Cursor, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "apng", "gif", "bmp", "dib", "tif", "tiff", "pcx", "tga", "icb",
    "vda", "vst", "ico", "ppm", "pgm", "pbm", "pnm", "pam", "webp", "qoi", "dds", "hdr",
];

pub fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn ext_lower(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

pub fn is_jpeg(path: &Path) -> bool {
    matches!(ext_lower(path).as_str(), "jpg" | "jpeg" | "jpe" | "jfif")
}

/// Nombre del tipo de archivo, como en la columna «Tipo» del explorador clásico.
pub fn type_name(path: &Path, is_dir: bool) -> String {
    if is_dir {
        return "Carpeta de archivos".into();
    }
    let e = ext_lower(path);
    let s = match e.as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" => "Imagen JPEG",
        "png" | "apng" => "Imagen PNG",
        "gif" => "Imagen GIF",
        "bmp" | "dib" => "Mapa de bits",
        "tif" | "tiff" => "Imagen TIFF",
        "pcx" => "Imagen PCX",
        "tga" | "icb" | "vda" | "vst" => "Imagen Targa",
        "ico" => "Icono",
        "ppm" | "pgm" | "pbm" | "pnm" | "pam" => "Imagen PNM",
        "webp" => "Imagen WebP",
        "qoi" => "Imagen QOI",
        "dds" => "Textura DDS",
        "hdr" => "Imagen HDR",
        "txt" => "Documento de texto",
        "pdf" => "Documento PDF",
        "zip" | "rar" | "7z" | "gz" | "xz" | "tar" => "Archivo comprimido",
        "mp4" | "avi" | "mkv" | "mov" | "webm" => "Vídeo",
        "mp3" | "wav" | "ogg" | "flac" => "Audio",
        "exe" | "msi" => "Aplicación",
        "doc" | "docx" | "odt" => "Documento",
        "xls" | "xlsx" | "ods" => "Hoja de cálculo",
        "heic" | "heif" => "Imagen HEIC",
        "svg" => "Imagen SVG",
        "" => "Archivo",
        _ => "",
    };
    if s.is_empty() {
        format!("Archivo {}", e.to_uppercase())
    } else {
        s.to_string()
    }
}

#[derive(Clone, Debug, Default)]
pub struct ImageInfo {
    pub width: u32,
    pub height: u32,
    pub bpp: u16,
    pub format: String,
    pub frames: u32,
    pub ok: bool,
}

pub struct Loaded {
    pub path: PathBuf,
    pub image: DynamicImage,
    pub frames: Vec<(RgbaImage, u32)>,
    pub info: ImageInfo,
    pub file_size: u64,
    pub exif: Option<Vec<u8>>, // datos TIFF (sin el prefijo «Exif\0\0»)
    pub icc: Option<Vec<u8>>,
    pub load_ms: u128,
}

fn bpp_of(ct: image::ExtendedColorType) -> u16 {
    ct.bits_per_pixel()
}

fn format_name(f: ImageFormat) -> String {
    match f {
        ImageFormat::Jpeg => "JPEG",
        ImageFormat::Png => "PNG",
        ImageFormat::Gif => "GIF",
        ImageFormat::Bmp => "BMP",
        ImageFormat::Tiff => "TIFF",
        ImageFormat::Tga => "TGA",
        ImageFormat::Ico => "ICO",
        ImageFormat::Pnm => "PNM",
        ImageFormat::WebP => "WebP",
        ImageFormat::Qoi => "QOI",
        ImageFormat::Dds => "DDS",
        ImageFormat::Hdr => "HDR",
        _ => "?",
    }
    .to_string()
}

fn limits() -> image::Limits {
    let mut l = image::Limits::default();
    l.max_alloc = Some(3 * 1024 * 1024 * 1024);
    l.max_image_width = Some(65_535);
    l.max_image_height = Some(65_535);
    l
}

// ------------------------------------------------------------------ JPEG con MozJPEG

struct JpegDecoded {
    image: DynamicImage,
    orig_w: u32,
    orig_h: u32,
    exif: Option<Vec<u8>>,
    icc: Option<Vec<u8>>,
}

/// Decodifica con MozJPEG (rápido, con SIMD). `scale` = numerador/8 para miniaturas.
fn decode_jpeg_moz(data: &[u8], scale: u8) -> Option<JpegDecoded> {
    std::panic::catch_unwind(|| -> Option<JpegDecoded> {
        let markers = [mozjpeg::Marker::APP(1), mozjpeg::Marker::APP(2)];
        let mut d = mozjpeg::Decompress::with_markers(&markers).from_mem(data).ok()?;
        let (ow, oh) = d.size();
        let mut exif = None;
        let mut icc_chunks: Vec<(u8, Vec<u8>)> = vec![];
        for m in d.markers() {
            match m.marker {
                mozjpeg::Marker::APP(1) if m.data.starts_with(b"Exif\0\0") => exif = Some(m.data[6..].to_vec()),
                mozjpeg::Marker::APP(2) if m.data.starts_with(b"ICC_PROFILE\0") && m.data.len() > 14 => {
                    icc_chunks.push((m.data[12], m.data[14..].to_vec()))
                }
                _ => {}
            }
        }
        icc_chunks.sort_by_key(|c| c.0);
        let icc = if icc_chunks.is_empty() { None } else { Some(icc_chunks.into_iter().flat_map(|c| c.1).collect()) };
        if scale < 8 {
            d.scale(scale);
        }
        let gray = matches!(d.color_space(), mozjpeg_sys::J_COLOR_SPACE::JCS_GRAYSCALE);
        let cmyk = matches!(d.color_space(), mozjpeg_sys::J_COLOR_SPACE::JCS_CMYK | mozjpeg_sys::J_COLOR_SPACE::JCS_YCCK);
        if cmyk {
            return None; // lo decodifica la otra biblioteca
        }
        let image = if gray {
            let mut s = d.grayscale().ok()?;
            let (w, h) = (s.width() as u32, s.height() as u32);
            let px = s.read_scanlines::<u8>().ok()?;
            s.finish().ok()?;
            DynamicImage::ImageLuma8(image::GrayImage::from_raw(w, h, px)?)
        } else {
            let mut s = d.rgb().ok()?;
            let (w, h) = (s.width() as u32, s.height() as u32);
            let px = s.read_scanlines::<u8>().ok()?;
            s.finish().ok()?;
            DynamicImage::ImageRgb8(RgbImage::from_raw(w, h, px)?)
        };
        Some(JpegDecoded { image, orig_w: ow as u32, orig_h: oh as u32, exif, icc })
    })
    .ok()
    .flatten()
}

// ------------------------------------------------------------------ PCX

fn decode_pcx(data: &[u8]) -> Result<(DynamicImage, u16), String> {
    let mut r = pcx::Reader::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    let (w, h) = (r.width() as usize, r.height() as usize);
    if r.is_paletted() {
        let mut idx = vec![0u8; w * h];
        for y in 0..h {
            r.next_row_paletted(&mut idx[y * w..(y + 1) * w]).map_err(|e| e.to_string())?;
        }
        let mut pal = [0u8; 256 * 3];
        let n = r.read_palette(&mut pal).map_err(|e| e.to_string())?;
        let mut out = RgbImage::new(w as u32, h as u32);
        for (i, p) in out.pixels_mut().enumerate() {
            let c = idx[i] as usize;
            if c < n.max(1) || n == 0 {
                p.0 = [pal[c * 3], pal[c * 3 + 1], pal[c * 3 + 2]];
            }
        }
        Ok((DynamicImage::ImageRgb8(out), 8))
    } else {
        let mut out = RgbImage::new(w as u32, h as u32);
        let mut row = vec![0u8; w * 3];
        for y in 0..h {
            r.next_row_rgb(&mut row).map_err(|e| e.to_string())?;
            for x in 0..w {
                out.put_pixel(x as u32, y as u32, image::Rgb([row[x * 3], row[x * 3 + 1], row[x * 3 + 2]]));
            }
        }
        Ok((DynamicImage::ImageRgb8(out), 24))
    }
}

// ------------------------------------------------------------------ EXIF

pub fn exif_orientation(exif: &[u8]) -> u32 {
    exif::Reader::new()
        .read_raw(exif.to_vec())
        .ok()
        .and_then(|e| e.get_field(exif::Tag::Orientation, exif::In::PRIMARY).and_then(|f| f.value.get_uint(0)))
        .unwrap_or(1)
}

pub fn apply_orientation(img: DynamicImage, o: u32) -> DynamicImage {
    match o {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

/// Tabla de etiquetas EXIF legibles para el diálogo de propiedades.
pub fn exif_table(path: &Path) -> Vec<(String, String)> {
    let Ok(f) = std::fs::File::open(path) else { return vec![] };
    let Ok(ex) = exif::Reader::new().read_from_container(&mut BufReader::new(f)) else { return vec![] };
    let mut rows = vec![];
    for field in ex.fields() {
        if matches!(field.tag, exif::Tag::MakerNote) {
            continue;
        }
        let mut v = field.display_value().with_unit(&ex).to_string();
        if v.len() > 200 {
            v.truncate(200);
            v.push('…');
        }
        rows.push((field.tag.to_string(), v));
    }
    rows
}

// ------------------------------------------------------------------ carga completa

pub fn load_image(path: &Path, autorotate: bool) -> Result<Loaded, String> {
    let t0 = Instant::now();
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let file_size = data.len() as u64;
    let ext = ext_lower(path);
    let guessed = image::guess_format(&data).ok();

    let mut frames: Vec<(RgbaImage, u32)> = vec![];
    let mut exif = None;
    let mut icc = None;
    let (image, bpp, format) = if ext == "pcx" {
        let (im, bpp) = decode_pcx(&data)?;
        (im, bpp, "PCX".to_string())
    } else if guessed == Some(ImageFormat::Jpeg) {
        if let Some(j) = decode_jpeg_moz(&data, 8) {
            exif = j.exif;
            icc = j.icc;
            let bpp = if matches!(j.image, DynamicImage::ImageLuma8(_)) { 8 } else { 24 };
            (j.image, bpp, "JPEG".to_string())
        } else {
            generic_decode(&data, guessed, &mut exif, &mut icc)?
        }
    } else {
        // animaciones
        match guessed {
            Some(ImageFormat::Gif) => {
                if let Ok(dec) = GifDecoder::new(Cursor::new(&data)) {
                    frames = collect_frames(dec.into_frames());
                }
            }
            Some(ImageFormat::WebP) => {
                if let Ok(dec) = WebPDecoder::new(Cursor::new(&data)) {
                    if dec.has_animation() {
                        frames = collect_frames(dec.into_frames());
                    }
                }
            }
            Some(ImageFormat::Png) => {
                if let Ok(dec) = PngDecoder::new(Cursor::new(&data)) {
                    if dec.is_apng().unwrap_or(false) {
                        if let Ok(a) = dec.apng() {
                            frames = collect_frames(a.into_frames());
                        }
                    }
                }
            }
            _ => {}
        }
        if frames.len() < 2 {
            frames.clear();
        }
        let (im, bpp, fmt) = generic_decode(&data, guessed, &mut exif, &mut icc)?;
        (im, bpp, fmt)
    };
    let mut image = image;
    if autorotate {
        if let Some(e) = &exif {
            let o = exif_orientation(e);
            if o != 1 {
                image = apply_orientation(image, o);
            }
        }
    }
    let info = ImageInfo {
        width: image.width(),
        height: image.height(),
        bpp,
        format,
        frames: frames.len().max(1) as u32,
        ok: true,
    };
    Ok(Loaded {
        path: path.to_path_buf(),
        image,
        frames,
        info,
        file_size,
        exif,
        icc,
        load_ms: t0.elapsed().as_millis(),
    })
}

fn collect_frames(fr: image::Frames<'_>) -> Vec<(RgbaImage, u32)> {
    let mut out = vec![];
    for f in fr.take(500) {
        match f {
            Ok(f) => {
                let (n, d) = f.delay().numer_denom_ms();
                let ms = if d == 0 { 100 } else { (n / d).max(20) };
                out.push((f.into_buffer(), ms));
            }
            Err(_) => break,
        }
    }
    out
}

fn generic_decode(
    data: &[u8],
    guessed: Option<ImageFormat>,
    exif: &mut Option<Vec<u8>>,
    icc: &mut Option<Vec<u8>>,
) -> Result<(DynamicImage, u16, String), String> {
    let mut reader = ImageReader::new(Cursor::new(data));
    reader.limits(limits());
    let reader = reader.with_guessed_format().map_err(|e| e.to_string())?;
    let fmt = reader.format().or(guessed).map(format_name).unwrap_or_else(|| "?".into());
    let mut dec = reader.into_decoder().map_err(|e| traducir_error(&e.to_string()))?;
    let bpp = bpp_of(dec.original_color_type());
    if exif.is_none() {
        if let Ok(Some(mut e)) = dec.exif_metadata() {
            if e.starts_with(b"Exif\0\0") {
                e.drain(..6);
            }
            *exif = Some(e);
        }
    }
    if icc.is_none() {
        *icc = dec.icc_profile().ok().flatten();
    }
    let im = DynamicImage::from_decoder(dec).map_err(|e| traducir_error(&e.to_string()))?;
    Ok((normalize(im), bpp, fmt))
}

fn traducir_error(e: &str) -> String {
    if e.contains("format") && e.contains("not") {
        format!("Formato no compatible ({e})")
    } else {
        e.to_string()
    }
}

/// Lleva las imágenes de 16 bits o flotantes a 8 bits por canal.
pub fn normalize(im: DynamicImage) -> DynamicImage {
    match im {
        DynamicImage::ImageLuma8(_) | DynamicImage::ImageRgb8(_) | DynamicImage::ImageRgba8(_) => im,
        DynamicImage::ImageLumaA8(_) => DynamicImage::ImageRgba8(im.to_rgba8()),
        DynamicImage::ImageLuma16(_) => DynamicImage::ImageLuma8(im.to_luma8()),
        DynamicImage::ImageRgb16(_) | DynamicImage::ImageRgb32F(_) => DynamicImage::ImageRgb8(im.to_rgb8()),
        _ => DynamicImage::ImageRgba8(im.to_rgba8()),
    }
}

// ------------------------------------------------------------------ información y miniaturas

pub fn read_info(path: &Path) -> ImageInfo {
    if ext_lower(path) == "pcx" {
        if let Ok(r) = pcx::Reader::from_file(path) {
            return ImageInfo {
                width: r.width() as u32,
                height: r.height() as u32,
                bpp: if r.is_paletted() { 8 } else { 24 },
                format: "PCX".into(),
                frames: 1,
                ok: true,
            };
        }
        return ImageInfo::default();
    }
    let Ok(r) = ImageReader::open(path) else { return ImageInfo::default() };
    let Ok(r) = r.with_guessed_format() else { return ImageInfo::default() };
    let fmt = r.format().map(format_name).unwrap_or_default();
    match r.into_decoder() {
        Ok(d) => {
            let (w, h) = d.dimensions();
            ImageInfo { width: w, height: h, bpp: bpp_of(d.original_color_type()), format: fmt, frames: 1, ok: true }
        }
        Err(_) => ImageInfo::default(),
    }
}

/// Miniatura rápida (JPEG decodificado a escala reducida por MozJPEG).
pub fn make_thumbnail(path: &Path, size: u32, autorotate: bool) -> Option<(RgbaImage, ImageInfo)> {
    let data = std::fs::read(path).ok()?;
    if image::guess_format(&data).ok() == Some(ImageFormat::Jpeg) {
        // averiguar tamaño para elegir la escala DCT
        let (w, h) = std::panic::catch_unwind(|| {
            mozjpeg::Decompress::new_mem(&data).map(|d| d.size()).unwrap_or((0, 0))
        })
        .unwrap_or((0, 0));
        if w > 0 {
            let big = w.max(h) as f32;
            let scale = ((8.0 * (size as f32 * 2.0) / big).ceil() as u8).clamp(1, 8);
            if let Some(j) = decode_jpeg_moz(&data, scale) {
                let bpp = if matches!(j.image, DynamicImage::ImageLuma8(_)) { 8 } else { 24 };
                let mut im = j.image.thumbnail(size, size);
                if autorotate {
                    if let Some(e) = &j.exif {
                        im = apply_orientation(im, exif_orientation(e));
                    }
                }
                let info = ImageInfo { width: j.orig_w, height: j.orig_h, bpp, format: "JPEG".into(), frames: 1, ok: true };
                return Some((im.to_rgba8(), info));
            }
        }
    }
    let l = load_image(path, autorotate).ok()?;
    let src = if let Some((f, _)) = l.frames.first() { DynamicImage::ImageRgba8(f.clone()) } else { l.image };
    let mut info = l.info;
    info.frames = l.frames.len().max(1) as u32;
    Some((src.thumbnail(size, size).to_rgba8(), info))
}

// ------------------------------------------------------------------ guardado

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveFormat {
    MozJpeg,
    Jpeg,
    Png,
    Bmp,
    Gif,
    Tiff,
    Pcx,
    Tga,
    Webp,
    Pnm,
    Ico,
}

pub const ALL_FORMATS: &[SaveFormat] = &[
    SaveFormat::MozJpeg,
    SaveFormat::Jpeg,
    SaveFormat::Png,
    SaveFormat::Bmp,
    SaveFormat::Gif,
    SaveFormat::Tiff,
    SaveFormat::Pcx,
    SaveFormat::Tga,
    SaveFormat::Webp,
    SaveFormat::Pnm,
    SaveFormat::Ico,
];

impl SaveFormat {
    pub fn name(self) -> &'static str {
        match self {
            SaveFormat::MozJpeg => "JPEG optimizado con MozJPEG",
            SaveFormat::Jpeg => "JPEG - Joint Photographic Experts Group",
            SaveFormat::Png => "PNG - Portable Network Graphics",
            SaveFormat::Bmp => "BMP - Mapa de bits de Windows",
            SaveFormat::Gif => "GIF - CompuServe Graphics Interchange",
            SaveFormat::Tiff => "TIFF - Tagged Image File Format",
            SaveFormat::Pcx => "PCX - ZSoft Paintbrush",
            SaveFormat::Tga => "TGA - Truevision Targa",
            SaveFormat::Webp => "WebP (sin pérdida)",
            SaveFormat::Pnm => "PPM - Portable Pixmap",
            SaveFormat::Ico => "ICO - Icono de Windows",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            SaveFormat::MozJpeg | SaveFormat::Jpeg => "jpg",
            SaveFormat::Png => "png",
            SaveFormat::Bmp => "bmp",
            SaveFormat::Gif => "gif",
            SaveFormat::Tiff => "tif",
            SaveFormat::Pcx => "pcx",
            SaveFormat::Tga => "tga",
            SaveFormat::Webp => "webp",
            SaveFormat::Pnm => "ppm",
            SaveFormat::Ico => "ico",
        }
    }
    pub fn from_ext(ext: &str) -> Option<SaveFormat> {
        Some(match ext {
            "jpg" | "jpeg" | "jpe" | "jfif" => SaveFormat::Jpeg,
            "png" => SaveFormat::Png,
            "bmp" | "dib" => SaveFormat::Bmp,
            "gif" => SaveFormat::Gif,
            "tif" | "tiff" => SaveFormat::Tiff,
            "pcx" => SaveFormat::Pcx,
            "tga" => SaveFormat::Tga,
            "webp" => SaveFormat::Webp,
            "ppm" | "pgm" | "pbm" | "pnm" => SaveFormat::Pnm,
            "ico" => SaveFormat::Ico,
            _ => return None,
        })
    }
    pub fn accepts_ext(self, ext: &str) -> bool {
        match self {
            SaveFormat::MozJpeg | SaveFormat::Jpeg => matches!(ext, "jpg" | "jpeg" | "jpe" | "jfif"),
            SaveFormat::Tiff => matches!(ext, "tif" | "tiff"),
            SaveFormat::Pnm => matches!(ext, "ppm" | "pgm" | "pbm" | "pnm"),
            SaveFormat::Bmp => matches!(ext, "bmp" | "dib"),
            f => ext == f.ext(),
        }
    }
    pub fn has_options(self) -> bool {
        matches!(self, SaveFormat::MozJpeg | SaveFormat::Jpeg | SaveFormat::Png)
    }
}

#[derive(Clone, Debug)]
pub struct SaveOpts {
    pub quality: u8,
    pub subsampling: Subsampling,
    pub keep_exif: bool,
    pub png_compress: u8,
}

fn flatten_rgb(img: &DynamicImage) -> RgbImage {
    match img {
        DynamicImage::ImageRgb8(i) => i.clone(),
        _ if img.color().has_alpha() => {
            let rgba = img.to_rgba8();
            let mut out = RgbImage::new(rgba.width(), rgba.height());
            for (o, p) in out.pixels_mut().zip(rgba.pixels()) {
                let a = p.0[3] as u32;
                for c in 0..3 {
                    o.0[c] = ((p.0[c] as u32 * a + 255 * (255 - a)) / 255) as u8;
                }
            }
            out
        }
        _ => img.to_rgb8(),
    }
}

/// Codifica con MozJPEG (progresivo, Trellis, tablas optimizadas).
pub fn encode_mozjpeg(img: &DynamicImage, quality: u8, sub: Subsampling, exif: Option<&[u8]>, icc: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let gray = matches!(img, DynamicImage::ImageLuma8(_));
    let (w, h, bytes) = if gray {
        let g = img.to_luma8();
        (g.width(), g.height(), g.into_raw())
    } else {
        let r = flatten_rgb(img);
        (r.width(), r.height(), r.into_raw())
    };
    std::panic::catch_unwind(move || -> Result<Vec<u8>, String> {
        let mut c = mozjpeg::Compress::new(if gray { mozjpeg::ColorSpace::JCS_GRAYSCALE } else { mozjpeg::ColorSpace::JCS_RGB });
        c.set_size(w as usize, h as usize);
        c.set_quality(quality as f32);
        c.set_progressive_mode();
        c.set_optimize_scans(true);
        c.set_optimize_coding(true);
        if !gray {
            let s = match sub {
                Subsampling::S420 => (2, 2),
                Subsampling::S422 => (2, 1),
                Subsampling::S444 => (1, 1),
            };
            c.set_chroma_sampling_pixel_sizes(s, s);
        }
        let mut st = c.start_compress(Vec::new()).map_err(|e| e.to_string())?;
        if let Some(e) = exif {
            let mut seg = b"Exif\0\0".to_vec();
            seg.extend_from_slice(e);
            if seg.len() < 65_000 {
                st.write_marker(mozjpeg::Marker::APP(1), &seg);
            }
        }
        if let Some(i) = icc {
            st.write_icc_profile(i);
        }
        st.write_scanlines(&bytes).map_err(|e| e.to_string())?;
        st.finish().map_err(|e| e.to_string())
    })
    .map_err(|p| {
        let m = format!("Error del codificador MozJPEG: {}", panic_text(p));
        log_error(&m);
        m
    })?
}

/// Texto de un pánico capturado (los errores fatales de libjpeg llegan así).
pub fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
    let s = if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = p.downcast_ref::<&str>() {
        s.to_string()
    } else {
        "error desconocido".to_string()
    };
    s.trim_start_matches("libjpeg fatal error: ").to_string()
}

/// Añade una línea al registro de errores (carpeta de datos/retrovisor.log).
pub fn log_error(msg: &str) {
    use std::io::Write;
    let dir = crate::settings::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("retrovisor.log");
    // no dejar crecer el registro indefinidamente
    if std::fs::metadata(&p).map(|m| m.len() > 1_000_000).unwrap_or(false) {
        let _ = std::fs::remove_file(&p);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "{now}  {} {}  {msg}", std::env::consts::OS, env!("CARGO_PKG_VERSION"));
    }
}

/// Comprueba el funcionamiento de MozJPEG en este equipo. Devuelve un informe.
pub fn mozjpeg_selftest() -> (bool, String) {
    let mut ok_all = true;
    let mut out = String::new();
    let mut line = |name: &str, r: Result<String, String>| {
        match r {
            Ok(t) => out.push_str(&format!("✔ {name}: {t}\n")),
            Err(e) => {
                ok_all = false;
                out.push_str(&format!("✘ {name}: {e}\n"));
            }
        }
    };
    let mut rgb = RgbImage::new(37, 23);
    for (x, y, p) in rgb.enumerate_pixels_mut() {
        *p = image::Rgb([(x * 7) as u8, (y * 11) as u8, ((x + y) * 5) as u8]);
    }
    let img = DynamicImage::ImageRgb8(rgb);
    let r = encode_mozjpeg(&img, 80, Subsampling::S420, None, None);
    let enc = r.clone().ok();
    line("Codificar color 4:2:0", r.map(|d| format!("{} bytes", d.len())));
    line("Codificar color 4:4:4", encode_mozjpeg(&img, 90, Subsampling::S444, None, None).map(|d| format!("{} bytes", d.len())));
    line("Codificar gris", encode_mozjpeg(&DynamicImage::ImageLuma8(img.to_luma8()), 80, Subsampling::S420, None, None).map(|d| format!("{} bytes", d.len())));
    let exif = b"MM\0*\0\0\0\x08\0\0\0\0\0\0".to_vec();
    line("Codificar con EXIF", encode_mozjpeg(&img, 80, Subsampling::S420, Some(&exif), None).map(|d| format!("{} bytes", d.len())));
    match &enc {
        Some(d) => {
            line(
                "Decodificar",
                decode_jpeg_moz(d, 8).map(|j| format!("{}x{}", j.image.width(), j.image.height())).ok_or_else(|| "falló".to_string()),
            );
        }
        None => line("Decodificar", Err("no hay JPEG de prueba".into())),
    }
    let even = DynamicImage::ImageRgb8(img.to_rgb8()).crop_imm(0, 0, 32, 16);
    match encode_mozjpeg(&even, 85, Subsampling::S420, None, None) {
        Ok(d) => line(
            "Rotar sin pérdida",
            jpegtran::transform(&d, jpegtran::Op::Rot90, true).map(|o| format!("{} bytes", o.len())).ok_or_else(|| "falló".to_string()),
        ),
        Err(e) => line("Rotar sin pérdida", Err(e)),
    }
    let r = encode(&img, SaveFormat::Jpeg, &SaveOpts { quality: 85, subsampling: Subsampling::S420, keep_exif: false, png_compress: 6 }, None, None);
    line("JPEG estándar (respaldo)", r.map(|d| format!("{} bytes", d.len())));
    (ok_all, out)
}

fn insert_exif(data: Vec<u8>, exif: Option<&[u8]>) -> Vec<u8> {
    let Some(e) = exif else { return data };
    if data.len() < 4 || data[0..2] != [0xFF, 0xD8] || e.len() + 8 > 0xFFFF {
        return data;
    }
    let mut seg = vec![0xFF, 0xE1];
    seg.extend_from_slice(&((e.len() + 8) as u16).to_be_bytes());
    seg.extend_from_slice(b"Exif\0\0");
    seg.extend_from_slice(e);
    let mut pos = 2;
    if data[2..4] == [0xFF, 0xE0] {
        pos = 4 + u16::from_be_bytes([data[4], data[5]]) as usize;
    }
    let mut out = Vec::with_capacity(data.len() + seg.len());
    out.extend_from_slice(&data[..pos]);
    out.extend_from_slice(&seg);
    out.extend_from_slice(&data[pos..]);
    out
}

pub fn encode(img: &DynamicImage, fmt: SaveFormat, o: &SaveOpts, exif: Option<&[u8]>, icc: Option<&[u8]>) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;
    let exif = if o.keep_exif { exif } else { None };
    let mut buf: Vec<u8> = vec![];
    let err = |e: image::ImageError| e.to_string();
    match fmt {
        SaveFormat::MozJpeg => return encode_mozjpeg(img, o.quality, o.subsampling, exif, icc),
        SaveFormat::Jpeg => {
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, o.quality);
            if matches!(img, DynamicImage::ImageLuma8(_)) {
                let g = img.to_luma8();
                enc.write_image(&g, g.width(), g.height(), image::ExtendedColorType::L8).map_err(err)?;
            } else {
                let r = flatten_rgb(img);
                enc.write_image(&r, r.width(), r.height(), image::ExtendedColorType::Rgb8).map_err(err)?;
            }
            return Ok(insert_exif(buf, exif));
        }
        SaveFormat::Png => {
            use image::codecs::png::{CompressionType, FilterType, PngEncoder};
            let ct = match o.png_compress {
                0..=2 => CompressionType::Fast,
                3..=6 => CompressionType::Default,
                _ => CompressionType::Best,
            };
            let mut enc = PngEncoder::new_with_quality(&mut buf, ct, FilterType::Adaptive);
            if let Some(i) = icc {
                let _ = enc.set_icc_profile(i.to_vec());
            }
            write_dyn(enc, img)?;
        }
        SaveFormat::Bmp => {
            let r = flatten_rgb(img);
            image::codecs::bmp::BmpEncoder::new(&mut buf)
                .write_image(&r, r.width(), r.height(), image::ExtendedColorType::Rgb8)
                .map_err(err)?;
        }
        SaveFormat::Gif => {
            let rgba = img.to_rgba8();
            let mut enc = image::codecs::gif::GifEncoder::new_with_speed(&mut buf, 10);
            enc.encode_frame(image::Frame::new(rgba)).map_err(err)?;
        }
        SaveFormat::Tiff => {
            let mut c = Cursor::new(&mut buf);
            write_dyn(image::codecs::tiff::TiffEncoder::new(&mut c), img)?;
        }
        SaveFormat::Tga => write_dyn(image::codecs::tga::TgaEncoder::new(&mut buf), img)?,
        SaveFormat::Webp => {
            let rgba = img.to_rgba8();
            image::codecs::webp::WebPEncoder::new_lossless(&mut buf)
                .write_image(&rgba, rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
                .map_err(err)?;
        }
        SaveFormat::Pnm => {
            use image::codecs::pnm::{PnmEncoder, PnmSubtype, SampleEncoding};
            let r = flatten_rgb(img);
            PnmEncoder::new(&mut buf)
                .with_subtype(PnmSubtype::Pixmap(SampleEncoding::Binary))
                .write_image(&r, r.width(), r.height(), image::ExtendedColorType::Rgb8)
                .map_err(err)?;
        }
        SaveFormat::Ico => {
            let im = if img.width() > 256 || img.height() > 256 { img.thumbnail(256, 256) } else { img.clone() };
            let rgba = im.to_rgba8();
            image::codecs::ico::IcoEncoder::new(&mut buf)
                .write_image(&rgba, rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
                .map_err(err)?;
        }
        SaveFormat::Pcx => {
            let r = flatten_rgb(img);
            let tmp = std::env::temp_dir().join(format!("rv-pcx-{}.pcx", std::process::id()));
            {
                let mut w = pcx::WriterRgb::create_file(&tmp, (r.width() as u16, r.height() as u16), (300, 300))
                    .map_err(|e| e.to_string())?;
                for row in r.rows() {
                    let bytes: Vec<u8> = row.flat_map(|p| p.0).collect();
                    w.write_row(&bytes).map_err(|e| e.to_string())?;
                }
                w.finish().map_err(|e| e.to_string())?;
            }
            buf = std::fs::read(&tmp).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(tmp);
        }
    }
    Ok(buf)
}

fn write_dyn<E: image::ImageEncoder>(enc: E, img: &DynamicImage) -> Result<(), String> {
    let (w, h) = (img.width(), img.height());
    match img {
        DynamicImage::ImageLuma8(g) => enc.write_image(g, w, h, image::ExtendedColorType::L8),
        DynamicImage::ImageRgb8(r) => enc.write_image(r, w, h, image::ExtendedColorType::Rgb8),
        _ => {
            let r = img.to_rgba8();
            enc.write_image(&r, w, h, image::ExtendedColorType::Rgba8)
        }
    }
    .map_err(|e| e.to_string())
}

/// Escritura atómica (archivo temporal + renombrado) conservando los permisos.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("img");
    let tmp = path.with_file_name(format!(".{name}.rvtmp"));
    {
        let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(data).map_err(|e| e.to_string())?;
        f.sync_all().ok();
    }
    if let Ok(m) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, m.permissions());
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

pub fn save_image(img: &DynamicImage, path: &Path, fmt: SaveFormat, o: &SaveOpts, exif: Option<&[u8]>, icc: Option<&[u8]>) -> Result<(), String> {
    let data = encode(img, fmt, o, exif, icc)?;
    write_atomic(path, &data)
}

// ------------------------------------------------------------------ JPEG sin pérdida

/// Pone a 1 la orientación en un bloque TIFF/EXIF en bruto (empieza por «II» o «MM»).
pub fn exif_reset_orientation_tiff(data: &mut [u8]) {
    if data.len() < 8 {
        return;
    }
    let le = &data[0..2] == b"II";
    let rd = |d: &[u8], o: usize, n: usize| -> usize {
        let s = &d[o..o + n];
        if le {
            s.iter().rev().fold(0usize, |a, &b| (a << 8) | b as usize)
        } else {
            s.iter().fold(0usize, |a, &b| (a << 8) | b as usize)
        }
    };
    let ifd = rd(data, 4, 4);
    if data.len() < ifd + 2 {
        return;
    }
    let n = rd(data, ifd, 2);
    for k in 0..n {
        let e = ifd + 2 + 12 * k;
        if data.len() < e + 10 {
            return;
        }
        if rd(data, e, 2) == 0x0112 {
            let one: [u8; 2] = if le { [1, 0] } else { [0, 1] };
            data[e + 8..e + 10].copy_from_slice(&one);
            return;
        }
    }
}

/// Pone la orientación EXIF a 1 en un archivo JPEG completo.
fn reset_exif_orientation(data: &mut [u8]) {
    let Some(i) = data.windows(6).take(65_536).position(|w| w == b"Exif\0\0") else { return };
    exif_reset_orientation_tiff(&mut data[i + 6..]);
}

/// Rota/voltea un archivo. Para JPEG usa la transformación sin pérdida de MozJPEG.
pub fn rotate_file(path: &Path, op: jpegtran::Op, lossless: bool) -> Result<(), String> {
    if lossless && is_jpeg(path) {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        if let Some(mut out) = jpegtran::transform(&data, op, true) {
            if matches!(op, jpegtran::Op::Rot90 | jpegtran::Op::Rot270) {
                reset_exif_orientation(&mut out);
            }
            return write_atomic(path, &out);
        }
    }
    let l = load_image(path, false)?;
    let im = match op {
        jpegtran::Op::Rot90 => l.image.rotate90(),
        jpegtran::Op::Rot180 => l.image.rotate180(),
        jpegtran::Op::Rot270 => l.image.rotate270(),
        jpegtran::Op::FlipH => l.image.fliph(),
        jpegtran::Op::FlipV => l.image.flipv(),
        jpegtran::Op::None => l.image,
    };
    let fmt = SaveFormat::from_ext(&ext_lower(path)).unwrap_or(SaveFormat::Png);
    let fmt = if fmt == SaveFormat::Jpeg { SaveFormat::MozJpeg } else { fmt };
    let o = SaveOpts { quality: 95, subsampling: Subsampling::S420, keep_exif: true, png_compress: 6 };
    match save_image(&im, path, fmt, &o, l.exif.as_deref(), l.icc.as_deref()) {
        Err(e) if fmt == SaveFormat::MozJpeg => {
            // respaldo: el codificador JPEG estándar, para que girar nunca falle
            log_error(&format!("rotar {}: {e}; se usa el JPEG estándar", path.display()));
            save_image(&im, path, SaveFormat::Jpeg, &o, l.exif.as_deref(), l.icc.as_deref())
        }
        r => r,
    }
}

/// Recomprime un JPEG sin pérdida con MozJPEG. Devuelve (antes, después).
pub fn mozjpeg_optimize(path: &Path) -> Result<(u64, u64), String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let before = data.len() as u64;
    let out = jpegtran::transform(&data, jpegtran::Op::None, true).ok_or("No es un JPEG válido")?;
    if (out.len() as u64) < before {
        write_atomic(path, &out)?;
        return Ok((before, out.len() as u64));
    }
    Ok((before, before))
}

pub fn human_size(n: u64) -> String {
    if n < 1024 {
        return format!("{n} bytes");
    }
    let mut v = n as f64 / 1024.0;
    for unit in ["KB", "MB", "GB", "TB"] {
        if v < 1024.0 || unit == "TB" {
            return if unit == "KB" {
                format!("{} KB", group(v.round() as u64))
            } else {
                format!("{:.1} {unit}", v).replace('.', ",")
            };
        }
        v /= 1024.0;
    }
    format!("{n} bytes")
}

pub fn kb_size(n: u64) -> String {
    format!("{} KB", group((n + 1023) / 1024))
}

pub fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

pub fn unique_path(p: &Path) -> PathBuf {
    if !p.exists() {
        return p.to_path_buf();
    }
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("archivo").to_string();
    let ext = p.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    for i in 2.. {
        let c = p.with_file_name(format!("{stem} ({i}){ext}"));
        if !c.exists() {
            return c;
        }
    }
    unreachable!()
}
