//! Ajustes de Jano en ~/.config/jano/ajustes.json y nombres propios de cuentas en alias.json.
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Ajustes {
    /// "auto", "es", "en", "zh" o "hi".
    pub idioma: String,
    /// "sistema", "oscuro" o "claro".
    pub tema: String,
    /// Buscar versiones nuevas en GitHub al abrir.
    pub actualizaciones: bool,
    /// Última plataforma abierta: "epic", "steam" o "minecraft".
    pub plataforma: String,
    /// Color de acento propio en hex ("#rrggbb"); vacío = el del tema.
    pub acento: String,
    /// Tamaño de las tarjetas: "compacto", "normal" o "grande".
    pub tamano: String,
    /// Cuentas favoritas (claves): salen primero y con estrella.
    pub favoritas: Vec<String>,
    /// Color propio del avatar de cada cuenta (clave -> "#rrggbb").
    pub colores: HashMap<String, String>,
    /// Ruta opcional a `accounts.json` de MultiMC/Prism (vacío = autodetección XDG).
    pub multimc_ruta: String,
    /// Fondo de la ventana: "ninguno", "aleatorio", "juego" o "imagen".
    pub fondo_modo: String,
    /// Ruta del fondo cuando `fondo_modo` es "juego" o "imagen".
    pub fondo_ruta: String,
    /// Intensidad de la imagen de fondo (0.05..=0.85).
    pub fondo_opacidad: f32,
    /// Segundos entre rotaciones automáticas en modo aleatorio (0 = solo al abrir / botón).
    pub fondo_rotar_segundos: u32,
    /// Fuente para fondos aleatorios: "todas", "steam", "heroic" o "lutris".
    pub fondo_fuente: String,
    /// Si las tarjetas y paneles dejan traslucir el fondo del juego.
    pub tarjetas_translucidas: bool,
    /// Radio de las esquinas de las tarjetas (6.0..=24.0).
    pub borde_redondeado: f32,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            idioma: "auto".into(), tema: "sistema".into(), actualizaciones: true, plataforma: "epic".into(),
            acento: String::new(), tamano: "normal".into(), favoritas: Vec::new(), colores: HashMap::new(), multimc_ruta: String::new(),
            fondo_modo: "ninguno".into(), fondo_ruta: String::new(), fondo_opacidad: 0.28,
            fondo_rotar_segundos: 0, fondo_fuente: "todas".into(),
            tarjetas_translucidas: true, borde_redondeado: 14.0,
        }
    }
}

pub fn carpeta() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Temp".into()))
                .join("AppData")
                .join("Roaming")
        });
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty() && std::path::Path::new(v).is_absolute())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config")
        });
    let nueva = base.join("jano");
    // Migración desde el nombre anterior (Cuentas de Epic).
    let vieja = base.join("cuentas-epic");
    if !nueva.exists() && vieja.exists() { let _ = std::fs::rename(&vieja, &nueva); }
    let _ = std::fs::create_dir_all(nueva.join("iconos"));
    nueva
}

fn rechazar_symlink(ruta: &std::path::Path) -> Result<(), String> {
    if std::fs::symlink_metadata(ruta).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!("No se sobrescribe un enlace simbólico: {}", ruta.display()));
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileAttributesW, FILE_ATTRIBUTE_REPARSE_POINT, INVALID_FILE_ATTRIBUTES,
        };
        let wide = crate::win::os_to_wide(ruta.as_os_str());
        // SAFETY: `wide` termina en nulo y es válido durante toda la llamada.
        let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
        if attrs != INVALID_FILE_ATTRIBUTES && (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return Err(format!(
                "No se sobrescribe un enlace simbólico o reparse point: {}",
                ruta.display()
            ));
        }
    }
    Ok(())
}

/// Escritura atómica en disco: temporal en el mismo directorio + sync_all + rename/MoveFileExW,
/// rechazando enlaces simbólicos y reparse points. Con `privado = true` aplica `0o600` en Unix.
pub fn escribir_atomico_privado(ruta: &std::path::Path, datos: &[u8], privado: bool) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    rechazar_symlink(ruta)?;
    let padre = ruta.parent().ok_or("Ruta sin directorio padre")?;
    std::fs::create_dir_all(padre).map_err(|e| e.to_string())?;
    static N: AtomicU64 = AtomicU64::new(0);
    let tmp = padre.join(format!(".jano-{}-{}.tmp", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let res = (|| -> Result<(), String> {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        if privado {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).map_err(|e| e.to_string())?;
        f.write_all(datos).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
        drop(f);
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::Storage::FileSystem::{
                MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
            };
            let _ = privado;
            let src_w = crate::win::os_to_wide(tmp.as_os_str());
            let dst_w = crate::win::os_to_wide(ruta.as_os_str());
            // SAFETY: ambas cadenas UTF-16 terminan en nulo y permanecen válidas durante la llamada.
            let ok = unsafe {
                MoveFileExW(
                    src_w.as_ptr(),
                    dst_w.as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            };
            if ok == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::fs::rename(&tmp, ruta).map_err(|e| e.to_string())
        }
    })();
    if res.is_err() { let _ = std::fs::remove_file(&tmp); }
    res
}

/// Escritura atómica en disco: temporal + sync_all + rename, rechazando enlaces simbólicos.
pub fn escribir_atomico(ruta: &std::path::Path, datos: &[u8]) -> Result<(), String> {
    escribir_atomico_privado(ruta, datos, false)
}

/// Escritura atómica conservando un respaldo `<archivo>.bak` del estado previo válido.
pub fn escribir_atomico_con_backup(ruta: &std::path::Path, datos: &[u8], privado: bool) -> Result<(), String> {
    rechazar_symlink(ruta)?;
    if ruta.is_file() {
        let mut nombre = ruta.file_name().ok_or("Ruta sin nombre de archivo")?.to_os_string();
        nombre.push(".bak");
        let bak = ruta.with_file_name(nombre);
        let previo = std::fs::read(ruta).map_err(|e| e.to_string())?;
        escribir_atomico_privado(&bak, &previo, privado)?;
    }
    escribir_atomico_privado(ruta, datos, privado)
}

pub fn desde_json(v: &serde_json::Value) -> Ajustes {
    let d = Ajustes::default();
    let s = |k: &str, def: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or(def).to_string();
    Ajustes {
        idioma: s("idioma", &d.idioma),
        tema: s("tema", &d.tema),
        actualizaciones: v.get("actualizaciones").and_then(|x| x.as_bool()).unwrap_or(d.actualizaciones),
        plataforma: s("plataforma", &d.plataforma),
        acento: s("acento", ""),
        tamano: s("tamano", &d.tamano),
        favoritas: v.get("favoritas").and_then(|x| serde_json::from_value(x.clone()).ok()).unwrap_or_default(),
        colores: v.get("colores").and_then(|x| serde_json::from_value(x.clone()).ok()).unwrap_or_default(),
        multimc_ruta: s("multimc_ruta", ""),
        fondo_modo: s("fondo_modo", &d.fondo_modo),
        fondo_ruta: s("fondo_ruta", ""),
        fondo_opacidad: v
            .get("fondo_opacidad")
            .and_then(|x| x.as_f64())
            .map(|x| (x as f32).clamp(0.05, 0.85))
            .unwrap_or(d.fondo_opacidad),
        fondo_rotar_segundos: v
            .get("fondo_rotar_segundos")
            .and_then(|x| x.as_u64())
            .map(|x| x as u32)
            .unwrap_or(d.fondo_rotar_segundos),
        fondo_fuente: s("fondo_fuente", &d.fondo_fuente),
        tarjetas_translucidas: v
            .get("tarjetas_translucidas")
            .and_then(|x| x.as_bool())
            .unwrap_or(d.tarjetas_translucidas),
        borde_redondeado: v
            .get("borde_redondeado")
            .and_then(|x| x.as_f64())
            .map(|x| (x as f32).clamp(6.0, 24.0))
            .unwrap_or(d.borde_redondeado),
    }
}

pub fn a_json(a: &Ajustes) -> serde_json::Value {
    serde_json::json!({
        "idioma": a.idioma, "tema": a.tema, "actualizaciones": a.actualizaciones, "plataforma": a.plataforma,
        "acento": a.acento, "tamano": a.tamano, "favoritas": a.favoritas, "colores": a.colores, "multimc_ruta": a.multimc_ruta,
        "fondo_modo": a.fondo_modo, "fondo_ruta": a.fondo_ruta, "fondo_opacidad": a.fondo_opacidad,
        "fondo_rotar_segundos": a.fondo_rotar_segundos, "fondo_fuente": a.fondo_fuente,
        "tarjetas_translucidas": a.tarjetas_translucidas, "borde_redondeado": a.borde_redondeado,
    })
}

pub fn cargar() -> Ajustes {
    std::fs::read_to_string(carpeta().join("ajustes.json")).ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .map(|v| desde_json(&v))
        .unwrap_or_default()
}

fn candado_escritura() -> std::sync::MutexGuard<'static, ()> {
    static CANDADO: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    CANDADO
        .get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub fn guardar(a: &Ajustes) {
    let _g = candado_escritura();
    if let Ok(t) = serde_json::to_vec_pretty(&a_json(a)) { let _ = escribir_atomico(&carpeta().join("ajustes.json"), &t); }
}

/// Nombres que la persona puso a cuentas que no se guardan con nombre (p. ej. Steam: "steam:<id>").
pub fn alias() -> HashMap<String, String> {
    std::fs::read_to_string(carpeta().join("alias.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn poner_alias(clave: &str, nombre: &str) {
    let _g = candado_escritura();
    let mut m = alias();
    if nombre.trim().is_empty() { m.remove(clave); } else { m.insert(clave.to_string(), nombre.trim().to_string()); }
    if let Ok(t) = serde_json::to_vec_pretty(&m) { let _ = escribir_atomico(&carpeta().join("alias.json"), &t); }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ajustes_viejos_siguen_valiendo() {
        // Un ajustes.json de la 1.1.0 (sin los campos nuevos) carga con valores por defecto.
        let v: serde_json::Value = serde_json::from_str(r#"{"idioma":"es","tema":"oscuro","actualizaciones":false,"plataforma":"steam"}"#).unwrap();
        let a = desde_json(&v);
        assert_eq!(a.plataforma, "steam");
        assert_eq!(a.tamano, "normal");
        assert!(a.acento.is_empty() && a.favoritas.is_empty());
    }

    #[test]
    fn ida_y_vuelta() {
        let mut a = Ajustes {
            acento: "#5ff2c0".into(),
            favoritas: vec!["Pilahito".into()],
            ..Default::default()
        };
        a.colores.insert("steam:1".into(), "#ff6b8a".into());
        assert_eq!(desde_json(&a_json(&a)), a);
    }
}
