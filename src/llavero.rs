//! Llavero del sistema:
//! - Linux: Secret Service vía `oo7` / D-Bus directo (compatible con `secret-tool` / `keyring-rs`).
//! - Windows: cifrado local con DPAPI (`CryptProtectData` / `CryptUnprotectData`) en
//!   `%APPDATA%\jano\vault\<servicio>\<cuenta>.dpapi`, sin límite de 2560 bytes.
//!
//! Conserva los mismos nombres de servicio y esquemas (`titan-epic-cuentas`, `jano-heroic-cuentas`).
#[cfg(any(target_os = "linux", test))]
use std::collections::HashMap;

/// Entrada que usa el Epic Games Launcher de Linux para guardar su sesión.
pub const EPIC: [(&str, &str); 2] = [
    ("service", "com.epicgames.eglv2.prod"),
    ("username", "credentials"),
];
/// Servicio donde este programa guarda una copia por cuenta de Epic.
pub const MIO: &str = "titan-epic-cuentas";
/// Esquema Freedesktop que usa `keyring-rs` / el launcher oficial.
#[cfg(any(target_os = "linux", test))]
pub const XDG_SCHEMA_KEY: &str = "xdg:schema";
#[cfg(any(target_os = "linux", test))]
pub const XDG_SCHEMA_GENERIC: &str = "org.freedesktop.Secret.Generic";

/// Añade `xdg:schema = org.freedesktop.Secret.Generic` al escribir para mantener
/// compatibilidad exacta con `keyring-rs` y entradas creadas previamente.
#[cfg(any(target_os = "linux", test))]
pub fn atributos_con_esquema<'a>(atributos: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut v = atributos.to_vec();
    if !v.iter().any(|(k, _)| *k == XDG_SCHEMA_KEY) {
        v.push((XDG_SCHEMA_KEY, XDG_SCHEMA_GENERIC));
    }
    v
}

/// Extrae `username` ordenados y sin duplicados a partir de mapas de atributos.
#[cfg(any(target_os = "linux", test))]
pub fn usernames_de_atributos(items: &[HashMap<String, String>]) -> Vec<String> {
    let mut v: Vec<String> = items
        .iter()
        .filter_map(|m| m.get("username").map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Codifica un nombre de cuenta en hexadecimal minúsculas para evitar colisiones NTFS
/// (insensible a mayúsculas), nombres reservados (`CON`, `NUL`, etc.) y path traversal.
#[cfg(any(target_os = "windows", test))]
pub fn codificar_nombre_vault(nombre: &str) -> String {
    let mut out = String::with_capacity(nombre.len() * 2 + 6);
    for b in nombre.as_bytes() {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out.push_str(".dpapi");
    out
}

#[cfg(any(target_os = "windows", test))]
pub fn decodificar_nombre_vault(archivo: &str) -> Option<String> {
    let hex = archivo.strip_suffix(".dpapi")?;
    if hex.is_empty() || !hex.len().is_multiple_of(2) {
        return None;
    }
    let mut bytes = Vec::with_capacity(hex.len() / 2);
    for i in (0..hex.len()).step_by(2) {
        let b = u8::from_str_radix(&hex[i..i + 2], 16).ok()?;
        bytes.push(b);
    }
    String::from_utf8(bytes).ok()
}

#[cfg(target_os = "linux")]
mod dbus {
    use super::{atributos_con_esquema, usernames_de_atributos};
    use oo7::dbus::{Collection, Error, Service, ServiceError};
    use oo7::Secret;
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    /// Serializa operaciones D-Bus de `oo7` para evitar ráfagas de conexiones simultáneas
    /// contra `gnome-keyring-daemon` / `KWallet` desde varios hilos de fondo.
    fn candado_dbus() -> std::sync::MutexGuard<'static, ()> {
        static CANDADO: OnceLock<Mutex<()>> = OnceLock::new();
        CANDADO
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    fn es_error_transitorio(e: &Error) -> bool {
        matches!(e, Error::ZBus(_))
    }

    fn mapear_error(e: Error) -> String {
        match e {
            Error::Service(ServiceError::IsLocked(_)) | Error::Dismissed => {
                "El llavero del sistema está bloqueado. Desbloquéalo e inténtalo de nuevo.".into()
            }
            Error::NotFound(_) | Error::ZBus(_) => {
                "No hay un servicio de llavero disponible (Secret Service / GNOME Keyring / KWallet)."
                    .into()
            }
            otro => format!("Error del llavero del sistema: {otro:?}"),
        }
    }

    async fn abrir_coleccion() -> Result<Collection, Error> {
        let servicio = Service::new().await?;
        let coleccion = servicio.default_collection().await?;
        if coleccion.is_locked().await? {
            coleccion.unlock(None).await?;
        }
        Ok(coleccion)
    }

    fn con_reintento<T>(
        mut f: impl FnMut() -> Result<T, Error>,
    ) -> Result<T, String> {
        let _g = candado_dbus();
        match f() {
            Ok(v) => Ok(v),
            Err(e) if es_error_transitorio(&e) => f().map_err(mapear_error),
            Err(e) => Err(mapear_error(e)),
        }
    }

    pub fn leer(atributos: &[(&str, &str)]) -> Result<Option<String>, String> {
        con_reintento(|| {
            futures_lite::future::block_on(async {
                let col = abrir_coleccion().await?;
                let items = col.search_items(&atributos).await?;
                for item in items {
                    if item.is_locked().await? {
                        item.unlock(None).await?;
                    }
                    let secreto = item.secret().await?;
                    if let Ok(texto) = String::from_utf8(secreto.as_bytes().to_vec()) {
                        if !texto.is_empty() {
                            return Ok(Some(texto));
                        }
                    }
                }
                Ok(None)
            })
        })
    }

    pub fn escribir(
        etiqueta: &str,
        atributos: &[(&str, &str)],
        secreto: &str,
    ) -> Result<(), String> {
        let attrs = atributos_con_esquema(atributos);
        con_reintento(|| {
            futures_lite::future::block_on(async {
                let col = abrir_coleccion().await?;
                col.create_item(etiqueta, &attrs, Secret::text(secreto), true, None)
                    .await?;
                Ok(())
            })
        })
    }

    pub fn borrar(atributos: &[(&str, &str)]) -> Result<(), String> {
        con_reintento(|| {
            futures_lite::future::block_on(async {
                let col = abrir_coleccion().await?;
                let items = col.search_items(&atributos).await?;
                for item in items {
                    match item.delete(None).await {
                        Ok(()) | Err(Error::NotFound(_)) => {}
                        Err(e) => return Err(e),
                    }
                }
                Ok(())
            })
        })
    }

    pub fn guardadas_en(servicio: &str) -> Result<Vec<String>, String> {
        let attrs = [("service", servicio)];
        con_reintento(|| {
            futures_lite::future::block_on(async {
                let col = abrir_coleccion().await?;
                let items = col.search_items(&attrs).await?;
                let mut mapas: Vec<HashMap<String, String>> = Vec::with_capacity(items.len());
                for item in items {
                    if let Ok(m) = item.attributes().await {
                        mapas.push(m);
                    }
                }
                Ok(usernames_de_atributos(&mapas))
            })
        })
    }
}

#[cfg(target_os = "windows")]
mod dpapi {
    use super::{codificar_nombre_vault, decodificar_nombre_vault};
    use std::path::PathBuf;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn vault_dir(servicio: &str) -> PathBuf {
        let limpio: String = servicio
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            .collect();
        crate::ajustes::carpeta().join("vault").join(limpio)
    }

    fn extraer_par<'a>(atributos: &[(&'a str, &'a str)]) -> Result<(&'a str, &'a str), String> {
        let service = atributos
            .iter()
            .find(|(k, _)| *k == "service")
            .map(|(_, v)| *v)
            .ok_or("Falta el atributo 'service' para el almacén DPAPI.")?;
        let username = atributos
            .iter()
            .find(|(k, _)| *k == "username")
            .map(|(_, v)| *v)
            .ok_or("Falta el atributo 'username' para el almacén DPAPI.")?;
        Ok((service, username))
    }

    fn ruta_item(atributos: &[(&str, &str)]) -> Result<PathBuf, String> {
        let (service, username) = extraer_par(atributos)?;
        Ok(vault_dir(service).join(codificar_nombre_vault(username)))
    }

    fn protect(datos: &[u8]) -> Result<Vec<u8>, String> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: datos.len() as u32,
            pbData: datos.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        // SAFETY: `input` referencia `datos` durante la llamada; `output.pbData` se libera con `LocalFree`.
        let ok = unsafe {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return Err("DPAPI no pudo cifrar la sesión en Windows.".into());
        }
        let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
        let res = slice.to_vec();
        unsafe { LocalFree(output.pbData.cast()) };
        Ok(res)
    }

    fn unprotect(cifrado: &[u8]) -> Result<Vec<u8>, String> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: cifrado.len() as u32,
            pbData: cifrado.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        // SAFETY: `input` referencia `cifrado` durante la llamada; `output.pbData` se libera con `LocalFree`.
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return Err("DPAPI no pudo descifrar la sesión guardada en Windows.".into());
        }
        let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
        let res = slice.to_vec();
        unsafe { LocalFree(output.pbData.cast()) };
        Ok(res)
    }

    pub fn leer(atributos: &[(&str, &str)]) -> Result<Option<String>, String> {
        let ruta = ruta_item(atributos)?;
        if !ruta.is_file() {
            return Ok(None);
        }
        let cifrado = std::fs::read(&ruta).map_err(|e| e.to_string())?;
        let plano = unprotect(&cifrado)?;
        let texto = String::from_utf8(plano)
            .map_err(|_| "La sesión descifrada en Windows no es UTF-8 válido.".to_string())?;
        Ok((!texto.is_empty()).then_some(texto))
    }

    pub fn escribir(
        _etiqueta: &str,
        atributos: &[(&str, &str)],
        secreto: &str,
    ) -> Result<(), String> {
        let ruta = ruta_item(atributos)?;
        let cifrado = protect(secreto.as_bytes())?;
        crate::ajustes::escribir_atomico_privado(&ruta, &cifrado, true)
    }

    pub fn borrar(atributos: &[(&str, &str)]) -> Result<(), String> {
        let ruta = ruta_item(atributos)?;
        match std::fs::remove_file(&ruta) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn guardadas_en(servicio: &str) -> Result<Vec<String>, String> {
        let dir = vault_dir(servicio);
        let mut nombres = Vec::new();
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if let Some(n) = entry
                .file_name()
                .to_str()
                .and_then(decodificar_nombre_vault)
            {
                nombres.push(n);
            }
        }
        nombres.sort();
        nombres.dedup();
        Ok(nombres)
    }
}

#[cfg(target_os = "linux")]
pub fn leer_res(atributos: &[(&str, &str)]) -> Result<Option<String>, String> {
    dbus::leer(atributos)
}

#[cfg(target_os = "windows")]
pub fn leer_res(atributos: &[(&str, &str)]) -> Result<Option<String>, String> {
    dpapi::leer(atributos)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn leer_res(_atributos: &[(&str, &str)]) -> Result<Option<String>, String> {
    Ok(None)
}

pub fn leer(atributos: &[(&str, &str)]) -> Option<String> {
    leer_res(atributos).ok().flatten()
}

#[cfg(target_os = "linux")]
pub fn escribir(etiqueta: &str, atributos: &[(&str, &str)], secreto: &str) -> Result<(), String> {
    dbus::escribir(etiqueta, atributos, secreto)
}

#[cfg(target_os = "windows")]
pub fn escribir(etiqueta: &str, atributos: &[(&str, &str)], secreto: &str) -> Result<(), String> {
    dpapi::escribir(etiqueta, atributos, secreto)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn escribir(_etiqueta: &str, _atributos: &[(&str, &str)], _secreto: &str) -> Result<(), String> {
    Err("Llavero no disponible en este sistema operativo.".into())
}

#[cfg(target_os = "linux")]
pub fn borrar(atributos: &[(&str, &str)]) -> Result<(), String> {
    dbus::borrar(atributos)
}

#[cfg(target_os = "windows")]
pub fn borrar(atributos: &[(&str, &str)]) -> Result<(), String> {
    dpapi::borrar(atributos)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn borrar(_atributos: &[(&str, &str)]) -> Result<(), String> {
    Err("Llavero no disponible en este sistema operativo.".into())
}

#[cfg(target_os = "linux")]
pub fn guardadas_en_res(servicio: &str) -> Result<Vec<String>, String> {
    dbus::guardadas_en(servicio)
}

#[cfg(target_os = "windows")]
pub fn guardadas_en_res(servicio: &str) -> Result<Vec<String>, String> {
    dpapi::guardadas_en(servicio)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn guardadas_en_res(_servicio: &str) -> Result<Vec<String>, String> {
    Ok(Vec::new())
}

/// Nombres de las cuentas guardadas en un servicio concreto (solo lee atributos, nunca el secreto).
pub fn guardadas_en(servicio: &str) -> Vec<String> {
    guardadas_en_res(servicio).unwrap_or_default()
}

/// Nombres de las cuentas de Epic guardadas.
pub fn guardadas() -> Vec<String> {
    guardadas_en(MIO)
}

/// Parser legacy mantenido para compatibilidad de pruebas de formato de atributos.
#[cfg(test)]
pub fn nombres_de(salida: &str) -> Vec<String> {
    let mut v: Vec<String> = salida
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("attribute.username = ")
                .map(|s| s.trim().to_string())
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atributos_conservan_servicio_y_agregan_esquema_compatible() {
        let epic = atributos_con_esquema(&EPIC);
        assert!(epic.contains(&("service", "com.epicgames.eglv2.prod")));
        assert!(epic.contains(&("username", "credentials")));
        assert!(epic.contains(&(XDG_SCHEMA_KEY, XDG_SCHEMA_GENERIC)));

        let ya = [
            ("service", MIO),
            ("username", "Alice"),
            (XDG_SCHEMA_KEY, XDG_SCHEMA_GENERIC),
        ];
        let out = atributos_con_esquema(&ya);
        assert_eq!(out.iter().filter(|(k, _)| *k == XDG_SCHEMA_KEY).count(), 1);
    }

    #[test]
    fn usernames_ordena_y_deduplica_sin_vacios() {
        let mut a = HashMap::new();
        a.insert("username".into(), "Zelda".into());
        let mut b = HashMap::new();
        b.insert("username".into(), "Alice".into());
        let mut c = HashMap::new();
        c.insert("username".into(), "Alice".into());
        let mut d = HashMap::new();
        d.insert("username".into(), "   ".into());
        assert_eq!(usernames_de_atributos(&[a, b, c, d]), vec!["Alice", "Zelda"]);
    }

    #[test]
    fn codificacion_vault_dpapi_es_reversible_y_segura() {
        for nombre in ["Alice", "alice", "../escape", "Cuenta España 🎮", "CON"] {
            let f = codificar_nombre_vault(nombre);
            assert!(f.ends_with(".dpapi"));
            assert!(!f.contains('/') && !f.contains('\\'));
            assert_eq!(decodificar_nombre_vault(&f).as_deref(), Some(nombre));
        }
        assert_ne!(
            codificar_nombre_vault("Alice"),
            codificar_nombre_vault("alice")
        );
        assert!(decodificar_nombre_vault("invalido.dpapi").is_none());
    }
}
