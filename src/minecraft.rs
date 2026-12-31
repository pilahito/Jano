//! Cambio de cuenta de Minecraft en Prism Launcher (y MultiMC, mismo formato).
//! Prism guarda las cuentas de Microsoft en accounts.json y marca una con "active": true.
//! Para cambiar basta con cerrar Prism, mover esa marca y volver a abrirlo.
//! Esta app nunca lee ni muestra los tokens: solo el nombre del perfil y la marca "active".
use crate::i18n::{t, tf};
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
#[cfg(not(target_os = "linux"))]
use std::process::Stdio;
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

#[cfg(not(windows))]
pub fn resolver_archivo_en(
    env_override: Option<&std::path::Path>,
    custom_ruta: &str,
    xdg_data_home: Option<&std::path::Path>,
    home: &std::path::Path,
) -> Option<PathBuf> {
    if let Some(p) = env_override {
        if p.is_absolute() && p.is_file() { return Some(p.to_path_buf()); }
    }
    if !custom_ruta.trim().is_empty() {
        let p = PathBuf::from(custom_ruta.trim());
        if p.is_absolute() && p.is_file() { return Some(p); }
    }
    let data = xdg_data_home
        .filter(|p| !p.as_os_str().is_empty() && p.is_absolute())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| home.join(".local/share"));
    [
        data.join("PrismLauncher/accounts.json"),
        data.join("multimc/accounts.json"),
        data.join("MultiMC/accounts.json"),
        home.join("MultiMC/accounts.json"),
        home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/accounts.json"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

#[cfg(any(target_os = "windows", test))]
pub fn resolver_archivo_windows_en(
    env_override: Option<&std::path::Path>,
    custom_ruta: &str,
    appdata: Option<&std::path::Path>,
    local_appdata: Option<&std::path::Path>,
) -> Option<PathBuf> {
    if let Some(p) = env_override {
        if p.is_absolute() && p.is_file() { return Some(p.to_path_buf()); }
    }
    if !custom_ruta.trim().is_empty() {
        let p = PathBuf::from(custom_ruta.trim());
        if p.is_absolute() && p.is_file() { return Some(p); }
    }
    let mut candidatos = Vec::new();
    if let Some(ad) = appdata {
        candidatos.push(ad.join("PrismLauncher/accounts.json"));
        candidatos.push(ad.join("MultiMC/accounts.json"));
    }
    if let Some(local) = local_appdata {
        candidatos.push(local.join("Programs/PrismLauncher/accounts.json"));
        candidatos.push(local.join("Programs/MultiMC/accounts.json"));
    }
    candidatos.into_iter().find(|p| p.is_file())
}

/// accounts.json del launcher instalado (Prism normal, MultiMC o Prism Flatpak).
pub fn archivo() -> Option<PathBuf> {
    let env_override = std::env::var_os("JANO_MINECRAFT_ACCOUNTS").map(PathBuf::from);
    let custom = crate::ajustes::cargar().multimc_ruta;
    #[cfg(target_os = "windows")]
    {
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        resolver_archivo_windows_en(
            env_override.as_deref(),
            &custom,
            appdata.as_deref(),
            local.as_deref(),
        )
    }
    #[cfg(not(windows))]
    {
        let h = home();
        let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        resolver_archivo_en(env_override.as_deref(), &custom, data.as_deref(), &h)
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
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS};
            let _ = Command::new(c)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
                .spawn();
        }
        #[cfg(target_os = "linux")]
        let _ = crate::procesos::lanzar_desacoplado_linux(&mut Command::new(c));
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        let _ = Command::new("setsid").args(["-f"]).arg(c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}

/// Escribe accounts.json de forma segura: respaldo `.bak` del último estado válido y reemplazo atómico (0600 en Unix).
fn escribir(nuevo: &str) -> Result<(), String> {
    let p = archivo().ok_or("accounts.json")?;
    crate::ajustes::escribir_atomico_con_backup(&p, nuevo.as_bytes(), true)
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
        if crate::procesos::dormir_cancelable(Duration::from_secs(2), cancelar) {
            return Err(t("Inicio de sesión cancelado."));
        }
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

    #[cfg(not(windows))]
    #[test]
    fn detecta_prism_nativo_custom_env_y_flatpak() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "jano-mc-paths-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        let flatpak = home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/accounts.json");
        let native = home.join(".local/share/PrismLauncher/accounts.json");
        let custom = root.join("custom/accounts.json");
        let env_p = root.join("env/accounts.json");

        for p in [&flatpak, &native, &custom, &env_p] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, EJEMPLO).unwrap();
        }

        // Solo Flatpak existe -> lo detecta
        let home_fp = root.join("home_fp");
        let fp_only = home_fp.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/accounts.json");
        std::fs::create_dir_all(fp_only.parent().unwrap()).unwrap();
        std::fs::write(&fp_only, EJEMPLO).unwrap();
        assert_eq!(resolver_archivo_en(None, "", None, &home_fp), Some(fp_only));

        // Nativo gana a Flatpak
        assert_eq!(resolver_archivo_en(None, "", None, &home), Some(native));
        // Ruta custom gana a nativo
        assert_eq!(
            resolver_archivo_en(None, custom.to_str().unwrap(), None, &home),
            Some(custom)
        );
        // Env gana a todo
        assert_eq!(
            resolver_archivo_en(Some(&env_p), "", None, &home),
            Some(env_p.clone())
        );

        // Escritura atómica con backup `.bak`
        let updated = marcar_activa(EJEMPLO, "bbb").unwrap();
        crate::ajustes::escribir_atomico_con_backup(&env_p, updated.as_bytes(), true).unwrap();
        assert_eq!(std::fs::read_to_string(&env_p).unwrap(), updated);
        assert_eq!(
            std::fs::read_to_string(root.join("env/accounts.json.bak")).unwrap(),
            EJEMPLO
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn detecta_prism_windows_por_prioridad() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "jano-mc-win-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        let ad = root.join("appdata");
        let local = root.join("local");
        let prism = ad.join("PrismLauncher/accounts.json");
        let multimc = ad.join("MultiMC/accounts.json");
        let custom = root.join("custom/accounts.json");
        let env_p = root.join("env/accounts.json");
        for p in [&prism, &multimc, &custom, &env_p] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, EJEMPLO).unwrap();
        }
        assert_eq!(
            resolver_archivo_windows_en(None, "", Some(&ad), Some(&local)),
            Some(prism)
        );
        assert_eq!(
            resolver_archivo_windows_en(None, custom.to_str().unwrap(), Some(&ad), Some(&local)),
            Some(custom)
        );
        assert_eq!(
            resolver_archivo_windows_en(Some(&env_p), "", Some(&ad), Some(&local)),
            Some(env_p)
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
