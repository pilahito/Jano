//! Actualizaciones desde las releases de GitHub. Solo avisa; instala únicamente si la persona
//! pulsa «Instalar», y comprueba la suma SHA-256 en Rust antes de reemplazar el ejecutable.
use crate::i18n::{t, tf};
use std::io::Read;
use std::process::Command;

pub const REPO: &str = "pilahito/Jano";
pub const ACTUAL: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
pub fn nombre_binario_para_os(es_windows: bool) -> &'static str {
    if es_windows {
        "jano-windows-x86_64.exe"
    } else {
        "jano-linux-x86_64"
    }
}

#[cfg(target_os = "windows")]
const BINARIO: &str = "jano-windows-x86_64.exe";
#[cfg(not(target_os = "windows"))]
const BINARIO: &str = "jano-linux-x86_64";

#[derive(Clone, Debug)]
pub struct Version {
    pub etiqueta: String,
    pub pagina: String,
    pub binario: Option<String>,
    pub suma: Option<String>,
}

fn numeros(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-'])
        .map_while(|x| x.parse().ok())
        .collect()
}

/// ¿`otra` es más nueva que `actual`?
pub fn es_mas_nueva(otra: &str, actual: &str) -> bool {
    let (a, b) = (numeros(otra), numeros(actual));
    !a.is_empty() && a > b
}

/// Solo permite URLs HTTPS estrictas sin caracteres de control.
pub fn url_https_valida(url: &str) -> bool {
    url.starts_with("https://")
        && url.len() > 8
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn pedir(url: &str) -> Result<ureq::Response, Box<ureq::Error>> {
    ureq::get(url)
        .set("User-Agent", &format!("Jano/{ACTUAL}"))
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .map_err(Box::new)
}

/// Calcula SHA-256 (FIPS 180-4) en Rust puro sin depender de `sha256sum`.
pub fn sha256_hex(datos: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut buf = datos.to_vec();
    let bits = (datos.len() as u64).wrapping_mul(8);
    buf.push(0x80);
    while buf.len() % 64 != 56 {
        buf.push(0);
    }
    buf.extend_from_slice(&bits.to_be_bytes());
    for bloque in buf.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, ch) in bloque.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*ch);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (dst, add) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *dst = dst.wrapping_add(add);
        }
    }
    let mut hex = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(hex, "{word:08x}");
    }
    hex
}

/// Busca la última release. Ok(None) si ya está al día (o el repo aún no tiene releases).
pub fn buscar() -> Result<Option<Version>, String> {
    let r = match pedir(&format!(
        "https://api.github.com/repos/{REPO}/releases/latest"
    )) {
        Ok(r) => r,
        Err(e) if matches!(*e, ureq::Error::Status(404, _)) => return Ok(None),
        Err(e) => {
            return Err(tf(
                "No he podido comprobar actualizaciones: {}",
                &[&e.to_string()],
            ))
        }
    };
    let v: serde_json::Value = r.into_json().map_err(|e| e.to_string())?;
    let etiqueta = v["tag_name"].as_str().unwrap_or("").to_string();
    if !es_mas_nueva(&etiqueta, ACTUAL) {
        return Ok(None);
    }
    let url_de = |n: &str| {
        v["assets"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["name"] == n))
            .and_then(|x| x["browser_download_url"].as_str())
            .filter(|u| url_https_valida(u))
            .map(String::from)
    };
    Ok(Some(Version {
        pagina: v["html_url"].as_str().unwrap_or("").to_string(),
        binario: url_de(BINARIO),
        suma: url_de(&format!("{BINARIO}.sha256")),
        etiqueta,
    }))
}

/// Comprueba si la ruta pertenece a un directorio gestionado por el sistema (AUR, paquetes, Flatpak o Windows).
#[cfg(any(target_os = "windows", test))]
pub fn ruta_es_de_sistema_windows(exe: &str) -> bool {
    let norm = exe.replace('/', "\\").to_ascii_lowercase();
    let sin_unidad = norm
        .split_once(":\\")
        .map_or(norm.as_str(), |(_, rest)| rest);
    sin_unidad.starts_with("program files\\")
        || sin_unidad.starts_with("program files (x86)\\")
        || sin_unidad.starts_with("windows\\")
}

pub fn ruta_es_de_sistema(exe: &std::path::Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        ruta_es_de_sistema_windows(&exe.to_string_lossy())
    }
    #[cfg(not(target_os = "windows"))]
    {
        ["/usr/bin", "/usr/local/bin", "/opt", "/app"]
            .iter()
            .any(|pref| exe.starts_with(pref))
    }
}

/// Elimina el binario antiguo `jano.exe.old` tras una autoactualización en Windows.
pub fn limpiar_anterior() {
    #[cfg(target_os = "windows")]
    if let Ok(exe) = std::env::current_exe() {
        for ext in ["old", "anterior"] {
            let p = exe.with_extension(ext);
            if p.is_file() {
                let _ = std::fs::remove_file(p);
            }
        }
    }
}

#[cfg(unix)]
fn ruta_escribible(ruta: &std::path::Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c_path) = std::ffi::CString::new(ruta.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `c_path` es una cadena C válida terminada en nulo.
    unsafe { libc::access(c_path.as_ptr(), libc::W_OK) == 0 }
}

#[cfg(not(unix))]
fn ruta_escribible(ruta: &std::path::Path) -> bool {
    !std::fs::metadata(ruta)
        .map(|m| m.permissions().readonly())
        .unwrap_or(true)
}

pub fn es_instalacion_sistema_en(
    exe: &std::path::Path,
    padre_escribible: bool,
    exe_escribible: bool,
) -> bool {
    ruta_es_de_sistema(exe) || !padre_escribible || !exe_escribible
}

/// Indica si el ejecutable actual está gestionado por el sistema o no es escribible por el usuario.
pub fn es_instalacion_sistema() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return true;
    };
    let exe_real = std::fs::canonicalize(&exe).unwrap_or(exe);
    let padre = exe_real.parent().unwrap_or(std::path::Path::new("/"));
    es_instalacion_sistema_en(&exe_real, ruta_escribible(padre), ruta_escribible(&exe_real))
}

/// Descarga, verifica con SHA-256 en Rust puro y reemplaza el ejecutable actual.
pub fn instalar(v: &Version) -> Result<String, String> {
    if es_instalacion_sistema() {
        return Err(t(
            "Esta instalación está gestionada por el sistema. Actualiza Jano con tu gestor de paquetes.",
        ));
    }
    let (Some(bin), Some(suma)) = (&v.binario, &v.suma) else {
        return Err(t(
            "Esta versión no trae binario para tu sistema; ábrela en GitHub.",
        ));
    };
    if !url_https_valida(bin) || !url_https_valida(suma) {
        return Err(t("La URL de descarga no es HTTPS válida."));
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let nuevo = exe.with_extension("nuevo");
    let mut datos = Vec::new();
    pedir(bin)
        .map_err(|e| e.to_string())?
        .into_reader()
        .take(200 * 1024 * 1024)
        .read_to_end(&mut datos)
        .map_err(|e| e.to_string())?;
    let esperada = pedir(suma)
        .map_err(|e| e.to_string())?
        .into_string()
        .map_err(|e| e.to_string())?;
    let esperada = esperada
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase();
    let real = sha256_hex(&datos);
    if esperada.len() != 64 || real != esperada {
        return Err(t(
            "La descarga no coincide con la suma SHA-256 publicada; no la instalo.",
        ));
    }
    crate::ajustes::escribir_atomico(&nuevo, &datos)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&nuevo, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "windows")]
    {
        let copia = exe.with_extension("old");
        // En Windows no se puede sobrescribir un .exe en ejecución, pero sí renombrarlo.
        if copia.exists() {
            let _ = std::fs::remove_file(&copia);
        }
        std::fs::rename(&exe, &copia).map_err(|e| e.to_string())?;
        if let Err(e) = std::fs::rename(&nuevo, &exe) {
            let _ = std::fs::rename(&copia, &exe);
            return Err(e.to_string());
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let copia = exe.with_extension("anterior");
        let _ = std::fs::copy(&exe, &copia);
        std::fs::rename(&nuevo, &exe).map_err(|e| e.to_string())?;
    }
    Ok(tf(
        "Versión {} instalada. Cierra y vuelve a abrir Jano.",
        &[&v.etiqueta],
    ))
}

/// Abre una URL HTTPS en el navegador (rechaza otros esquemas).
pub fn abrir_url(url: &str) {
    if !url_https_valida(url) {
        return;
    }
    #[cfg(windows)]
    let _ = Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(not(windows))]
    let _ = Command::new("xdg-open").arg(url).spawn();
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compara_versiones() {
        assert!(es_mas_nueva("v1.2.0", "1.1.9"));
        assert!(es_mas_nueva("1.10.0", "1.9.3"));
        assert!(!es_mas_nueva("v1.1.0", "1.1.0"));
        assert!(!es_mas_nueva("", "1.0.0"));
    }

    #[test]
    fn valida_urls_https_estrictas() {
        assert!(url_https_valida("https://github.com/pilahito/Jano"));
        assert!(!url_https_valida("http://github.com/pilahito/Jano"));
        assert!(!url_https_valida("file:///etc/passwd"));
        assert!(!url_https_valida("https://a.com/x\nmal"));
    }

    #[test]
    fn sha256_vector_nist() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn detecta_instalaciones_de_sistema() {
        use std::path::Path;
        #[cfg(not(target_os = "windows"))]
        {
            for sys in [
                "/usr/bin/jano",
                "/usr/local/bin/jano",
                "/opt/jano/jano",
                "/app/bin/jano",
            ] {
                assert!(ruta_es_de_sistema(Path::new(sys)));
                assert!(es_instalacion_sistema_en(Path::new(sys), true, true));
            }
            let user_bin = Path::new("/home/david/.local/bin/jano");
            assert!(!ruta_es_de_sistema(user_bin));
            assert!(!es_instalacion_sistema_en(user_bin, true, true));
            assert!(es_instalacion_sistema_en(user_bin, false, true));
            assert!(es_instalacion_sistema_en(user_bin, true, false));
        }
        #[cfg(target_os = "windows")]
        {
            let sys = Path::new(r"C:\Program Files\Jano\jano.exe");
            assert!(ruta_es_de_sistema(sys));
            assert!(es_instalacion_sistema_en(sys, true, true));
            let user_bin = Path::new(r"C:\Users\david\Apps\Jano\jano.exe");
            assert!(!ruta_es_de_sistema(user_bin));
            assert!(!es_instalacion_sistema_en(user_bin, true, true));
            assert!(es_instalacion_sistema_en(user_bin, false, true));
            assert!(es_instalacion_sistema_en(user_bin, true, false));
        }

        assert!(ruta_es_de_sistema_windows(r"C:\Program Files\Jano\jano.exe"));
        assert!(ruta_es_de_sistema_windows(r"C:\Program Files (x86)\Jano\jano.exe"));
        assert!(ruta_es_de_sistema_windows(r"C:\Windows\System32\jano.exe"));
        assert!(!ruta_es_de_sistema_windows(r"C:\Users\david\Apps\Jano\jano.exe"));

        assert_eq!(nombre_binario_para_os(false), "jano-linux-x86_64");
        assert_eq!(nombre_binario_para_os(true), "jano-windows-x86_64.exe");
    }
}
