use std::env;
use std::path::PathBuf;

fn main() {
    // Rutas de cabeceras que exporta mozjpeg-sys (config generada + fuentes vendor).
    let inc = env::var("DEP_JPEG_INCLUDE").expect("mozjpeg-sys no exportó DEP_JPEG_INCLUDE");
    let dirs: Vec<PathBuf> = env::split_paths(&inc).collect();
    let vendor = dirs
        .iter()
        .find(|d| d.join("transupp.c").exists())
        .expect("no se encontró transupp.c en mozjpeg-sys")
        .clone();
    let mut b = cc::Build::new();
    for d in &dirs {
        b.include(d);
    }
    b.file(vendor.join("transupp.c"))
        .file("csrc/jpegtran_wrap.c")
        .warnings(false)
        .compile("rvjpegtran");
    println!("cargo:rerun-if-changed=csrc/jpegtran_wrap.c");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/retrovisor.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
