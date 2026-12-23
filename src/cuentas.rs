//! Lógica de cambio de cuenta. Nunca cierra sesión en Epic: solo intercambia la sesión guardada
//! con el launcher cerrado. Si hay un juego de Epic abierto (p. ej. Fortnite), no toca nada.
use crate::i18n::{t, tf};
use crate::llavero::{self, EPIC, MIO};
#[cfg(not(windows))]
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const COPIA_ORIGINAL: &str = "_copia-original";

#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub cuenta_id: String,
    /// Fecha en que caduca la sesión guardada ("dd/mm hh:mm"), si se conoce.
    pub caduca: Option<String>,
}

/// Saca el id de cuenta y la caducidad del refresh token del JSON de sesión (sin mostrar tokens).
pub fn info(secreto: &str) -> Info {
    let v: serde_json::Value = serde_json::from_str(secreto).unwrap_or_default();
    let at = &v["access_token"];
    let ahora_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    // Si la fecha ya pasó, Epic la renueva al abrir la cuenta: no se muestra para no confundir.
    #[cfg(unix)]
    let caduca = at["refresh_expires_at_ms"].as_i64().filter(|ms| *ms > ahora_ms).map(|ms| {
        let o = Command::new("date").args(["-d", &format!("@{}", ms / 1000), "+%d/%m %H:%M"]).output();
        o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
    });
    #[cfg(not(unix))]
    let caduca = at["refresh_expires_at_ms"].as_i64().filter(|ms| *ms > ahora_ms).map(|ms| format!("Unix {}", ms / 1000));
    Info { cuenta_id: at["account_id"].as_str().unwrap_or("").to_string(), caduca }
}

/// Detecta procesos de juegos, no nombres escritos en una terminal.
pub fn juego_abierto() -> bool { crate::procesos::juego() }

pub fn launcher_abierto() -> bool { crate::procesos::abierto(crate::procesos::Objetivo::Epic) }

fn cerrar_launcher() -> Result<(), String> {
    if !launcher_abierto() {
        return Ok(());
    }
    if crate::procesos::pedir_cierre_ventanas(crate::procesos::Objetivo::Epic).unwrap_or(0)>0 {
        let hasta=Instant::now()+Duration::from_secs(3);
        while launcher_abierto() && Instant::now()<hasta { std::thread::sleep(Duration::from_millis(150)); }
        if !launcher_abierto() { return Ok(()); }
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

#[derive(Debug,PartialEq,Eq)]
enum Arranque { Visible, SinVentana, SinCompositor, SinProceso }
fn estado_arranque(proceso:bool, visible:Option<bool>)->Arranque {
    match (proceso,visible) {
        (true,Some(true))=>Arranque::Visible,
        (true,Some(false))=>Arranque::SinVentana,
        (true,None)=>Arranque::SinCompositor,
        _=>Arranque::SinProceso,
    }
}
fn abrir_launcher() -> Result<Arranque,String> {
    #[cfg(windows)]
    {
        return Err("El cambio de sesión de Epic Games en Windows aún no está soportado; Steam, Minecraft y la importación sí funcionan.".into());
    }
    #[cfg(not(windows))]
    {
        let solicitar=Command::new("gtk-launch").arg("epic-games-launcher")
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        if !solicitar.is_ok_and(|s|s.success()) {
            Command::new("setsid").args(["-f","EpicGamesLauncher"])
                .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
                .status().ok().filter(|s|s.success()).ok_or_else(||t("No se pudo iniciar Epic Games Launcher."))?;
        }
        let limite=Instant::now()+Duration::from_secs(9);
        loop {
            let hay=launcher_abierto();
            let estado=estado_arranque(hay, crate::procesos::ventana_visible(crate::procesos::Objetivo::Epic));
            if matches!(estado,Arranque::Visible|Arranque::SinCompositor) || Instant::now()>=limite {return Ok(estado);}
            std::thread::sleep(Duration::from_millis(350));
        }
    }
}
fn aviso_arranque(a:Arranque)->Result<String,String>{
    match a {
        Arranque::Visible=>Ok(t("Ventana de Epic abierta. Comprueba el perfil en el launcher.")),
        Arranque::SinVentana=>Err(t("Epic está ejecutándose, pero Jano no ve su ventana. Prueba «Mostrar Epic».")),
        Arranque::SinCompositor=>Ok(t("Epic está ejecutándose. No se pudo comprobar su ventana.")),
        Arranque::SinProceso=>Err(t("Epic no se mantuvo abierto. Prueba «Mostrar Epic».")),
    }
}
pub fn mostrar_epic()->Result<String,String>{aviso_arranque(abrir_launcher()?)}
#[cfg(test)]
#[test]
fn no_confunde_proceso_con_ventana(){
    assert_eq!(estado_arranque(true,Some(false)),Arranque::SinVentana);
    assert_eq!(estado_arranque(true,Some(true)),Arranque::Visible);
    assert_eq!(estado_arranque(true,None),Arranque::SinCompositor);
    assert_eq!(estado_arranque(false,Some(false)),Arranque::SinProceso);
}

fn atrib(nombre: &str) -> [(&'static str, &str); 2] {
    [("service", MIO), ("username", nombre)]
}

pub fn sesion_actual() -> Option<String> {
    llavero::leer(&EPIC)
}

pub fn sesion_de(nombre: &str) -> Option<String> {
    llavero::leer(&atrib(nombre))
}

pub fn guardar(nombre: &str, secreto: &str) -> Result<(), String> {
    let nombre = nombre.trim();
    if nombre.is_empty() || nombre.contains(char::is_control) {
        return Err(t("Pon un nombre para la cuenta."));
    }
    llavero::escribir(&format!("Epic Games — {nombre} (TitanOS)"), &atrib(nombre), secreto)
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
        .unwrap_or_else(|| format!("sin-nombre-{}", cuenta_id.chars().take(6).collect::<String>()))
}

/// Antes de cambiar, actualiza la copia de la cuenta activa (su token rota a menudo).
fn autoguardar_activa() -> Option<String> {
    let s = sesion_actual()?;
    let id = info(&s).cuenta_id;
    let lista: Vec<(String, String)> = llavero::guardadas()
        .into_iter()
        .map(|n| { let i = sesion_de(&n).map(|x| info(&x).cuenta_id).unwrap_or_default(); (n, i) })
        .collect();
    let nombre = nombre_para(&id, &lista);
    guardar(&nombre, &s).ok().map(|_| nombre)
}

pub fn cambiar(nombre: &str) -> Result<String, String> { cambiar_con_cierre(nombre,false) }

pub fn cambiar_con_cierre(nombre: &str, cerrar_fortnite: bool) -> Result<String, String> {
    use crate::procesos::{self,Objetivo};
    let destino = sesion_de(nombre).ok_or(tf("No existe la cuenta «{}».", &[nombre]))?;
    if procesos::otro_juego() {
        return Err(t("Cierra el otro juego de Epic antes de cambiar de cuenta."));
    }
    if procesos::abierto(Objetivo::Fortnite) {
        if !cerrar_fortnite {
            return Err(t("Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta."));
        }
        let aviso=||t("Fortnite no respondió al cierre. Usa «Forzar cierre de Fortnite» y vuelve a intentarlo.");
        if procesos::pedir_cierre_ventanas(Objetivo::Fortnite).ok().filter(|n|*n>0).is_none() {
            return Err(aviso());
        }
        let hasta=Instant::now()+Duration::from_secs(12);
        while procesos::abierto(Objetivo::Fortnite) && Instant::now()<hasta {
            std::thread::sleep(Duration::from_millis(150));
        }
        if procesos::abierto(Objetivo::Fortnite) { return Err(aviso()); }
    }
    if juego_abierto() { return Err(t("Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.")); }
    cerrar_launcher()?;
    if juego_abierto() { return Err(t("Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.")); }
    copia_original();
    autoguardar_activa();
    llavero::escribir(&format!("keyring:credentials@{}", EPIC[0].1), &EPIC, &destino)?;
    let prefijo=tf("«{}» elegida en este PC.", &[nombre]);
    mostrar_epic().map(|m|format!("{prefijo} {m}")).map_err(|m|format!("{prefijo} {m}"))
}

/// Deja Epic listo para entrar con otra cuenta (sin cerrar sesión en los servidores de Epic).
pub fn nueva() -> Result<String, String> {
    if juego_abierto() {
        return Err(t("Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta."));
    }
    copia_original();
    cerrar_launcher()?;
    let anterior = autoguardar_activa();
    let _ = llavero::borrar(&EPIC);
    mostrar_epic()?;
    Ok(format!(
        "Guardada «{}». Entra en Epic con la otra cuenta y luego pulsa «Guardar la cuenta actual».",
        anterior.unwrap_or_else(|| "la anterior".into())
    ))
}

/// Tras `nueva()`, espera a que la persona inicie sesión en la ventana de Epic y guarda esa
/// sesión con el nombre elegido. La contraseña la escribe en Epic: esta app nunca la ve.
pub fn esperar_y_guardar(nombre: &str, cancelar: &std::sync::atomic::AtomicBool) -> Result<String, String> {
    let nombre = nombre.trim();
    let inicio = Instant::now();
    while inicio.elapsed() < Duration::from_secs(15 * 60) {
        if cancelar.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(t("Inicio de sesión cancelado. Si ya habías entrado, pulsa «Guardar la cuenta actual»."));
        }
        if let Some(s) = sesion_actual() {
            let id = info(&s).cuenta_id;
            if !id.is_empty() {
                // ¿Es una cuenta que ya estaba guardada con otro nombre? Entonces se actualiza esa.
                let ya = llavero::guardadas().into_iter()
                    .filter(|n| n != COPIA_ORIGINAL && n != nombre)
                    .find(|n| sesion_de(n).map(|x| info(&x).cuenta_id).as_deref() == Some(id.as_str()));
                return match ya {
                    Some(otro) => { guardar(&otro, &s)?; Ok(tf("Esa cuenta ya estaba guardada como «{}»: la he actualizado.", &[&otro])) }
                    None => { guardar(nombre, &s)?; Ok(tf("Sesión iniciada y guardada como «{}».", &[nombre])) }
                };
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err(t("Pasaron 15 minutos sin iniciar sesión. Vuelve a intentarlo."))
}

/// Cambia el nombre de una cuenta guardada (copia la sesión con el nombre nuevo y borra la vieja).
pub fn renombrar(viejo: &str, nuevo: &str) -> Result<(), String> {
    let nuevo = nuevo.trim();
    if nuevo == viejo {
        return Ok(());
    }
    if llavero::guardadas().iter().any(|n| n == nuevo) {
        return Err(tf("Ya hay una cuenta llamada «{}». Elige otro nombre.", &[nuevo]));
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
    fn nombre_para_reutiliza_la_copia_de_la_misma_cuenta() {
        let g = vec![("Pilahito".to_string(), "abc".to_string()), (COPIA_ORIGINAL.to_string(), "abc".to_string())];
        assert_eq!(nombre_para("abc", &g), "Pilahito");
        assert_eq!(nombre_para("zzz999", &g), "sin-nombre-zzz999");
    }

    #[test]
    fn lee_los_nombres_de_secret_tool_sin_el_secreto() {
        let salida = "[/org/x/1]\nlabel = Epic\nsecret = {\"token\":\"NO\"}\nattribute.service = titan-epic-cuentas\nattribute.username = Pilahito\n[/org/x/2]\nattribute.username = MisterPelao\n";
        assert_eq!(crate::llavero::nombres_de(salida), vec!["MisterPelao", "Pilahito"]);
    }
}
