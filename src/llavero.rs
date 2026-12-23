//! Llavero del sistema (secret service en Linux a través de `secret-tool`).
//! Las sesiones de Epic se guardan cifradas en el propio llavero, nunca en archivos.
//! Los secretos pasan por la entrada estándar de secret-tool y nunca se imprimen.
#[cfg(unix)]
use std::io::Write;
#[cfg(unix)]
use std::process::{Command, Stdio};

/// Entrada que usa el Epic Games Launcher de Linux para guardar su sesión.
pub const EPIC: [(&str, &str); 2] = [("service", "com.epicgames.eglv2.prod"), ("username", "credentials")];
/// Servicio donde este programa guarda una copia por cuenta.
pub const MIO: &str = "titan-epic-cuentas";

#[cfg(unix)]
pub fn leer(atributos: &[(&str, &str)]) -> Option<String> {
    let mut c = Command::new("secret-tool");
    c.arg("lookup");
    for (k, v) in atributos {
        c.args([k, v]);
    }
    let o = c.stderr(Stdio::null()).output().ok()?;
    let s = String::from_utf8(o.stdout).ok()?;
    (o.status.success() && !s.is_empty()).then_some(s)
}

#[cfg(not(unix))]
pub fn leer(_atributos: &[(&str, &str)]) -> Option<String> {
    None
}

#[cfg(unix)]
pub fn escribir(etiqueta: &str, atributos: &[(&str, &str)], secreto: &str) -> Result<(), String> {
    let mut c = Command::new("secret-tool");
    c.args(["store", &format!("--label={etiqueta}")]);
    for (k, v) in atributos {
        c.args([k, v]);
    }
    // Mismo esquema que usa el launcher (keyring-rs), para que lo reconozca.
    c.args(["xdg:schema", "org.freedesktop.Secret.Generic"]);
    let mut p = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    p.stdin.take().ok_or("sin entrada")?.write_all(secreto.as_bytes()).map_err(|e| e.to_string())?;
    let o = p.wait_with_output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(format!("El llavero no guardó la cuenta: {}", String::from_utf8_lossy(&o.stderr).trim())) }
}

#[cfg(not(unix))]
pub fn escribir(_etiqueta: &str, _atributos: &[(&str, &str)], _secreto: &str) -> Result<(), String> {
    Err("El cambio de sesión de Epic Games en Windows aún no está soportado; Steam, Minecraft y la importación sí funcionan.".into())
}

#[cfg(unix)]
pub fn borrar(atributos: &[(&str, &str)]) -> Result<(), String> {
    let mut c = Command::new("secret-tool");
    c.arg("clear");
    for (k, v) in atributos {
        c.args([k, v]);
    }
    let s = c.status().map_err(|e| e.to_string())?;
    if s.success() { Ok(()) } else { Err("No se pudo borrar la entrada del llavero".into()) }
}

#[cfg(not(unix))]
pub fn borrar(_atributos: &[(&str, &str)]) -> Result<(), String> {
    Err("El cambio de sesión de Epic Games en Windows aún no está soportado.".into())
}

/// Nombres de las cuentas guardadas (lee solo los atributos de `secret-tool search`).
#[cfg(unix)]
pub fn guardadas() -> Vec<String> {
    // secret-tool escribe la etiqueta y el secreto por stdout, pero los atributos por stderr:
    // hay que leer las dos salidas (el secreto se ignora en nombres_de).
    let o = Command::new("secret-tool").args(["search", "--all", "service", MIO]).output();
    let texto = o
        .map(|o| format!("{}\n{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
        .unwrap_or_default();
    nombres_de(&texto)
}

#[cfg(not(unix))]
pub fn guardadas() -> Vec<String> {
    Vec::new()
}

/// Extrae los `attribute.username` de la salida de `secret-tool search` (ignora la línea del secreto).
pub fn nombres_de(salida: &str) -> Vec<String> {
    let mut v: Vec<String> = salida
        .lines()
        .filter_map(|l| l.trim().strip_prefix("attribute.username = ").map(|s| s.trim().to_string()))
        .collect();
    v.sort();
    v.dedup();
    v
}
