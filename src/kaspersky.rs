//! Importador asistido de exportaciones de Kaspersky Password Manager (`.txt`)
//! y Bitwarden (`.csv` / `.json` sin cifrar).
//!
//! Seguridad: lee el archivo en memoria, descarta contraseñas, TOTP y notas en el acto,
//! y guarda únicamente `(plataforma, nombre, usuario)` en `pendientes.json` para ayudar a
//! entrar una por una mediante la ventana oficial de cada launcher.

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

fn ordenar_y_deduplicar(mut salida: Vec<CuentaDetectada>) -> Vec<CuentaDetectada> {
    let mut vistos = HashSet::new();
    salida.retain(|c| {
        vistos.insert((
            c.plataforma.codigo().to_ascii_lowercase(),
            c.usuario.to_ascii_lowercase(),
        ))
    });
    salida.sort_by_key(|c| match c.plataforma {
        PlataformaDetectada::Epic => 0,
        PlataformaDetectada::Steam => 1,
        PlataformaDetectada::Minecraft => 2,
        PlataformaDetectada::Otra(_) => 3,
    });
    salida
}

/// Parsea una exportación JSON sin cifrar de Bitwarden descartando `password`, `totp` y `notes`.
pub fn parsear_bitwarden_json(contenido: &str) -> Result<Vec<CuentaDetectada>, String> {
    let v: serde_json::Value = serde_json::from_str(contenido)
        .map_err(|_| "El archivo JSON no tiene formato válido de Bitwarden.".to_string())?;
    if v.get("encrypted").and_then(|x| x.as_bool()) == Some(true) {
        return Err(
            "El archivo de Bitwarden está cifrado. Exporta un JSON sin cifrar o un CSV y bórralo al terminar."
                .into(),
        );
    }
    let items = v
        .get("items")
        .and_then(|x| x.as_array())
        .ok_or_else(|| "El JSON no contiene el campo 'items' de Bitwarden.".to_string())?;
    let mut salida = Vec::new();
    for item in items {
        // Tipo 1 = login en el esquema de exportación de Bitwarden.
        if item.get("type").and_then(|x| x.as_i64()) != Some(1) {
            continue;
        }
        let login = match item.get("login") {
            Some(l) => l,
            None => continue,
        };
        let usuario = login
            .get("username")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if usuario.is_empty() {
            continue;
        }
        let nombre = item
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let url = login
            .get("uris")
            .and_then(|x| x.as_array())
            .and_then(|arr| arr.iter().find_map(|u| u.get("uri").and_then(|s| s.as_str())))
            .unwrap_or("");
        let plat = detectar_plataforma(&nombre, url);
        salida.push(CuentaDetectada {
            plataforma: plat,
            nombre,
            usuario,
        });
    }
    Ok(ordenar_y_deduplicar(salida))
}

/// Parsea registros CSV (RFC 4180) soportando comas y saltos de línea dentro de comillas.
fn parsear_filas_csv(contenido: &str) -> Vec<Vec<String>> {
    let mut filas = Vec::new();
    let mut fila = Vec::new();
    let mut campo = String::new();
    let mut en_comillas = false;
    let mut chars = contenido.strip_prefix('\u{feff}').unwrap_or(contenido).chars().peekable();

    while let Some(ch) = chars.next() {
        if en_comillas {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    campo.push('"');
                } else {
                    en_comillas = false;
                }
            } else {
                campo.push(ch);
            }
        } else {
            match ch {
                '"' => en_comillas = true,
                ',' => {
                    fila.push(std::mem::take(&mut campo));
                }
                '\n' => {
                    fila.push(std::mem::take(&mut campo));
                    if !(fila.len() == 1 && fila[0].trim().is_empty()) {
                        filas.push(std::mem::take(&mut fila));
                    } else {
                        fila.clear();
                    }
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    fila.push(std::mem::take(&mut campo));
                    if !(fila.len() == 1 && fila[0].trim().is_empty()) {
                        filas.push(std::mem::take(&mut fila));
                    } else {
                        fila.clear();
                    }
                }
                _ => campo.push(ch),
            }
        }
    }
    if !campo.is_empty() || !fila.is_empty() {
        fila.push(campo);
        if !(fila.len() == 1 && fila[0].trim().is_empty()) {
            filas.push(fila);
        }
    }
    filas
}

/// Parsea una exportación CSV de Bitwarden descartando `login_password`, `login_totp`, `notes` y `fields`.
pub fn parsear_bitwarden_csv(contenido: &str) -> Result<Vec<CuentaDetectada>, String> {
    let filas = parsear_filas_csv(contenido);
    let Some(cabecera) = filas.first() else {
        return Err("El archivo CSV está vacío.".into());
    };
    let idx = |nombre: &str| {
        cabecera
            .iter()
            .position(|c| c.trim().eq_ignore_ascii_case(nombre))
    };
    let i_tipo = idx("type");
    let i_nombre = idx("name");
    let i_uri = idx("login_uri");
    let i_usr = idx("login_username");
    if i_usr.is_none() || (i_nombre.is_none() && i_uri.is_none()) {
        return Err("La cabecera CSV no corresponde a una exportación de Bitwarden.".into());
    }
    fn col(fila: &[String], i: Option<usize>) -> &str {
        i.and_then(|k| fila.get(k)).map(|s| s.trim()).unwrap_or("")
    }
    let mut salida = Vec::new();
    for fila in filas.iter().skip(1) {
        if let Some(it) = i_tipo {
            let t = fila.get(it).map(|s| s.trim()).unwrap_or("");
            if !t.is_empty() && !t.eq_ignore_ascii_case("login") {
                continue;
            }
        }
        let usuario = col(fila, i_usr);
        if usuario.is_empty() {
            continue;
        }
        let nombre = col(fila, i_nombre);
        let url = col(fila, i_uri);
        let plat = detectar_plataforma(nombre, url);
        salida.push(CuentaDetectada {
            plataforma: plat,
            nombre: nombre.to_string(),
            usuario: usuario.to_string(),
        });
    }
    Ok(ordenar_y_deduplicar(salida))
}

/// Lee un archivo regular (Kaspersky `.txt` o Bitwarden `.csv`/`.json`), rechaza symlinks y >10 MiB.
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
    let ext = ruta
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let trimmed = texto.trim_start_matches('\u{feff}').trim_start();
    let primera = trimmed.lines().next().unwrap_or("").to_ascii_lowercase();

    let lista = if ext == "json" || trimmed.starts_with('{') {
        parsear_bitwarden_json(&texto)?
    } else if ext == "csv" || (primera.contains("login_username") && primera.contains("login_uri")) {
        parsear_bitwarden_csv(&texto)?
    } else {
        parsear_txt(&texto)
    };
    // `texto` se libera aquí al salir de ámbito; las contraseñas nunca salen de esta función.
    if lista.is_empty() {
        return Err(
            "No se encontraron cuentas con formato de Kaspersky (.txt) ni Bitwarden (.csv/.json)."
                .into(),
        );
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

    #[test]
    fn parsea_bitwarden_json_y_descarta_secretos() {
        let bw = r#"{
            "encrypted": false,
            "items": [
                {
                    "type": 1,
                    "name": "Epic Principal",
                    "notes": "NOTA_SECRETA",
                    "login": {
                        "username": "epic@example.com",
                        "password": "BW_SECRET_PASSWORD_1",
                        "totp": "JBSWY3DPEHPK3PXP",
                        "uris": [{"uri": "https://www.epicgames.com/id/login"}]
                    }
                },
                {
                    "type": 2,
                    "name": "Nota segura",
                    "notes": "ignorar"
                },
                {
                    "type": 1,
                    "name": "Mi Steam",
                    "login": {
                        "username": "steam_user",
                        "password": "BW_SECRET_PASSWORD_2",
                        "uris": [{"uri": "https://store.steampowered.com"}]
                    }
                }
            ]
        }"#;
        let r = parsear_bitwarden_json(bw).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].plataforma, PlataformaDetectada::Epic);
        assert_eq!(r[0].usuario, "epic@example.com");
        assert_eq!(r[1].plataforma, PlataformaDetectada::Steam);
        assert_eq!(r[1].usuario, "steam_user");

        let cifrado = r#"{"encrypted": true, "items": []}"#;
        assert!(parsear_bitwarden_json(cifrado).is_err());
    }

    #[test]
    fn parsea_bitwarden_csv_con_comillas_y_multilinea() {
        let csv = "\u{feff}folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\
Games,0,login,\"Epic, Main\",\"linea 1\nlinea 2\",,0,https://epicgames.com,david@example.com,BW_CSV_PASS,123456\n\
Games,0,note,Secreta,algo,,0,,,,\n\
Games,0,login,Minecraft,, ,0,https://login.live.com,mc@example.com,OTRA_PASS,654321\n";
        let r = parsear_bitwarden_csv(csv).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].plataforma, PlataformaDetectada::Epic);
        assert_eq!(r[0].nombre, "Epic, Main");
        assert_eq!(r[0].usuario, "david@example.com");
        assert_eq!(r[1].plataforma, PlataformaDetectada::Minecraft);
        assert_eq!(r[1].usuario, "mc@example.com");
    }
}
