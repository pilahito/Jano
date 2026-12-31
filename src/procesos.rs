//! Detección y cierre seguro de procesos de Epic, Heroic, Steam y Minecraft.
//! En Linux usa `/proc`, `pidfd` y Hyprland (estrictamente bajo `cfg(target_os = "linux")`).
//! En Windows usa ToolHelp32, `QueryFullProcessImageNameW`, `EnumWindows` (`WM_CLOSE`),
//! `ShowWindow` / `SetForegroundWindow` y `TerminateProcess` solo tras confirmación forzada.

#[cfg(not(target_os = "linux"))]
use std::io;
#[cfg(target_os = "linux")]
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
#[cfg(target_os = "linux")]
use std::os::unix::fs::MetadataExt;
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::{fs, io};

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

/// Clasificación pura de ejecutables de Windows (`.exe`).
/// Permite probar en Linux que cerrar Epic/Heroic jamás coincide con Fortnite u otros juegos.
#[cfg(any(target_os = "windows", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoWin {
    Epic,
    Fortnite,
    Heroic,
    Steam,
    Minecraft,
    MinecraftJuego,
    Ninguno,
}

pub fn base_nombre(s: &str) -> &str {
    s.rsplit(['/', '\\']).next().unwrap_or("")
}

pub fn es_exe_fortnite(nombre_lower: &str) -> bool {
    matches!(
        nombre_lower,
        "fortniteclient-win64-shipping.exe"
            | "fortniteclient-win64-shipping_eac.exe"
            | "fortniteclient-win64-shipping_eac_eos.exe"
            | "fortniteclient-win64-shipping_be.exe"
            | "fortnitelauncher.exe"
            | "fortnitebootstrapper.exe"
    )
}

#[cfg(any(target_os = "windows", test))]
pub fn clasificar_proceso_windows(exe_path: &str) -> TipoWin {
    let nombre = base_nombre(exe_path).to_ascii_lowercase();
    if es_exe_fortnite(&nombre) {
        return TipoWin::Fortnite;
    }
    match nombre.as_str() {
        "epicgameslauncher.exe" => TipoWin::Epic,
        "heroic.exe" => TipoWin::Heroic,
        "steam.exe" | "steamwebhelper.exe" => TipoWin::Steam,
        "prismlauncher.exe" | "multimc.exe" => TipoWin::Minecraft,
        "javaw.exe" => TipoWin::MinecraftJuego,
        _ => TipoWin::Ninguno,
    }
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
fn es_python_proton(exe: &str, args: &[&str]) -> bool {
    let es_python = exe == "python"
        || exe == "python3"
        || exe
            .strip_prefix("python3.")
            .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()));
    es_python
        && args
            .iter()
            .take(3)
            .any(|a| base_nombre(a).eq_ignore_ascii_case("proton"))
}

#[cfg(target_os = "linux")]
fn tipo(exe: &str, args: &[&str]) -> Tipo {
    let exe = base_nombre(exe.strip_suffix(" (deleted)").unwrap_or(exe));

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

    if es_python_proton(exe, args) {
        if args
            .iter()
            .any(|a| es_exe_fortnite(&base_nombre(a).to_ascii_lowercase()))
        {
            return Tipo::Fortnite;
        }
        if args
            .iter()
            .any(|a| a.starts_with("-epicapp=") || *a == "-epicapp")
        {
            return Tipo::OtroJuego;
        }
        return Tipo::Ninguno;
    }

    if !matches!(
        exe,
        "wine64-preloader" | "wine-preloader" | "wine64" | "wine"
    ) {
        return Tipo::Ninguno;
    }
    for a in args.iter().take(3) {
        let lower = base_nombre(a).to_ascii_lowercase();
        if lower == "epicgameslauncher.exe" {
            return Tipo::Epic;
        }
        if es_exe_fortnite(&lower) {
            return Tipo::Fortnite;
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

#[cfg(target_os = "linux")]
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
    let filtrados: Vec<&str> = args.split('\0').filter(|s| !s.is_empty()).collect();
    if filtrados.is_empty() {
        return Tipo::Ninguno;
    }
    tipo(&exe.to_string_lossy(), &filtrados)
}

#[cfg(target_os = "linux")]
fn lista() -> impl Iterator<Item = (i32, PathBuf)> {
    fs::read_dir("/proc").into_iter().flatten().filter_map(|x| {
        let x = x.ok()?;
        let pid = x.file_name().to_str()?.parse().ok()?;
        Some((pid, x.path()))
    })
}

#[cfg(target_os = "linux")]
fn coincide(o: Objetivo, t: Tipo) -> bool {
    matches!(
        (o, t),
        (Objetivo::Epic, Tipo::Epic) | (Objetivo::Fortnite, Tipo::Fortnite)
    )
}

#[cfg(target_os = "linux")]
pub fn abierto(o: Objetivo) -> bool {
    lista().any(|(_, p)| coincide(o, leer(&p)))
}

#[cfg(target_os = "linux")]
pub fn otro_juego() -> bool {
    lista().any(|(_, p)| leer(&p) == Tipo::OtroJuego)
}

#[cfg(target_os = "linux")]
pub fn juego() -> bool {
    lista().any(|(_, p)| matches!(leer(&p), Tipo::Fortnite | Tipo::OtroJuego))
}

#[cfg(target_os = "linux")]
pub fn steam_abierto() -> bool {
    lista().any(|(_, p)| leer(&p) == Tipo::Steam)
}

#[cfg(target_os = "linux")]
pub fn steam_juego_abierto() -> bool {
    lista().any(|(_, p)| leer(&p) == Tipo::SteamJuego)
}

#[cfg(target_os = "linux")]
pub fn minecraft_abierto() -> bool {
    lista().any(|(_, p)| leer(&p) == Tipo::Minecraft)
}

#[cfg(target_os = "linux")]
pub fn minecraft_juego_abierto() -> bool {
    lista().any(|(_, p)| leer(&p) == Tipo::MinecraftJuego)
}

#[cfg(target_os = "linux")]
fn direccion_valida(addr: &str) -> bool {
    addr.strip_prefix("0x")
        .is_some_and(|s| !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
pub fn lanzar_desacoplado_linux(cmd: &mut std::process::Command) -> io::Result<()> {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: `libc::setsid()` es async-signal-safe (POSIX) y solo crea una nueva sesión
    // en el proceso hijo antes de `exec`.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Duerme hasta `duracion` en tramos cortos para responder rápido a la cancelación o al cierre.
/// Devuelve `true` si se activó `cancelar` durante la espera.
pub fn dormir_cancelable(
    duracion: std::time::Duration,
    cancelar: &std::sync::atomic::AtomicBool,
) -> bool {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};
    let fin = Instant::now() + duracion;
    loop {
        if cancelar.load(Ordering::Relaxed) {
            return true;
        }
        let restante = fin.saturating_duration_since(Instant::now());
        if restante.is_zero() {
            return false;
        }
        std::thread::sleep(restante.min(Duration::from_millis(150)));
    }
}

#[cfg(target_os = "linux")]
fn esperar(fd: &OwnedFd, ms: i32) -> io::Result<bool> {
    use std::time::{Duration, Instant};
    let limite = Instant::now() + Duration::from_millis(ms.max(0) as u64);
    let mut d = libc::pollfd {
        fd: fd.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        let restante = limite.saturating_duration_since(Instant::now());
        let timeout_ms = restante.as_millis().min(i32::MAX as u128) as i32;
        d.revents = 0;
        // SAFETY: `d` apunta a una estructura `pollfd` válida durante toda la llamada.
        let r = unsafe { libc::poll(&mut d, 1, timeout_ms) };
        if r < 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() == Some(libc::EINTR) && Instant::now() < limite {
                continue;
            }
            return Err(e);
        }
        return Ok(r > 0);
    }
}

#[cfg(target_os = "linux")]
#[cfg_attr(not(test), allow(dead_code))]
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

#[cfg(target_os = "linux")]
fn esperar_salida_objetivo(o: Objetivo, limite_dur: std::time::Duration) -> bool {
    use std::time::{Duration, Instant};
    let limite = Instant::now() + limite_dur;
    while abierto(o) && Instant::now() < limite {
        std::thread::sleep(Duration::from_millis(120));
    }
    !abierto(o)
}

#[cfg(target_os = "linux")]
fn pedir_cierre_tipo(esperado: Tipo) -> io::Result<()> {
    let mut primer_err: Option<io::Error> = None;
    let mut enviados = 0usize;
    for (pid, p) in lista().filter(|(_, p)| leer(p) == esperado) {
        let fd = match abrir_fd(pid) {
            Ok(fd) => fd,
            Err(e) if e.raw_os_error() == Some(libc::ESRCH) => continue,
            Err(e) => {
                if primer_err.is_none() {
                    primer_err = Some(e);
                }
                continue;
            }
        };
        if leer(&p) == esperado {
            match senal(&fd, libc::SIGTERM) {
                Ok(()) => enviados += 1,
                Err(e) if e.raw_os_error() == Some(libc::ESRCH) => {}
                Err(e) => {
                    if primer_err.is_none() {
                        primer_err = Some(e);
                    }
                }
            }
        }
    }
    if enviados == 0 {
        if let Some(e) = primer_err {
            return Err(e);
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn pedir_cierre_epic() -> io::Result<()> {
    pedir_cierre_tipo(Tipo::Epic)
}

#[cfg(target_os = "linux")]
pub fn pedir_cierre_steam() -> io::Result<()> {
    pedir_cierre_tipo(Tipo::Steam)
}

#[cfg(target_os = "linux")]
pub fn pedir_cierre_minecraft() -> io::Result<()> {
    pedir_cierre_tipo(Tipo::Minecraft)
}

#[cfg(target_os = "linux")]
pub fn cerrar(o: Objetivo) -> Result<String, String> {
    use crate::i18n::tf;
    use std::time::Duration;
    let mut fds: Vec<(PathBuf, OwnedFd)> = Vec::new();
    for (pid, p) in lista().filter(|(_, p)| coincide(o, leer(p))) {
        let fd = match abrir_fd(pid) {
            Ok(fd) => fd,
            Err(e) if e.raw_os_error() == Some(libc::ESRCH) => continue,
            Err(_) => continue,
        };
        if coincide(o, leer(&p)) {
            let _ = senal(&fd, libc::SIGTERM);
            fds.push((p, fd));
        }
    }
    let vistos = fds.len();
    if vistos > 0 && !esperar_salida_objetivo(o, Duration::from_millis(1500)) {
        for (p, fd) in &fds {
            if coincide(o, leer(p)) {
                let _ = senal(fd, libc::SIGKILL);
            }
        }
        // Capturar también cualquier proceso hijo nuevo coincidente que haya aparecido.
        for (pid, p) in lista().filter(|(_, p)| coincide(o, leer(p))) {
            if let Ok(fd) = abrir_fd(pid) {
                if coincide(o, leer(&p)) {
                    let _ = senal(&fd, libc::SIGKILL);
                }
            }
        }
        let _ = esperar_salida_objetivo(o, Duration::from_millis(2500));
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

#[cfg(target_os = "windows")]
pub fn listar_procesos_windows() -> Vec<(u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) };
    while ok != 0 {
        let pid = entry.th32ProcessID;
        let mut ruta = crate::win::from_wide_nul(&entry.szExeFile);
        if pid != 0 {
            let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if !h.is_null() {
                let mut buf = vec![0u16; 1024];
                let mut len = buf.len() as u32;
                let q = unsafe {
                    QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len)
                };
                if q != 0 && len > 0 {
                    ruta = String::from_utf16_lossy(&buf[..len as usize]);
                }
                unsafe { CloseHandle(h) };
            }
        }
        out.push((pid, ruta));
        ok = unsafe { Process32NextW(snapshot, &mut entry) };
    }
    unsafe { CloseHandle(snapshot) };
    out
}

#[cfg(target_os = "windows")]
pub fn enviar_wm_close(pids: &[u32]) -> usize {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };
    struct Ctx<'a> {
        pids: &'a [u32],
        enviados: usize,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: isize) -> i32 {
        let ctx = unsafe { &mut *(lparam as *mut Ctx<'_>) };
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if ctx.pids.contains(&pid) && unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) } != 0 {
            ctx.enviados += 1;
        }
        1
    }
    let mut ctx = Ctx { pids, enviados: 0 };
    unsafe { EnumWindows(Some(cb), (&mut ctx as *mut Ctx<'_>) as isize) };
    ctx.enviados
}

#[cfg(target_os = "windows")]
pub fn enfocar_ventanas_pids(pids: &[u32]) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow,
        ShowWindow, SW_RESTORE,
    };
    struct Ctx<'a> {
        pids: &'a [u32],
        encontrada: bool,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: isize) -> i32 {
        let ctx = unsafe { &mut *(lparam as *mut Ctx<'_>) };
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if ctx.pids.contains(&pid) && unsafe { IsWindowVisible(hwnd) } != 0 {
            if unsafe { IsIconic(hwnd) } != 0 {
                unsafe { ShowWindow(hwnd, SW_RESTORE) };
            }
            unsafe { SetForegroundWindow(hwnd) };
            ctx.encontrada = true;
            return 0;
        }
        1
    }
    let mut ctx = Ctx {
        pids,
        encontrada: false,
    };
    unsafe { EnumWindows(Some(cb), (&mut ctx as *mut Ctx<'_>) as isize) };
    ctx.encontrada
}

#[cfg(target_os = "windows")]
pub fn terminar_pid(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    let h = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
    if h.is_null() {
        return false;
    }
    let ok = unsafe { TerminateProcess(h, 1) } != 0;
    unsafe { CloseHandle(h) };
    ok
}

#[cfg(target_os = "windows")]
fn pids_tipo_win(esperado: TipoWin) -> Vec<u32> {
    listar_procesos_windows()
        .into_iter()
        .filter_map(|(pid, exe)| (clasificar_proceso_windows(&exe) == esperado).then_some(pid))
        .collect()
}

#[cfg(target_os = "windows")]
fn tipo_objetivo(o: Objetivo) -> TipoWin {
    match o {
        Objetivo::Epic => TipoWin::Epic,
        Objetivo::Fortnite => TipoWin::Fortnite,
    }
}

#[cfg(target_os = "windows")]
pub fn enfocar_ventana(o: Objetivo) -> bool {
    let pids = pids_tipo_win(tipo_objetivo(o));
    !pids.is_empty() && enfocar_ventanas_pids(&pids)
}

#[cfg(target_os = "windows")]
pub fn abierto(o: Objetivo) -> bool {
    !pids_tipo_win(tipo_objetivo(o)).is_empty()
}

#[cfg(target_os = "windows")]
pub fn otro_juego() -> bool {
    false
}

#[cfg(target_os = "windows")]
pub fn juego() -> bool {
    abierto(Objetivo::Fortnite)
}

#[cfg(target_os = "windows")]
pub fn steam_abierto() -> bool {
    !pids_tipo_win(TipoWin::Steam).is_empty()
}

#[cfg(target_os = "windows")]
pub fn steam_juego_abierto() -> bool {
    false
}

#[cfg(target_os = "windows")]
pub fn minecraft_abierto() -> bool {
    !pids_tipo_win(TipoWin::Minecraft).is_empty()
}

#[cfg(target_os = "windows")]
pub fn minecraft_juego_abierto() -> bool {
    !pids_tipo_win(TipoWin::MinecraftJuego).is_empty()
}

#[cfg(target_os = "windows")]
pub fn pedir_cierre_ventanas(o: Objetivo) -> io::Result<usize> {
    let pids = pids_tipo_win(tipo_objetivo(o));
    if pids.is_empty() {
        return Ok(0);
    }
    Ok(enviar_wm_close(&pids))
}

#[cfg(target_os = "windows")]
pub fn pedir_cierre_epic() -> io::Result<()> {
    let _ = pedir_cierre_ventanas(Objetivo::Epic)?;
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn pedir_cierre_steam() -> io::Result<()> {
    let pids = pids_tipo_win(TipoWin::Steam);
    let _ = enviar_wm_close(&pids);
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn pedir_cierre_minecraft() -> io::Result<()> {
    let pids = pids_tipo_win(TipoWin::Minecraft);
    let _ = enviar_wm_close(&pids);
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn cerrar(o: Objetivo) -> Result<String, String> {
    use crate::i18n::tf;
    use std::time::{Duration, Instant};
    let esperado = tipo_objetivo(o);
    let pids = pids_tipo_win(esperado);
    if pids.is_empty() {
        return Ok(tf("{} ya estaba cerrado.", &[o.nombre()]));
    }
    let _ = enviar_wm_close(&pids);
    let limite = Instant::now() + Duration::from_secs(5);
    while !pids_tipo_win(esperado).is_empty() && Instant::now() < limite {
        std::thread::sleep(Duration::from_millis(150));
    }
    for pid in pids_tipo_win(esperado) {
        let _ = terminar_pid(pid);
    }
    let limite_kill = Instant::now() + Duration::from_secs(2);
    while !pids_tipo_win(esperado).is_empty() && Instant::now() < limite_kill {
        std::thread::sleep(Duration::from_millis(100));
    }
    if abierto(o) {
        Err(tf("{} sigue abierto.", &[o.nombre()]))
    } else {
        Ok(tf("{} se ha cerrado.", &[o.nombre()]))
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn abierto(_o: Objetivo) -> bool {
    false
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn otro_juego() -> bool {
    false
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn juego() -> bool {
    false
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn steam_abierto() -> bool {
    false
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn steam_juego_abierto() -> bool {
    false
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn minecraft_abierto() -> bool {
    false
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn minecraft_juego_abierto() -> bool {
    false
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn ventana_visible(_o: Objetivo) -> Option<bool> {
    None
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn pedir_cierre_ventanas(_o: Objetivo) -> io::Result<usize> {
    Ok(0)
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn pedir_cierre_epic() -> io::Result<()> {
    Ok(())
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn pedir_cierre_steam() -> io::Result<()> {
    Ok(())
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn pedir_cierre_minecraft() -> io::Result<()> {
    Ok(())
}
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn cerrar(o: Objetivo) -> Result<String, String> {
    Ok(crate::i18n::tf("{} ya estaba cerrado.", &[o.nombre()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clasifica_procesos_windows_sin_mezclar_juegos() {
        assert_eq!(
            clasificar_proceso_windows(
                r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe"
            ),
            TipoWin::Epic
        );
        assert_eq!(
            clasificar_proceso_windows(
                r"C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe"
            ),
            TipoWin::Fortnite
        );
        assert_eq!(
            clasificar_proceso_windows(
                r"C:\Games\Fortnite\FortniteGame\Binaries\Win64\FortniteLauncher.exe"
            ),
            TipoWin::Fortnite
        );
        assert_eq!(
            clasificar_proceso_windows(r"C:\Users\u\AppData\Local\Programs\heroic\Heroic.exe"),
            TipoWin::Heroic
        );
        // Un juego dentro de Games\Heroic\ no debe clasificarse como Heroic ni como Epic.
        assert_eq!(
            clasificar_proceso_windows(r"C:\Games\Heroic\SomeGame\Game.exe"),
            TipoWin::Ninguno
        );
        assert_eq!(
            clasificar_proceso_windows(r"C:\Games\Heroic\legendary.exe"),
            TipoWin::Ninguno
        );
        assert_eq!(
            clasificar_proceso_windows(r"C:\Program Files (x86)\Steam\steam.exe"),
            TipoWin::Steam
        );
        assert_eq!(
            clasificar_proceso_windows(r"C:\Users\u\AppData\Local\Programs\PrismLauncher\prismlauncher.exe"),
            TipoWin::Minecraft
        );
        assert_eq!(
            clasificar_proceso_windows(r"C:\Program Files\Java\jdk\bin\javaw.exe"),
            TipoWin::MinecraftJuego
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn solo_acepta_direcciones_estrictas() {
        assert!(direccion_valida("0x5ba87"));
        for x in ["", "0x", "active", "0x4'", "0x99;otro"] {
            assert!(!direccion_valida(x));
        }
    }

    #[cfg(target_os = "linux")]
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
        assert_eq!(
            tipo(
                "/usr/bin/python3.14",
                &[
                    "python3",
                    "/home/u/.local/share/com.epicgames.eglv2/compat/runtime/GE-Proton/proton",
                    "waitforexitandrun",
                    "/mnt/velocidad/Juegos/Fortnite/FortniteGame/Binaries/Win64/FortniteBootstrapper.exe",
                ]
            ),
            Tipo::Fortnite
        );
        assert_eq!(
            tipo(
                "/usr/bin/python3.14",
                &[
                    "python3",
                    "/home/u/.local/share/com.epicgames.eglv2/compat/runtime/GE-Proton/proton",
                    "waitforexitandrun",
                    "/mnt/juegos/Otro/Juego.exe",
                    "-epicapp=Demo",
                ]
            ),
            Tipo::OtroJuego
        );
        assert_eq!(
            tipo(
                "/home/u/GE-Proton/files/lib/wine/i386-unix/wine64-preloader",
                &[r"Z:\mnt\velocidad\Juegos\Fortnite\Engine\Binaries\Win64\CrashReportClient.exe"]
            ),
            Tipo::Ninguno
        );
        assert_eq!(tipo("/bin/sh", &["-c", "prismlauncher"]), Tipo::Ninguno);
    }

    #[test]
    fn dormir_cancelable_responde_de_inmediato() {
        use std::sync::atomic::AtomicBool;
        use std::time::{Duration, Instant};
        let flag = AtomicBool::new(true);
        let t0 = Instant::now();
        assert!(dormir_cancelable(Duration::from_secs(5), &flag));
        assert!(t0.elapsed() < Duration::from_millis(200));
        flag.store(false, std::sync::atomic::Ordering::Relaxed);
        assert!(!dormir_cancelable(Duration::from_millis(20), &flag));
    }

    #[cfg(target_os = "linux")]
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
