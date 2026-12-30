//! Generación de miniaturas en hilos de fondo, con caché en disco.

use crate::imaging::{self, ImageInfo};
use crate::settings;
use crossbeam_channel::{unbounded, Receiver, Sender};
use image::RgbaImage;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

pub struct Job {
    pub path: PathBuf,
    pub size: u32,
    pub gen: u64,
    pub autorotate: bool,
    pub use_cache: bool,
}

pub struct Done {
    pub path: PathBuf,
    pub size: u32,
    pub gen: u64,
    pub image: Option<RgbaImage>,
    pub info: ImageInfo,
}

pub struct ThumbLoader {
    // LIFO: las peticiones más recientes (lo visible) se atienden antes
    queue: Arc<Mutex<Vec<Job>>>,
    signal: Sender<()>,
    pub rx: Receiver<Done>,
    pub generation: Arc<AtomicU64>,
}

impl ThumbLoader {
    pub fn new(ctx: eframe::egui::Context) -> Self {
        let (sig_tx, sig_rx) = unbounded::<()>();
        let (done_tx, done_rx) = unbounded::<Done>();
        let queue: Arc<Mutex<Vec<Job>>> = Arc::new(Mutex::new(vec![]));
        let generation = Arc::new(AtomicU64::new(1));
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(2, 6);
        for _ in 0..n {
            let q = queue.clone();
            let rx = sig_rx.clone();
            let tx = done_tx.clone();
            let g = generation.clone();
            let ctx = ctx.clone();
            std::thread::Builder::new()
                .name("miniaturas".into())
                .spawn(move || loop {
                    let job = q.lock().unwrap().pop();
                    let Some(job) = job else {
                        if rx.recv().is_err() {
                            return;
                        }
                        continue;
                    };
                    if job.gen != g.load(Ordering::Relaxed) {
                        continue;
                    }
                    let (image, info) = make(&job);
                    if tx.send(Done { path: job.path, size: job.size, gen: job.gen, image, info }).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                })
                .ok();
        }
        ThumbLoader { queue, signal: sig_tx, rx: done_rx, generation }
    }

    pub fn new_generation(&self) -> u64 {
        self.queue.lock().unwrap().clear();
        self.generation.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn gen(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    pub fn request(&self, job: Job) {
        self.queue.lock().unwrap().push(job);
        let _ = self.signal.send(());
    }
}

fn cache_key(path: &Path, size: u32, autorotate: bool) -> Option<PathBuf> {
    let md = std::fs::metadata(path).ok()?;
    let mtime = md.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    md.len().hash(&mut h);
    mtime.hash(&mut h);
    size.hash(&mut h);
    autorotate.hash(&mut h);
    let dir = settings::cache_dir().join("miniaturas");
    Some(dir.join(format!("{:016x}.rvt", h.finish())))
}

// formato de caché: «RVT1» w h bpp ow oh frames(u32 LE) + RGBA en bruto comprimido con PNG
fn load_cached(p: &Path) -> Option<(RgbaImage, ImageInfo)> {
    let data = std::fs::read(p).ok()?;
    if data.len() < 28 || &data[0..4] != b"RVT1" {
        return None;
    }
    let rd = |o: usize| u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
    let info = ImageInfo { width: rd(4), height: rd(8), bpp: rd(12) as u16, format: String::new(), frames: rd(16), ok: true };
    let fmt_len = rd(20) as usize;
    let fmt_end = 24 + fmt_len;
    if data.len() < fmt_end {
        return None;
    }
    let format = String::from_utf8_lossy(&data[24..fmt_end]).to_string();
    let img = image::load_from_memory_with_format(&data[fmt_end..], image::ImageFormat::Png).ok()?.to_rgba8();
    Some((img, ImageInfo { format, ..info }))
}

fn store_cached(p: &Path, img: &RgbaImage, info: &ImageInfo) {
    let mut out = b"RVT1".to_vec();
    for v in [info.width, info.height, info.bpp as u32, info.frames, info.format.len() as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(info.format.as_bytes());
    let mut png = vec![];
    use image::ImageEncoder;
    if image::codecs::png::PngEncoder::new_with_quality(&mut png, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub)
        .write_image(img, img.width(), img.height(), image::ExtendedColorType::Rgba8)
        .is_ok()
    {
        out.extend_from_slice(&png);
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(p, out);
    }
}

fn make(job: &Job) -> (Option<RgbaImage>, ImageInfo) {
    let key = if job.use_cache { cache_key(&job.path, job.size, job.autorotate) } else { None };
    if let Some(k) = &key {
        if let Some((img, info)) = load_cached(k) {
            return (Some(img), info);
        }
    }
    let r = std::panic::catch_unwind(|| imaging::make_thumbnail(&job.path, job.size, job.autorotate)).ok().flatten();
    match r {
        Some((img, info)) => {
            // no guardar en caché miniaturas de imágenes ya pequeñas ni de la propia caché
            if let Some(k) = &key {
                if info.width.max(info.height) > job.size * 2 && !job.path.starts_with(settings::cache_dir()) {
                    store_cached(k, &img, &info);
                }
            }
            (Some(img), info)
        }
        None => (None, ImageInfo::default()),
    }
}

pub fn clear_cache() -> u64 {
    let dir = settings::cache_dir().join("miniaturas");
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            n += e.metadata().map(|m| m.len()).unwrap_or(0);
            let _ = std::fs::remove_file(e.path());
        }
    }
    n
}
