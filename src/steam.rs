//! Cambio de cuenta de Steam sin escribir la contraseña (como TcNo Account Switcher).
//! Steam ya guarda las cuentas con "recordar contraseña" en config/loginusers.vdf; para cambiar
//! basta con cerrar Steam, marcar la cuenta en registry.vdf (AutoLoginUser) y volver a abrirlo.
//! Esta app no guarda ni ve ninguna contraseña ni token de Steam.
use crate::i18n::{t, tf};
use crate::vdf::{self, Nodo};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct CuentaSteam {
    pub id: String,
    pub cuenta: String,
    pub persona: String,
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
}

pub fn carpeta() -> Option<PathBuf> {
    let h = home();
    [h.join(".local/share/Steam"), h.join(".steam/steam"), h.join(".var/app/com.valvesoftware.Steam/data/Steam")]
        .into_iter().find(|p| p.join("config").exists())
}

fn registro() -> PathBuf {
    let h = home();
    let flatpak = h.join(".var/app/com.valvesoftware.Steam/.steam/registry.vdf");
    if !h.join(".steam/registry.vdf").exists() && flatpak.exists() { flatpak } else { h.join(".steam/registry.vdf") }
}

fn loginusers() -> Option<PathBuf> {
    carpeta().map(|c| c.join("config/loginusers.vdf"))
}

pub fn instalado() -> bool {
    carpeta().is_some()
}

pub fn cuentas() -> Vec<CuentaSteam> {
    let Some(t) = loginusers().and_then(|p| std::fs::read_to_string(p).ok()) else { return Vec::new() };
    let r = vdf::leer(&t);
    let Some(users) = r.hijo("users").and_then(Nodo::obj) else { return Vec::new() };
    users.iter().map(|(id, n)| CuentaSteam {
        id: id.clone(),
        cuenta: n.texto("AccountName").unwrap_or("").to_string(),
        persona: n.texto("PersonaName").unwrap_or("").to_string(),
    }).filter(|c| !c.cuenta.is_empty()).collect()
}

/// Nombre de cuenta con el que Steam entra solo al abrirse.
pub fn activa() -> String {
    std::fs::read_to_string(registro()).ok()
        .map(|t| vdf::leer(&t))
        .and_then(|r| r.ruta(&["Registry", "HKCU", "Software", "Valve", "Steam"]).and_then(|n| n.texto("AutoLoginUser")).map(String::from))
        .unwrap_or_default()
}

pub fn avatar(id: &str) -> Option<PathBuf> {
    let p = carpeta()?.join(format!("config/avatarcache/{id}.png"));
    p.exists().then_some(p)
}

fn pgrep(args: &[&str]) -> bool {
    Command::new("pgrep").args(args).stdout(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

pub fn abierto() -> bool {
    pgrep(&["-x", "steam"]) || pgrep(&["-x", "steamwebhelper"])
}

/// Hay un juego de Steam en marcha (Steam lo lanza con "reaper SteamLaunch").
pub fn juego_abierto() -> bool {
    pgrep(&["-f", "SteamLaunch AppId="])
}

fn cerrar() -> Result<(), String> {
    if !abierto() { return Ok(()); }
    let _ = Command::new("steam").arg("-shutdown").stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let inicio = Instant::now();
    while abierto() && inicio.elapsed() < Duration::from_secs(20) { std::thread::sleep(Duration::from_millis(400)); }
    if abierto() {
        let _ = Command::new("pkill").args(["-TERM", "-x", "steam"]).status();
        std::thread::sleep(Duration::from_secs(3));
    }
    if abierto() { Err(t("No he podido cerrar Steam. Ciérralo a mano y vuelve a intentarlo.")) } else { Ok(()) }
}

fn abrir() {
    let _ = Command::new("setsid").args(["-f", "steam"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// Copia de seguridad única de cada archivo antes de tocarlo por primera vez.
fn copia(p: &PathBuf) {
    let b = p.with_extension("vdf.bak-jano");
    if !b.exists() { let _ = std::fs::copy(p, b); }
}

fn poner_autologin(cuenta: &str) -> Result<(), String> {
    let p = registro();
    let t = std::fs::read_to_string(&p).map_err(|e| format!("registry.vdf: {e}"))?;
    copia(&p);
    let mut r = vdf::leer(&t);
    let n = r.ruta_mut(&["Registry", "HKCU", "Software", "Valve", "Steam"]).ok_or("registry.vdf")?;
    n.poner("AutoLoginUser", cuenta);
    n.poner("RememberPassword", "1");
    std::fs::write(&p, vdf::escribir(&r)).map_err(|e| format!("registry.vdf: {e}"))
}

fn marcar_reciente(id: &str) -> Result<(), String> {
    let p = loginusers().ok_or("loginusers.vdf")?;
    let t = std::fs::read_to_string(&p).map_err(|e| format!("loginusers.vdf: {e}"))?;
    copia(&p);
    let mut r = vdf::leer(&t);
    if let Some(users) = r.hijo_mut("users").and_then(Nodo::obj_mut) {
        for (uid, n) in users.iter_mut() {
            let es = uid == id;
            n.poner("MostRecent", if es { "1" } else { "0" });
            if es {
                n.poner("RememberPassword", "1");
                n.poner("AllowAutoLogin", "1");
                n.poner("WantsOfflineMode", "0");
            }
        }
    }
    std::fs::write(&p, vdf::escribir(&r)).map_err(|e| format!("loginusers.vdf: {e}"))
}

pub fn cambiar(c: &CuentaSteam) -> Result<String, String> {
    if juego_abierto() { return Err(t("Cierra el juego de Steam antes de cambiar de cuenta.")); }
    cerrar()?;
    marcar_reciente(&c.id)?;
    poner_autologin(&c.cuenta)?;
    abrir();
    Ok(tf("Cuenta cambiada a «{}». Abriendo Steam…", &[&c.persona]))
}

/// Abre Steam en la pantalla de inicio de sesión (sin olvidar las cuentas guardadas).
pub fn nueva() -> Result<(), String> {
    if juego_abierto() { return Err(t("Cierra el juego de Steam antes de cambiar de cuenta.")); }
    cerrar()?;
    poner_autologin("")?;
    abrir();
    Ok(())
}

/// Espera a que aparezca una cuenta nueva en loginusers.vdf (la persona marca "recordarme" al entrar).
pub fn esperar_nueva(antes: &[String], cancelar: &std::sync::atomic::AtomicBool) -> Result<CuentaSteam, String> {
    let inicio = Instant::now();
    while inicio.elapsed() < Duration::from_secs(15 * 60) {
        if cancelar.load(std::sync::atomic::Ordering::Relaxed) { return Err(t("Inicio de sesión cancelado.")); }
        if let Some(c) = cuentas().into_iter().find(|c| !antes.contains(&c.id)) { return Ok(c); }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err(t("Pasaron 15 minutos sin iniciar sesión. Vuelve a intentarlo."))
}

/// Quita la cuenta de la lista de Steam (lo mismo que "olvidar" en Steam). Cierra Steam si está abierto.
pub fn olvidar(id: &str) -> Result<(), String> {
    cerrar()?;
    let p = loginusers().ok_or("loginusers.vdf")?;
    let txt = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
    copia(&p);
    let mut r = vdf::leer(&txt);
    if let Some(users) = r.hijo_mut("users").and_then(Nodo::obj_mut) { users.retain(|(uid, _)| uid != id); }
    std::fs::write(&p, vdf::escribir(&r)).map_err(|e| e.to_string())
}
