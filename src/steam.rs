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

#[cfg(any(target_os = "windows", test))]
pub fn detectar_carpeta_windows_en(
    reg_steam_path: Option<&std::path::Path>,
    pf86: Option<&std::path::Path>,
    pf: Option<&std::path::Path>,
) -> Option<PathBuf> {
    let mut rutas = Vec::new();
    if let Some(p) = reg_steam_path {
        #[cfg(target_os = "windows")]
        let normalizado = PathBuf::from(p.to_string_lossy().replace('/', "\\"));
        #[cfg(not(target_os = "windows"))]
        let normalizado = p.to_path_buf();
        rutas.push(normalizado);
    }
    if let Some(p) = pf86 {
        rutas.push(p.join("Steam"));
    }
    if let Some(p) = pf {
        rutas.push(p.join("Steam"));
    }
    rutas.push(PathBuf::from(r"C:\Steam"));
    rutas
        .iter()
        .find(|p| p.join("config/loginusers.vdf").is_file())
        .or_else(|| rutas.iter().find(|p| p.join("config").is_dir()))
        .cloned()
}

#[cfg(target_os = "windows")]
pub fn carpeta() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
    let reg = crate::win::reg_read_string(
        HKEY_CURRENT_USER,
        r"Software\Valve\Steam",
        "SteamPath",
    )
    .map(PathBuf::from);
    let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from);
    detectar_carpeta_windows_en(reg.as_deref(), pf86.as_deref(), pf.as_deref())
}

#[cfg(not(windows))]
pub fn detectar_carpeta_en(xdg_data_home: Option<&std::path::Path>, home: &std::path::Path) -> Option<PathBuf> {
    let mut candidatos = Vec::new();
    if let Some(data) = xdg_data_home.filter(|p| !p.as_os_str().is_empty() && p.is_absolute()) {
        candidatos.push(data.join("Steam"));
    }
    candidatos.push(home.join(".local/share/Steam"));
    candidatos.push(home.join(".steam/steam"));
    // Flatpak: prioritario `.local/share/Steam` y fallback `data/Steam`.
    candidatos.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
    candidatos.push(home.join(".var/app/com.valvesoftware.Steam/data/Steam"));

    candidatos
        .iter()
        .find(|p| p.join("config/loginusers.vdf").is_file())
        .or_else(|| candidatos.iter().find(|p| p.join("config").is_dir()))
        .cloned()
}

#[cfg(not(windows))]
pub fn carpeta() -> Option<PathBuf> {
    let h = home();
    let xdg = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    detectar_carpeta_en(xdg.as_deref(), &h)
}

#[cfg(not(windows))]
fn registro() -> PathBuf {
    let h = home();
    let nativo = h.join(".steam/registry.vdf");
    let flatpak = h.join(".var/app/com.valvesoftware.Steam/.steam/registry.vdf");
    if !nativo.exists() && flatpak.exists() { flatpak } else { nativo }
}

fn loginusers() -> Option<PathBuf> {
    carpeta().map(|c| c.join("config/loginusers.vdf"))
}

pub fn instalado() -> bool {
    carpeta().is_some()
}

pub fn leer_cuentas_vdf(texto: &str) -> Vec<CuentaSteam> {
    let r = vdf::leer(texto);
    let Some(users) = r.hijo("users").and_then(Nodo::obj) else { return Vec::new() };
    users.iter().map(|(id, n)| CuentaSteam {
        id: id.clone(),
        cuenta: n.texto("AccountName").unwrap_or("").to_string(),
        persona: n.texto("PersonaName").unwrap_or("").to_string(),
    }).filter(|c| !c.cuenta.is_empty()).collect()
}

pub fn cuentas() -> Vec<CuentaSteam> {
    let Some(t) = loginusers().and_then(|p| std::fs::read_to_string(p).ok()) else { return Vec::new() };
    leer_cuentas_vdf(&t)
}

/// Nombre de cuenta con el que Steam entra solo al abrirse.
#[cfg(not(windows))]
pub fn activa() -> String {
    std::fs::read_to_string(registro()).ok()
        .map(|t| vdf::leer(&t))
        .and_then(|r| r.ruta(&["Registry", "HKCU", "Software", "Valve", "Steam"]).and_then(|n| n.texto("AutoLoginUser")).map(String::from))
        .unwrap_or_default()
}

#[cfg(target_os = "windows")]
pub fn activa() -> String {
    use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
    crate::win::reg_read_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "AutoLoginUser")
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
        if let Ok(mut child) = Command::new(exe).arg("-shutdown").stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            std::thread::spawn(move || { let _ = child.wait(); });
        }
    }
    #[cfg(not(windows))]
    {
        let es_flatpak = carpeta()
            .is_some_and(|p| p.to_string_lossy().contains("com.valvesoftware.Steam"));
        let mut cmd = if es_flatpak {
            let mut c = Command::new("flatpak");
            c.args(["run", "com.valvesoftware.Steam", "-shutdown"]);
            c
        } else {
            let mut c = Command::new("steam");
            c.arg("-shutdown");
            c
        };
        if let Ok(mut child) = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            std::thread::spawn(move || { let _ = child.wait(); });
        }
    }
    let inicio = Instant::now();
    while abierto() && inicio.elapsed() < Duration::from_secs(20) { std::thread::sleep(Duration::from_millis(300)); }
    if abierto() {
        let _ = crate::procesos::pedir_cierre_steam();
        let limite = Instant::now() + Duration::from_secs(5);
        while abierto() && Instant::now() < limite {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    if abierto() { Err(t("No he podido cerrar Steam. Ciérralo a mano y vuelve a intentarlo.")) } else { Ok(()) }
}

#[cfg(target_os = "windows")]
fn abrir() {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS};
    if let Some(exe) = carpeta().map(|c| c.join("steam.exe")).filter(|p| p.exists()) {
        let _ = Command::new(exe)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .spawn();
    }
}

#[cfg(not(windows))]
fn abrir() {
    let es_flatpak = carpeta()
        .is_some_and(|p| p.to_string_lossy().contains("com.valvesoftware.Steam"));
    let mut cmd = if es_flatpak {
        let mut c = Command::new("flatpak");
        c.args(["run", "com.valvesoftware.Steam"]);
        c
    } else {
        Command::new("steam")
    };
    #[cfg(target_os = "linux")]
    let _ = crate::procesos::lanzar_desacoplado_linux(&mut cmd);
    #[cfg(not(target_os = "linux"))]
    let _ = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// Escritura atómica con respaldo `.bak` del último estado válido.
fn guardar_vdf(p: &std::path::Path, contenido: &str) -> Result<(), String> {
    crate::ajustes::escribir_atomico_con_backup(p, contenido.as_bytes(), true)
}

#[cfg(not(windows))]
fn poner_autologin(cuenta: &str) -> Result<(), String> {
    let p = registro();
    let t = std::fs::read_to_string(&p).map_err(|e| format!("registry.vdf: {e}"))?;
    let mut r = vdf::leer(&t);
    let n = r.ruta_mut(&["Registry", "HKCU", "Software", "Valve", "Steam"]).ok_or("registry.vdf")?;
    n.poner("AutoLoginUser", cuenta);
    n.poner("RememberPassword", "1");
    guardar_vdf(&p, &vdf::escribir(&r)).map_err(|e| format!("registry.vdf: {e}"))
}

#[cfg(target_os = "windows")]
fn poner_autologin(cuenta: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
    crate::win::reg_write_string(
        HKEY_CURRENT_USER,
        r"Software\Valve\Steam",
        "AutoLoginUser",
        cuenta,
    )?;
    crate::win::reg_write_dword(
        HKEY_CURRENT_USER,
        r"Software\Valve\Steam",
        "RememberPassword",
        1,
    )
}

pub fn actualizar_reciente_vdf(texto: &str, id: &str) -> Result<String, String> {
    let mut r = vdf::leer(texto);
    let users = r.hijo_mut("users").and_then(Nodo::obj_mut).ok_or("loginusers.vdf")?;
    let mut encontrada = false;
    for (uid, n) in users.iter_mut() {
        let es = uid == id;
        encontrada |= es;
        n.poner("MostRecent", if es { "1" } else { "0" });
        if es {
            n.poner("RememberPassword", "1");
            n.poner("AllowAutoLogin", "1");
            n.poner("WantsOfflineMode", "0");
        }
    }
    if !encontrada {
        return Err(tf("No existe la cuenta «{}».", &[id]));
    }
    Ok(vdf::escribir(&r))
}

fn marcar_reciente(id: &str) -> Result<(), String> {
    let p = loginusers().ok_or("loginusers.vdf")?;
    let t = std::fs::read_to_string(&p).map_err(|e| format!("loginusers.vdf: {e}"))?;
    let nuevo = actualizar_reciente_vdf(&t, id)?;
    guardar_vdf(&p, &nuevo).map_err(|e| format!("loginusers.vdf: {e}"))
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
        if crate::procesos::dormir_cancelable(Duration::from_secs(2), cancelar) {
            return Err(t("Inicio de sesión cancelado."));
        }
    }
    Err(t("Pasaron 15 minutos sin iniciar sesión. Vuelve a intentarlo."))
}

/// Quita la cuenta de la lista de Steam (lo mismo que "olvidar" en Steam). Cierra Steam si está abierto.
pub fn olvidar(id: &str) -> Result<(), String> {
    cerrar()?;
    let p = loginusers().ok_or("loginusers.vdf")?;
    let txt = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
    let mut r = vdf::leer(&txt);
    if let Some(users) = r.hijo_mut("users").and_then(Nodo::obj_mut) { users.retain(|(uid, _)| uid != id); }
    guardar_vdf(&p, &vdf::escribir(&r))
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_root(label: &str) -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "jano-steam-{label}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const LOGINUSERS: &str = r#""users"
{
	"76561198000000001"
	{
		"AccountName"		"usuario_uno"
		"PersonaName"		"Uno"
		"RememberPassword"		"1"
		"WantsOfflineMode"		"0"
		"SkipOfflineModeWarning"		"0"
		"AllowAutoLogin"		"1"
		"MostRecent"		"1"
		"Timestamp"		"1700000001"
	}
	"76561198000000002"
	{
		"AccountName"		"usuario_dos"
		"PersonaName"		"Dos"
		"RememberPassword"		"1"
		"SkipOfflineModeWarning"		"1"
		"MostRecent"		"0"
		"Timestamp"		"1700000002"
	}
}
"#;

    #[test]
    fn lee_y_cambia_loginusers_preservando_claves() {
        let cs = leer_cuentas_vdf(LOGINUSERS);
        assert_eq!(cs.len(), 2);
        assert_eq!(cs[0].cuenta, "usuario_uno");
        assert_eq!(cs[1].persona, "Dos");

        let nuevo = actualizar_reciente_vdf(LOGINUSERS, "76561198000000002").unwrap();
        let r = vdf::leer(&nuevo);
        let u1 = r.ruta(&["users", "76561198000000001"]).unwrap();
        let u2 = r.ruta(&["users", "76561198000000002"]).unwrap();
        assert_eq!(u1.texto("MostRecent"), Some("0"));
        assert_eq!(u1.texto("Timestamp"), Some("1700000001"));
        assert_eq!(u2.texto("MostRecent"), Some("1"));
        assert_eq!(u2.texto("AllowAutoLogin"), Some("1"));
        assert_eq!(u2.texto("SkipOfflineModeWarning"), Some("1"));
        assert_eq!(u2.texto("Timestamp"), Some("1700000002"));
        assert!(actualizar_reciente_vdf(LOGINUSERS, "inexistente").is_err());
    }

    #[test]
    fn guardar_vdf_escribe_atomico_y_crea_bak() {
        let root = temp_root("bak");
        let p = root.join("loginusers.vdf");
        guardar_vdf(&p, LOGINUSERS).unwrap();
        assert!(!root.join("loginusers.vdf.bak").exists());

        let actualizado = actualizar_reciente_vdf(LOGINUSERS, "76561198000000002").unwrap();
        guardar_vdf(&p, &actualizado).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), actualizado);
        assert_eq!(
            std::fs::read_to_string(root.join("loginusers.vdf.bak")).unwrap(),
            LOGINUSERS
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn detecta_steam_nativo_y_flatpak() {
        let root = temp_root("paths");
        let home = root.join("home");
        let fp_local = home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/config");
        let fp_data = home.join(".var/app/com.valvesoftware.Steam/data/Steam/config");
        let native = home.join(".local/share/Steam/config");

        std::fs::create_dir_all(&fp_data).unwrap();
        std::fs::write(fp_data.join("loginusers.vdf"), LOGINUSERS).unwrap();
        assert_eq!(
            detectar_carpeta_en(None, &home).unwrap(),
            fp_data.parent().unwrap()
        );

        std::fs::create_dir_all(&fp_local).unwrap();
        std::fs::write(fp_local.join("loginusers.vdf"), LOGINUSERS).unwrap();
        assert_eq!(
            detectar_carpeta_en(None, &home).unwrap(),
            fp_local.parent().unwrap()
        );

        std::fs::create_dir_all(&native).unwrap();
        std::fs::write(native.join("loginusers.vdf"), LOGINUSERS).unwrap();
        assert_eq!(
            detectar_carpeta_en(None, &home).unwrap(),
            native.parent().unwrap()
        );

        let reg_steam = root.join("reg_steam");
        std::fs::create_dir_all(reg_steam.join("config")).unwrap();
        std::fs::write(reg_steam.join("config/loginusers.vdf"), LOGINUSERS).unwrap();
        assert_eq!(
            detectar_carpeta_windows_en(Some(&reg_steam), None, None).unwrap(),
            reg_steam
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
