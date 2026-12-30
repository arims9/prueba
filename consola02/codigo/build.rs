fn main() {
    println!("cargo:rerun-if-changed=recursos");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        // Icono y manifiesto (la ventana se ve nítida con escalado de pantalla).
        embed_resource::compile("recursos/app.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
