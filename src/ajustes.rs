//! Ajustes de Jano en ~/.config/jano/ajustes.json y nombres propios de cuentas en alias.json.
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Ajustes {
    /// "auto", "es", "en", "zh" o "hi".
    pub idioma: String,
    /// "sistema", "oscuro" o "claro".
    pub tema: String,
    /// Buscar versiones nuevas en GitHub al abrir.
    pub actualizaciones: bool,
    /// Última plataforma abierta: "epic", "steam" o "minecraft".
    pub plataforma: String,
    /// Color de acento propio en hex ("#rrggbb"); vacío = el del tema.
    pub acento: String,
    /// Tamaño de las tarjetas: "compacto", "normal" o "grande".
    pub tamano: String,
    /// Cuentas favoritas (claves): salen primero y con estrella.
    pub favoritas: Vec<String>,
    /// Color propio del avatar de cada cuenta (clave -> "#rrggbb").
    pub colores: HashMap<String, String>,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            idioma: "auto".into(), tema: "sistema".into(), actualizaciones: true, plataforma: "epic".into(),
            acento: String::new(), tamano: "normal".into(), favoritas: Vec::new(), colores: HashMap::new(),
        }
    }
}

pub fn carpeta() -> PathBuf {
    let h = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()));
    let nueva = h.join(".config/jano");
    // Migración desde el nombre anterior (Cuentas de Epic).
    let vieja = h.join(".config/cuentas-epic");
    if !nueva.exists() && vieja.exists() { let _ = std::fs::rename(&vieja, &nueva); }
    let _ = std::fs::create_dir_all(nueva.join("iconos"));
    nueva
}

pub fn desde_json(v: &serde_json::Value) -> Ajustes {
    let d = Ajustes::default();
    let s = |k: &str, def: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or(def).to_string();
    Ajustes {
        idioma: s("idioma", &d.idioma),
        tema: s("tema", &d.tema),
        actualizaciones: v.get("actualizaciones").and_then(|x| x.as_bool()).unwrap_or(d.actualizaciones),
        plataforma: s("plataforma", &d.plataforma),
        acento: s("acento", ""),
        tamano: s("tamano", &d.tamano),
        favoritas: v.get("favoritas").and_then(|x| serde_json::from_value(x.clone()).ok()).unwrap_or_default(),
        colores: v.get("colores").and_then(|x| serde_json::from_value(x.clone()).ok()).unwrap_or_default(),
    }
}

pub fn a_json(a: &Ajustes) -> serde_json::Value {
    serde_json::json!({
        "idioma": a.idioma, "tema": a.tema, "actualizaciones": a.actualizaciones, "plataforma": a.plataforma,
        "acento": a.acento, "tamano": a.tamano, "favoritas": a.favoritas, "colores": a.colores,
    })
}

pub fn cargar() -> Ajustes {
    std::fs::read_to_string(carpeta().join("ajustes.json")).ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .map(|v| desde_json(&v))
        .unwrap_or_default()
}

pub fn guardar(a: &Ajustes) {
    if let Ok(t) = serde_json::to_string_pretty(&a_json(a)) { let _ = std::fs::write(carpeta().join("ajustes.json"), t); }
}

/// Nombres que la persona puso a cuentas que no se guardan con nombre (p. ej. Steam: "steam:<id>").
pub fn alias() -> HashMap<String, String> {
    std::fs::read_to_string(carpeta().join("alias.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn poner_alias(clave: &str, nombre: &str) {
    let mut m = alias();
    if nombre.trim().is_empty() { m.remove(clave); } else { m.insert(clave.to_string(), nombre.trim().to_string()); }
    if let Ok(t) = serde_json::to_string_pretty(&m) { let _ = std::fs::write(carpeta().join("alias.json"), t); }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ajustes_viejos_siguen_valiendo() {
        // Un ajustes.json de la 1.1.0 (sin los campos nuevos) carga con valores por defecto.
        let v: serde_json::Value = serde_json::from_str(r#"{"idioma":"es","tema":"oscuro","actualizaciones":false,"plataforma":"steam"}"#).unwrap();
        let a = desde_json(&v);
        assert_eq!(a.plataforma, "steam");
        assert_eq!(a.tamano, "normal");
        assert!(a.acento.is_empty() && a.favoritas.is_empty());
    }

    #[test]
    fn ida_y_vuelta() {
        let mut a = Ajustes::default();
        a.acento = "#5ff2c0".into();
        a.favoritas = vec!["Pilahito".into()];
        a.colores.insert("steam:1".into(), "#ff6b8a".into());
        assert_eq!(desde_json(&a_json(&a)), a);
    }
}
