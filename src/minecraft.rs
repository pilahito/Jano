//! Cambio de cuenta de Minecraft en Prism Launcher (y MultiMC, mismo formato).
//! Prism guarda las cuentas de Microsoft en accounts.json y marca una con "active": true.
//! Para cambiar basta con cerrar Prism, mover esa marca y volver a abrirlo.
//! Esta app nunca lee ni muestra los tokens: solo el nombre del perfil y la marca "active".
use crate::i18n::{t, tf};
use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct CuentaMc {
    /// UUID del perfil de Minecraft (o posición si no tiene perfil).
    pub id: String,
    pub nombre: String,
    pub activa: bool,
    /// "MSA" (Microsoft) u "Offline".
    pub tipo: String,
}

#[cfg(not(windows))]
fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
}

/// accounts.json del launcher instalado (Prism normal, Prism Flatpak o MultiMC).
pub fn archivo() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("JANO_MINECRAFT_ACCOUNTS").map(PathBuf::from) {
        if p.is_absolute() && p.is_file() { return Some(p); }
    }
    let custom = crate::ajustes::cargar().multimc_ruta;
    if !custom.trim().is_empty() {
        let p = PathBuf::from(custom.trim());
        if p.is_absolute() && p.is_file() { return Some(p); }
    }
    #[cfg(windows)]
    {
        let mut candidatos = Vec::new();
        if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
            candidatos.push(appdata.join("PrismLauncher\\accounts.json"));
            candidatos.push(appdata.join("MultiMC\\accounts.json"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            candidatos.push(local.join("Programs\\PrismLauncher\\accounts.json"));
        }
        candidatos.into_iter().find(|p| p.is_file())
    }
    #[cfg(not(windows))]
    {
        let h = home();
        let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from)
            .filter(|p| p.is_absolute()).unwrap_or_else(|| h.join(".local/share"));
        [
            data.join("PrismLauncher/accounts.json"),
            h.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/accounts.json"),
            data.join("multimc/accounts.json"),
            data.join("MultiMC/accounts.json"),
            h.join("MultiMC/accounts.json"),
        ]
        .into_iter()
        .find(|p| p.is_file())
    }
}

pub fn instalado() -> bool {
    archivo().is_some() || cmd_launcher().is_some()
}

#[cfg(windows)]
fn cmd_launcher() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PATH") {
        for c in ["prismlauncher.exe", "multimc.exe"] {
            if let Some(hit) = std::env::split_paths(&path)
                .map(|d| d.join(c))
                .find(|p| p.is_file())
            {
                return Some(hit);
            }
        }
    }
    let mut extras = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        extras.push(local.join("Programs\\PrismLauncher\\prismlauncher.exe"));
    }
    if let Some(pf) = std::env::var_os("ProgramFiles").map(PathBuf::from) {
        extras.push(pf.join("PrismLauncher\\prismlauncher.exe"));
    }
    extras.into_iter().find(|p| p.is_file())
}

#[cfg(not(windows))]
fn cmd_launcher() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    ["prismlauncher", "multimc"]
        .into_iter()
        .find(|c| std::env::split_paths(&path).any(|d| d.join(c).is_file()))
        .map(PathBuf::from)
}

/// Extrae las cuentas de un accounts.json (sin tocar tokens).
pub fn leer(texto: &str) -> Vec<CuentaMc> {
    let v: Value = serde_json::from_str(texto).unwrap_or_default();
    let Some(lista) = v.get("accounts").and_then(Value::as_array) else { return Vec::new() };
    lista.iter().enumerate().map(|(i, a)| {
        let p = &a["profile"];
        CuentaMc {
            id: p["id"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| format!("pos{i}")),
            nombre: p["name"].as_str().unwrap_or("").to_string(),
            activa: a["active"].as_bool().unwrap_or(false),
            tipo: a["type"].as_str().unwrap_or("").to_string(),
        }
    }).collect()
}

/// Devuelve el JSON con solo la cuenta `id` marcada como activa. El resto queda igual.
pub fn marcar_activa(texto: &str, id: &str) -> Result<String, String> {
    let mut v: Value = serde_json::from_str(texto).map_err(|e| format!("accounts.json: {e}"))?;
    let lista = v.get_mut("accounts").and_then(Value::as_array_mut).ok_or("accounts.json")?;
    let mut encontrada = false;
    for (i, a) in lista.iter_mut().enumerate() {
        let aid = a["profile"]["id"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| format!("pos{i}"));
        let es = aid == id;
        encontrada |= es;
        if let Some(o) = a.as_object_mut() {
            if es { o.insert("active".into(), Value::Bool(true)); } else { o.remove("active"); }
        }
    }
    if !encontrada { return Err(tf("No existe la cuenta «{}».", &[id])); }
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}

/// Quita una cuenta del JSON (como «Quitar» en Prism).
pub fn quitar(texto: &str, id: &str) -> Result<String, String> {
    let mut v: Value = serde_json::from_str(texto).map_err(|e| format!("accounts.json: {e}"))?;
    let lista = v.get_mut("accounts").and_then(Value::as_array_mut).ok_or("accounts.json")?;
    let mut i = 0;
    lista.retain(|a| {
        let aid = a["profile"]["id"].as_str().filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| format!("pos{i}"));
        i += 1;
        aid != id
    });
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}

pub fn cuentas() -> Vec<CuentaMc> {
    archivo().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| leer(&t)).unwrap_or_default()
}

pub fn abierto() -> bool {
    crate::procesos::minecraft_abierto()
}

/// Hay una partida de Minecraft en marcha (el juego corre en Java con su clase principal).
pub fn juego_abierto() -> bool {
    crate::procesos::minecraft_juego_abierto()
}

fn cerrar() -> Result<(), String> {
    if !abierto() { return Ok(()); }
    let _ = crate::procesos::pedir_cierre_minecraft();
    let inicio = Instant::now();
    while abierto() && inicio.elapsed() < Duration::from_secs(15) { std::thread::sleep(Duration::from_millis(300)); }
    if abierto() { Err(t("No he podido cerrar el launcher de Minecraft. Ciérralo a mano y vuelve a intentarlo.")) } else { Ok(()) }
}

pub fn abrir() {
    if let Some(c) = cmd_launcher() {
        #[cfg(windows)]
        let _ = Command::new(c).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        #[cfg(not(windows))]
        let _ = Command::new("setsid").args(["-f"]).arg(c).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}

/// Escribe accounts.json de forma segura: copia única la primera vez y reemplazo atómico.
fn escribir(nuevo: &str) -> Result<(), String> {
    let p = archivo().ok_or("accounts.json")?;
    let copia = p.with_extension("json.bak-jano");
    if !copia.exists() { let _ = std::fs::copy(&p, &copia); }
    crate::ajustes::escribir_atomico(&p, nuevo.as_bytes())
}

pub fn cambiar(c: &CuentaMc) -> Result<String, String> {
    if juego_abierto() { return Err(t("Cierra Minecraft antes de cambiar de cuenta.")); }
    cerrar()?;
    let p = archivo().ok_or("accounts.json")?;
    let texto = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
    escribir(&marcar_activa(&texto, &c.id)?)?;
    abrir();
    Ok(tf("Cuenta cambiada a «{}». Abriendo el launcher de Minecraft…", &[&c.nombre]))
}

/// Abre el launcher para que la persona añada la cuenta allí (Cuentas → Añadir Microsoft).
pub fn nueva() -> Result<(), String> {
    if cmd_launcher().is_none() { return Err(t("No encuentro Prism Launcher ni MultiMC.")); }
    abrir();
    Ok(())
}

/// Espera a que aparezca una cuenta nueva en accounts.json.
pub fn esperar_nueva(antes: &[String], cancelar: &std::sync::atomic::AtomicBool) -> Result<CuentaMc, String> {
    let inicio = Instant::now();
    while inicio.elapsed() < Duration::from_secs(15 * 60) {
        if cancelar.load(std::sync::atomic::Ordering::Relaxed) { return Err(t("Inicio de sesión cancelado.")); }
        if let Some(c) = cuentas().into_iter().find(|c| !antes.contains(&c.id) && !c.nombre.is_empty()) { return Ok(c); }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err(t("Pasaron 15 minutos sin iniciar sesión. Vuelve a intentarlo."))
}

/// Quita la cuenta del launcher (con el launcher cerrado).
pub fn olvidar(id: &str) -> Result<(), String> {
    if juego_abierto() { return Err(t("Cierra Minecraft antes de cambiar de cuenta.")); }
    cerrar()?;
    let p = archivo().ok_or("accounts.json")?;
    let texto = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
    escribir(&quitar(&texto, id)?)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const EJEMPLO: &str = r#"{"formatVersion":3,"accounts":[
        {"type":"MSA","active":true,"msa":{"token":"NO"},"profile":{"id":"aaa","name":"DavidPilahito7"}},
        {"type":"MSA","msa":{"token":"NO"},"profile":{"id":"bbb","name":"Segunda"}}]}"#;

    #[test]
    fn lee_sin_tokens() {
        let c = leer(EJEMPLO);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].nombre, "DavidPilahito7");
        assert!(c[0].activa && !c[1].activa);
        assert!(leer("basura").is_empty());
    }

    #[test]
    fn mueve_la_marca_y_conserva_el_resto() {
        let n = marcar_activa(EJEMPLO, "bbb").unwrap();
        let c = leer(&n);
        assert!(!c[0].activa && c[1].activa);
        assert!(n.contains("\"token\": \"NO\""), "los datos de la cuenta no se tocan");
        assert!(marcar_activa(EJEMPLO, "zzz").is_err());
    }

    #[test]
    fn quita_una_cuenta() {
        let c = leer(&quitar(EJEMPLO, "aaa").unwrap());
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].nombre, "Segunda");
    }
}
