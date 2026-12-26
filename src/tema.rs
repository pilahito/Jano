//! Colores de la interfaz: oscuro, claro o los del tema del sistema.
//! El tema del sistema se lee de:
//!  1. end4 / illogical-impulse: ~/.local/state/quickshell/user/generated/colors.json (Material You)
//!  2. GTK 4 / GTK 3: @define-color de ~/.config/gtk-4.0/gtk.css (y sus @import), como libadwaita.
use eframe::egui::{self, Color32};
#[cfg(any(not(target_os = "windows"), test))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::RwLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paleta {
    pub fondo: Color32,
    pub panel: Color32,
    pub panel_hover: Color32,
    pub borde: Color32,
    pub acento: Color32,
    pub texto: Color32,
    pub tenue: Color32,
    pub boton: Color32,
    pub boton_texto: Color32,
    pub ok: Color32,
    pub aviso: Color32,
    pub peligro: Color32,
    pub oscuro: bool,
}

pub const OSCURA: Paleta = Paleta {
    fondo: Color32::from_rgb(14, 20, 29),
    panel: Color32::from_rgb(20, 28, 40),
    panel_hover: Color32::from_rgb(28, 39, 56),
    borde: Color32::from_rgb(38, 52, 74),
    acento: Color32::from_rgb(142, 184, 239),
    texto: Color32::from_rgb(219, 232, 255),
    tenue: Color32::from_rgb(138, 155, 184),
    boton: Color32::from_rgb(60, 116, 154),
    boton_texto: Color32::WHITE,
    ok: Color32::from_rgb(95, 211, 154),
    aviso: Color32::from_rgb(242, 193, 78),
    peligro: Color32::from_rgb(224, 82, 82),
    oscuro: true,
};

pub const CLARA: Paleta = Paleta {
    fondo: Color32::from_rgb(244, 246, 250),
    panel: Color32::from_rgb(255, 255, 255),
    panel_hover: Color32::from_rgb(232, 238, 248),
    borde: Color32::from_rgb(206, 214, 228),
    acento: Color32::from_rgb(46, 112, 200),
    texto: Color32::from_rgb(24, 30, 42),
    tenue: Color32::from_rgb(98, 110, 132),
    boton: Color32::from_rgb(46, 112, 200),
    boton_texto: Color32::WHITE,
    ok: Color32::from_rgb(30, 150, 96),
    aviso: Color32::from_rgb(176, 120, 10),
    peligro: Color32::from_rgb(200, 50, 50),
    oscuro: false,
};

static PAL: RwLock<Paleta> = RwLock::new(OSCURA);

/// Paleta en uso.
pub fn c() -> Paleta {
    *PAL.read().unwrap_or_else(|e| e.into_inner())
}

pub fn hex(s: &str) -> Option<Color32> {
    let h = s.trim().trim_start_matches('#');
    if h.len() < 6 || !h.is_char_boundary(6) { return None; }
    let v = u32::from_str_radix(&h[..6], 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

fn mezcla(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

fn luz(c: Color32) -> f32 {
    (0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32) / 255.0
}

/// Construye la paleta a partir de los colores base del sistema.
#[cfg(any(not(target_os = "windows"), test))]
fn construir(fondo: Color32, panel: Color32, texto: Color32, acento: Color32, boton: Color32, boton_texto: Color32, peligro: Option<Color32>) -> Paleta {
    let oscuro = luz(fondo) < 0.5;
    let base = if oscuro { OSCURA } else { CLARA };
    Paleta {
        fondo, panel,
        panel_hover: mezcla(panel, texto, 0.07),
        borde: mezcla(panel, texto, 0.16),
        acento, texto,
        tenue: mezcla(texto, fondo, 0.38),
        boton, boton_texto,
        ok: base.ok, aviso: base.aviso,
        peligro: peligro.unwrap_or(base.peligro),
        oscuro,
    }
}

fn home() -> PathBuf {
    #[cfg(windows)]
    return PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Temp".into()));
    #[cfg(not(windows))]
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
}

/// Archivos de los que sale el tema del sistema (para vigilar si cambian).
pub fn archivos_sistema() -> Vec<PathBuf> {
    let h = home();
    vec![
        h.join(".local/state/quickshell/user/generated/colors.json"),
        h.join(".config/gtk-4.0/gtk.css"),
        h.join(".config/gtk-3.0/gtk.css"),
    ]
}

/// Paleta Material You de end4 (colors.json con claves "background", "primary"…).
#[cfg(any(not(target_os = "windows"), test))]
pub fn desde_material(texto: &str) -> Option<Paleta> {
    let v: serde_json::Value = serde_json::from_str(texto).ok()?;
    let g = |k: &str| v.get(k).and_then(|x| x.as_str()).and_then(hex);
    let fondo = g("background")?;
    Some(construir(
        fondo,
        g("surface_container").or_else(|| g("surfaceContainer")).unwrap_or(fondo),
        g("on_background").or_else(|| g("onBackground"))?,
        g("primary")?,
        g("primary")?,
        g("on_primary").or_else(|| g("onPrimary")).unwrap_or(Color32::BLACK),
        g("error"),
    ))
}

/// Lee los @define-color de un CSS de GTK siguiendo sus @import (máx. 4 niveles).
#[cfg(any(not(target_os = "windows"), test))]
fn colores_gtk(ruta: &Path, prof: u8, out: &mut std::collections::HashMap<String, Color32>) {
    if prof > 4 { return; }
    let Ok(t) = std::fs::read_to_string(ruta) else { return };
    for l in t.lines() {
        let l = l.trim();
        if let Some(r) = l.strip_prefix("@import url(") {
            let f = r.trim_end_matches(';').trim_end_matches(')').trim_matches(|c| c == '"' || c == '\'');
            let f = f.trim_start_matches("file://");
            let p = if Path::new(f).is_absolute() { PathBuf::from(f) } else { ruta.parent().unwrap_or(Path::new("/")).join(f) };
            colores_gtk(&p, prof + 1, out);
        } else if let Some(r) = l.strip_prefix("@define-color ") {
            let mut partes = r.trim_end_matches(';').splitn(2, ' ');
            if let (Some(n), Some(val)) = (partes.next(), partes.next()) {
                if let Some(col) = hex(val) { out.insert(n.to_string(), col); }
            }
        }
    }
}

#[cfg(any(not(target_os = "windows"), test))]
pub fn desde_gtk(ruta: &Path) -> Option<Paleta> {
    let mut m = std::collections::HashMap::new();
    colores_gtk(ruta, 0, &mut m);
    let g = |k: &str| m.get(k).copied();
    let fondo = g("window_bg_color")?;
    let texto = g("window_fg_color")?;
    Some(construir(
        fondo,
        g("card_bg_color").or(g("popover_bg_color")).or(g("headerbar_bg_color")).unwrap_or(fondo),
        texto,
        g("accent_color").or(g("accent_bg_color"))?,
        g("accent_bg_color").or(g("accent_color"))?,
        g("accent_fg_color").unwrap_or(Color32::WHITE),
        g("destructive_bg_color").or(g("error_bg_color")),
    ))
}

/// Convierte un DWORD ABGR de Windows (`HKCU\...\DWM\AccentColor`) a `Color32`.
#[cfg(any(target_os = "windows", test))]
pub fn color_abgr_windows(val: u32) -> Color32 {
    Color32::from_rgb((val & 0xFF) as u8, ((val >> 8) & 0xFF) as u8, ((val >> 16) & 0xFF) as u8)
}

/// Tema del sistema, si se encuentra.
#[cfg(target_os = "windows")]
pub fn del_sistema() -> Option<Paleta> {
    use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
    let claro = crate::win::reg_read_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "AppsUseLightTheme",
    )
    .map(|v| v != 0);
    let mut p = match claro {
        Some(true) => CLARA,
        Some(false) => OSCURA,
        None => return None,
    };
    if let Some(abgr) = crate::win::reg_read_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\DWM",
        "AccentColor",
    ) {
        let a = color_abgr_windows(abgr);
        p.acento = a;
        p.boton = a;
        p.boton_texto = if luz(a) > 0.55 { Color32::BLACK } else { Color32::WHITE };
    }
    Some(p)
}

#[cfg(not(target_os = "windows"))]
pub fn del_sistema() -> Option<Paleta> {
    let a = archivos_sistema();
    std::fs::read_to_string(&a[0]).ok().and_then(|t| desde_material(&t))
        .or_else(|| desde_gtk(&a[1]))
        .or_else(|| desde_gtk(&a[2]))
}

/// Elige la paleta según el ajuste ("sistema", "oscuro" o "claro") y la aplica a egui.
/// `acento` ("#rrggbb") sustituye el color de acento y de los botones; vacío = el del tema.
pub fn aplicar(ctx: &egui::Context, modo: &str, acento: &str) {
    let mut p = match modo {
        "claro" => CLARA,
        "oscuro" => OSCURA,
        _ => del_sistema().unwrap_or(OSCURA),
    };
    if let Some(a) = hex(acento) {
        p.acento = a;
        p.boton = a;
        p.boton_texto = if luz(a) > 0.55 { Color32::BLACK } else { Color32::WHITE };
    }
    *PAL.write().unwrap_or_else(|e| e.into_inner()) = p;
    let mut v = if p.oscuro { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.fondo;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.fondo;
    v.override_text_color = Some(p.texto);
    v.selection.bg_fill = p.boton;
    v.hyperlink_color = p.acento;
    v.widgets.inactive.weak_bg_fill = p.panel_hover;
    v.widgets.hovered.weak_bg_fill = mezcla(p.panel_hover, p.texto, 0.08);
    v.window_stroke = egui::Stroke::new(1.0_f32, p.borde);
    ctx.set_visuals(v);
}

/// Momento de la última modificación de los archivos del tema (para seguir cambios en vivo).
pub fn huella() -> u128 {
    archivos_sistema().iter()
        .filter_map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis()).sum()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_gtk_con_import() {
        let d = std::env::temp_dir().join(format!("jano-tema-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("gtk.css"), "@import url(\"otro.css\");\n").unwrap();
        std::fs::write(d.join("otro.css"), "@define-color window_bg_color #121318;\n@define-color window_fg_color #e3e1e9;\n@define-color accent_color #b9c3ff;\n").unwrap();
        let p = desde_gtk(&d.join("gtk.css")).unwrap();
        assert!(p.oscuro);
        assert_eq!(p.acento, Color32::from_rgb(0xb9, 0xc3, 0xff));
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn lee_material() {
        let p = desde_material(r##"{"background":"#fdf8ff","on_background":"#1b1b21","primary":"#4a5ba9","on_primary":"#ffffff"}"##).unwrap();
        assert!(!p.oscuro);
    }

    #[test]
    fn convierte_acento_abgr_de_windows() {
        assert_eq!(color_abgr_windows(0xFF_C0_80_40), Color32::from_rgb(0x40, 0x80, 0xC0));
    }
}
