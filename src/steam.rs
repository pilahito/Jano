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

#[cfg(not(windows))]
fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
}

#[cfg(windows)]
pub fn carpeta() -> Option<PathBuf> {
    let mut rutas = Vec::new();
    if let Some(p) = std::env::var_os("ProgramFiles(x86)") {
        rutas.push(PathBuf::from(p).join("Steam"));
    }
    if let Some(p) = std::env::var_os("ProgramFiles") {
        rutas.push(PathBuf::from(p).join("Steam"));
    }
    rutas.push(PathBuf::from("C:\\Steam"));
    rutas.into_iter().find(|p| p.join("config").exists())
}

#[cfg(not(windows))]
pub fn carpeta() -> Option<PathBuf> {
    let h = home();
    [h.join(".local/share/Steam"), h.join(".steam/steam"), h.join(".var/app/com.valvesoftware.Steam/data/Steam")]
        .into_iter().find(|p| p.join("config").exists())
}

#[cfg(not(windows))]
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
#[cfg(not(windows))]
pub fn activa() -> String {
    std::fs::read_to_string(registro()).ok()
        .map(|t| vdf::leer(&t))
        .and_then(|r| r.ruta(&["Registry", "HKCU", "Software", "Valve", "Steam"]).and_then(|n| n.texto("AutoLoginUser")).map(String::from))
        .unwrap_or_default()
}

#[cfg(windows)]
pub fn activa() -> String {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(o) = Command::new("reg")
        .args(["query", "HKCU\\Software\\Valve\\Steam", "/v", "AutoLoginUser"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return String::new();
    };
    if !o.status.success() {
        return String::new();
    }
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .find_map(|l| {
            let idx = l.find("REG_SZ")?;
            Some(l[idx + 6..].trim().to_string())
        })
        .unwrap_or_default()
}

pub fn avatar(id: &str) -> Option<PathBuf> {
    let p = carpeta()?.join(format!("config/avatarcache/{id}.png"));
    p.exists().then_some(p)
}

pub fn abierto() -> bool {
    crate::procesos::steam_abierto()
}

/// Hay un juego de Steam en marcha (Steam lo lanza con "reaper SteamLaunch").
pub fn juego_abierto() -> bool {
    crate::procesos::steam_juego_abierto()
}

fn cerrar() -> Result<(), String> {
    if !abierto() { return Ok(()); }
    #[cfg(windows)]
    if let Some(exe) = carpeta().map(|c| c.join("steam.exe")).filter(|p| p.exists()) {
        let _ = Command::new(exe).arg("-shutdown").stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
    #[cfg(not(windows))]
    let _ = Command::new("steam").arg("-shutdown").stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let inicio = Instant::now();
    while abierto() && inicio.elapsed() < Duration::from_secs(20) { std::thread::sleep(Duration::from_millis(400)); }
    if abierto() {
        let _ = crate::procesos::pedir_cierre_steam();
        std::thread::sleep(Duration::from_secs(3));
    }
    if abierto() { Err(t("No he podido cerrar Steam. Ciérralo a mano y vuelve a intentarlo.")) } else { Ok(()) }
}

fn abrir() {
    #[cfg(windows)]
    {
        if let Some(exe) = carpeta().map(|c| c.join("steam.exe")).filter(|p| p.exists()) {
            let _ = Command::new(exe).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        }
    }
    #[cfg(not(windows))]
    let _ = Command::new("setsid").args(["-f", "steam"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// Copia de seguridad única de cada archivo antes de tocarlo por primera vez.
fn copia(p: &PathBuf) {
    let b = p.with_extension("vdf.bak-jano");
    if !b.exists() { let _ = std::fs::copy(p, b); }
}

#[cfg(not(windows))]
fn poner_autologin(cuenta: &str) -> Result<(), String> {
    let p = registro();
    let t = std::fs::read_to_string(&p).map_err(|e| format!("registry.vdf: {e}"))?;
    copia(&p);
    let mut r = vdf::leer(&t);
    let n = r.ruta_mut(&["Registry", "HKCU", "Software", "Valve", "Steam"]).ok_or("registry.vdf")?;
    n.poner("AutoLoginUser", cuenta);
    n.poner("RememberPassword", "1");
    crate::ajustes::escribir_atomico(&p, vdf::escribir(&r).as_bytes()).map_err(|e| format!("registry.vdf: {e}"))
}

#[cfg(windows)]
fn poner_autologin(cuenta: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let s1 = Command::new("reg")
        .args(["add", "HKCU\\Software\\Valve\\Steam", "/v", "AutoLoginUser", "/t", "REG_SZ", "/d", cuenta, "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("reg.exe: {e}"))?;
    let s2 = Command::new("reg")
        .args(["add", "HKCU\\Software\\Valve\\Steam", "/v", "RememberPassword", "/t", "REG_DWORD", "/d", "1", "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("reg.exe: {e}"))?;
    if s1.success() && s2.success() { Ok(()) } else { Err("No se pudo actualizar el registro de Steam.".into()) }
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
    crate::ajustes::escribir_atomico(&p, vdf::escribir(&r).as_bytes()).map_err(|e| format!("loginusers.vdf: {e}"))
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
    crate::ajustes::escribir_atomico(&p, vdf::escribir(&r).as_bytes())
}
