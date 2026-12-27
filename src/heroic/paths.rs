//! Resolución de rutas de configuración de Heroic Games Launcher (Linux nativo/Flatpak y Windows).
use std::path::{Path, PathBuf};

pub const ENV_HEROIC_CONFIG: &str = "JANO_HEROIC_CONFIG";
#[cfg(any(target_os = "linux", test))]
pub const FLATPAK_APP_ID: &str = "com.heroicgameslauncher.hgl";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroicKind {
    Native,
    #[cfg(any(target_os = "linux", test))]
    Flatpak,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroicPaths {
    pub kind: HeroicKind,
    pub config_dir: PathBuf,
    pub user_json: PathBuf,
    pub store_config: PathBuf,
    pub library_cache: PathBuf,
}

impl HeroicPaths {
    pub fn from_dir(config_dir: PathBuf, kind: HeroicKind) -> Self {
        let user_json = config_dir.join("legendaryConfig/legendary/user.json");
        let store_config = config_dir.join("store/config.json");
        let library_cache = config_dir.join("store_cache/legendary_library.json");
        Self {
            kind,
            config_dir,
            user_json,
            store_config,
            library_cache,
        }
    }
}

#[cfg(any(target_os = "linux", test))]
fn infer_kind(path: &Path) -> HeroicKind {
    if path.to_string_lossy().contains(FLATPAK_APP_ID) {
        HeroicKind::Flatpak
    } else {
        HeroicKind::Native
    }
}

/// Resuelve las rutas de Heroic en Linux con la prioridad:
/// 1. `env_override` (`JANO_HEROIC_CONFIG`).
/// 2. Nativa: `$XDG_CONFIG_HOME/heroic` (fallback `~/.config/heroic`).
/// 3. Flatpak: `~/.var/app/com.heroicgameslauncher.hgl/config/heroic`.
#[cfg(any(target_os = "linux", test))]
pub fn resolve_from(
    env_override: Option<&Path>,
    xdg_config_home: Option<&Path>,
    home: &Path,
) -> Option<HeroicPaths> {
    if let Some(custom) = env_override {
        if custom.is_absolute() && custom.is_dir() {
            return Some(HeroicPaths::from_dir(
                custom.to_path_buf(),
                infer_kind(custom),
            ));
        }
    }

    let native_base = xdg_config_home
        .filter(|p| !p.as_os_str().is_empty() && p.is_absolute())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join(".config"));
    let native = native_base.join("heroic");
    if native.is_dir() {
        return Some(HeroicPaths::from_dir(native, HeroicKind::Native));
    }

    let flatpak = home
        .join(".var/app")
        .join(FLATPAK_APP_ID)
        .join("config/heroic");
    if flatpak.is_dir() {
        return Some(HeroicPaths::from_dir(flatpak, HeroicKind::Flatpak));
    }

    None
}

/// Resuelve las rutas de Heroic en Windows con la prioridad:
/// 1. `JANO_HEROIC_CONFIG`.
/// 2. `%APPDATA%\heroic`.
#[cfg(any(target_os = "windows", test))]
pub fn resolve_windows(env_override: Option<&Path>, appdata: Option<&Path>) -> Option<HeroicPaths> {
    if let Some(custom) = env_override {
        if custom.is_absolute() && custom.is_dir() {
            return Some(HeroicPaths::from_dir(
                custom.to_path_buf(),
                HeroicKind::Native,
            ));
        }
    }
    let dir = appdata?.join("heroic");
    dir.is_dir()
        .then(|| HeroicPaths::from_dir(dir, HeroicKind::Native))
}

/// Busca `Heroic.exe` en rutas estándar de Windows o entradas de desinstalación del Registro.
#[cfg(any(target_os = "windows", test))]
pub fn find_heroic_exe_windows(
    local_appdata: Option<&Path>,
    pf: Option<&Path>,
    pf86: Option<&Path>,
    uninstall_exes: &[PathBuf],
) -> Option<PathBuf> {
    let mut candidatos = Vec::new();
    if let Some(local) = local_appdata {
        candidatos.push(local.join("Programs/heroic/Heroic.exe"));
        candidatos.push(local.join("Programs/Heroic/Heroic.exe"));
    }
    for base in [pf, pf86].into_iter().flatten() {
        candidatos.push(base.join("Heroic/Heroic.exe"));
    }
    candidatos.extend(uninstall_exes.iter().cloned());
    candidatos.into_iter().find(|p| p.is_file())
}

#[cfg(target_os = "windows")]
pub fn detect_heroic_exe() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let mut uninstall = Vec::new();
    for (root, base) in [
        (
            HKEY_CURRENT_USER,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ] {
        for sub in crate::win::reg_enum_subkeys(root, base) {
            let full = format!(r"{base}\{sub}");
            let name = crate::win::reg_read_string(root, &full, "DisplayName")
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !name.contains("heroic") {
                continue;
            }
            if let Some(loc) = crate::win::reg_read_string(root, &full, "InstallLocation") {
                uninstall.push(PathBuf::from(loc).join("Heroic.exe"));
            }
            if let Some(icon) = crate::win::reg_read_string(root, &full, "DisplayIcon") {
                let limpio = icon
                    .split(',')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_matches('"');
                if !limpio.is_empty() {
                    uninstall.push(PathBuf::from(limpio));
                }
            }
        }
    }
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    find_heroic_exe_windows(local.as_deref(), pf.as_deref(), pf86.as_deref(), &uninstall)
}

#[cfg(not(target_os = "windows"))]
fn binary_exists_in_path(name: &str, path_var: Option<&std::ffi::OsStr>) -> bool {
    let Some(path_var) = path_var else {
        return false;
    };
    std::env::split_paths(path_var).any(|dir| dir.join(name).is_file())
}

#[cfg(not(target_os = "windows"))]
fn flatpak_app_installed(home: &Path) -> bool {
    Path::new("/var/lib/flatpak/app")
        .join(FLATPAK_APP_ID)
        .is_dir()
        || home
            .join(".local/share/flatpak/app")
            .join(FLATPAK_APP_ID)
            .is_dir()
}

pub fn detect() -> Option<HeroicPaths> {
    let env_override = std::env::var_os(ENV_HEROIC_CONFIG)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    #[cfg(target_os = "windows")]
    {
        let appdata = std::env::var_os("APPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        if let Some(p) = resolve_windows(env_override.as_deref(), appdata.as_deref()) {
            return Some(p);
        }
        if detect_heroic_exe().is_some() {
            return appdata.map(|a| HeroicPaths::from_dir(a.join("heroic"), HeroicKind::Native));
        }
        None
    }
    #[cfg(not(target_os = "windows"))]
    {
        let xdg = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()));
        if let Some(p) = resolve_from(env_override.as_deref(), xdg.as_deref(), &home) {
            return Some(p);
        }
        // Heroic instalado pero aún nunca abierto (sin carpeta ~/.config/heroic todavía).
        if binary_exists_in_path("heroic", std::env::var_os("PATH").as_deref()) {
            let native_base = xdg
                .filter(|p| !p.as_os_str().is_empty() && p.is_absolute())
                .unwrap_or_else(|| home.join(".config"));
            return Some(HeroicPaths::from_dir(
                native_base.join("heroic"),
                HeroicKind::Native,
            ));
        }
        if flatpak_app_installed(&home) {
            return Some(HeroicPaths::from_dir(
                home.join(".var/app")
                    .join(FLATPAK_APP_ID)
                    .join("config/heroic"),
                HeroicKind::Flatpak,
            ));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_root(label: &str) -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "jano-heroic-paths-{label}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn resolves_by_priority_env_xdg_home_flatpak() {
        let root = temp_root("prio");
        let home = root.join("home");
        let xdg = root.join("xdg");
        let env_dir = root.join("override");
        let xdg_heroic = xdg.join("heroic");
        let home_heroic = home.join(".config/heroic");
        let flatpak_heroic = home
            .join(".var/app")
            .join(FLATPAK_APP_ID)
            .join("config/heroic");

        fs::create_dir_all(&flatpak_heroic).unwrap();
        let p = resolve_from(None, Some(&xdg), &home).unwrap();
        assert_eq!(p.kind, HeroicKind::Flatpak);
        assert_eq!(p.config_dir, flatpak_heroic);

        fs::create_dir_all(&home_heroic).unwrap();
        let p = resolve_from(None, Some(Path::new("relativa")), &home).unwrap();
        assert_eq!(p.kind, HeroicKind::Native);
        assert_eq!(p.config_dir, home_heroic);

        fs::create_dir_all(&xdg_heroic).unwrap();
        let p = resolve_from(None, Some(&xdg), &home).unwrap();
        assert_eq!(p.kind, HeroicKind::Native);
        assert_eq!(p.config_dir, xdg_heroic);

        fs::create_dir_all(&env_dir).unwrap();
        let p = resolve_from(Some(&env_dir), Some(&xdg), &home).unwrap();
        assert_eq!(p.kind, HeroicKind::Native);
        assert_eq!(p.config_dir, env_dir);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn infers_flatpak_kind_from_env_override() {
        let root = temp_root("flatpak-env");
        let custom = root
            .join("custom")
            .join(FLATPAK_APP_ID)
            .join("config/heroic");
        fs::create_dir_all(&custom).unwrap();
        let p = resolve_from(Some(&custom), None, &root).unwrap();
        assert_eq!(p.kind, HeroicKind::Flatpak);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolves_windows_config_and_exe() {
        let root = temp_root("win");
        let appdata = root.join("appdata");
        let heroic_cfg = appdata.join("heroic");
        let env_dir = root.join("custom_heroic");
        fs::create_dir_all(&heroic_cfg).unwrap();
        fs::create_dir_all(&env_dir).unwrap();

        let p = resolve_windows(None, Some(&appdata)).unwrap();
        assert_eq!(p.config_dir, heroic_cfg);
        assert_eq!(
            p.user_json,
            heroic_cfg.join("legendaryConfig/legendary/user.json")
        );
        let p_env = resolve_windows(Some(&env_dir), Some(&appdata)).unwrap();
        assert_eq!(p_env.config_dir, env_dir);

        let exe = root.join("local/Programs/heroic/Heroic.exe");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, b"exe").unwrap();
        assert_eq!(
            find_heroic_exe_windows(Some(&root.join("local")), None, None, &[]),
            Some(exe)
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn detects_heroic_binary_in_path_before_first_launch() {
        let root = temp_root("bin-path");
        let bin = root.join("heroic");
        fs::write(&bin, "#!/bin/sh\n").unwrap();
        assert!(binary_exists_in_path("heroic", Some(root.as_os_str())));
        assert!(!binary_exists_in_path("otro", Some(root.as_os_str())));
        let _ = fs::remove_dir_all(&root);
    }
}
