//! Actualizaciones desde las releases de GitHub. Solo avisa; instala únicamente si la persona
//! pulsa «Instalar», y comprueba la suma SHA-256 publicada junto al binario antes de reemplazarlo.
use crate::i18n::{t, tf};
use std::io::Read;
use std::process::Command;

pub const REPO: &str = "pilahito/Jano";
pub const ACTUAL: &str = env!("CARGO_PKG_VERSION");
const BINARIO: &str = "jano-linux-x86_64";

#[derive(Clone, Debug)]
pub struct Version {
    pub etiqueta: String,
    pub pagina: String,
    pub binario: Option<String>,
    pub suma: Option<String>,
}

fn numeros(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-']).map_while(|x| x.parse().ok()).collect()
}

/// ¿`otra` es más nueva que `actual`?
pub fn es_mas_nueva(otra: &str, actual: &str) -> bool {
    let (a, b) = (numeros(otra), numeros(actual));
    !a.is_empty() && a > b
}

fn pedir(url: &str) -> Result<ureq::Response, ureq::Error> {
    ureq::get(url).set("User-Agent", &format!("Jano/{ACTUAL}")).timeout(std::time::Duration::from_secs(15)).call()
}

/// Busca la última release. Ok(None) si ya está al día (o el repo aún no tiene releases).
pub fn buscar() -> Result<Option<Version>, String> {
    let r = match pedir(&format!("https://api.github.com/repos/{REPO}/releases/latest")) {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(e) => return Err(tf("No he podido comprobar actualizaciones: {}", &[&e.to_string()])),
    };
    let v: serde_json::Value = r.into_json().map_err(|e| e.to_string())?;
    let etiqueta = v["tag_name"].as_str().unwrap_or("").to_string();
    if !es_mas_nueva(&etiqueta, ACTUAL) { return Ok(None); }
    let url_de = |n: &str| v["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"] == n)).and_then(|x| x["browser_download_url"].as_str()).map(String::from);
    Ok(Some(Version {
        pagina: v["html_url"].as_str().unwrap_or("").to_string(),
        binario: url_de(BINARIO),
        suma: url_de(&format!("{BINARIO}.sha256")),
        etiqueta,
    }))
}

/// Descarga, verifica y reemplaza el ejecutable actual. Hay que reiniciar Jano después.
pub fn instalar(v: &Version) -> Result<String, String> {
    let (Some(bin), Some(suma)) = (&v.binario, &v.suma) else {
        return Err(t("Esta versión no trae binario para Linux; ábrela en GitHub."));
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let nuevo = exe.with_extension("nuevo");
    let mut datos = Vec::new();
    pedir(bin).map_err(|e| e.to_string())?.into_reader().take(200 * 1024 * 1024).read_to_end(&mut datos).map_err(|e| e.to_string())?;
    let esperada = pedir(suma).map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let esperada = esperada.split_whitespace().next().unwrap_or("").to_lowercase();
    std::fs::write(&nuevo, &datos).map_err(|e| e.to_string())?;
    let o = Command::new("sha256sum").arg(&nuevo).output().map_err(|e| e.to_string())?;
    let real = String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap_or("").to_string();
    if esperada.len() != 64 || real != esperada {
        let _ = std::fs::remove_file(&nuevo);
        return Err(t("La descarga no coincide con la suma SHA-256 publicada; no la instalo."));
    }
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&nuevo, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    let copia = exe.with_extension("anterior");
    let _ = std::fs::copy(&exe, &copia);
    std::fs::rename(&nuevo, &exe).map_err(|e| e.to_string())?;
    Ok(tf("Versión {} instalada. Cierra y vuelve a abrir Jano.", &[&v.etiqueta]))
}

/// Abre una URL en el navegador.
pub fn abrir_url(url: &str) {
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
}
