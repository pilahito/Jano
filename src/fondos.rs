//! Detección local y decodificación segura de fondos de juegos (Steam, Heroic y Lutris)
//! para personalizar la interfaz de Jano sin descargar nada de internet.
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_BYTES_FONDO: u64 = 20 * 1024 * 1024;
const MIN_BYTES_HEROIC: u64 = 20 * 1024;
const MAX_CANDIDATOS_POR_FUENTE: usize = 350;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FondoJuego {
    pub nombre: String,
    /// `"steam"`, `"heroic"` o `"lutris"`.
    pub fuente: &'static str,
    pub ruta: PathBuf,
}

fn home() -> PathBuf {
    #[cfg(windows)]
    return PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Temp".into()));
    #[cfg(not(windows))]
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
}

/// Detecta si un archivo contiene una imagen JPEG, PNG o WebP por su cabecera mágica
/// (útil para cachés sin extensión como `heroic/images-cache`).
pub fn es_archivo_imagen_por_firma(ruta: &Path) -> bool {
    let Ok(mut f) = std::fs::File::open(ruta) else {
        return false;
    };
    let mut buf = [0u8; 12];
    let Ok(n) = f.read(&mut buf) else {
        return false;
    };
    firma_es_imagen(&buf[..n])
}

pub fn firma_es_imagen(cabecera: &[u8]) -> bool {
    cabecera.starts_with(b"\x89PNG\r\n\x1a\n")
        || cabecera.starts_with(&[0xFF, 0xD8, 0xFF])
        || (cabecera.len() >= 12 && &cabecera[0..4] == b"RIFF" && &cabecera[8..12] == b"WEBP")
}

fn nombres_juegos_steam(steam_dir: &Path) -> HashMap<String, String> {
    let mut mapa = HashMap::new();
    let mut bibliotecas = vec![steam_dir.to_path_buf()];
    if let Ok(t) = std::fs::read_to_string(steam_dir.join("steamapps/libraryfolders.vdf")) {
        for l in t.lines().filter(|l| l.trim_start().starts_with("\"path\"")) {
            if let Some(p) = l.split('"').nth(3) {
                let pb = PathBuf::from(p.replace("\\\\", "\\"));
                if !bibliotecas.contains(&pb) {
                    bibliotecas.push(pb);
                }
            }
        }
    }
    for bib in bibliotecas {
        for entry in std::fs::read_dir(bib.join("steamapps"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let nombre_arch = entry.file_name().to_string_lossy().to_string();
            let Some(appid) = nombre_arch
                .strip_prefix("appmanifest_")
                .and_then(|s| s.strip_suffix(".acf"))
            else {
                continue;
            };
            let Ok(txt) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            if let Some(titulo) = txt
                .lines()
                .find(|l| l.trim_start().starts_with("\"name\""))
                .and_then(|l| l.split('"').nth(3))
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if titulo.starts_with("Proton")
                    || titulo.starts_with("Steam Linux Runtime")
                    || titulo.starts_with("Steamworks")
                {
                    continue;
                }
                mapa.insert(appid.to_string(), titulo.to_string());
            }
        }
    }
    mapa
}

fn buscar_library_hero(dir: &Path) -> Option<PathBuf> {
    for nombre in ["library_hero.jpg", "library_hero.png", "header.jpg", "header.png"] {
        let p = dir.join(nombre);
        if p.is_file() {
            return Some(p);
        }
    }
    // Steam reciente guarda algunos fondos dentro de subcarpetas con hash.
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = entry.path();
        if p.is_dir() {
            for nombre in ["library_hero.jpg", "library_hero.png", "header.jpg"] {
                let c = p.join(nombre);
                if c.is_file() {
                    return Some(c);
                }
            }
        }
    }
    None
}

fn escanear_steam(steam_dir: &Path, out: &mut Vec<FondoJuego>) {
    let cache = steam_dir.join("appcache/librarycache");
    if !cache.is_dir() {
        return;
    }
    let nombres = nombres_juegos_steam(steam_dir);
    let mut con_nombre = Vec::new();
    let mut sin_nombre = Vec::new();
    for entry in std::fs::read_dir(&cache).into_iter().flatten().flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let appid = entry.file_name().to_string_lossy().to_string();
        if !appid.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Some(img) = buscar_library_hero(&dir) else {
            continue;
        };
        if let Some(titulo) = nombres.get(&appid) {
            con_nombre.push(FondoJuego {
                nombre: titulo.clone(),
                fuente: "steam",
                ruta: img,
            });
        } else {
            sin_nombre.push(FondoJuego {
                nombre: format!("Steam #{appid}"),
                fuente: "steam",
                ruta: img,
            });
        }
    }
    con_nombre.sort_by_key(|a| a.nombre.to_lowercase());
    sin_nombre.sort_by_key(|a| a.nombre.clone());
    out.extend(con_nombre);
    let restante = MAX_CANDIDATOS_POR_FUENTE.saturating_sub(out.len());
    out.extend(sin_nombre.into_iter().take(restante));
}

fn carpetas_heroic() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(custom) = std::env::var_os("JANO_HEROIC_CONFIG").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(custom));
    }
    #[cfg(target_os = "windows")]
    if let Some(ad) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(ad).join("heroic"));
    }
    #[cfg(not(target_os = "windows"))]
    {
        let h = home();
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty() && Path::new(v).is_absolute())
        {
            dirs.push(PathBuf::from(xdg).join("heroic"));
        }
        dirs.push(h.join(".config/heroic"));
        dirs.push(h.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"));
    }
    dirs
}

fn escanear_heroic(out: &mut Vec<FondoJuego>) {
    let mut vistos = HashSet::new();
    let mut agregados = 0usize;
    for base in carpetas_heroic() {
        let cache = base.join("images-cache");
        if !cache.is_dir() {
            continue;
        }
        let mut archivos: Vec<(u64, PathBuf)> = std::fs::read_dir(&cache)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if !vistos.insert(p.clone()) {
                    return None;
                }
                let md = std::fs::symlink_metadata(&p).ok()?;
                if !md.is_file() || md.len() < MIN_BYTES_HEROIC || md.len() > MAX_BYTES_FONDO {
                    return None;
                }
                es_archivo_imagen_por_firma(&p).then_some((md.len(), p))
            })
            .collect();
        // Priorizar las imágenes más pesadas (suelen ser fondos HD de juegos, no miniaturas).
        archivos.sort_by_key(|a| std::cmp::Reverse(a.0));
        for (_, ruta) in archivos.into_iter().take(MAX_CANDIDATOS_POR_FUENTE) {
            agregados += 1;
            out.push(FondoJuego {
                nombre: format!("Heroic #{agregados}"),
                fuente: "heroic",
                ruta,
            });
        }
    }
}

fn escanear_lutris(out: &mut Vec<FondoJuego>) {
    let h = home();
    let mut vistos = HashSet::new();
    let mut agregados = 0usize;
    for dir in [
        h.join(".local/share/lutris/banners"),
        h.join(".local/share/lutris/coverart"),
        h.join(".cache/lutris/coverart"),
    ] {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if agregados >= MAX_CANDIDATOS_POR_FUENTE {
                return;
            }
            let p = entry.path();
            if !vistos.insert(p.clone()) {
                continue;
            }
            let Ok(md) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if !md.is_file() || md.len() > MAX_BYTES_FONDO || !es_archivo_imagen_por_firma(&p) {
                continue;
            }
            let nombre = p
                .file_stem()
                .map(|s| s.to_string_lossy().replace(['-', '_', '.'], " "))
                .unwrap_or_else(|| "Lutris".into());
            agregados += 1;
            out.push(FondoJuego {
                nombre,
                fuente: "lutris",
                ruta: p,
            });
        }
    }
}

/// Escanea fondos locales de juegos instalados/cacheados (Steam, Heroic y Lutris).
pub fn escanear() -> Vec<FondoJuego> {
    let mut out = Vec::new();
    if let Some(steam_dir) = crate::steam::carpeta() {
        escanear_steam(&steam_dir, &mut out);
    }
    escanear_heroic(&mut out);
    escanear_lutris(&mut out);
    out
}

/// Filtra fondos por fuente (`"todas"`, `"steam"`, `"heroic"`, `"lutris"`).
pub fn filtrar_por_fuente<'a>(lista: &'a [FondoJuego], fuente: &str) -> Vec<&'a FondoJuego> {
    if fuente == "todas" || fuente.is_empty() {
        lista.iter().collect()
    } else {
        lista.iter().filter(|f| f.fuente == fuente).collect()
    }
}

/// Número pseudoaleatorio simple sin dependencias externas (SplitMix64).
fn semilla_aleatoria() -> u64 {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let mut z = nanos ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (std::process::id() as u64);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Elige un fondo aleatorio distinto del actual cuando hay al menos 2 opciones.
pub fn elegir_aleatorio<'a>(
    lista: &'a [FondoJuego],
    fuente: &str,
    actual: Option<&Path>,
) -> Option<&'a FondoJuego> {
    let mut candidatas = filtrar_por_fuente(lista, fuente);
    if candidatas.is_empty() && fuente != "todas" {
        candidatas = lista.iter().collect();
    }
    if candidatas.is_empty() {
        return None;
    }
    if candidatas.len() == 1 {
        return Some(candidatas[0]);
    }
    let sin_actual: Vec<&FondoJuego> = candidatas
        .iter()
        .copied()
        .filter(|f| Some(f.ruta.as_path()) != actual)
        .collect();
    let pool = if sin_actual.is_empty() {
        &candidatas
    } else {
        &sin_actual
    };
    let idx = (semilla_aleatoria() as usize) % pool.len();
    Some(pool[idx])
}

/// Decodifica una imagen de fondo (con o sin extensión) hasta `1600×900` para egui.
pub fn decodificar_fondo(ruta: &Path) -> Option<eframe::egui::ColorImage> {
    let md = std::fs::symlink_metadata(ruta).ok()?;
    if !md.is_file() || md.len() > MAX_BYTES_FONDO {
        return None;
    }
    if ruta
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    {
        let datos = std::fs::read(ruta).ok()?;
        let pixmap = crate::iconos::rasterizar_svg(&datos, 1024)?;
        return Some(eframe::egui::ColorImage::from_rgba_premultiplied(
            [pixmap.width() as usize, pixmap.height() as usize],
            pixmap.data(),
        ));
    }
    let reader = image::ImageReader::open(ruta)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let img = reader.decode().ok()?.thumbnail(1600, 900).to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    Some(eframe::egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        img.as_raw(),
    ))
}

/// Calcula coordenadas UV centradas en modo *cover* para pintar el fondo sin deformarlo.
pub fn uv_cover(rect_size: [f32; 2], img_size: [f32; 2]) -> eframe::egui::Rect {
    let [rw, rh] = rect_size;
    let [iw, ih] = img_size;
    if rw <= 0.0 || rh <= 0.0 || iw <= 0.0 || ih <= 0.0 {
        return eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(0.0, 0.0),
            eframe::egui::pos2(1.0, 1.0),
        );
    }
    let ar_rect = rw / rh;
    let ar_img = iw / ih;
    if ar_img > ar_rect {
        let visible = (ar_rect / ar_img).clamp(0.0, 1.0);
        let x0 = (1.0 - visible) * 0.5;
        eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(x0, 0.0),
            eframe::egui::pos2(x0 + visible, 1.0),
        )
    } else {
        let visible = (ar_img / ar_rect).clamp(0.0, 1.0);
        let y0 = (1.0 - visible) * 0.5;
        eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(0.0, y0),
            eframe::egui::pos2(1.0, y0 + visible),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detecta_firmas_de_imagen() {
        assert!(firma_es_imagen(b"\x89PNG\r\n\x1a\nxxxx"));
        assert!(firma_es_imagen(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]));
        assert!(firma_es_imagen(b"RIFF1234WEBP"));
        assert!(!firma_es_imagen(b"{\"json\":true}"));
        assert!(!firma_es_imagen(b""));
    }

    #[test]
    fn elige_aleatorio_evita_repetir_y_filtra_fuente() {
        let lista = vec![
            FondoJuego {
                nombre: "A".into(),
                fuente: "steam",
                ruta: PathBuf::from("/a.jpg"),
            },
            FondoJuego {
                nombre: "B".into(),
                fuente: "steam",
                ruta: PathBuf::from("/b.jpg"),
            },
            FondoJuego {
                nombre: "C".into(),
                fuente: "heroic",
                ruta: PathBuf::from("/c"),
            },
        ];
        assert_eq!(filtrar_por_fuente(&lista, "heroic").len(), 1);
        assert_eq!(filtrar_por_fuente(&lista, "steam").len(), 2);
        let elegido = elegir_aleatorio(&lista, "steam", Some(Path::new("/a.jpg"))).unwrap();
        assert_eq!(elegido.ruta, PathBuf::from("/b.jpg"));
        // Si la fuente pedida no tiene fondos, hace fallback al resto.
        let fb = elegir_aleatorio(&lista, "lutris", None).unwrap();
        assert!(lista.iter().any(|x| x.ruta == fb.ruta));
    }

    #[test]
    fn uv_cover_preserva_proporcion() {
        let uv = uv_cover([800.0, 600.0], [1600.0, 600.0]);
        assert!((uv.min.x - 0.25).abs() < 0.001);
        assert!((uv.max.x - 0.75).abs() < 0.001);
        assert_eq!(uv.min.y, 0.0);
        assert_eq!(uv.max.y, 1.0);

        let uv_alto = uv_cover([800.0, 600.0], [800.0, 1200.0]);
        assert_eq!(uv_alto.min.x, 0.0);
        assert_eq!(uv_alto.max.x, 1.0);
        assert!((uv_alto.min.y - 0.25).abs() < 0.001);
        assert!((uv_alto.max.y - 0.75).abs() < 0.001);
    }
}
