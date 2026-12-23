//! Importador asistido de exportaciones `.txt` de Kaspersky Password Manager.
//!
//! Seguridad: lee el archivo en memoria, descarta las contraseñas en el acto y guarda
//! únicamente `(plataforma, nombre, usuario)` en `~/.config/jano/pendientes.json` para
//! ayudar a entrar una por una mediante la ventana oficial de cada launcher.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlataformaDetectada {
    Epic,
    Steam,
    Minecraft,
    Otra(String),
}

impl PlataformaDetectada {
    pub fn codigo(&self) -> &str {
        match self {
            Self::Epic => "epic",
            Self::Steam => "steam",
            Self::Minecraft => "minecraft",
            Self::Otra(s) => s.as_str(),
        }
    }

    pub fn desde_codigo(s: &str) -> Self {
        match s {
            "epic" => Self::Epic,
            "steam" => Self::Steam,
            "minecraft" => Self::Minecraft,
            otra => Self::Otra(otra.to_string()),
        }
    }

    pub fn etiqueta(&self) -> &str {
        match self {
            Self::Epic => "Epic Games",
            Self::Steam => "Steam",
            Self::Minecraft => "Minecraft",
            Self::Otra(s) => s.as_str(),
        }
    }

    pub fn soportada(&self) -> bool {
        matches!(self, Self::Epic | Self::Steam | Self::Minecraft)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CuentaDetectada {
    pub plataforma: PlataformaDetectada,
    pub nombre: String,
    pub usuario: String,
}

impl CuentaDetectada {
    pub fn alias_sugerido(&self) -> String {
        if !self.nombre.trim().is_empty() {
            self.nombre.trim().to_string()
        } else if let Some((antes, _)) = self.usuario.split_once('@') {
            antes.to_string()
        } else {
            self.usuario.trim().to_string()
        }
    }
}

pub fn ruta_pendientes() -> PathBuf {
    crate::ajustes::carpeta().join("pendientes.json")
}

fn detectar_plataforma(nombre: &str, url: &str) -> PlataformaDetectada {
    let n = nombre.to_ascii_lowercase();
    let u = url.to_ascii_lowercase();

    if u.contains("epicgames.com")
        || u.contains("unrealengine.com")
        || n.contains("epic games")
        || n.contains("epicgames")
        || n.contains("fortnite")
        || n == "epic"
    {
        return PlataformaDetectada::Epic;
    }
    if u.contains("steampowered.com")
        || u.contains("steamcommunity.com")
        || u.contains("store.steam")
        || n.contains("steam")
    {
        return PlataformaDetectada::Steam;
    }
    if u.contains("minecraft.net")
        || u.contains("mojang.com")
        || u.contains("login.live.com")
        || u.contains("account.microsoft.com")
        || u.contains("login.microsoftonline.com")
        || n.contains("minecraft")
        || n.contains("mojang")
        || n.contains("microsoft")
    {
        return PlataformaDetectada::Minecraft;
    }
    let etiq = if !nombre.trim().is_empty() {
        nombre.trim().to_string()
    } else if let Some(dominio) = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .and_then(|r| r.split('/').next())
    {
        dominio.to_string()
    } else {
        "Otra".to_string()
    };
    PlataformaDetectada::Otra(etiq)
}

fn extraer_campo<'a>(linea: &'a str, etiquetas: &[&str]) -> Option<&'a str> {
    let lower = linea.to_ascii_lowercase();
    for et in etiquetas {
        if lower.starts_with(et) {
            return Some(linea[et.len()..].trim());
        }
    }
    None
}

fn cerrar_bloque(
    sitio: &mut String,
    url: &mut String,
    login_name: &mut String,
    login: &mut String,
    vistos: &mut HashSet<(String, String)>,
    salida: &mut Vec<CuentaDetectada>,
) {
    let usuario = if !login.trim().is_empty() {
        login.trim().to_string()
    } else {
        String::new()
    };
    let nombre = if !login_name.trim().is_empty() {
        login_name.trim().to_string()
    } else {
        sitio.trim().to_string()
    };
    if !usuario.is_empty() && (!sitio.trim().is_empty() || !url.trim().is_empty()) {
        let plat = detectar_plataforma(sitio, url);
        let clave = (
            plat.codigo().to_ascii_lowercase(),
            usuario.to_ascii_lowercase(),
        );
        if vistos.insert(clave) {
            salida.push(CuentaDetectada {
                plataforma: plat,
                nombre,
                usuario,
            });
        }
    }
    sitio.clear();
    url.clear();
    login_name.clear();
    login.clear();
}

/// Parsea el contenido de un `.txt` de Kaspersky Password Manager descartando contraseñas.
pub fn parsear_txt(contenido: &str) -> Vec<CuentaDetectada> {
    let mut salida = Vec::new();
    let mut vistos = HashSet::new();

    let mut sitio = String::new();
    let mut url = String::new();
    let mut login_name = String::new();
    let mut login = String::new();

    for cruda in contenido.lines() {
        let l = cruda.trim();
        if l.is_empty() || l == "---" {
            cerrar_bloque(
                &mut sitio,
                &mut url,
                &mut login_name,
                &mut login,
                &mut vistos,
                &mut salida,
            );
            continue;
        }
        if let Some(v) = extraer_campo(
            l,
            &[
                "website name:",
                "application name:",
                "nombre del sitio web:",
                "nombre de la aplicación:",
                "nombre de la aplicacion:",
            ],
        ) {
            if !sitio.is_empty() || !login.is_empty() {
                cerrar_bloque(
                    &mut sitio,
                    &mut url,
                    &mut login_name,
                    &mut login,
                    &mut vistos,
                    &mut salida,
                );
            }
            sitio = v.to_string();
        } else if let Some(v) = extraer_campo(l, &["website url:", "url del sitio web:"]) {
            url = v.to_string();
        } else if let Some(v) = extraer_campo(
            l,
            &[
                "login name:",
                "nombre de inicio de sesión:",
                "nombre de inicio de sesion:",
            ],
        ) {
            login_name = v.to_string();
        } else if let Some(v) = extraer_campo(
            l,
            &[
                "login:",
                "usuario:",
                "correo electrónico:",
                "correo electronico:",
            ],
        ) {
            login = v.to_string();
        }
        // `Password:` / `Contraseña:` y `Comment:` / `Comentario:` se ignoran intencionadamente.
    }
    cerrar_bloque(
        &mut sitio,
        &mut url,
        &mut login_name,
        &mut login,
        &mut vistos,
        &mut salida,
    );

    // Ordenar: primero las plataformas soportadas por Jano.
    salida.sort_by_key(|c| match c.plataforma {
        PlataformaDetectada::Epic => 0,
        PlataformaDetectada::Steam => 1,
        PlataformaDetectada::Minecraft => 2,
        PlataformaDetectada::Otra(_) => 3,
    });
    salida
}

/// Lee un archivo `.txt` regular (rechaza symlinks y archivos mayores de 10 MiB) y lo parsea.
pub fn leer_archivo(ruta: &Path) -> Result<Vec<CuentaDetectada>, String> {
    let meta =
        fs::symlink_metadata(ruta).map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
    if !meta.is_file() {
        return Err("La ruta no es un archivo regular (se rechazan enlaces simbólicos).".into());
    }
    if meta.len() > MAX_BYTES {
        return Err("El archivo supera el límite de 10 MiB.".into());
    }
    let texto = fs::read_to_string(ruta)
        .map_err(|e| format!("No se pudo leer el texto del archivo: {e}"))?;
    let lista = parsear_txt(&texto);
    // `texto` se libera aquí al salir de ámbito; las contraseñas nunca salen de esta función.
    if lista.is_empty() {
        return Err("No se encontraron cuentas con formato de Kaspersky Password Manager.".into());
    }
    Ok(lista)
}

/// Guarda únicamente `(plataforma, nombre, usuario)` de forma atómica (sin contraseñas).
pub fn guardar_pendientes_en(ruta: &Path, lista: &[CuentaDetectada]) -> Result<(), String> {
    let arr: Vec<serde_json::Value> = lista
        .iter()
        .filter(|c| c.plataforma.soportada())
        .map(|c| {
            serde_json::json!({
                "plataforma": c.plataforma.codigo(),
                "nombre": c.nombre,
                "usuario": c.usuario,
            })
        })
        .collect();
    let bytes = serde_json::to_vec_pretty(&arr).map_err(|e| e.to_string())?;
    crate::ajustes::escribir_atomico(ruta, &bytes)
}

pub fn guardar_pendientes(lista: &[CuentaDetectada]) -> Result<(), String> {
    guardar_pendientes_en(&ruta_pendientes(), lista)
}

pub fn cargar_pendientes_en(ruta: &Path) -> Vec<CuentaDetectada> {
    if !fs::symlink_metadata(ruta).is_ok_and(|m| m.is_file()) {
        return Vec::new();
    }
    let Ok(bytes) = fs::read(ruta) else {
        return Vec::new();
    };
    let Ok(arr) = serde_json::from_slice::<Vec<serde_json::Value>>(&bytes) else {
        return Vec::new();
    };
    arr.into_iter()
        .filter_map(|v| {
            let plat = PlataformaDetectada::desde_codigo(v["plataforma"].as_str()?);
            if !plat.soportada() {
                return None;
            }
            let usuario = v["usuario"].as_str()?.trim().to_string();
            if usuario.is_empty() {
                return None;
            }
            let nombre = v["nombre"].as_str().unwrap_or("").trim().to_string();
            Some(CuentaDetectada {
                plataforma: plat,
                nombre,
                usuario,
            })
        })
        .collect()
}

pub fn cargar_pendientes() -> Vec<CuentaDetectada> {
    cargar_pendientes_en(&ruta_pendientes())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const MUESTRA_EN: &str = r#"
Websites

Website name: Epic Games
Website URL: https://www.epicgames.com/id/login
Login name: Principal
Login: david@example.com
Password: SUPER_SECRET_PASSWORD_123
Comment: cuenta main

Website name: Steam
Website URL: https://store.steampowered.com/login
Login name:
Login: david_steam
Password: ANOTHER_SECRET_PASSWORD_456
Comment:

Website name: Microsoft Minecraft
Website URL: https://login.live.com/
Login name: MC David
Login: david.mc@example.com
Password: MC_SECRET_PASSWORD_789
Comment:

Website name: GitHub
Website URL: https://github.com
Login name: Dev
Login: pilahito
Password: GH_SECRET_PASSWORD_000
Comment:
"#;

    #[test]
    fn parsea_kaspersky_en_y_descarta_contrasenas() {
        let r = parsear_txt(MUESTRA_EN);
        assert_eq!(r.len(), 4);
        assert_eq!(r[0].plataforma, PlataformaDetectada::Epic);
        assert_eq!(r[0].nombre, "Principal");
        assert_eq!(r[0].usuario, "david@example.com");
        assert_eq!(r[1].plataforma, PlataformaDetectada::Steam);
        assert_eq!(r[1].usuario, "david_steam");
        assert_eq!(r[2].plataforma, PlataformaDetectada::Minecraft);
        assert_eq!(r[2].usuario, "david.mc@example.com");
        assert!(matches!(r[3].plataforma, PlataformaDetectada::Otra(_)));

        // Ninguna contraseña se guarda ni aparece al serializar.
        let base = std::env::temp_dir().join(format!("jano-kp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let ruta = base.join("pendientes.json");
        guardar_pendientes_en(&ruta, &r).unwrap();
        let texto = fs::read_to_string(&ruta).unwrap();
        for secreto in [
            "SUPER_SECRET_PASSWORD_123",
            "ANOTHER_SECRET_PASSWORD_456",
            "MC_SECRET_PASSWORD_789",
            "GH_SECRET_PASSWORD_000",
        ] {
            assert!(!texto.contains(secreto));
        }
        let recargado = cargar_pendientes_en(&ruta);
        assert_eq!(recargado.len(), 3); // solo Epic, Steam, Minecraft
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn parsea_etiquetas_en_espanol_y_deduplica() {
        let es = r#"
Nombre del sitio web: Epic Games Store
URL del sitio web: https://epicgames.com
Nombre de inicio de sesión: Alt
Usuario: alt@example.com
Contraseña: no-guardar

Nombre del sitio web: Epic Games
URL del sitio web: https://epicgames.com/id
Usuario: alt@example.com
Contraseña: tampoco-guardar
"#;
        let r = parsear_txt(es);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].plataforma, PlataformaDetectada::Epic);
        assert_eq!(r[0].usuario, "alt@example.com");
    }

    #[cfg(unix)]
    #[test]
    fn leer_archivo_rechaza_symlinks() {
        let base = std::env::temp_dir().join(format!("jano-kp-sym-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let real = base.join("real.txt");
        let link = base.join("link.txt");
        fs::write(&real, MUESTRA_EN).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(leer_archivo(&link).is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
