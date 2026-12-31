//! Galería avanzada de iconos: busca en este PC iconos de plataformas y juegos
//! (Steam, Epic, Heroic, Lutris, launchers de Windows bajo Wine como Ubisoft Connect,
//! Battle.net, EA o GOG) y en el tema Papirus. No descarga nada de internet.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone)]
pub struct Candidato {
    pub nombre: String,
    pub origen: &'static str,
    pub ruta: PathBuf,
}

fn home() -> PathBuf {
    #[cfg(windows)]
    return PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Temp".into()));
    #[cfg(not(windows))]
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
}

const PAPIRUS: &str = "/usr/share/icons/Papirus/64x64/apps";

/// Plataformas conocidas dentro del tema Papirus.
const PLATAFORMAS: &[(&str, &[&str])] = &[
    ("Steam", &["com.valvesoftware.Steam", "steam"]),
    ("Epic Games", &["epic-games", "com.heroicgameslauncher.hgl"]),
    ("Heroic", &["heroic"]),
    ("Lutris", &["lutris", "net.lutris.Lutris"]),
    ("itch.io", &["itch", "io.itch.itch"]),
    ("Minecraft", &["minecraft-launcher", "minecraft"]),
    ("Discord", &["discord"]),
    ("Amazon Games", &["amazon-store"]),
    ("Bottles", &["com.usebottles.bottles", "bottles"]),
];

/// Launchers de Windows que pueden estar instalados bajo Wine/Proton: su icono sale del propio .exe.
const LAUNCHERS_WIN: &[(&str, &[&str])] = &[
    ("Ubisoft Connect", &["UbisoftConnect.exe", "upc.exe", "Uplay.exe"]),
    ("Battle.net", &["Battle.net Launcher.exe", "Battle.net.exe"]),
    ("EA app", &["EADesktop.exe", "Origin.exe"]),
    ("GOG Galaxy", &["GalaxyClient.exe"]),
    ("Rockstar Games", &["LauncherPatcher.exe"]),
    ("Riot Client", &["RiotClientServices.exe"]),
];

pub fn todos_papirus() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(PAPIRUS).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".svg")).map(String::from))
        .collect();
    v.sort();
    v
}

/// Busca en el tema Papirus (máx. `limite` resultados).
pub fn buscar_papirus(todos: &[String], q: &str, limite: usize) -> Vec<Candidato> {
    let q = q.trim().to_lowercase().replace(' ', "-");
    if q.chars().count() < 2 { return Vec::new(); }
    todos.iter().filter(|n| n.to_lowercase().contains(&q)).take(limite)
        .map(|n| Candidato { nombre: n.trim_start_matches("lutris_").replace(['-', '_'], " "), origen: "Tema Papirus", ruta: Path::new(PAPIRUS).join(format!("{n}.svg")) })
        .collect()
}

/// Escaneo completo (lento: se hace en segundo plano).
pub fn escanear() -> Vec<Candidato> {
    let h = home();
    let mut v = Vec::new();

    // Fortnite y Rocket League (los mismos del menú rápido).
    for (n, k) in [("Fortnite", "fortnite"), ("Rocket League", "rocket-league")] {
        if let Some(r) = crate::iconos::icono_juego(k) { v.push(Candidato { nombre: n.into(), origen: "Plataformas", ruta: r }); }
    }
    for (nombre, claves) in PLATAFORMAS {
        if let Some(r) = claves.iter().map(|k| Path::new(PAPIRUS).join(format!("{k}.svg"))).find(|p| p.exists()) {
            v.push(Candidato { nombre: nombre.to_string(), origen: "Plataformas", ruta: r });
        }
    }

    // Launchers de Windows bajo Wine/Proton (Ubisoft, Battle.net, EA, GOG…).
    let mut raices = vec![h.join(".wine"), h.join("Games"), h.join(".local/share/bottles"), h.join(".local/share/lutris")];
    for e in std::fs::read_dir("/mnt").into_iter().flatten().flatten() {
        for sub in ["Juegos", "Games"] { raices.push(e.path().join(sub)); }
    }
    let mut exes = Vec::new();
    for r in &raices { buscar_exes(r, 0, &mut exes); }
    for (nombre, ruta) in exes {
        if v.iter().any(|c| c.nombre == nombre) { continue; }
        if let Some(png) = icono_de_exe(&ruta, &nombre) { v.push(Candidato { nombre, origen: "Plataformas", ruta: png }); }
    }

    // Juegos de Steam instalados.
    let steam = h.join(".local/share/Steam");
    let mut bibliotecas = vec![steam.clone()];
    if let Ok(t) = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
        for l in t.lines().filter(|l| l.trim_start().starts_with("\"path\"")) {
            if let Some(p) = l.split('"').nth(3) { let p = PathBuf::from(p); if !bibliotecas.contains(&p) { bibliotecas.push(p); } }
        }
    }
    for b in bibliotecas {
        for e in std::fs::read_dir(b.join("steamapps")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let Some(id) = n.strip_prefix("appmanifest_").and_then(|x| x.strip_suffix(".acf")) else { continue };
            let t = std::fs::read_to_string(e.path()).unwrap_or_default();
            let nombre = t.lines().find(|l| l.trim_start().starts_with("\"name\"")).and_then(|l| l.split('"').nth(3)).unwrap_or(id).to_string();
            if nombre.starts_with("Proton") || nombre.starts_with("Steam Linux Runtime") || nombre.starts_with("Steamworks") { continue; }
            if let Some(r) = icono_steam(&h, &steam, id) { v.push(Candidato { nombre, origen: "Juegos de Steam", ruta: r }); }
        }
    }

    // Heroic y Lutris (portadas e iconos que ya guardaron, incluidos archivos sin extensión en Heroic).
    for (dir, origen) in [(h.join(".config/heroic/icons"), "Heroic"), (h.join(".config/heroic/images-cache"), "Heroic"),
        (h.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/images-cache"), "Heroic"),
        (h.join(".local/share/lutris/coverart"), "Lutris"), (h.join(".cache/lutris/coverart"), "Lutris")] {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten().take(200) {
            let p = e.path();
            if es_imagen(&p) || (p.extension().is_none() && p.is_file() && crate::fondos::es_archivo_imagen_por_firma(&p)) {
                v.push(Candidato { nombre: bonito(&p), origen, ruta: p });
            }
        }
    }

    // Iconos de apps que tienes instaladas para tu usuario (juegos con acceso directo, etc.).
    for e in std::fs::read_dir(h.join(".local/share/icons/hicolor/128x128/apps")).into_iter().flatten().flatten() {
        let p = e.path();
        let n = bonito(&p);
        if es_imagen(&p) && !n.starts_with("steam icon") { v.push(Candidato { nombre: n, origen: "Tus iconos", ruta: p }); }
    }
    v
}

fn buscar_exes(d: &Path, prof: usize, out: &mut Vec<(String, PathBuf)>) {
    if prof > 7 { return; }
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        let Ok(tipo) = e.file_type() else { continue };
        if tipo.is_symlink() { continue; }
        let n = e.file_name().to_string_lossy().to_string();
        if tipo.is_dir() {
            // Carpetas que no tienen launchers y son enormes.
            if matches!(n.as_str(), "windows" | "Content" | "Paks" | "shadercache" | "compatdata" | "dosdevices") { continue; }
            buscar_exes(&p, prof + 1, out);
        } else if let Some((nombre, _)) = LAUNCHERS_WIN.iter().find(|(_, exes)| exes.iter().any(|x| x.eq_ignore_ascii_case(&n))) {
            if !out.iter().any(|(o, _)| o == nombre) { out.push((nombre.to_string(), p)); }
        }
    }
}

fn icono_de_exe(exe: &Path, nombre: &str) -> Option<PathBuf> {
    let destino = crate::iconos::carpeta().join("iconos").join(format!("exe-{}.png", nombre.to_lowercase().replace([' ', '.'], "-")));
    if destino.exists() { return Some(destino); }
    let tmp = crate::iconos::DirTemporal::nuevo("jano-exe");
    Command::new("7z").arg("x").arg("-y").arg(format!("-o{}", tmp.0.display())).arg(exe).arg(".rsrc/*/ICON/*")
        .stdout(Stdio::null()).stderr(Stdio::null()).status().ok()?;
    let mut pngs = Vec::new();
    let mut pila = vec![tmp.0.clone()];
    while let Some(x) = pila.pop() {
        for e in std::fs::read_dir(&x).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { pila.push(p) } else if std::fs::read(&p).map(|b| b.starts_with(b"\x89PNG")).unwrap_or(false) { pngs.push(p) }
        }
    }
    let mejor = pngs.into_iter().max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))?;
    let bytes = std::fs::read(&mejor).ok()?;
    crate::ajustes::escribir_atomico(&destino, &bytes).ok()?;
    Some(destino)
}

fn icono_steam(h: &Path, steam: &Path, id: &str) -> Option<PathBuf> {
    for t in ["256x256", "128x128", "96x96", "64x64", "48x48", "32x32"] {
        let p = h.join(format!(".local/share/icons/hicolor/{t}/apps/steam_icon_{id}.png"));
        if p.exists() { return Some(p); }
    }
    let cache = steam.join("appcache/librarycache").join(id);
    // Icono pequeño (jpg suelto) o, si no, la carátula.
    let suelto = std::fs::read_dir(&cache).ok()?.flatten().map(|e| e.path()).find(|p| p.is_file() && es_imagen(p));
    if suelto.is_some() { return suelto; }
    let mut pila = vec![cache];
    while let Some(x) = pila.pop() {
        for e in std::fs::read_dir(&x).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { pila.push(p) } else if p.file_name().is_some_and(|n| n == "library_capsule.jpg" || n == "library_600x900.jpg") { return Some(p); }
        }
    }
    None
}

fn es_imagen(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref(), Some("png" | "jpg" | "jpeg" | "webp" | "svg"))
}

fn bonito(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().replace(['-', '_', '.'], " ")).unwrap_or_default()
}

/// Imagen rasterizada (PNG) lista para egui. Los SVG se pasan a PNG en memoria con `resvg` y se guardan en caché.
pub fn rasterizar(ruta: &Path, tam: u32) -> Option<PathBuf> {
    if ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        let n = ruta.file_stem()?.to_string_lossy().to_string();
        let d = crate::iconos::carpeta().join("iconos/cache");
        let _ = std::fs::create_dir_all(&d);
        let out = d.join(format!("{n}-{tam}.png"));
        if !out.exists() {
            let bytes = std::fs::read(ruta).ok()?;
            crate::iconos::rasterizar_svg_a_png(&bytes, tam, &out)?;
        }
        Some(out)
    } else {
        Some(ruta.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busqueda_papirus() {
        let todos = vec!["steam".to_string(), "lutris_among-us".into(), "firefox".into()];
        let r = buscar_papirus(&todos, "among us", 10);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].nombre, "among us");
        assert!(buscar_papirus(&todos, "s", 10).is_empty());
    }
}
