//! Operaciones con archivos y con el sistema (papelera, copiar/mover, descript.ion,
//! fondo de escritorio, abrir con otra aplicación, impresión, integración).

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    Replace,
    Skip,
    Rename,
}

pub fn trash(paths: &[PathBuf]) -> Result<(), String> {
    trash::delete_all(paths).map_err(|e| e.to_string())
}

pub fn delete_permanent(paths: &[PathBuf]) -> Result<(), String> {
    for p in paths {
        let r = if p.is_dir() && !p.is_symlink() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
        r.map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(())
}

fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        for e in std::fs::read_dir(src)? {
            let e = e?;
            copy_recursive(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(src, dst).map(|_| ())
    }
}

/// Destinos que ya existen (para preguntar antes).
pub fn conflicts(paths: &[PathBuf], dest: &Path) -> Vec<PathBuf> {
    paths
        .iter()
        .filter_map(|p| p.file_name().map(|n| dest.join(n)))
        .filter(|d| d.exists())
        .collect()
}

/// Copia o mueve; devuelve la lista de rutas resultantes.
pub fn copy_or_move(paths: &[PathBuf], dest: &Path, mv: bool, policy: Conflict) -> Result<Vec<PathBuf>, String> {
    let mut out = vec![];
    for p in paths {
        let Some(name) = p.file_name() else { continue };
        let mut target = dest.join(name);
        if target == *p {
            if mv {
                continue;
            }
            target = crate::imaging::unique_path(&target);
        } else if target.exists() {
            match policy {
                Conflict::Skip => continue,
                Conflict::Rename => target = crate::imaging::unique_path(&target),
                Conflict::Replace => {
                    if target.is_dir() {
                        std::fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
                    } else {
                        std::fs::remove_file(&target).map_err(|e| e.to_string())?;
                    }
                }
            }
        }
        if p.is_dir() && dest.starts_with(p) {
            return Err(format!("No se puede copiar «{}» dentro de sí misma.", p.display()));
        }
        if mv {
            if std::fs::rename(p, &target).is_err() {
                copy_recursive(p, &target).map_err(|e| format!("{}: {e}", p.display()))?;
                delete_permanent(&[p.clone()])?;
            }
        } else {
            copy_recursive(p, &target).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        out.push(target);
    }
    Ok(out)
}

pub fn rename(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    let new_name = new_name.trim();
    if new_name.is_empty() || new_name.contains('/') || (cfg!(windows) && new_name.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])) {
        return Err("El nombre no es válido.".into());
    }
    let target = path.with_file_name(new_name);
    if target.exists() && target != path {
        // permitir cambiar solo mayúsculas/minúsculas en sistemas que no las distinguen
        let same = target.to_string_lossy().to_lowercase() == path.to_string_lossy().to_lowercase();
        if !same {
            return Err(format!("Ya existe un archivo llamado «{new_name}»."));
        }
    }
    std::fs::rename(path, &target).map_err(|e| e.to_string())?;
    // mover también la descripción
    if let Some(dir) = path.parent() {
        let mut d = read_descriptions(dir);
        if let Some(v) = d.remove(&file_name(path)) {
            d.insert(new_name.to_string(), v);
            let _ = write_descriptions(dir, &d);
        }
    }
    Ok(target)
}

pub fn file_name(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().to_string())
}

// ------------------------------------------------------------------ descript.ion

fn desc_file(dir: &Path) -> PathBuf {
    dir.join("descript.ion")
}

pub fn read_descriptions(dir: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(bytes) = std::fs::read(desc_file(dir)) else { return map };
    let text = match String::from_utf8(bytes.clone()) {
        Ok(s) => s,
        Err(_) => bytes.iter().map(|&b| cp1252(b)).collect(),
    };
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let (name, rest) = if let Some(stripped) = line.strip_prefix('"') {
            match stripped.find('"') {
                Some(i) => (stripped[..i].to_string(), stripped[i + 1..].trim_start().to_string()),
                None => continue,
            }
        } else {
            match line.find([' ', '\t']) {
                Some(i) => (line[..i].to_string(), line[i + 1..].trim_start().to_string()),
                None => (line.to_string(), String::new()),
            }
        };
        // descartar el bloque extra de Total Commander (\x04\xC2)
        let rest = rest.split('\u{4}').next().unwrap_or("").replace("\\n", "\n");
        map.insert(name, rest);
    }
    map
}

fn cp1252(b: u8) -> char {
    const HI: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    if (0x80..0xA0).contains(&b) {
        HI[(b - 0x80) as usize]
    } else {
        b as char
    }
}

pub fn write_descriptions(dir: &Path, map: &HashMap<String, String>) -> Result<(), String> {
    let f = desc_file(dir);
    let mut keys: Vec<&String> = map.keys().filter(|k| !map[*k].trim().is_empty()).collect();
    if keys.is_empty() {
        if f.exists() {
            std::fs::remove_file(&f).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    keys.sort();
    let mut out = String::new();
    for k in keys {
        let name = if k.contains(' ') { format!("\"{k}\"") } else { k.clone() };
        out.push_str(&format!("{name} {}\r\n", map[k].trim().replace('\n', "\\n")));
    }
    std::fs::write(f, out).map_err(|e| e.to_string())
}

pub fn set_description(path: &Path, text: &str) -> Result<(), String> {
    let dir = path.parent().ok_or("sin carpeta")?;
    let mut d = read_descriptions(dir);
    if text.trim().is_empty() {
        d.remove(&file_name(path));
    } else {
        d.insert(file_name(path), text.trim().to_string());
    }
    write_descriptions(dir, &d)
}

// ------------------------------------------------------------------ procesos externos

fn which(prog: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for d in std::env::split_paths(&path) {
        let c = d.join(prog);
        if c.is_file() {
            return Some(c);
        }
        #[cfg(windows)]
        {
            let c = d.join(format!("{prog}.exe"));
            if c.is_file() {
                return Some(c);
            }
        }
    }
    None
}

pub fn spawn(cmd: &str, args: &[&str]) -> Result<(), String> {
    let mut c = Command::new(cmd);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c.spawn().map(|_| ()).map_err(|e| format!("No se pudo ejecutar «{cmd}»: {e}"))
}

fn run_output(cmd: &str, args: &[&str]) -> Option<String> {
    let mut c = Command::new(cmd);
    c.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let o = c.output().ok()?;
    if o.status.success() {
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
    } else {
        None
    }
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

#[cfg(windows)]
fn shell_execute(verb: &str, file: &str, params: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let v = wide(verb);
    let f = wide(file);
    let p = wide(params);
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            if verb.is_empty() { std::ptr::null() } else { v.as_ptr() },
            f.as_ptr(),
            if params.is_empty() { std::ptr::null() } else { p.as_ptr() },
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if r > 32 {
        Ok(())
    } else {
        Err(format!("Windows no pudo abrir «{file}» (código {r})."))
    }
}

/// Abre con la aplicación predeterminada del sistema.
pub fn open_default(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        shell_execute("open", &path.to_string_lossy(), "")
    }
    #[cfg(not(windows))]
    {
        spawn("xdg-open", &[&path.to_string_lossy()])
    }
}

pub fn show_in_file_manager(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let arg = format!("/select,\"{}\"", path.display());
        shell_execute("open", "explorer.exe", &arg)
    }
    #[cfg(not(windows))]
    {
        let dir = if path.is_dir() { path.to_path_buf() } else { path.parent().unwrap_or(path).to_path_buf() };
        for fm in ["nemo", "nautilus", "caja", "thunar", "dolphin", "pcmanfm"] {
            if which(fm).is_some() {
                let arg = if path.is_dir() { dir.to_string_lossy().to_string() } else { path.to_string_lossy().to_string() };
                return spawn(fm, &[&arg]);
            }
        }
        spawn("xdg-open", &[&dir.to_string_lossy()])
    }
}

pub fn open_terminal(dir: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        if which("wt").is_some() {
            return shell_execute("open", "wt.exe", &format!("-d \"{}\"", dir.display()));
        }
        let mut c = Command::new("cmd");
        c.args(["/c", "start", "cmd", "/k"]).current_dir(dir);
        c.spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        for t in ["x-terminal-emulator", "gnome-terminal", "mate-terminal", "xfce4-terminal", "konsole", "xterm"] {
            if which(t).is_some() {
                let mut c = Command::new(t);
                c.current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
                return c.spawn().map(|_| ()).map_err(|e| e.to_string());
            }
        }
        Err("No se encontró ningún terminal.".into())
    }
}

pub fn default_editor() -> Option<String> {
    #[cfg(windows)]
    {
        Some("mspaint".into())
    }
    #[cfg(not(windows))]
    {
        ["gimp", "pinta", "krita", "kolourpaint", "mtpaint", "drawing"].iter().find(|e| which(e).is_some()).map(|s| s.to_string())
    }
}

pub fn open_in_editor(paths: &[PathBuf], editor: &str) -> Result<(), String> {
    let ed = if editor.trim().is_empty() { default_editor().ok_or("No se encontró un editor de imágenes. Indíquelo en Opciones → General.")? } else { editor.trim().to_string() };
    let args: Vec<String> = paths.iter().map(|p| p.to_string_lossy().to_string()).collect();
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    spawn(&ed, &a)
}

pub fn acquire() -> Result<(), String> {
    #[cfg(windows)]
    {
        shell_execute("open", "WFS.exe", "").or_else(|_| shell_execute("open", "ms-settings:printers", ""))
    }
    #[cfg(not(windows))]
    {
        for s in ["simple-scan", "xsane", "skanlite", "skanpage", "gscan2pdf"] {
            if which(s).is_some() {
                return spawn(s, &[]);
            }
        }
        Err("No se encontró ningún programa de escaneo (instale «simple-scan»).".into())
    }
}

// ------------------------------------------------------------------ fondo de escritorio

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WallMode {
    Center,
    Tile,
    Stretch,
    Fill,
}

#[cfg(not(windows))]
fn desktop() -> String {
    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase()
}

/// Devuelve (ruta anterior, opción anterior) para poder restaurar.
pub fn set_wallpaper(img: &Path, mode: WallMode) -> Result<(String, String), String> {
    // copia estable (el original podría moverse o borrarse)
    let ext = crate::imaging::ext_lower(img);
    let keep = crate::settings::data_dir().join(format!("fondo.{}", if ext.is_empty() { "jpg".to_string() } else { ext }));
    let wall = if cfg!(windows) && !matches!(crate::imaging::ext_lower(img).as_str(), "jpg" | "jpeg" | "bmp" | "png") {
        let im = crate::imaging::load_image(img, true)?;
        let k = crate::settings::data_dir().join("fondo.png");
        im.image.save(&k).map_err(|e| e.to_string())?;
        k
    } else {
        std::fs::copy(img, &keep).map_err(|e| e.to_string())?;
        keep
    };
    let w = wall.to_string_lossy().to_string();
    #[cfg(windows)]
    {
        let (style, tile) = match mode {
            WallMode::Center => ("0", "0"),
            WallMode::Tile => ("0", "1"),
            WallMode::Stretch => ("2", "0"),
            WallMode::Fill => ("10", "0"),
        };
        let prev = run_output("reg", &["query", r"HKCU\Control Panel\Desktop", "/v", "WallPaper"])
            .and_then(|s| s.lines().find(|l| l.contains("REG_SZ")).map(|l| l.split("REG_SZ").nth(1).unwrap_or("").trim().to_string()))
            .unwrap_or_default();
        let prev_style = run_output("reg", &["query", r"HKCU\Control Panel\Desktop", "/v", "WallpaperStyle"])
            .and_then(|s| s.lines().find(|l| l.contains("REG_SZ")).map(|l| l.split("REG_SZ").nth(1).unwrap_or("").trim().to_string()))
            .unwrap_or_default();
        let _ = run_output("reg", &["add", r"HKCU\Control Panel\Desktop", "/v", "WallpaperStyle", "/t", "REG_SZ", "/d", style, "/f"]);
        let _ = run_output("reg", &["add", r"HKCU\Control Panel\Desktop", "/v", "TileWallpaper", "/t", "REG_SZ", "/d", tile, "/f"]);
        win_set_wall(&w)?;
        Ok((prev, prev_style))
    }
    #[cfg(not(windows))]
    {
        let uri = format!("file://{}", w);
        let de = desktop();
        let gs = |schema: &str, key: &str| run_output("gsettings", &["get", schema, key]).unwrap_or_default().trim_matches('\'').to_string();
        let set = |schema: &str, key: &str, val: &str| run_output("gsettings", &["set", schema, key, val]).is_some();
        let opt_gnome = match mode {
            WallMode::Center => "centered",
            WallMode::Tile => "wallpaper",
            WallMode::Stretch => "stretched",
            WallMode::Fill => "zoom",
        };
        if de.contains("cinnamon") {
            let prev = (gs("org.cinnamon.desktop.background", "picture-uri"), gs("org.cinnamon.desktop.background", "picture-options"));
            set("org.cinnamon.desktop.background", "picture-options", opt_gnome);
            if set("org.cinnamon.desktop.background", "picture-uri", &uri) {
                return Ok(prev);
            }
        }
        if de.contains("mate") {
            let prev = (gs("org.mate.background", "picture-filename"), gs("org.mate.background", "picture-options"));
            set("org.mate.background", "picture-options", opt_gnome);
            if set("org.mate.background", "picture-filename", &w) {
                return Ok(prev);
            }
        }
        if de.contains("xfce") {
            if let Some(list) = run_output("xfconf-query", &["-c", "xfce4-desktop", "-l"]) {
                let style = match mode {
                    WallMode::Center => "1",
                    WallMode::Tile => "2",
                    WallMode::Stretch => "3",
                    WallMode::Fill => "5",
                };
                let mut prev = String::new();
                for prop in list.lines().filter(|l| l.ends_with("/last-image")) {
                    if prev.is_empty() {
                        prev = run_output("xfconf-query", &["-c", "xfce4-desktop", "-p", prop]).unwrap_or_default();
                    }
                    let _ = run_output("xfconf-query", &["-c", "xfce4-desktop", "-p", prop, "-s", &w]);
                    let sp = prop.replace("/last-image", "/image-style");
                    let _ = run_output("xfconf-query", &["-c", "xfce4-desktop", "-p", &sp, "-s", style]);
                }
                return Ok((prev, String::new()));
            }
        }
        if de.contains("kde") {
            let script = format!(
                "var a=desktops();for(var i=0;i<a.length;i++){{var d=a[i];d.wallpaperPlugin='org.kde.image';d.currentConfigGroup=['Wallpaper','org.kde.image','General'];d.writeConfig('Image','{uri}');d.writeConfig('FillMode',{});}}",
                match mode {
                    WallMode::Center => 6,
                    WallMode::Tile => 3,
                    WallMode::Stretch => 0,
                    WallMode::Fill => 2,
                }
            );
            if run_output("qdbus", &["org.kde.plasmashell", "/PlasmaShell", "org.kde.PlasmaShell.evaluateScript", &script]).is_some() {
                return Ok((String::new(), String::new()));
            }
        }
        // GNOME y derivados
        let prev = (gs("org.gnome.desktop.background", "picture-uri"), gs("org.gnome.desktop.background", "picture-options"));
        set("org.gnome.desktop.background", "picture-options", opt_gnome);
        let ok = set("org.gnome.desktop.background", "picture-uri", &uri);
        set("org.gnome.desktop.background", "picture-uri-dark", &uri);
        if ok {
            return Ok(prev);
        }
        if which("feh").is_some() {
            let f = match mode {
                WallMode::Center => "--bg-center",
                WallMode::Tile => "--bg-tile",
                WallMode::Stretch => "--bg-scale",
                WallMode::Fill => "--bg-fill",
            };
            spawn("feh", &[f, &w])?;
            return Ok((String::new(), String::new()));
        }
        Err("No se pudo cambiar el fondo en este escritorio.".into())
    }
}

#[cfg(windows)]
fn win_set_wall(path: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER};
    let w = wide(path);
    let ok = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, w.as_ptr() as *mut _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
    if ok != 0 {
        Ok(())
    } else {
        Err("Windows rechazó el cambio de fondo.".into())
    }
}

pub fn restore_wallpaper(prev: &str, option: &str) -> Result<(), String> {
    if prev.is_empty() {
        return Err("No hay ningún fondo anterior guardado.".into());
    }
    #[cfg(windows)]
    {
        if !option.is_empty() {
            let _ = run_output("reg", &["add", r"HKCU\Control Panel\Desktop", "/v", "WallpaperStyle", "/t", "REG_SZ", "/d", option, "/f"]);
        }
        win_set_wall(prev)
    }
    #[cfg(not(windows))]
    {
        let de = desktop();
        let set = |schema: &str, key: &str, val: &str| run_output("gsettings", &["set", schema, key, val]).is_some();
        if de.contains("cinnamon") {
            if !option.is_empty() {
                set("org.cinnamon.desktop.background", "picture-options", option);
            }
            set("org.cinnamon.desktop.background", "picture-uri", prev);
            return Ok(());
        }
        if de.contains("mate") {
            if !option.is_empty() {
                set("org.mate.background", "picture-options", option);
            }
            set("org.mate.background", "picture-filename", prev);
            return Ok(());
        }
        if de.contains("xfce") {
            if let Some(list) = run_output("xfconf-query", &["-c", "xfce4-desktop", "-l"]) {
                for prop in list.lines().filter(|l| l.ends_with("/last-image")) {
                    let _ = run_output("xfconf-query", &["-c", "xfce4-desktop", "-p", prop, "-s", prev]);
                }
                return Ok(());
            }
        }
        if !option.is_empty() {
            set("org.gnome.desktop.background", "picture-options", option);
        }
        set("org.gnome.desktop.background", "picture-uri", prev);
        set("org.gnome.desktop.background", "picture-uri-dark", prev);
        Ok(())
    }
}

// ------------------------------------------------------------------ impresión

pub fn printers() -> Vec<String> {
    #[cfg(windows)]
    {
        vec![]
    }
    #[cfg(not(windows))]
    {
        let mut v: Vec<String> = run_output("lpstat", &["-a"])
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split_whitespace().next().map(|s| s.to_string()))
            .collect();
        if let Some(d) = run_output("lpstat", &["-d"]) {
            if let Some(def) = d.split(':').nth(1).map(|s| s.trim().to_string()) {
                if let Some(i) = v.iter().position(|x| *x == def) {
                    let x = v.remove(i);
                    v.insert(0, x);
                }
            }
        }
        v
    }
}

/// Imprime un archivo ya preparado (PNG/JPEG de la página).
pub fn print_file(path: &Path, printer: &str, copies: u32, landscape: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = (printer, copies, landscape);
        shell_execute("print", &path.to_string_lossy(), "")
    }
    #[cfg(not(windows))]
    {
        if which("lp").is_none() {
            return Err("No se encontró el sistema de impresión (CUPS, orden «lp»).".into());
        }
        let n = copies.max(1).to_string();
        let mut args: Vec<String> = vec!["-n".into(), n, "-o".into(), "fit-to-page".into()];
        if landscape {
            args.push("-o".into());
            args.push("landscape".into());
        }
        if !printer.is_empty() {
            args.push("-d".into());
            args.push(printer.into());
        }
        args.push(path.to_string_lossy().to_string());
        let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        run_output("lp", &a).map(|_| ()).ok_or_else(|| "La impresora rechazó el trabajo.".into())
    }
}

// ------------------------------------------------------------------ integración en el sistema

pub fn exe_for_integration() -> PathBuf {
    if let Some(a) = std::env::var_os("APPIMAGE") {
        return PathBuf::from(a);
    }
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("retrovisor"))
}

pub const MIME_TYPES: &str = "image/jpeg;image/png;image/gif;image/bmp;image/x-bmp;image/tiff;image/x-pcx;image/x-tga;image/x-icon;image/vnd.microsoft.icon;image/x-portable-pixmap;image/x-portable-graymap;image/x-portable-bitmap;image/x-portable-anymap;image/webp;image/x-qoi;image/apng;inode/directory;";

/// Crea el acceso en el menú (Linux) o el registro «Abrir con» (Windows).
pub fn integrate_desktop(icon_png: &[u8]) -> Result<String, String> {
    let exe = exe_for_integration();
    #[cfg(windows)]
    {
        let _ = icon_png;
        let exe_s = exe.to_string_lossy().to_string();
        let app_key = r"HKCU\Software\Classes\Applications\RetroVisor.exe";
        let cmd = format!("\"{exe_s}\" \"%1\"");
        run_output("reg", &["add", &format!(r"{app_key}\shell\open\command"), "/ve", "/d", &cmd, "/f"]).ok_or("No se pudo escribir en el registro.")?;
        let _ = run_output("reg", &["add", app_key, "/v", "FriendlyAppName", "/d", "RetroVisor", "/f"]);
        for e in crate::imaging::IMAGE_EXTS {
            let _ = run_output("reg", &["add", &format!(r"{app_key}\SupportedTypes"), "/v", &format!(".{e}"), "/d", "", "/f"]);
            let _ = run_output("reg", &["add", &format!(r"HKCU\Software\Classes\.{e}\OpenWithList\RetroVisor.exe"), "/f"]);
        }
        // acceso directo en el menú Inicio
        let lnk_dir = dirs::data_dir().unwrap_or_default().join(r"Microsoft\Windows\Start Menu\Programs");
        let lnk = lnk_dir.join("RetroVisor.lnk");
        let ps = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.Save()",
            lnk.display().to_string().replace('\'', "''"),
            exe_s.replace('\'', "''")
        );
        let _ = run_output("powershell", &["-NoProfile", "-Command", &ps]);
        Ok("RetroVisor aparece ahora en el menú Inicio y en «Abrir con».".into())
    }
    #[cfg(not(windows))]
    {
        let data = dirs::data_dir().ok_or("sin carpeta de datos")?;
        let apps = data.join("applications");
        let icons = data.join("icons/hicolor/256x256/apps");
        std::fs::create_dir_all(&apps).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&icons).map_err(|e| e.to_string())?;
        std::fs::write(icons.join("retrovisor.png"), icon_png).map_err(|e| e.to_string())?;
        let exe_s = exe.to_string_lossy().replace(' ', "\\s");
        let desktop = format!(
            "[Desktop Entry]\nType=Application\nName=RetroVisor\nGenericName=Visor de imágenes\nComment=Visor y explorador de imágenes clásico\nExec={exe_s} %F\nIcon=retrovisor\nTerminal=false\nCategories=Graphics;Viewer;2DGraphics;RasterGraphics;\nMimeType={MIME_TYPES}\nKeywords=imagen;foto;visor;explorador;jpeg;mozjpeg;\nStartupWMClass=retrovisor\nActions=Slideshow;\n\n[Desktop Action Slideshow]\nName=Presentación\nExec={exe_s} --slideshow %F\n"
        );
        let f = apps.join("retrovisor.desktop");
        std::fs::write(&f, desktop).map_err(|e| e.to_string())?;
        let _ = run_output("update-desktop-database", &[&apps.to_string_lossy()]);
        Ok(format!("Se creó {}.", f.display()))
    }
}

pub fn set_default_viewer() -> Result<String, String> {
    #[cfg(windows)]
    {
        let _ = shell_execute("open", "ms-settings:defaultapps", "");
        Ok("Windows 11 no permite que un programa se declare predeterminado por sí mismo: elija RetroVisor en la ventana de «Aplicaciones predeterminadas» que se acaba de abrir.".into())
    }
    #[cfg(not(windows))]
    {
        let mut n = 0;
        for m in MIME_TYPES.split(';').filter(|m| m.starts_with("image/")) {
            if run_output("xdg-mime", &["default", "retrovisor.desktop", m]).is_some() {
                n += 1;
            }
        }
        if n == 0 {
            return Err("No se pudo usar «xdg-mime».".into());
        }
        Ok(format!("RetroVisor es ahora el visor predeterminado para {n} tipos de imagen."))
    }
}

// ------------------------------------------------------------------ unidades / lugares

pub fn roots() -> Vec<(String, PathBuf)> {
    let mut v = vec![];
    if let Some(h) = dirs::home_dir() {
        v.push(("Carpeta personal".to_string(), h));
    }
    if let Some(d) = dirs::desktop_dir() {
        v.push(("Escritorio".to_string(), d));
    }
    if let Some(d) = dirs::picture_dir() {
        v.push(("Imágenes".to_string(), d));
    }
    #[cfg(windows)]
    {
        for c in b'A'..=b'Z' {
            let p = PathBuf::from(format!("{}:\\", c as char));
            if std::fs::metadata(&p).is_ok() {
                v.push((format!("Disco ({}:)", c as char), p));
            }
        }
    }
    #[cfg(not(windows))]
    {
        v.push(("Sistema de archivos".to_string(), PathBuf::from("/")));
        let user = std::env::var("USER").unwrap_or_default();
        for base in [PathBuf::from("/media").join(&user), PathBuf::from("/run/media").join(&user), PathBuf::from("/mnt")] {
            if let Ok(rd) = std::fs::read_dir(&base) {
                for e in rd.flatten() {
                    if e.path().is_dir() {
                        v.push((e.file_name().to_string_lossy().to_string(), e.path()));
                    }
                }
            }
        }
    }
    v
}

pub fn is_hidden(p: &Path) -> bool {
    let name_hidden = p.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(m) = std::fs::metadata(p) {
            if m.file_attributes() & 0x2 != 0 {
                return true;
            }
        }
    }
    name_hidden
}

pub fn write_temp(name: &str, data: &[u8]) -> Result<PathBuf, String> {
    let p = std::env::temp_dir().join(name);
    let mut f = std::fs::File::create(&p).map_err(|e| e.to_string())?;
    f.write_all(data).map_err(|e| e.to_string())?;
    Ok(p)
}
