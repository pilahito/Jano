//! Iconos de cuenta: inicial (por defecto), Fortnite, Rocket League o una imagen propia.
//! Las imágenes de los juegos se sacan de lo que YA hay en este PC (no se dibujan logotipos):
//!  - Fortnite: el icono que lleva dentro FortniteLauncher.exe (se extrae con 7z).
//!  - Rocket League: el icono del tema Papirus.
//!
//! Elección por cuenta en ~/.config/jano/iconos.json.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn carpeta() -> PathBuf {
    crate::ajustes::carpeta()
}

const FORTNITE_REL: &str = "FortniteGame/Binaries/Win64/FortniteLauncher.exe";

/// Busca la carpeta de Fortnite en los sitios habituales (o en $JANO_FORTNITE).
fn fortnite_exe() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("JANO_FORTNITE") {
        let p = Path::new(&d).join(FORTNITE_REL);
        if p.exists() { return Some(p); }
    }
    #[cfg(windows)]
    let home = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default());
    #[cfg(not(windows))]
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    let mut raices = vec![home.join("Games"), home.join("Games/Heroic"), home.join(".wine/drive_c/Program Files/Epic Games"),
        home.join("Juegos"), PathBuf::from("/opt/Epic Games")];
    for base in ["/mnt", "/media", &format!("/run/media/{}", std::env::var("USER").unwrap_or_default())] {
        for e in std::fs::read_dir(base).into_iter().flatten().flatten() {
            let d = e.path();
            raices.push(d.clone());
            for sub in ["Juegos", "Games", "Epic Games", "Juegos/Epic", "Games/Epic"] { raices.push(d.join(sub)); }
        }
    }
    raices.iter().map(|r| r.join("Fortnite").join(FORTNITE_REL)).find(|p| p.exists())
}
const ROCKET_SVG: &[&str] = &[
    "/usr/share/icons/Papirus/64x64/apps/rocket-league.svg",
    "/usr/share/icons/Papirus/48x48/apps/rocket-league.svg",
];

/// Directorio temporal único por operación que se borra automáticamente al salir (incluso ante errores).
pub struct DirTemporal(pub PathBuf);

impl DirTemporal {
    pub fn nuevo(prefijo: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let ruta = std::env::temp_dir().join(format!(
            "{prefijo}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&ruta);
        let _ = std::fs::create_dir_all(&ruta);
        Self(ruta)
    }
}

impl Drop for DirTemporal {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Ruta PNG del icono de un juego, preparándolo la primera vez. None si el juego no está en el PC.
pub fn icono_juego(clave: &str) -> Option<PathBuf> {
    let destino = carpeta().join("iconos").join(format!("{clave}.png"));
    if destino.exists() {
        return Some(destino);
    }
    match clave {
        "fortnite" => {
            let exe = fortnite_exe()?;
            let tmp = DirTemporal::nuevo("jano-fn");
            Command::new("7z").arg("x").arg("-y").arg(format!("-o{}", tmp.0.display())).arg(exe).arg(".rsrc/*/ICON/*")
                .stdout(Stdio::null()).stderr(Stdio::null()).status().ok()?;
            // El icono grande (256 px) viene como PNG sin extensión: se elige el PNG más pesado.
            let mejor = buscar_png(&tmp.0).into_iter().max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))?;
            let bytes = std::fs::read(&mejor).ok()?;
            crate::ajustes::escribir_atomico(&destino, &bytes).ok()?;
            Some(destino)
        }
        "rocket-league" => {
            let svg = ROCKET_SVG.iter().find(|p| Path::new(p).exists())?;
            let bytes = std::fs::read(svg).ok()?;
            rasterizar_svg_a_png(&bytes, 256, &destino)?;
            Some(destino)
        }
        _ => None,
    }
}

fn buscar_png(d: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let mut pila = vec![d.to_path_buf()];
    while let Some(x) = pila.pop() {
        for e in std::fs::read_dir(&x).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                pila.push(p);
            } else if std::fs::read(&p).map(|b| b.starts_with(b"\x89PNG")).unwrap_or(false) {
                v.push(p);
            }
        }
    }
    v
}

/// Elección de icono por cuenta: "inicial", "fortnite", "rocket-league" o una ruta de imagen.
pub fn cargar() -> HashMap<String, String> {
    let m: HashMap<String, String> = std::fs::read_to_string(carpeta().join("iconos.json")).ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    // Rutas guardadas con el nombre antiguo de la carpeta (Cuentas de Epic → Jano).
    m.into_iter().map(|(k, v)| (k, v.replace("/.config/cuentas-epic/", "/.config/jano/"))).collect()
}

fn candado_iconos() -> std::sync::MutexGuard<'static, ()> {
    static CANDADO: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    CANDADO
        .get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub fn guardar(m: &HashMap<String, String>) {
    let _g = candado_iconos();
    if let Ok(t) = serde_json::to_vec_pretty(m) {
        let _ = crate::ajustes::escribir_atomico(&carpeta().join("iconos.json"), &t);
    }
}

/// Ruta de la imagen que toca para esa elección (None = dibujar la inicial).
pub fn ruta_de(eleccion: &str) -> Option<PathBuf> {
    match eleccion {
        "" | "inicial" => None,
        "fortnite" | "rocket-league" => icono_juego(eleccion),
        otra => Path::new(otra).exists().then(|| PathBuf::from(otra)),
    }
}

/// Rasteriza un SVG en memoria con `resvg` + `tiny-skia` en un lienzo cuadrado `tam x tam`.
pub fn rasterizar_svg(svg_bytes: &[u8], tam: u32) -> Option<tiny_skia::Pixmap> {
    if tam == 0 {
        return None;
    }
    let opts = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(svg_bytes, &opts).ok()?;
    let size = tree.size();
    if size.width() <= 0.0 || size.height() <= 0.0 {
        return None;
    }
    let mut pixmap = tiny_skia::Pixmap::new(tam, tam)?;
    let scale = (tam as f32 / size.width()).min(tam as f32 / size.height());
    let tx = (tam as f32 - size.width() * scale) * 0.5;
    let ty = (tam as f32 - size.height() * scale) * 0.5;
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap)
}

/// Rasteriza bytes SVG y guarda el PNG resultante de forma atómica.
pub fn rasterizar_svg_a_png(svg_bytes: &[u8], tam: u32, destino: &Path) -> Option<()> {
    let pixmap = rasterizar_svg(svg_bytes, tam)?;
    let png = pixmap.encode_png().ok()?;
    crate::ajustes::escribir_atomico(destino, &png).ok()
}

/// Selector de imagen nativo multiplataforma vía `rfd` (`xdg-portal` en Linux, sin GTK3).
pub fn elegir_imagen() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Jano")
        .add_filter("Imágenes", &["png", "jpg", "jpeg", "webp", "svg"])
        .pick_file()
        .map(|p| p.display().to_string())
}

/// Lee una imagen PNG/JPG/WebP/SVG y la deja lista para egui (reducida a 256 px).
pub fn decodificar(ruta: &Path) -> Option<eframe::egui::ColorImage> {
    if ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        let datos = std::fs::read(ruta).ok()?;
        let pixmap = rasterizar_svg(&datos, 256)?;
        return Some(eframe::egui::ColorImage::from_rgba_premultiplied(
            [pixmap.width() as usize, pixmap.height() as usize],
            pixmap.data(),
        ));
    }
    let reader = image::ImageReader::open(ruta)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let img = reader.decode().ok()?.thumbnail(256, 256).to_rgba8();
    let (w, h) = img.dimensions();
    Some(eframe::egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_temporal_es_unico_y_se_limpia() {
        let a = DirTemporal::nuevo("jano-test");
        let b = DirTemporal::nuevo("jano-test");
        assert_ne!(a.0, b.0);
        let ruta_a = a.0.clone();
        let ruta_b = b.0.clone();
        assert!(ruta_a.is_dir() && ruta_b.is_dir());
        drop(a);
        drop(b);
        assert!(!ruta_a.exists() && !ruta_b.exists());
    }

    #[test]
    fn rasteriza_svg_en_memoria() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="100" height="100" fill="#ff0000"/></svg>"##;
        let pixmap = rasterizar_svg(svg, 64).expect("debe rasterizar el SVG");
        assert_eq!(pixmap.width(), 64);
        assert_eq!(pixmap.height(), 64);
        assert!(pixmap.data().iter().any(|&b| b != 0));
        assert!(rasterizar_svg(b"no es svg", 64).is_none());
        assert!(rasterizar_svg(svg, 0).is_none());
    }
}
