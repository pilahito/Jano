//! Detección robusta, cierre seguro y lanzamiento desacoplado de Heroic Games Launcher.
use super::paths::HeroicKind;
#[cfg(any(target_os = "linux", test))]
use super::paths::FLATPAK_APP_ID;
use std::process::Command;
#[cfg(target_os = "windows")]
use std::process::Stdio;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroicProcRole {
    Main,
    #[cfg(any(target_os = "linux", test))]
    Helper,
}

#[cfg(any(target_os = "linux", test))]
fn clean_base(path: &str) -> &str {
    let stripped = path.strip_suffix(" (deleted)").unwrap_or(path);
    stripped.rsplit(['/', '\\']).next().unwrap_or("")
}

#[cfg(any(target_os = "linux", test))]
fn is_excluded_binary(name_lower: &str) -> bool {
    name_lower.starts_with("python3.")
        || matches!(
            name_lower,
            // Runners de juegos y capas de compatibilidad
            "wine"
                | "wine64"
                | "wine-preloader"
                | "wine64-preloader"
                | "wineserver"
                | "wineserver64"
                | "proton"
                | "umu-run"
                | "umu_run"
                | "legendary"
                | "gogdl"
                | "nile"
                | "gamescope"
                | "gamemoderun"
                | "mangohud"
                | "reaper"
                // Intérpretes, shells y utilidades generales
                | "python"
                | "python3"
                | "sh"
                | "bash"
                | "dash"
                | "zsh"
                | "fish"
                | "env"
                | "grep"
                | "rg"
                | "cat"
                | "less"
                | "vim"
                | "nvim"
                | "nano"
                | "git"
                // Procesos auxiliares externos / sandbox que no son el ejecutable de Heroic
                | "chrome_crashpad"
                | "chrome_crashpad_handler"
                | "flatpak"
                | "flatpak-spawn"
                | "bwrap"
                | "xdg-dbus-proxy"
        )
}

#[cfg(any(target_os = "linux", test))]
fn has_game_args(args: &[&str]) -> bool {
    for (i, raw) in args.iter().enumerate() {
        let lower = raw.to_ascii_lowercase();
        let file = clean_base(&lower);
        if lower.starts_with("-epicapp=") || lower == "-epicapp" {
            return true;
        }
        if crate::procesos::es_exe_fortnite(file) {
            return true;
        }
        if i <= 4
            && !lower.starts_with("--")
            && !lower.starts_with("heroic://")
            && (file.ends_with(".exe")
                || matches!(
                    file,
                    "wine"
                        | "wine64"
                        | "wine-preloader"
                        | "wine64-preloader"
                        | "proton"
                        | "umu-run"
                        | "umu_run"
                        | "legendary"
                ))
        {
            return true;
        }
    }
    false
}

#[cfg(any(target_os = "linux", test))]
fn is_heroic_binary_name(name_lower: &str) -> bool {
    matches!(
        name_lower,
        "heroic" | "heroic-bin" | "heroic-games-launcher" | "heroic-games-launcher-bin"
    )
}

#[cfg(any(target_os = "linux", test))]
fn is_electron_binary_name(name_lower: &str) -> bool {
    name_lower == "electron"
        || name_lower.strip_prefix("electron").is_some_and(|rest| {
            !rest.is_empty() && (rest.bytes().all(|b| b.is_ascii_digit()) || rest == "-bin")
        })
}

#[cfg(any(target_os = "linux", test))]
fn is_heroic_appimage_name(name_lower: &str) -> bool {
    name_lower.starts_with("heroic") && name_lower.ends_with(".appimage")
}

#[cfg(any(target_os = "linux", test))]
fn is_heroic_electron_arg(arg: &str) -> bool {
    let lower = arg.to_ascii_lowercase();
    if lower.contains(FLATPAK_APP_ID) {
        return true;
    }
    if lower.contains("/opt/heroic/")
        || lower.contains("/app/bin/heroic")
        || lower.contains("/app/lib/heroic")
        || lower.contains("/usr/lib/heroic")
        || lower.contains("/usr/share/heroic")
        || lower.contains("/heroic-games-launcher")
        || lower.contains("/heroic/app.asar")
        || lower.contains("/heroic/resources/app")
        || lower.contains("/.mount_heroic")
        || lower.starts_with("heroic://")
    {
        return true;
    }
    if let Some(dir) = lower.strip_prefix("--user-data-dir=") {
        if dir.trim_end_matches('/').ends_with("/heroic") {
            return true;
        }
    }
    false
}

/// Clasifica si un proceso pertenece al launcher Heroic en Linux (nativo, AppImage, Flatpak o Electron),
/// excluyendo explícitamente juegos hijos (Wine, Proton, umu, Fortnite o `legendary`).
#[cfg(any(target_os = "linux", test))]
pub fn classify_heroic_process(comm: &str, exe: &str, args: &[&str]) -> Option<HeroicProcRole> {
    let comm_l = comm.trim().to_ascii_lowercase();
    let exe_clean = exe.strip_suffix(" (deleted)").unwrap_or(exe);
    let exe_l = exe_clean.to_ascii_lowercase();
    let exe_base = clean_base(&exe_l);
    let arg0_base = args
        .first()
        .map(|a| clean_base(a).to_ascii_lowercase())
        .unwrap_or_default();

    if is_excluded_binary(exe_base) || is_excluded_binary(&comm_l) || has_game_args(args) {
        return None;
    }

    let is_helper = args.iter().any(|a| a.starts_with("--type="));

    if is_heroic_appimage_name(exe_base) || is_heroic_appimage_name(&arg0_base) {
        return Some(HeroicProcRole::Helper);
    }

    if is_heroic_binary_name(exe_base)
        || is_heroic_binary_name(&comm_l)
        || is_heroic_binary_name(&arg0_base)
    {
        return Some(if is_helper {
            HeroicProcRole::Helper
        } else {
            HeroicProcRole::Main
        });
    }

    if (is_electron_binary_name(exe_base) || is_electron_binary_name(&comm_l))
        && args.iter().any(|a| is_heroic_electron_arg(a))
    {
        return Some(if is_helper {
            HeroicProcRole::Helper
        } else {
            HeroicProcRole::Main
        });
    }

    None
}

/// Clasifica un proceso en Windows por la ruta del ejecutable (excluyendo juegos hijos).
#[cfg(any(target_os = "windows", test))]
pub fn classify_heroic_process_windows(exe_path: &str) -> Option<HeroicProcRole> {
    match crate::procesos::clasificar_proceso_windows(exe_path) {
        crate::procesos::TipoWin::Heroic => Some(HeroicProcRole::Main),
        _ => None,
    }
}

/// Valida un `app_name` de Legendary antes de incrustarlo en la URI `heroic://launch/legendary/<APP_NAME>`.
pub fn is_valid_app_name(app_name: &str) -> bool {
    !app_name.is_empty()
        && app_name.len() <= 128
        && app_name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
}

pub fn build_launch_uri(app_name: Option<&str>) -> Result<Option<String>, String> {
    match app_name.map(str::trim).filter(|s| !s.is_empty()) {
        Some(app) => {
            if !is_valid_app_name(app) {
                return Err("Identificador de juego no válido para Heroic.".into());
            }
            Ok(Some(format!("heroic://launch/legendary/{app}")))
        }
        None => Ok(None),
    }
}

/// Construye programa y argumentos para lanzar Heroic en Linux (o un juego concreto).
#[cfg(any(target_os = "linux", test))]
pub fn launch_args(
    kind: HeroicKind,
    app_name: Option<&str>,
) -> Result<(String, Vec<String>), String> {
    let uri = build_launch_uri(app_name)?;
    let mut args = match kind {
        HeroicKind::Native => ("heroic".to_string(), Vec::new()),
        HeroicKind::Flatpak => (
            "flatpak".to_string(),
            vec!["run".to_string(), FLATPAK_APP_ID.to_string()],
        ),
    };
    if let Some(u) = uri {
        args.1.push(u);
    }
    Ok(args)
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{classify_heroic_process, HeroicProcRole};
    use std::fs;
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;
    use std::time::{Duration, Instant};

    fn read_heroic_role(proc_dir: &Path) -> Option<HeroicProcRole> {
        let md = proc_dir.metadata().ok()?;
        // SAFETY: `geteuid` no tiene precondiciones ni puede fallar.
        if md.uid() != unsafe { libc::geteuid() } {
            return None;
        }
        let comm = fs::read_to_string(proc_dir.join("comm")).unwrap_or_default();
        let exe = fs::read_link(proc_dir.join("exe"))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let cmdline = fs::read(proc_dir.join("cmdline")).unwrap_or_default();
        let cmdline_str = String::from_utf8_lossy(&cmdline);
        let args: Vec<&str> = cmdline_str.split('\0').filter(|s| !s.is_empty()).collect();
        classify_heroic_process(&comm, &exe, &args)
    }

    pub fn heroic_procs() -> Vec<(i32, HeroicProcRole)> {
        fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let pid: i32 = entry.file_name().to_str()?.parse().ok()?;
                let role = read_heroic_role(&entry.path())?;
                Some((pid, role))
            })
            .collect()
    }

    fn open_pidfd(pid: i32) -> io::Result<OwnedFd> {
        // SAFETY: `pidfd_open` recibe un PID y devuelve un descriptor nuevo o `-1`.
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) } as i32;
        if fd < 0 {
            Err(io::Error::last_os_error())
        } else {
            // SAFETY: `fd` es un descriptor válido y único recién devuelto por el kernel.
            Ok(unsafe { OwnedFd::from_raw_fd(fd) })
        }
    }

    fn send_signal(fd: &OwnedFd, sig: i32) -> io::Result<()> {
        // SAFETY: `fd` es un pidfd válido abierto y `siginfo` nulo es aceptado por el kernel.
        let r = unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                fd.as_raw_fd(),
                sig,
                std::ptr::null::<libc::siginfo_t>(),
                0u32,
            )
        };
        if r == 0 {
            Ok(())
        } else {
            let e = io::Error::last_os_error();
            if e.raw_os_error() == Some(libc::ESRCH) {
                Ok(())
            } else {
                Err(e)
            }
        }
    }

    fn signal_pids(pids: &[i32], sig: i32) -> io::Result<usize> {
        let mut count = 0usize;
        let mut first_err: Option<io::Error> = None;
        for &pid in pids {
            let proc_dir = Path::new("/proc").join(pid.to_string());
            let fd = match open_pidfd(pid) {
                Ok(fd) => fd,
                Err(e) if e.raw_os_error() == Some(libc::ESRCH) => continue,
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                    continue;
                }
            };
            if read_heroic_role(&proc_dir).is_some() {
                match send_signal(&fd, sig) {
                    Ok(()) => count += 1,
                    Err(e) if e.raw_os_error() == Some(libc::ESRCH) => {}
                    Err(e) => {
                        if first_err.is_none() {
                            first_err = Some(e);
                        }
                    }
                }
            }
        }
        if count == 0 {
            if let Some(e) = first_err {
                return Err(e);
            }
        }
        Ok(count)
    }

    fn wait_exit(timeout: Duration, interval: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if heroic_procs().is_empty() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(interval);
        }
    }

    pub fn close_heroic(allow_force: bool) -> Result<bool, String> {
        let procs = heroic_procs();
        if procs.is_empty() {
            return Ok(false);
        }
        let main_pids: Vec<i32> = procs
            .iter()
            .filter_map(|&(pid, role)| (role == HeroicProcRole::Main).then_some(pid))
            .collect();
        if !main_pids.is_empty() {
            signal_pids(&main_pids, libc::SIGTERM)
                .map_err(|_| "No se pudo cerrar Heroic de forma segura.".to_string())?;
            if wait_exit(Duration::from_secs(5), Duration::from_millis(150)) {
                return Ok(true);
            }
        }
        let remaining: Vec<i32> = heroic_procs().into_iter().map(|(pid, _)| pid).collect();
        if !remaining.is_empty() {
            signal_pids(&remaining, libc::SIGTERM)
                .map_err(|_| "No se pudo cerrar Heroic de forma segura.".to_string())?;
            if wait_exit(Duration::from_secs(2), Duration::from_millis(150)) {
                return Ok(true);
            }
        }
        if allow_force {
            let remaining: Vec<i32> = heroic_procs().into_iter().map(|(pid, _)| pid).collect();
            if !remaining.is_empty() {
                signal_pids(&remaining, libc::SIGKILL)
                    .map_err(|_| "No se pudo forzar el cierre de Heroic.".to_string())?;
                if wait_exit(Duration::from_secs(2), Duration::from_millis(100)) {
                    return Ok(true);
                }
            }
        }
        if heroic_procs().is_empty() {
            Ok(true)
        } else {
            Err("Heroic no se ha cerrado; no cambio nada.".into())
        }
    }
}

#[cfg(target_os = "windows")]
mod win {
    use super::classify_heroic_process_windows;
    use std::time::{Duration, Instant};

    pub fn heroic_pids() -> Vec<u32> {
        crate::procesos::listar_procesos_windows()
            .into_iter()
            .filter_map(|(pid, exe)| classify_heroic_process_windows(&exe).map(|_| pid))
            .collect()
    }

    pub fn close_heroic(allow_force: bool) -> Result<bool, String> {
        let pids = heroic_pids();
        if pids.is_empty() {
            return Ok(false);
        }
        let _ = crate::procesos::enviar_wm_close(&pids);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !heroic_pids().is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(150));
        }
        if !heroic_pids().is_empty() && allow_force {
            for pid in heroic_pids() {
                let _ = crate::procesos::terminar_pid(pid);
            }
            let force_deadline = Instant::now() + Duration::from_secs(2);
            while !heroic_pids().is_empty() && Instant::now() < force_deadline {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        if heroic_pids().is_empty() {
            Ok(true)
        } else {
            Err("Heroic no se ha cerrado; no cambio nada.".into())
        }
    }

    pub fn focus_heroic() -> bool {
        let pids = heroic_pids();
        !pids.is_empty() && crate::procesos::enfocar_ventanas_pids(&pids)
    }
}

#[cfg(target_os = "linux")]
pub fn is_heroic_running() -> bool {
    !linux::heroic_procs().is_empty()
}

#[cfg(target_os = "windows")]
pub fn is_heroic_running() -> bool {
    !win::heroic_pids().is_empty()
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn is_heroic_running() -> bool {
    false
}

#[cfg(target_os = "linux")]
pub fn close_heroic(allow_force: bool) -> Result<bool, String> {
    linux::close_heroic(allow_force)
}

#[cfg(target_os = "windows")]
pub fn close_heroic(allow_force: bool) -> Result<bool, String> {
    win::close_heroic(allow_force)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn close_heroic(_allow_force: bool) -> Result<bool, String> {
    Err("El soporte de Heroic solo está disponible en Linux y Windows.".into())
}

/// Lanza Heroic desacoplado en segundo plano:
/// - Linux: `libc::setsid()` vía `CommandExt::pre_exec` (sin binario externo `setsid`).
/// - Windows: `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP` (enfocando ventana si ya corre sin juego).
pub fn launch_heroic(kind: HeroicKind, app_name: Option<&str>) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS};
        let _ = kind;
        let uri = build_launch_uri(app_name)?;
        if uri.is_none() && win::focus_heroic() {
            return Ok(());
        }
        let exe = super::paths::detect_heroic_exe()
            .ok_or_else(|| "No se encontró Heroic.exe instalado en Windows.".to_string())?;
        let mut cmd = Command::new(exe);
        if let Some(u) = uri {
            cmd.arg(u);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .map(|_| ())
            .map_err(|_| "No se pudo iniciar Heroic Games Launcher.".into())
    }
    #[cfg(target_os = "linux")]
    {
        let (prog, args) = launch_args(kind, app_name)?;
        let mut cmd = Command::new(&prog);
        cmd.args(&args);
        crate::procesos::lanzar_desacoplado_linux(&mut cmd)
            .map_err(|_| "No se pudo iniciar Heroic Games Launcher.".to_string())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (kind, app_name);
        Err("El soporte de Heroic solo está disponible en Linux y Windows.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_native_appimage_flatpak_and_electron_heroic() {
        assert_eq!(
            classify_heroic_process("heroic", "/opt/Heroic/heroic", &["/opt/Heroic/heroic"]),
            Some(HeroicProcRole::Main)
        );
        assert_eq!(
            classify_heroic_process(
                "heroic-bin",
                "/usr/lib/heroic-games-launcher/heroic-bin",
                &[
                    "/usr/lib/heroic-games-launcher/heroic-bin",
                    "--ozone-platform=wayland"
                ],
            ),
            Some(HeroicProcRole::Main)
        );
        assert_eq!(
            classify_heroic_process(
                "heroic",
                "/opt/Heroic/heroic",
                &["/opt/Heroic/heroic", "--type=renderer", "--enable-sandbox"],
            ),
            Some(HeroicProcRole::Helper)
        );
        assert_eq!(
            classify_heroic_process(
                "electron",
                "/usr/lib/electron31/electron",
                &["/usr/lib/electron31/electron", "/usr/lib/heroic/app.asar"],
            ),
            Some(HeroicProcRole::Main)
        );
        assert_eq!(
            classify_heroic_process(
                "electron",
                "/usr/lib/electron31/electron",
                &[
                    "/usr/lib/electron31/electron",
                    "--type=gpu-process",
                    "--user-data-dir=/home/david/.config/heroic",
                ],
            ),
            Some(HeroicProcRole::Helper)
        );
        assert_eq!(
            classify_heroic_process(
                "heroic",
                "/var/lib/flatpak/app/com.heroicgameslauncher.hgl/x86_64/stable/active/files/bin/heroic/heroic",
                &["/app/bin/heroic/heroic"],
            ),
            Some(HeroicProcRole::Main)
        );
        assert_eq!(
            classify_heroic_process(
                "heroic",
                "/tmp/.mount_HeroicXYZ123/heroic",
                &["/tmp/.mount_HeroicXYZ123/heroic"],
            ),
            Some(HeroicProcRole::Main)
        );
        assert_eq!(
            classify_heroic_process(
                "Heroic-2.15.2-l",
                "/home/david/Apps/Heroic-2.15.2-linux-x86_64.AppImage",
                &["/home/david/Apps/Heroic-2.15.2-linux-x86_64.AppImage"],
            ),
            Some(HeroicProcRole::Helper)
        );
        assert_eq!(
            classify_heroic_process_windows(r"C:\Users\u\AppData\Local\Programs\heroic\Heroic.exe"),
            Some(HeroicProcRole::Main)
        );
    }

    #[test]
    fn excludes_games_runners_shells_and_other_electron_apps() {
        assert_eq!(
            classify_heroic_process(
                "wine64-preloader",
                "/home/david/.var/app/com.heroicgameslauncher.hgl/config/heroic/tools/wine/Wine-GE/bin/wine64-preloader",
                &[r"C:\Games\Fortnite\FortniteClient-Win64-Shipping_EAC_EOS.exe", "-epicapp=Fortnite"],
            ),
            None
        );
        assert_eq!(
            classify_heroic_process(
                "umu-run",
                "/home/david/.config/heroic/tools/runtimes/umu/umu-run",
                &["umu-run", "/home/david/Games/Heroic/Game/game.exe"],
            ),
            None
        );
        assert_eq!(
            classify_heroic_process(
                "python3",
                "/usr/bin/python3",
                &["python3", "/usr/bin/legendary", "launch", "Fortnite"],
            ),
            None
        );
        assert_eq!(
            classify_heroic_process(
                "proton",
                "/home/david/.config/heroic/tools/proton/GE-Proton/proton",
                &["proton", "run", "/home/david/Games/Heroic/Foo/Foo.exe"],
            ),
            None
        );
        assert_eq!(
            classify_heroic_process(
                "legendary",
                "/app/bin/legendary",
                &["legendary", "launch", "Sugar"],
            ),
            None
        );
        assert_eq!(
            classify_heroic_process(
                "heroic",
                "/opt/Heroic/heroic",
                &["wine64", r"C:\Games\Game.exe"],
            ),
            None
        );
        assert_eq!(
            classify_heroic_process("bash", "/usr/bin/bash", &["bash", "-c", "heroic"]),
            None
        );
        assert_eq!(
            classify_heroic_process(
                "chrome_crashpad",
                "/opt/Heroic/chrome_crashpad_handler",
                &["/opt/Heroic/chrome_crashpad_handler", "--monitor-self"],
            ),
            None
        );
        assert_eq!(
            classify_heroic_process(
                "flatpak",
                "/usr/bin/flatpak",
                &["flatpak", "run", FLATPAK_APP_ID],
            ),
            None
        );
        assert_eq!(
            classify_heroic_process(
                "electron",
                "/usr/lib/electron31/electron",
                &["/usr/lib/electron31/electron", "/usr/lib/discord/app.asar"],
            ),
            None
        );
        assert_eq!(
            classify_heroic_process_windows(
                r"C:\Games\Heroic\Fortnite\FortniteClient-Win64-Shipping.exe"
            ),
            None
        );
    }

    #[test]
    fn builds_launch_args_for_native_and_flatpak() {
        assert_eq!(
            launch_args(HeroicKind::Native, None).unwrap(),
            ("heroic".into(), vec![])
        );
        assert_eq!(
            launch_args(HeroicKind::Native, Some("Fortnite")).unwrap(),
            (
                "heroic".into(),
                vec!["heroic://launch/legendary/Fortnite".into()]
            )
        );
        assert_eq!(
            launch_args(HeroicKind::Flatpak, None).unwrap(),
            ("flatpak".into(), vec!["run".into(), FLATPAK_APP_ID.into()])
        );
        assert_eq!(
            launch_args(HeroicKind::Flatpak, Some("Sugar_1.0")).unwrap(),
            (
                "flatpak".into(),
                vec![
                    "run".into(),
                    FLATPAK_APP_ID.into(),
                    "heroic://launch/legendary/Sugar_1.0".into(),
                ]
            )
        );
        assert!(launch_args(HeroicKind::Native, Some("bad app;id")).is_err());
        assert!(launch_args(HeroicKind::Native, Some("../escape")).is_err());
    }
}
