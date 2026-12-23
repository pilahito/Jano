//! Detección y cierre seguro de procesos de Epic, Steam y Minecraft.
//! En Linux usa `/proc` y `pidfd` (evita falsos positivos de `pgrep -f` / `pkill -f`).
//! En Windows usa `tasklist /FO CSV /NH` y `taskkill` sin ventanas de consola.

#[cfg(unix)]
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::{fs, io};
#[cfg(not(unix))]
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Objetivo {
    Epic,
    Fortnite,
}

impl Objetivo {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Epic => "Epic Games Launcher",
            Self::Fortnite => "Fortnite",
        }
    }
}

#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tipo {
    Epic,
    Fortnite,
    OtroJuego,
    Steam,
    SteamJuego,
    Minecraft,
    MinecraftJuego,
    Ninguno,
}

#[cfg(unix)]
fn base(s: &str) -> &str {
    s.rsplit(['/', '\\']).next().unwrap_or("")
}

#[cfg(unix)]
fn tipo(exe: &str, args: &[&str]) -> Tipo {
    let exe = base(exe.strip_suffix(" (deleted)").unwrap_or(exe));

    if exe == "EpicGamesLauncher" {
        return Tipo::Epic;
    }
    if exe == "reaper"
        && args.contains(&"SteamLaunch")
        && args.iter().any(|a| a.starts_with("AppId="))
    {
        return Tipo::SteamJuego;
    }
    if exe == "steam" || exe == "steamwebhelper" {
        return Tipo::Steam;
    }
    if exe == "prismlauncher" || exe == "MultiMC" {
        return Tipo::Minecraft;
    }
    if (exe == "java" || exe == "javaw")
        && args.iter().any(|a| {
            matches!(
                *a,
                "net.minecraft.client.main.Main"
                    | "org.prismlauncher.EntryPoint"
                    | "org.multimc.EntryPoint"
            )
        })
    {
        return Tipo::MinecraftJuego;
    }

    if !matches!(
        exe,
        "wine64-preloader" | "wine-preloader" | "wine64" | "wine"
    ) {
        return Tipo::Ninguno;
    }
    for a in args.iter().take(3) {
        match base(a).to_ascii_lowercase().as_str() {
            "epicgameslauncher.exe" => return Tipo::Epic,
            "fortniteclient-win64-shipping.exe"
            | "fortniteclient-win64-shipping_eac.exe"
            | "fortniteclient-win64-shipping_eac_eos.exe"
            | "fortniteclient-win64-shipping_be.exe"
            | "fortnitelauncher.exe"
            | "fortnitebootstrapper.exe" => return Tipo::Fortnite,
            _ => {}
        }
    }
    if args
        .iter()
        .any(|a| a.starts_with("-epicapp=") || *a == "-epicapp")
    {
        Tipo::OtroJuego
    } else {
        Tipo::Ninguno
    }
}

#[cfg(unix)]
fn leer(p: &Path) -> Tipo {
    let Ok(md) = p.metadata() else {
        return Tipo::Ninguno;
    };
    // SAFETY: `geteuid` no tiene precondiciones ni puede fallar.
    if md.uid() != unsafe { libc::geteuid() } {
        return Tipo::Ninguno;
    }
    let (Ok(exe), Ok(args)) = (fs::read_link(p.join("exe")), fs::read(p.join("cmdline"))) else {
        return Tipo::Ninguno;
    };
    if args.is_empty() {
        return Tipo::Ninguno;
    }
    let args = String::from_utf8_lossy(&args);
    tipo(
        &exe.to_string_lossy(),
        &args.split('\0').collect::<Vec<_>>(),
    )
}

#[cfg(unix)]
fn lista() -> impl Iterator<Item = (i32, PathBuf)> {
    fs::read_dir("/proc").into_iter().flatten().filter_map(|x| {
        let x = x.ok()?;
        let pid = x.file_name().to_str()?.parse().ok()?;
        Some((pid, x.path()))
    })
}

#[cfg(unix)]
fn coincide(o: Objetivo, t: Tipo) -> bool {
    matches!(
        (o, t),
        (Objetivo::Epic, Tipo::Epic) | (Objetivo::Fortnite, Tipo::Fortnite)
    )
}

#[cfg(unix)]
pub fn abierto(o: Objetivo) -> bool {
    lista().any(|(_, p)| coincide(o, leer(&p)))
}

#[cfg(unix)]
pub fn otro_juego() -> bool {
    lista().any(|(_, p)| leer(&p) == Tipo::OtroJuego)
}

#[cfg(unix)]
pub fn juego() -> bool {
    lista().any(|(_, p)| matches!(leer(&p), Tipo::Fortnite | Tipo::OtroJuego))
}

#[cfg(unix)]
pub fn steam_abierto() -> bool {
    lista().any(|(_, p)| leer(&p) == Tipo::Steam)
}

#[cfg(unix)]
pub fn steam_juego_abierto() -> bool {
    lista().any(|(_, p)| leer(&p) == Tipo::SteamJuego)
}

#[cfg(unix)]
pub fn minecraft_abierto() -> bool {
    lista().any(|(_, p)| leer(&p) == Tipo::Minecraft)
}

#[cfg(unix)]
pub fn minecraft_juego_abierto() -> bool {
    lista().any(|(_, p)| leer(&p) == Tipo::MinecraftJuego)
}

#[cfg(unix)]
fn direccion_valida(addr: &str) -> bool {
    addr.strip_prefix("0x")
        .is_some_and(|s| !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(unix)]
pub fn ventana_visible(o: Objetivo) -> Option<bool> {
    let salida = std::process::Command::new("hyprctl")
        .args(["-j", "clients"])
        .output()
        .ok()?;
    if !salida.status.success() {
        return None;
    }
    let datos: Vec<serde_json::Value> = serde_json::from_slice(&salida.stdout).ok()?;
    Some(datos.into_iter().any(|v| {
        let Some(pid) = v["pid"].as_i64().filter(|p| *p > 1) else {
            return false;
        };
        v["mapped"].as_bool() == Some(true)
            && v["hidden"].as_bool() == Some(false)
            && v["workspace"]["name"]
                .as_str()
                .is_some_and(|w| !w.starts_with("special:"))
            && coincide(o, leer(&Path::new("/proc").join(pid.to_string())))
    }))
}

#[cfg(unix)]
pub fn pedir_cierre_ventanas(o: Objetivo) -> io::Result<usize> {
    use std::process::Command;
    let salida = Command::new("hyprctl").args(["-j", "clients"]).output()?;
    if !salida.status.success() {
        return Err(io::Error::other("Hyprland no responde"));
    }
    let datos: Vec<serde_json::Value> =
        serde_json::from_slice(&salida.stdout).map_err(io::Error::other)?;
    let mut n = 0;
    for v in datos {
        let Some(pid) = v["pid"].as_i64().filter(|p| *p > 1) else {
            continue;
        };
        let Some(addr) = v["address"].as_str().filter(|a| direccion_valida(a)) else {
            continue;
        };
        if v["mapped"].as_bool() != Some(true)
            || !coincide(o, leer(&Path::new("/proc").join(pid.to_string())))
        {
            continue;
        }
        let cmd = format!("hl.dsp.window.close({{window = 'address:{addr}'}})");
        let salida = Command::new("hyprctl").args(["dispatch", &cmd]).output()?;
        if salida.status.success() && String::from_utf8_lossy(&salida.stdout).trim() == "ok" {
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(unix)]
fn abrir_fd(pid: i32) -> io::Result<OwnedFd> {
    // SAFETY: `pidfd_open` recibe un PID válido y devuelve un descriptor nuevo o `-1`.
    let n = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) } as i32;
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: `n` es un descriptor de archivo válido y único recién devuelto por el kernel.
        Ok(unsafe { OwnedFd::from_raw_fd(n) })
    }
}

#[cfg(unix)]
fn senal(fd: &OwnedFd, sig: i32) -> io::Result<()> {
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

#[cfg(unix)]
fn esperar(fd: &OwnedFd, ms: i32) -> io::Result<bool> {
    let mut d = libc::pollfd {
        fd: fd.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `d` apunta a una estructura `pollfd` válida durante toda la llamada.
    let r = unsafe { libc::poll(&mut d, 1, ms) };
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(r > 0)
    }
}

#[cfg(unix)]
fn detener(fd: &OwnedFd) -> io::Result<()> {
    senal(fd, libc::SIGTERM)?;
    if !esperar(fd, 1200)? {
        senal(fd, libc::SIGKILL)?;
        if !esperar(fd, 2000)? {
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn pedir_cierre_tipo(esperado: Tipo) -> io::Result<()> {
    for (pid, p) in lista().filter(|(_, p)| leer(p) == esperado) {
        let fd = match abrir_fd(pid) {
            Ok(fd) => fd,
            Err(e) if e.raw_os_error() == Some(libc::ESRCH) => continue,
            Err(e) => return Err(e),
        };
        if leer(&p) == esperado {
            senal(&fd, libc::SIGTERM)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
pub fn pedir_cierre_epic() -> io::Result<()> {
    pedir_cierre_tipo(Tipo::Epic)
}

#[cfg(unix)]
pub fn pedir_cierre_steam() -> io::Result<()> {
    pedir_cierre_tipo(Tipo::Steam)
}

#[cfg(unix)]
pub fn pedir_cierre_minecraft() -> io::Result<()> {
    pedir_cierre_tipo(Tipo::Minecraft)
}

#[cfg(unix)]
pub fn cerrar(o: Objetivo) -> Result<String, String> {
    use crate::i18n::tf;
    let mut vistos = 0;
    for (pid, p) in lista().filter(|(_, p)| coincide(o, leer(p))) {
        let fd = match abrir_fd(pid) {
            Ok(fd) => fd,
            Err(e) if e.raw_os_error() == Some(libc::ESRCH) => continue,
            Err(_) => return Err(tf("No se pudo cerrar {} de forma segura.", &[o.nombre()])),
        };
        if !coincide(o, leer(&p)) {
            continue;
        }
        vistos += 1;
        detener(&fd).map_err(|_| tf("No se pudo cerrar {} de forma segura.", &[o.nombre()]))?;
    }
    if abierto(o) {
        return Err(tf("{} sigue abierto.", &[o.nombre()]));
    }
    Ok(tf(
        if vistos == 0 {
            "{} ya estaba cerrado."
        } else {
            "{} se ha cerrado."
        },
        &[o.nombre()],
    ))
}

#[cfg(windows)]
fn procesos_windows() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(out) = std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let trimmed = l.trim();
            let rest = trimmed.strip_prefix('"')?;
            let (nombre, _) = rest.split_once('"')?;
            Some(nombre.to_ascii_lowercase())
        })
        .collect()
}

#[cfg(windows)]
fn taskkill_imagen(imagen: &str, forzar: bool) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = std::process::Command::new("taskkill");
    if forzar {
        cmd.arg("/F");
    }
    cmd.args(["/IM", imagen]).creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.output()?;
    Ok(())
}

#[cfg(windows)]
pub fn abierto(o: Objetivo) -> bool {
    let ps = procesos_windows();
    match o {
        Objetivo::Epic => ps.iter().any(|p| p == "epicgameslauncher.exe"),
        Objetivo::Fortnite => ps.iter().any(|p| {
            matches!(
                p.as_str(),
                "fortniteclient-win64-shipping.exe"
                    | "fortniteclient-win64-shipping_eac.exe"
                    | "fortniteclient-win64-shipping_eac_eos.exe"
                    | "fortniteclient-win64-shipping_be.exe"
                    | "fortnitelauncher.exe"
                    | "fortnitebootstrapper.exe"
            )
        }),
    }
}

#[cfg(windows)]
pub fn otro_juego() -> bool {
    false
}

#[cfg(windows)]
pub fn juego() -> bool {
    abierto(Objetivo::Fortnite)
}

#[cfg(windows)]
pub fn steam_abierto() -> bool {
    procesos_windows()
        .iter()
        .any(|p| p == "steam.exe" || p == "steamwebhelper.exe")
}

#[cfg(windows)]
pub fn steam_juego_abierto() -> bool {
    false
}

#[cfg(windows)]
pub fn minecraft_abierto() -> bool {
    procesos_windows()
        .iter()
        .any(|p| p == "prismlauncher.exe" || p == "multimc.exe")
}

#[cfg(windows)]
pub fn minecraft_juego_abierto() -> bool {
    procesos_windows()
        .iter()
        .any(|p| p == "javaw.exe")
}

#[cfg(windows)]
pub fn ventana_visible(_o: Objetivo) -> Option<bool> {
    None
}

#[cfg(windows)]
pub fn pedir_cierre_ventanas(o: Objetivo) -> io::Result<usize> {
    if !abierto(o) {
        return Ok(0);
    }
    let img = match o {
        Objetivo::Epic => "EpicGamesLauncher.exe",
        Objetivo::Fortnite => "FortniteClient-Win64-Shipping.exe",
    };
    taskkill_imagen(img, false)?;
    Ok(1)
}

#[cfg(windows)]
pub fn pedir_cierre_epic() -> io::Result<()> {
    taskkill_imagen("EpicGamesLauncher.exe", false)
}

#[cfg(windows)]
pub fn pedir_cierre_steam() -> io::Result<()> {
    taskkill_imagen("steam.exe", false)
}

#[cfg(windows)]
pub fn pedir_cierre_minecraft() -> io::Result<()> {
    let _ = taskkill_imagen("prismlauncher.exe", false);
    let _ = taskkill_imagen("multimc.exe", false);
    Ok(())
}

#[cfg(windows)]
pub fn cerrar(o: Objetivo) -> Result<String, String> {
    use crate::i18n::tf;
    if !abierto(o) {
        return Ok(tf("{} ya estaba cerrado.", &[o.nombre()]));
    }
    let imgs: &[&str] = match o {
        Objetivo::Epic => &["EpicGamesLauncher.exe"],
        Objetivo::Fortnite => &[
            "FortniteClient-Win64-Shipping.exe",
            "FortniteClient-Win64-Shipping_EAC_EOS.exe",
            "FortniteClient-Win64-Shipping_EAC.exe",
            "FortniteClient-Win64-Shipping_BE.exe",
            "FortniteLauncher.exe",
        ],
    };
    for img in imgs {
        let _ = taskkill_imagen(img, true);
    }
    if abierto(o) {
        Err(tf("{} sigue abierto.", &[o.nombre()]))
    } else {
        Ok(tf("{} se ha cerrado.", &[o.nombre()]))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn solo_acepta_direcciones_estrictas() {
        assert!(direccion_valida("0x5ba87"));
        for x in ["", "0x", "active", "0x4'", "0x99;otro"] {
            assert!(!direccion_valida(x));
        }
    }

    #[test]
    fn detecta_solo_objetivos() {
        assert_eq!(tipo("/usr/bin/EpicGamesLauncher", &[]), Tipo::Epic);
        assert_eq!(
            tipo(
                "/usr/bin/wine64-preloader",
                &[r"C:\Games\FortniteClient-Win64-Shipping_EAC_EOS.exe"]
            ),
            Tipo::Fortnite
        );
        assert_eq!(
            tipo("/bin/bash", &["-c", "FortniteClient-Win64-Shipping.exe"]),
            Tipo::Ninguno
        );
        assert_eq!(
            tipo("/usr/bin/wine", &["Otro.exe", "-epicapp=demo"]),
            Tipo::OtroJuego
        );
        assert_eq!(tipo("/usr/lib/steam/steam", &[]), Tipo::Steam);
        assert_eq!(
            tipo(
                "/home/u/.local/share/Steam/ubuntu12_32/reaper",
                &["SteamLaunch", "AppId=252950"]
            ),
            Tipo::SteamJuego
        );
        assert_eq!(tipo("/usr/bin/prismlauncher", &[]), Tipo::Minecraft);
        assert_eq!(
            tipo("/usr/bin/java", &["-jar", "net.minecraft.client.main.Main"]),
            Tipo::MinecraftJuego
        );
        assert_eq!(tipo("/bin/sh", &["-c", "prismlauncher"]), Tipo::Ninguno);
    }

    #[test]
    fn senal_solo_al_proceso_de_prueba() {
        let mut uno = std::process::Command::new("sleep")
            .arg("8")
            .spawn()
            .unwrap();
        let mut dos = std::process::Command::new("sleep")
            .arg("8")
            .spawn()
            .unwrap();
        let res = detener(&abrir_fd(uno.id() as i32).unwrap());
        let quedo_vivo = dos.try_wait().unwrap().is_none();
        let _ = dos.kill();
        let _ = dos.wait();
        let _ = uno.wait();
        assert!(res.is_ok() && quedo_vivo);
    }
}
