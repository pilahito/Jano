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

/// Ruta PNG del icono de un juego, preparándolo la primera vez. None si el juego no está en el PC.
pub fn icono_juego(clave: &str) -> Option<PathBuf> {
    let destino = carpeta().join("iconos").join(format!("{clave}.png"));
    if destino.exists() {
        return Some(destino);
    }
    match clave {
        "fortnite" => {
            let exe = fortnite_exe()?;
            let tmp = std::env::temp_dir().join(format!("jano-fn-{}", std::process::id()));
            let _ = std::fs::create_dir_all(&tmp);
            Command::new("7z").arg("x").arg("-y").arg(format!("-o{}", tmp.display())).arg(exe).arg(".rsrc/*/ICON/*")
                .stdout(Stdio::null()).stderr(Stdio::null()).status().ok()?;
            // El icono grande (256 px) viene como PNG sin extensión: se elige el PNG más pesado.
            let mejor = buscar_png(&tmp).into_iter().max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))?;
            std::fs::copy(&mejor, &destino).ok()?;
            let _ = std::fs::remove_dir_all(&tmp);
            Some(destino)
        }
        "rocket-league" => {
            let svg = ROCKET_SVG.iter().find(|p| Path::new(p).exists())?;
            let ok = Command::new("rsvg-convert").args(["-w", "256", "-h", "256", "-o"]).arg(&destino).arg(svg)
                .stderr(Stdio::null()).status().ok()?.success();
            ok.then_some(destino)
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

pub fn guardar(m: &HashMap<String, String>) {
    if let Ok(t) = serde_json::to_string_pretty(m) {
        let _ = std::fs::write(carpeta().join("iconos.json"), t);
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

/// Selector de imagen del escritorio (`zenity` en Linux, diálogo nativo en Windows).
#[cfg(windows)]
pub fn elegir_imagen() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let ps = "Add-Type -AssemblyName System.Windows.Forms; \
        $f = New-Object System.Windows.Forms.OpenFileDialog; \
        $f.Title = 'Jano'; \
        $f.Filter = 'Imagenes (*.png;*.jpg;*.jpeg)|*.png;*.jpg;*.jpeg'; \
        if ($f.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $f.FileName }";
    let o = Command::new("powershell")
        .args(["-NoProfile", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let r = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (o.status.success() && !r.is_empty()).then_some(r)
}

#[cfg(not(windows))]
pub fn elegir_imagen() -> Option<String> {
    let o = Command::new("zenity")
        .args(["--file-selection", "--title=Jano", "--file-filter=Imágenes | *.png *.jpg *.jpeg"])
        .output().ok()?;
    let r = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (o.status.success() && !r.is_empty()).then_some(r)
}

/// Lee una imagen PNG/JPG y la deja lista para egui (reducida a 256 px para que vaya fluido).
pub fn decodificar(ruta: &Path) -> Option<eframe::egui::ColorImage> {
    let img = image::open(ruta).ok()?.thumbnail(256, 256).to_rgba8();
    let (w, h) = img.dimensions();
    Some(eframe::egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw()))
}
