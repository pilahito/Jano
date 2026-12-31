//! Lógica de cambio de cuenta de Epic Games. Nunca cierra sesión en los servidores de Epic:
//! solo intercambia la sesión guardada con el launcher cerrado.
//! - Linux: llavero Secret Service (`oo7`).
//! - Windows: bloque `[RememberMe]` de `GameUserSettings.ini` cifrado con DPAPI.
//!
//! Si hay un juego de Epic abierto (p. ej. Fortnite), no toca nada sin confirmación.
use crate::i18n::{t, tf};
use crate::llavero::{self, MIO};
#[cfg(target_os = "linux")]
use crate::llavero::EPIC;
#[cfg(any(target_os = "windows", test))]
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const COPIA_ORIGINAL: &str = "_copia-original";
#[cfg(target_os = "windows")]
pub const ENV_EPIC_CONFIG: &str = "JANO_EPIC_CONFIG";

#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub cuenta_id: String,
    /// Fecha en que caduca la sesión guardada ("dd/mm hh:mm"), si se conoce.
    pub caduca: Option<String>,
}

/// Extrae el bloque completo `[RememberMe]` de un `GameUserSettings.ini` de Epic (Windows).
#[cfg(any(target_os = "windows", test))]
pub fn extraer_remember_me(ini: &str) -> Option<String> {
    let mut dentro = false;
    let mut bloque = Vec::new();
    for line in ini.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if dentro {
                break;
            }
            if trimmed.eq_ignore_ascii_case("[RememberMe]") {
                dentro = true;
                bloque.push(line.trim_end_matches(['\r', '\n']));
            }
        } else if dentro {
            bloque.push(line.trim_end_matches(['\r', '\n']));
        }
    }
    if !dentro {
        return None;
    }
    while bloque.last().is_some_and(|l| l.trim().is_empty()) {
        bloque.pop();
    }
    let tiene_data = bloque
        .iter()
        .any(|l| l.trim_start().to_ascii_lowercase().starts_with("data="));
    if !tiene_data {
        return None;
    }
    let eol = if ini.contains("\r\n") { "\r\n" } else { "\n" };
    Some(bloque.join(eol))
}

/// Reemplaza (o elimina si `bloque` es `None`) únicamente la sección `[RememberMe]`
/// preservando intactas todas las demás secciones, claves, comentarios y saltos de línea.
#[cfg(any(target_os = "windows", test))]
pub fn reemplazar_remember_me(ini: &str, bloque: Option<&str>) -> String {
    let eol = if ini.contains("\r\n") { "\r\n" } else { "\n" };
    let mut salida = String::with_capacity(ini.len() + bloque.map_or(0, str::len));
    let mut dentro = false;
    let mut reemplazada = false;

    for line in ini.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if dentro {
                dentro = false;
                if let Some(b) = bloque {
                    salida.push_str(&b.replace("\r\n", "\n").replace('\n', eol));
                    salida.push_str(eol);
                    salida.push_str(eol);
                    reemplazada = true;
                }
            }
            if trimmed.eq_ignore_ascii_case("[RememberMe]") {
                dentro = true;
                continue;
            }
        } else if dentro {
            continue;
        }
        salida.push_str(line);
    }

    if dentro {
        if let Some(b) = bloque {
            salida.push_str(&b.replace("\r\n", "\n").replace('\n', eol));
            salida.push_str(eol);
        }
    } else if !reemplazada {
        if let Some(b) = bloque {
            if !salida.is_empty() && !salida.ends_with('\n') {
                salida.push_str(eol);
            }
            if !salida.is_empty() && !salida.ends_with("\n\n") && !salida.ends_with("\r\n\r\n") {
                salida.push_str(eol);
            }
            salida.push_str(&b.replace("\r\n", "\n").replace('\n', eol));
            salida.push_str(eol);
        }
    }

    salida
}

#[cfg(any(target_os = "windows", test))]
pub fn resolver_epic_ini_windows(
    env_override: Option<&Path>,
    local_appdata: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(p) = env_override {
        if p.is_absolute() {
            if p.is_file() {
                return Some(p.to_path_buf());
            }
            let ini = p.join("GameUserSettings.ini");
            if ini.is_file() {
                return Some(ini);
            }
        }
    }
    let local = local_appdata?;
    [
        local.join("EpicGamesLauncher/Saved/Config/WindowsEditor/GameUserSettings.ini"),
        local.join("EpicGamesLauncher/Saved/Config/Windows/GameUserSettings.ini"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

#[cfg(any(target_os = "windows", test))]
pub fn detectar_epic_exe_windows(
    reg_install_dir: Option<&Path>,
    pf86: Option<&Path>,
    pf: Option<&Path>,
) -> Option<PathBuf> {
    let mut candidatos = Vec::new();
    if let Some(dir) = reg_install_dir {
        candidatos.push(dir.join("Launcher/Portal/Binaries/Win64/EpicGamesLauncher.exe"));
        candidatos.push(dir.join("Launcher/Portal/Binaries/Win32/EpicGamesLauncher.exe"));
        candidatos.push(dir.join("Portal/Binaries/Win64/EpicGamesLauncher.exe"));
        candidatos.push(dir.join("Portal/Binaries/Win32/EpicGamesLauncher.exe"));
        candidatos.push(dir.join("EpicGamesLauncher.exe"));
    }
    for base in [pf86, pf].into_iter().flatten() {
        candidatos.push(base.join("Epic Games/Launcher/Portal/Binaries/Win64/EpicGamesLauncher.exe"));
        candidatos.push(base.join("Epic Games/Launcher/Portal/Binaries/Win32/EpicGamesLauncher.exe"));
    }
    candidatos.into_iter().find(|p| p.is_file())
}

#[cfg(target_os = "windows")]
fn epic_ini_windows() -> Option<PathBuf> {
    let env_p = std::env::var_os(ENV_EPIC_CONFIG).map(PathBuf::from);
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    resolver_epic_ini_windows(env_p.as_deref(), local.as_deref())
}

#[cfg(target_os = "windows")]
fn epic_exe_windows() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let reg_dir = crate::win::reg_read_string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\WOW6432Node\Epic Games\EpicGamesLauncher",
        "AppDataPath",
    )
    .or_else(|| {
        crate::win::reg_read_string(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Epic Games\EpicGamesLauncher",
            "INSTALLDIR",
        )
    })
    .map(PathBuf::from);
    let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from);
    detectar_epic_exe_windows(reg_dir.as_deref(), pf86.as_deref(), pf.as_deref())
}

/// Saca el id de cuenta y la caducidad del refresh token del JSON de sesión (Linux)
/// o un identificador SHA-256 estable del bloque `[RememberMe]` (Windows), sin mostrar tokens.
pub fn info(secreto: &str) -> Info {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(secreto) {
        let at = &v["access_token"];
        let ahora_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        // Si la fecha ya pasó, Epic la renueva al abrir la cuenta: no se muestra para no confundir.
        #[cfg(unix)]
        let caduca = at["refresh_expires_at_ms"]
            .as_i64()
            .filter(|ms| *ms > ahora_ms)
            .map(|ms| {
                let o = Command::new("date")
                    .args(["-d", &format!("@{}", ms / 1000), "+%d/%m %H:%M"])
                    .output();
                o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    .unwrap_or_default()
            });
        #[cfg(not(unix))]
        let caduca = at["refresh_expires_at_ms"]
            .as_i64()
            .filter(|ms| *ms > ahora_ms)
            .map(|ms| format!("Unix {}", ms / 1000));
        return Info {
            cuenta_id: at["account_id"].as_str().unwrap_or("").to_string(),
            caduca,
        };
    }
    if let Some(data) = secreto
        .lines()
        .find_map(|l| l.trim().strip_prefix("Data=").or_else(|| l.trim().strip_prefix("data=")))
        .filter(|d| !d.is_empty())
    {
        let hash = crate::actualizar::sha256_hex(data.as_bytes());
        return Info {
            cuenta_id: format!("win-{}", &hash[..16]),
            caduca: None,
        };
    }
    Info {
        cuenta_id: String::new(),
        caduca: None,
    }
}

/// Detecta procesos de juegos, no nombres escritos en una terminal.
pub fn juego_abierto() -> bool {
    crate::procesos::juego()
}

pub fn launcher_abierto() -> bool {
    crate::procesos::abierto(crate::procesos::Objetivo::Epic)
}

fn cerrar_launcher() -> Result<(), String> {
    if !launcher_abierto() {
        return Ok(());
    }
    if crate::procesos::pedir_cierre_ventanas(crate::procesos::Objetivo::Epic).unwrap_or(0) > 0 {
        let hasta = Instant::now() + Duration::from_secs(3);
        while launcher_abierto() && Instant::now() < hasta {
            std::thread::sleep(Duration::from_millis(150));
        }
        if !launcher_abierto() {
            return Ok(());
        }
    }
    crate::procesos::pedir_cierre_epic().map_err(|_| t("Epic no se ha cerrado; no cambio nada."))?;
    let inicio = Instant::now();
    while inicio.elapsed() < Duration::from_secs(15) {
        if !launcher_abierto() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Err(t("Epic no se ha cerrado; no cambio nada."))
}

#[derive(Debug, PartialEq, Eq)]
enum Arranque {
    Visible,
    SinVentana,
    SinCompositor,
    SinProceso,
}

fn estado_arranque(proceso: bool, visible: Option<bool>) -> Arranque {
    match (proceso, visible) {
        (true, Some(true)) => Arranque::Visible,
        (true, Some(false)) => Arranque::SinVentana,
        (true, None) => Arranque::SinCompositor,
        _ => Arranque::SinProceso,
    }
}

fn abrir_launcher() -> Result<Arranque, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS};
        if crate::procesos::enfocar_ventana(crate::procesos::Objetivo::Epic) {
            return Ok(Arranque::Visible);
        }
        let exe = epic_exe_windows().ok_or_else(|| t("No se pudo iniciar Epic Games Launcher."))?;
        Command::new(exe)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .map_err(|_| t("No se pudo iniciar Epic Games Launcher."))?;
        let limite = Instant::now() + Duration::from_secs(9);
        while !launcher_abierto() && Instant::now() < limite {
            std::thread::sleep(Duration::from_millis(350));
        }
        Ok(estado_arranque(launcher_abierto(), Some(launcher_abierto())))
    }
    #[cfg(target_os = "linux")]
    {
        let solicitar = Command::new("gtk-launch")
            .arg("epic-games-launcher")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !solicitar.is_ok_and(|s| s.success()) {
            let mut cmd = Command::new("EpicGamesLauncher");
            crate::procesos::lanzar_desacoplado_linux(&mut cmd)
                .map_err(|_| t("No se pudo iniciar Epic Games Launcher."))?;
        }
        let limite = Instant::now() + Duration::from_secs(9);
        loop {
            let hay = launcher_abierto();
            let estado = estado_arranque(
                hay,
                crate::procesos::ventana_visible(crate::procesos::Objetivo::Epic),
            );
            if matches!(estado, Arranque::Visible | Arranque::SinCompositor)
                || Instant::now() >= limite
            {
                return Ok(estado);
            }
            std::thread::sleep(Duration::from_millis(350));
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err(t("No se pudo iniciar Epic Games Launcher."))
    }
}

fn aviso_arranque(a: Arranque) -> Result<String, String> {
    match a {
        Arranque::Visible => Ok(t(
            "Ventana de Epic abierta. Comprueba el perfil en el launcher.",
        )),
        Arranque::SinVentana => Err(t(
            "Epic está ejecutándose, pero Jano no ve su ventana. Prueba «Mostrar Epic».",
        )),
        Arranque::SinCompositor => Ok(t(
            "Epic está ejecutándose. No se pudo comprobar su ventana.",
        )),
        Arranque::SinProceso => Err(t("Epic no se mantuvo abierto. Prueba «Mostrar Epic».")),
    }
}

pub fn mostrar_epic() -> Result<String, String> {
    aviso_arranque(abrir_launcher()?)
}

#[cfg(test)]
#[test]
fn no_confunde_proceso_con_ventana() {
    assert_eq!(estado_arranque(true, Some(false)), Arranque::SinVentana);
    assert_eq!(estado_arranque(true, Some(true)), Arranque::Visible);
    assert_eq!(estado_arranque(true, None), Arranque::SinCompositor);
    assert_eq!(estado_arranque(false, Some(false)), Arranque::SinProceso);
}

fn atrib(nombre: &str) -> [(&'static str, &str); 2] {
    [("service", MIO), ("username", nombre)]
}

#[cfg(target_os = "linux")]
pub fn sesion_actual() -> Option<String> {
    llavero::leer(&EPIC)
}

#[cfg(target_os = "windows")]
pub fn sesion_actual() -> Option<String> {
    let p = epic_ini_windows()?;
    let ini = std::fs::read_to_string(p).ok()?;
    extraer_remember_me(&ini)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn sesion_actual() -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
fn escribir_sesion_actual(destino: &str) -> Result<(), String> {
    llavero::escribir(&format!("keyring:credentials@{}", EPIC[0].1), &EPIC, destino)
}

#[cfg(target_os = "windows")]
fn escribir_sesion_actual(destino: &str) -> Result<(), String> {
    let p = epic_ini_windows().ok_or("No encuentro GameUserSettings.ini de Epic Games.")?;
    let ini = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
    let nuevo = reemplazar_remember_me(&ini, Some(destino));
    crate::ajustes::escribir_atomico_con_backup(&p, nuevo.as_bytes(), true)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn escribir_sesion_actual(_destino: &str) -> Result<(), String> {
    Err("Epic Games no está soportado en este sistema operativo.".into())
}

#[cfg(target_os = "linux")]
fn limpiar_sesion_actual() {
    let _ = llavero::borrar(&EPIC);
}

#[cfg(target_os = "windows")]
fn limpiar_sesion_actual() {
    if let Some(p) = epic_ini_windows() {
        if let Ok(ini) = std::fs::read_to_string(&p) {
            let nuevo = reemplazar_remember_me(&ini, None);
            let _ = crate::ajustes::escribir_atomico_con_backup(&p, nuevo.as_bytes(), true);
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn limpiar_sesion_actual() {}

pub fn sesion_de(nombre: &str) -> Option<String> {
    llavero::leer(&atrib(nombre))
}

pub fn guardar(nombre: &str, secreto: &str) -> Result<(), String> {
    let nombre = nombre.trim();
    if nombre.is_empty() || nombre.contains(char::is_control) {
        return Err(t("Pon un nombre para la cuenta."));
    }
    llavero::escribir(
        &format!("Epic Games — {nombre} (TitanOS)"),
        &atrib(nombre),
        secreto,
    )
}

/// La primera vez guarda la sesión tal cual estaba, por si hay que volver atrás.
fn copia_original() {
    if sesion_de(COPIA_ORIGINAL).is_none() {
        if let Some(s) = sesion_actual() {
            let _ = guardar(COPIA_ORIGINAL, &s);
        }
    }
}

/// Elige con qué nombre guardar la sesión activa: el de la copia con el mismo id, o uno nuevo.
pub fn nombre_para(cuenta_id: &str, guardadas: &[(String, String)]) -> String {
    guardadas
        .iter()
        .find(|(n, id)| n != COPIA_ORIGINAL && !cuenta_id.is_empty() && id == cuenta_id)
        .map(|(n, _)| n.clone())
        .unwrap_or_else(|| {
            format!(
                "sin-nombre-{}",
                cuenta_id.chars().take(6).collect::<String>()
            )
        })
}

/// Antes de cambiar, actualiza la copia de la cuenta activa (su token rota a menudo).
fn autoguardar_activa() -> Option<String> {
    let s = sesion_actual()?;
    let id = info(&s).cuenta_id;
    let lista: Vec<(String, String)> = llavero::guardadas()
        .into_iter()
        .map(|n| {
            let i = sesion_de(&n)
                .map(|x| info(&x).cuenta_id)
                .unwrap_or_default();
            (n, i)
        })
        .collect();
    let nombre = nombre_para(&id, &lista);
    guardar(&nombre, &s).ok().map(|_| nombre)
}

pub fn cambiar(nombre: &str) -> Result<String, String> {
    cambiar_con_cierre(nombre, false)
}

/// Cierra Fortnite cuando la persona ya lo ha confirmado: primero pide el cierre a su ventana y,
/// si no tiene (se quedó colgado) o no responde, termina el proceso.
pub(crate) fn cerrar_fortnite_confirmado() -> Result<(), String> {
    use crate::procesos::{self, Objetivo};
    let avisadas = procesos::pedir_cierre_ventanas(Objetivo::Fortnite).unwrap_or(0);
    let hasta = Instant::now() + Duration::from_secs(12);
    while avisadas > 0 && procesos::abierto(Objetivo::Fortnite) && Instant::now() < hasta {
        std::thread::sleep(Duration::from_millis(150));
    }
    if procesos::abierto(Objetivo::Fortnite) {
        procesos::cerrar(Objetivo::Fortnite)?;
    }
    Ok(())
}

pub fn cambiar_con_cierre(nombre: &str, cerrar_fortnite: bool) -> Result<String, String> {
    use crate::procesos::{self, Objetivo};
    let destino = sesion_de(nombre).ok_or(tf("No existe la cuenta «{}».", &[nombre]))?;
    if procesos::otro_juego() {
        return Err(t(
            "Cierra el otro juego de Epic antes de cambiar de cuenta.",
        ));
    }
    if procesos::abierto(Objetivo::Fortnite) {
        if !cerrar_fortnite {
            return Err(t(
                "Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.",
            ));
        }
        cerrar_fortnite_confirmado()?;
    }
    if juego_abierto() {
        return Err(t(
            "Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.",
        ));
    }
    cerrar_launcher()?;
    if juego_abierto() {
        return Err(t(
            "Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.",
        ));
    }
    copia_original();
    autoguardar_activa();
    escribir_sesion_actual(&destino)?;
    let prefijo = tf("«{}» elegida en este PC.", &[nombre]);
    mostrar_epic()
        .map(|m| format!("{prefijo} {m}"))
        .map_err(|m| format!("{prefijo} {m}"))
}

/// Deja Epic listo para entrar con otra cuenta (sin cerrar sesión en los servidores de Epic).
pub fn nueva() -> Result<String, String> {
    if juego_abierto() {
        return Err(t(
            "Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.",
        ));
    }
    copia_original();
    cerrar_launcher()?;
    let anterior = autoguardar_activa();
    limpiar_sesion_actual();
    mostrar_epic()?;
    Ok(format!(
        "Guardada «{}». Entra en Epic con la otra cuenta y luego pulsa «Guardar la cuenta actual».",
        anterior.unwrap_or_else(|| "la anterior".into())
    ))
}

/// Tras `nueva()`, espera a que la persona inicie sesión en la ventana de Epic y guarda esa
/// sesión con el nombre elegido. La contraseña la escribe en Epic: esta app nunca la ve.
pub fn esperar_y_guardar(
    nombre: &str,
    cancelar: &std::sync::atomic::AtomicBool,
) -> Result<String, String> {
    let nombre = nombre.trim();
    let inicio = Instant::now();
    while inicio.elapsed() < Duration::from_secs(15 * 60) {
        if cancelar.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(t(
                "Inicio de sesión cancelado. Si ya habías entrado, pulsa «Guardar la cuenta actual».",
            ));
        }
        if let Some(s) = sesion_actual() {
            let id = info(&s).cuenta_id;
            if !id.is_empty() {
                // ¿Es una cuenta que ya estaba guardada con otro nombre? Entonces se actualiza esa.
                let ya = llavero::guardadas()
                    .into_iter()
                    .filter(|n| n != COPIA_ORIGINAL && n != nombre)
                    .find(|n| {
                        sesion_de(n).map(|x| info(&x).cuenta_id).as_deref() == Some(id.as_str())
                    });
                return match ya {
                    Some(otro) => {
                        guardar(&otro, &s)?;
                        Ok(tf(
                            "Esa cuenta ya estaba guardada como «{}»: la he actualizado.",
                            &[&otro],
                        ))
                    }
                    None => {
                        guardar(nombre, &s)?;
                        Ok(tf("Sesión iniciada y guardada como «{}».", &[nombre]))
                    }
                };
            }
        }
        if crate::procesos::dormir_cancelable(Duration::from_secs(2), cancelar) {
            return Err(t(
                "Inicio de sesión cancelado. Si ya habías entrado, pulsa «Guardar la cuenta actual».",
            ));
        }
    }
    Err(t(
        "Pasaron 15 minutos sin iniciar sesión. Vuelve a intentarlo.",
    ))
}

/// Cambia el nombre de una cuenta guardada (copia la sesión con el nombre nuevo y borra la vieja).
pub fn renombrar(viejo: &str, nuevo: &str) -> Result<(), String> {
    let nuevo = nuevo.trim();
    if nuevo == viejo {
        return Ok(());
    }
    if llavero::guardadas().iter().any(|n| n == nuevo) {
        return Err(tf(
            "Ya hay una cuenta llamada «{}». Elige otro nombre.",
            &[nuevo],
        ));
    }
    let s = sesion_de(viejo).ok_or(tf("No existe la cuenta «{}».", &[viejo]))?;
    guardar(nuevo, &s)?;
    llavero::borrar(&atrib(viejo))
}

pub fn borrar_copia(nombre: &str) -> Result<(), String> {
    if nombre == COPIA_ORIGINAL {
        return Err(t("La copia original no se borra desde aquí."));
    }
    llavero::borrar(&atrib(nombre))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_id_y_no_falla_con_basura() {
        let s = r#"{"refresh_token":"x","access_token":{"account_id":"abc123","refresh_expires_at_ms":1797000000000}}"#;
        assert_eq!(info(s).cuenta_id, "abc123");
        assert!(info(s).caduca.is_none(), "una fecha pasada no se muestra");
        let futuro = r#"{"access_token":{"account_id":"a","refresh_expires_at_ms":4102444800000}}"#;
        assert!(info(futuro).caduca.is_some());
        assert_eq!(info("no es json").cuenta_id, "");
    }

    #[test]
    fn remember_me_extrae_y_reemplaza_preservando_resto() {
        let ini = "[Portal.OSS]\r\nFoo=Bar\r\n\r\n[RememberMe]\r\nEnable=True\r\nData=TOKEN_A\r\n\r\n[OtherSection]\r\nKeep=1\r\n";
        let blk = extraer_remember_me(ini).expect("debe extraer [RememberMe]");
        assert!(blk.contains("Data=TOKEN_A"));
        assert!(info(&blk).cuenta_id.starts_with("win-"));

        let nuevo_blk = "[RememberMe]\nEnable=True\nData=TOKEN_B";
        let actualizado = reemplazar_remember_me(ini, Some(nuevo_blk));
        assert!(actualizado.contains("Foo=Bar"));
        assert!(actualizado.contains("Keep=1"));
        assert!(actualizado.contains("Data=TOKEN_B"));
        assert!(!actualizado.contains("TOKEN_A"));

        let borrado = reemplazar_remember_me(&actualizado, None);
        assert!(extraer_remember_me(&borrado).is_none());
        assert!(borrado.contains("Foo=Bar"));
        assert!(borrado.contains("Keep=1"));
    }

    #[test]
    fn resuelve_rutas_windows_de_epic() {
        let root = std::env::temp_dir().join(format!("jano-epic-win-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let editor = root.join("EpicGamesLauncher/Saved/Config/WindowsEditor/GameUserSettings.ini");
        let win = root.join("EpicGamesLauncher/Saved/Config/Windows/GameUserSettings.ini");
        let custom = root.join("custom/GameUserSettings.ini");
        for p in [&win, &editor, &custom] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "[RememberMe]\nEnable=True\nData=X\n").unwrap();
        }
        assert_eq!(resolver_epic_ini_windows(None, Some(&root)), Some(editor));
        assert_eq!(
            resolver_epic_ini_windows(Some(&custom), Some(&root)),
            Some(custom)
        );
        let exe = root.join("pf86/Epic Games/Launcher/Portal/Binaries/Win64/EpicGamesLauncher.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"exe").unwrap();
        assert_eq!(
            detectar_epic_exe_windows(None, Some(&root.join("pf86")), None),
            Some(exe)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn nombre_para_reutiliza_la_copia_de_la_misma_cuenta() {
        let g = vec![
            ("Pilahito".to_string(), "abc".to_string()),
            (COPIA_ORIGINAL.to_string(), "abc".to_string()),
        ];
        assert_eq!(nombre_para("abc", &g), "Pilahito");
        assert_eq!(nombre_para("zzz999", &g), "sin-nombre-zzz999");
    }

    #[test]
    fn lee_los_nombres_de_secret_tool_sin_el_secreto() {
        let salida = "[/org/x/1]\nlabel = Epic\nsecret = {\"token\":\"NO\"}\nattribute.service = titan-epic-cuentas\nattribute.username = Pilahito\n[/org/x/2]\nattribute.username = MisterPelao\n";
        assert_eq!(
            crate::llavero::nombres_de(salida),
            vec!["MisterPelao", "Pilahito"]
        );
    }
}
