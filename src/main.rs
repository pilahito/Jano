#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
//! Jano — cambia de cuenta de Epic Games, Heroic, Steam y Minecraft sin cerrar sesión.
//! Interfaz al estilo de TcNo Account Switcher: cuadrícula de cuentas, doble clic para entrar.
//! Uso: jano                                              -> ventana
//!      jano list [--platform ...] [--json]                 -> lista cuentas
//!      jano switch <plataforma> <cuenta> [--launch] [--game APP] [--json]
//!      jano status [--json]                                -> cuenta activa por plataforma
//!      Legacy: jano lista | cambiar N | heroic lista | heroic cambiar N | heroic abrir [APP]
mod actualizar;
mod ajustes;
mod cli;
mod cuentas;
mod galeria;
mod heroic;
mod i18n;
mod iconos;
mod kaspersky;
mod llavero;
mod minecraft;
mod procesos;
mod steam;
mod tema;
mod vdf;
#[cfg(target_os = "windows")]
mod win;

use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, Stroke, Vec2};
use i18n::{t, tf};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use tema::c;

const AYUDA_PRESENCIA_EPIC:&str="https://www.epicgames.com/help/c-32735058/c-36403860/why-am-i-still-showing-as-away-in-the-epic-games-launcher-after-logging-out-a25683191";
const AYUDA_SESIONES_EPIC:&str="https://www.epicgames.com/help/c-45487929/c-38978022/como-cierro-la-sesion-en-todos-los-dispositivos-y-todas-las-sesiones-iniciadas-de-mi-cuenta-de-epic-games-a15959104?lang=es-ES";

const TARJETA: Vec2 = Vec2::new(150.0, 172.0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Plataforma {
    Epic,
    Steam,
    Minecraft,
    Heroic,
}

impl Plataforma {
    fn nombre(self) -> &'static str {
        match self {
            Plataforma::Epic => "Epic Games",
            Plataforma::Steam => "Steam",
            Plataforma::Minecraft => "Minecraft",
            Plataforma::Heroic => "Heroic",
        }
    }
    /// Color del punto de cada plataforma en el selector (sin logotipos de marca).
    fn color(self) -> Color32 {
        match self {
            Plataforma::Epic => Color32::from_rgb(200, 205, 215),
            Plataforma::Steam => Color32::from_rgb(102, 192, 244),
            Plataforma::Minecraft => Color32::from_rgb(98, 180, 76),
            Plataforma::Heroic => Color32::from_rgb(156, 114, 244),
        }
    }
    const TODAS: [Plataforma; 4] = [
        Plataforma::Epic,
        Plataforma::Steam,
        Plataforma::Minecraft,
        Plataforma::Heroic,
    ];

    fn clave(self) -> &'static str {
        match self {
            Plataforma::Epic => "epic",
            Plataforma::Steam => "steam",
            Plataforma::Minecraft => "minecraft",
            Plataforma::Heroic => "heroic",
        }
    }
}

struct Cuenta {
    /// Clave para iconos y alias (Epic: el nombre guardado; Steam: "steam:<id>"; Minecraft: "mc:<id>"; Heroic: "heroic:<nombre>").
    clave: String,
    nombre: String,
    activa: bool,
    estado: String,
    steam: Option<steam::CuentaSteam>,
    mc: Option<minecraft::CuentaMc>,
    heroic: Option<heroic::HeroicAccount>,
}

struct SnapshotPlataforma {
    plataforma: Plataforma,
    cuentas: Vec<Cuenta>,
    alias: HashMap<String, String>,
    juego: bool,
    fortnite: bool,
    otro_juego: bool,
    launcher: bool,
    steam_instalado: bool,
    mc_instalado: bool,
    heroic_instalado: bool,
    epic_para_heroic: Vec<String>,
}

struct EstadoVivo {
    plataforma: Plataforma,
    juego: bool,
    fortnite: bool,
    otro_juego: bool,
    launcher: bool,
    huella_tema: u128,
    tiene_tema_sistema: bool,
}

enum DestinoArchivo {
    Cuenta(String),
    Galeria(String),
    Kaspersky,
}

enum PostAccion {
    RenombrarMeta { vieja: String, nueva: String },
    IconoListo { clave: String, ruta_png: String },
}

struct ResultadoTarea {
    resultado: Result<String, String>,
    post: Option<PostAccion>,
}

#[derive(Default)]
struct CacheExistentes {
    epic: Vec<String>,
    steam: Vec<String>,
    mc: Vec<String>,
}

type GaleriaPayload = (Vec<galeria::Candidato>, Vec<String>);
type KasperskyInitPayload = (Vec<kaspersky::CuentaDetectada>, CacheExistentes);
type KasperskyAnalisisPayload = Result<(Vec<kaspersky::CuentaDetectada>, String), String>;

/// Colores para el acento de la app y el avatar de cada cuenta.
const COLORES: [(&str, &str); 6] = [
    ("Jade", "#3ecf9e"), ("Azul", "#3d8bfd"), ("Violeta", "#9b6bff"),
    ("Rosa", "#ff6b9d"), ("Naranja", "#ff8a3d"), ("Rojo", "#e05252"),
];

/// Estrella rellena hecha con triángulos (la fuente de egui no trae ★).
fn estrella(p: &egui::Painter, centro: egui::Pos2, r: f32, color: Color32) {
    let punto = |ang: f32, rad: f32| centro + Vec2::new(ang.to_radians().cos(), ang.to_radians().sin()) * rad;
    let fuera: Vec<egui::Pos2> = (0..5).map(|i| punto(-90.0 + 72.0 * i as f32, r)).collect();
    let dentro: Vec<egui::Pos2> = (0..5).map(|i| punto(-54.0 + 72.0 * i as f32, r * 0.45)).collect();
    p.add(egui::Shape::convex_polygon(dentro.clone(), color, Stroke::NONE));
    for i in 0..5 {
        p.add(egui::Shape::convex_polygon(vec![dentro[(i + 4) % 5], fuera[i], dentro[i]], color, Stroke::NONE));
    }
}

enum Dialogo {
    Ninguno,
    Guardar(String),
    Renombrar { clave: String, nuevo: String },
    Borrar(String),
    ForzarCierre(procesos::Objetivo),
    ForzarCierreHeroic,
    CambiarCerrandoFortnite { clave: String, nombre: String, abrir_heroic: bool },
    Galeria { cuenta: String, buscar: String },
    Anadir(String),
    Ajustes,
    Kaspersky { ruta: String, mostrar_otras: bool, vista: Vec<kaspersky::CuentaDetectada>, mensaje: Option<(bool, String)> },
}

struct App {
    plataforma: Plataforma,
    cuentas: Vec<Cuenta>,
    juego: bool,
    fortnite_abierto: bool,
    otro_juego_abierto: bool,
    launcher: bool,
    steam_instalado: bool,
    mc_instalado: bool,
    heroic_instalado: bool,
    epic_para_heroic: Vec<String>,
    instalacion_sistema: bool,
    tiene_tema_sistema: bool,
    seleccion: Option<String>,
    aviso: Option<(bool, String)>,
    tarea: Option<Receiver<ResultadoTarea>>,
    recarga_gen: u64,
    recargando: bool,
    recarga_rx: Option<Receiver<(u64, SnapshotPlataforma)>>,
    sondeo_rx: Option<Receiver<EstadoVivo>>,
    archivo_rx: Option<Receiver<(DestinoArchivo, Option<String>)>>,
    dialogo: Dialogo,
    ajustes: ajustes::Ajustes,
    alias: HashMap<String, String>,
    iconos: HashMap<String, String>,
    texturas: HashMap<String, Option<egui::TextureHandle>>,
    texturas_pendientes: HashSet<String>,
    textura_tx: Sender<(String, Option<egui::ColorImage>)>,
    textura_rx: Receiver<(String, Option<egui::ColorImage>)>,
    galeria: Vec<galeria::Candidato>,
    galeria_rx: Option<Receiver<GaleriaPayload>>,
    papirus: Vec<String>,
    miniaturas: HashMap<std::path::PathBuf, Option<egui::TextureHandle>>,
    miniatura_pendientes: HashSet<std::path::PathBuf>,
    miniatura_tx: Sender<(std::path::PathBuf, Option<egui::ColorImage>)>,
    miniatura_rx: Receiver<(std::path::PathBuf, Option<egui::ColorImage>)>,
    kaspersky_existentes: CacheExistentes,
    kaspersky_init_rx: Option<Receiver<KasperskyInitPayload>>,
    kaspersky_analisis_rx: Option<Receiver<KasperskyAnalisisPayload>>,
    inicio: Option<(String, Arc<AtomicBool>)>,
    version_nueva: Option<actualizar::Version>,
    version_rx: Option<Receiver<Result<Option<actualizar::Version>, String>>>,
    huella_tema: u128,
    ultima_mirada: f64,
    fuentes: (bool, bool),
}

/// Punto de color dibujado + texto (la fuente de egui no trae el carácter ●).
fn estado(ui: &mut egui::Ui, color: Color32, texto: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 4.5, color);
    ui.label(RichText::new(texto).color(color).size(13.0));
}

/// Color estable por nombre para el avatar.
fn color_de(nombre: &str) -> Color32 {
    let h = nombre.bytes().fold(5381u32, |a, b| a.wrapping_mul(33) ^ b as u32);
    let paleta = [
        Color32::from_rgb(96, 116, 154), Color32::from_rgb(76, 140, 120), Color32::from_rgb(150, 98, 160),
        Color32::from_rgb(196, 120, 70), Color32::from_rgb(70, 130, 190), Color32::from_rgb(170, 80, 96),
    ];
    paleta[(h as usize) % paleta.len()]
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum BotonEpic { Espera, Elegir, EnUso, Cambiar, CerrarYCambiar }
fn boton_epic(ocupado:bool, seleccion:Option<bool>, juego:bool)->BotonEpic {
    match (ocupado,seleccion,juego) {
        (true,_,_)=>BotonEpic::Espera,
        (_,None,_)=>BotonEpic::Elegir,
        (_,Some(true),_)=>BotonEpic::EnUso,
        (_,Some(false),true)=>BotonEpic::CerrarYCambiar,
        _=>BotonEpic::Cambiar,
    }
}
#[cfg(test)]
#[test]
fn boton_epic_no_cierra_la_cuenta_activa_ni_durante_otra_tarea() {
    assert_eq!(boton_epic(false,Some(true),true),BotonEpic::EnUso);
    assert_eq!(boton_epic(true,Some(false),true),BotonEpic::Espera);
    assert_eq!(boton_epic(false,None,false),BotonEpic::Elegir);
    assert_eq!(boton_epic(false,Some(false),true),BotonEpic::CerrarYCambiar);
    assert_eq!(boton_epic(false,Some(false),false),BotonEpic::Cambiar);
}

fn boton_principal(texto: String) -> egui::Button<'static> {
    egui::Button::new(RichText::new(texto).size(15.0).strong().color(c().boton_texto)).fill(c().boton)
}

/// Fuentes del sistema para chino y devanagari (egui solo trae latín).
fn cargar_fuentes(ctx: &egui::Context, cjk: bool, deva: bool) {
    let mut f = egui::FontDefinitions::default();
    let mut extra = |nombre: &str, rutas: &[&str], indice: u32| {
        if let Some(b) = rutas.iter().find_map(|r| std::fs::read(r).ok()) {
            let mut d = egui::FontData::from_owned(b);
            d.index = indice;
            f.font_data.insert(nombre.into(), d);
            for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                f.families.entry(fam).or_default().push(nombre.into());
            }
        }
    };
    if cjk {
        // En NotoSansCJK.ttc la cara 2 es chino simplificado.
        extra("cjk", &["/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc"], 2);
    }
    if deva {
        extra("deva", &["/usr/share/fonts/noto/NotoSansDevanagari-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf", "/usr/share/fonts/google-noto/NotoSansDevanagari-Regular.ttf"], 0);
    }
    ctx.set_fonts(f);
}

/// Construye el estado de la plataforma activa fuera del hilo de UI.
fn cargar_snapshot(plataforma: Plataforma, favoritas: Vec<String>) -> SnapshotPlataforma {
    let alias = ajustes::alias();
    let steam_instalado = steam::instalado();
    let mc_instalado = minecraft::instalado();
    let mut heroic_instalado = false;
    let mut epic_para_heroic = Vec::new();
    let (mut cuentas, juego, fortnite, otro_juego, launcher) = match plataforma {
        Plataforma::Epic => {
            let activa = cuentas::sesion_actual()
                .map(|s| cuentas::info(&s).cuenta_id)
                .unwrap_or_default();
            let list: Vec<Cuenta> = llavero::guardadas()
                .into_iter()
                .filter(|n| n != cuentas::COPIA_ORIGINAL)
                .map(|n| {
                    let info = cuentas::sesion_de(&n)
                        .map(|s| cuentas::info(&s))
                        .unwrap_or(cuentas::Info {
                            cuenta_id: String::new(),
                            caduca: None,
                        });
                    let es = !info.cuenta_id.is_empty() && info.cuenta_id == activa;
                    Cuenta {
                        clave: n.clone(),
                        nombre: n,
                        activa: es,
                        steam: None,
                        mc: None,
                        heroic: None,
                        estado: info
                            .caduca
                            .map(|d| tf("válida hasta {}", &[&d]))
                            .unwrap_or_else(|| t("se renueva al usarla")),
                    }
                })
                .collect();
            let fn_ab = procesos::abierto(procesos::Objetivo::Fortnite);
            let otro = procesos::otro_juego();
            (
                list,
                fn_ab || otro,
                fn_ab,
                otro,
                cuentas::launcher_abierto(),
            )
        }
        Plataforma::Steam => {
            let activa = steam::activa();
            let list = steam::cuentas()
                .into_iter()
                .map(|s| {
                    let clave = format!("steam:{}", s.id);
                    Cuenta {
                        nombre: alias.get(&clave).cloned().unwrap_or_else(|| {
                            if s.persona.is_empty() {
                                s.cuenta.clone()
                            } else {
                                s.persona.clone()
                            }
                        }),
                        activa: !activa.is_empty() && activa.eq_ignore_ascii_case(&s.cuenta),
                        estado: s.cuenta.clone(),
                        clave,
                        steam: Some(s),
                        mc: None,
                        heroic: None,
                    }
                })
                .collect();
            (
                list,
                steam::juego_abierto(),
                false,
                false,
                steam::abierto(),
            )
        }
        Plataforma::Minecraft => {
            let list = minecraft::cuentas()
                .into_iter()
                .map(|m| {
                    let clave = format!("mc:{}", m.id);
                    Cuenta {
                        nombre: alias
                            .get(&clave)
                            .cloned()
                            .unwrap_or_else(|| m.nombre.clone()),
                        activa: m.activa,
                        estado: if m.tipo == "MSA" {
                            "Microsoft".into()
                        } else {
                            m.tipo.clone()
                        },
                        clave,
                        steam: None,
                        mc: Some(m),
                        heroic: None,
                    }
                })
                .collect();
            (
                list,
                minecraft::juego_abierto(),
                false,
                false,
                minecraft::abierto(),
            )
        }
        Plataforma::Heroic => {
            let mgr = heroic::HeroicManager::new();
            heroic_instalado = mgr.is_installed();
            let accounts = mgr.list_accounts();
            let en_heroic: Vec<String> = accounts
                .iter()
                .map(|h| h.name.to_ascii_lowercase())
                .collect();
            epic_para_heroic = llavero::guardadas()
                .into_iter()
                .filter(|n| {
                    n != cuentas::COPIA_ORIGINAL && !en_heroic.contains(&n.to_ascii_lowercase())
                })
                .collect();
            let list = accounts
                .into_iter()
                .map(|h| {
                    let clave = format!("heroic:{}", h.name);
                    let estado = if h.display_name.is_empty() || h.display_name == h.name {
                        h.account_id.chars().take(8).collect::<String>()
                    } else {
                        h.display_name.clone()
                    };
                    Cuenta {
                        nombre: h.name.clone(),
                        activa: h.active,
                        estado,
                        clave,
                        steam: None,
                        mc: None,
                        heroic: Some(h),
                    }
                })
                .collect();
            let fn_ab = procesos::abierto(procesos::Objetivo::Fortnite);
            let otro = procesos::otro_juego();
            (list, fn_ab || otro, fn_ab, otro, mgr.is_running())
        }
    };
    cuentas.sort_by_key(|x| !favoritas.contains(&x.clave));
    SnapshotPlataforma {
        plataforma,
        cuentas,
        alias,
        juego,
        fortnite,
        otro_juego,
        launcher,
        steam_instalado,
        mc_instalado,
        heroic_instalado,
        epic_para_heroic,
    }
}

fn sondear_estado_vivo(plataforma: Plataforma) -> EstadoVivo {
    let (juego, fortnite, otro_juego, launcher) = match plataforma {
        Plataforma::Epic => {
            let fn_ab = procesos::abierto(procesos::Objetivo::Fortnite);
            let otro = procesos::otro_juego();
            (fn_ab || otro, fn_ab, otro, cuentas::launcher_abierto())
        }
        Plataforma::Heroic => {
            let fn_ab = procesos::abierto(procesos::Objetivo::Fortnite);
            let otro = procesos::otro_juego();
            (
                fn_ab || otro,
                fn_ab,
                otro,
                heroic::process::is_heroic_running(),
            )
        }
        Plataforma::Steam => (steam::juego_abierto(), false, false, steam::abierto()),
        Plataforma::Minecraft => (
            minecraft::juego_abierto(),
            false,
            false,
            minecraft::abierto(),
        ),
    };
    EstadoVivo {
        plataforma,
        juego,
        fortnite,
        otro_juego,
        launcher,
        huella_tema: tema::huella(),
        tiene_tema_sistema: tema::del_sistema().is_some(),
    }
}

impl App {
    fn nuevo(cc: &eframe::CreationContext<'_>) -> Self {
        let aj = ajustes::cargar();
        i18n::poner(&aj.idioma);
        tema::aplicar(&cc.egui_ctx, &aj.tema, &aj.acento);
        let plataforma = match aj.plataforma.as_str() {
            "steam" => Plataforma::Steam,
            "minecraft" => Plataforma::Minecraft,
            "heroic" => Plataforma::Heroic,
            _ => Plataforma::Epic,
        };
        let (textura_tx, textura_rx) = mpsc::channel();
        let (miniatura_tx, miniatura_rx) = mpsc::channel();
        let mut a = Self {
            plataforma,
            cuentas: vec![],
            juego: false,
            fortnite_abierto: false,
            otro_juego_abierto: false,
            launcher: false,
            steam_instalado: true,
            mc_instalado: true,
            heroic_instalado: true,
            epic_para_heroic: Vec::new(),
            instalacion_sistema: actualizar::es_instalacion_sistema(),
            tiene_tema_sistema: true,
            seleccion: None,
            aviso: None,
            tarea: None,
            recarga_gen: 0,
            recargando: false,
            recarga_rx: None,
            sondeo_rx: None,
            archivo_rx: None,
            dialogo: Dialogo::Ninguno,
            ajustes: aj,
            alias: HashMap::new(),
            iconos: iconos::cargar(),
            texturas: HashMap::new(),
            texturas_pendientes: HashSet::new(),
            textura_tx,
            textura_rx,
            galeria: Vec::new(),
            galeria_rx: None,
            papirus: Vec::new(),
            miniaturas: HashMap::new(),
            miniatura_pendientes: HashSet::new(),
            miniatura_tx,
            miniatura_rx,
            kaspersky_existentes: CacheExistentes::default(),
            kaspersky_init_rx: None,
            kaspersky_analisis_rx: None,
            inicio: None,
            version_nueva: None,
            version_rx: None,
            huella_tema: tema::huella(),
            ultima_mirada: -10.0,
            fuentes: (false, false),
        };
        a.poner_fuentes(&cc.egui_ctx);
        if a.ajustes.actualizaciones {
            a.buscar_version(&cc.egui_ctx);
        }
        // Primera carga y sondeo en segundo plano para nunca bloquear el arranque en Wayland.
        a.recargar_async(&cc.egui_ctx);
        a
    }

    /// Carga las fuentes de chino o hindi solo cuando hacen falta (una vez cargadas se quedan).
    fn poner_fuentes(&mut self, ctx: &egui::Context) {
        let l = i18n::actual();
        let quiere = (self.fuentes.0 || l == "zh", self.fuentes.1 || l == "hi");
        if quiere != self.fuentes {
            cargar_fuentes(ctx, quiere.0, quiere.1);
            self.fuentes = quiere;
        }
    }

    fn buscar_version(&mut self, ctx: &egui::Context) {
        if self.version_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let cx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(actualizar::buscar());
            cx.request_repaint();
        });
        self.version_rx = Some(rx);
    }

    /// Lanza la lectura del llavero, archivos y procesos de la plataforma activa en segundo plano.
    fn recargar_async(&mut self, ctx: &egui::Context) {
        self.recarga_gen = self.recarga_gen.wrapping_add(1);
        let gen = self.recarga_gen;
        let plat = self.plataforma;
        let fav = self.ajustes.favoritas.clone();
        let (tx, rx) = mpsc::channel();
        let cx = ctx.clone();
        self.recarga_rx = Some(rx);
        self.recargando = true;
        std::thread::spawn(move || {
            let snap = cargar_snapshot(plat, fav);
            let _ = tx.send((gen, snap));
            cx.request_repaint();
        });
    }

    fn aplicar_snapshot(&mut self, snap: SnapshotPlataforma) {
        if snap.plataforma != self.plataforma {
            return;
        }
        self.alias = snap.alias;
        self.cuentas = snap.cuentas;
        self.juego = snap.juego;
        self.fortnite_abierto = snap.fortnite;
        self.otro_juego_abierto = snap.otro_juego;
        self.launcher = snap.launcher;
        self.steam_instalado = snap.steam_instalado;
        self.mc_instalado = snap.mc_instalado;
        self.heroic_instalado = snap.heroic_instalado;
        self.epic_para_heroic = snap.epic_para_heroic;
        self.texturas.clear();
        self.texturas_pendientes.clear();
    }

    fn cambiar_plataforma(&mut self, ctx: &egui::Context, p: Plataforma) {
        if p == self.plataforma {
            return;
        }
        self.plataforma = p;
        self.seleccion = None;
        self.aviso = None;
        self.cuentas.clear();
        self.ajustes.plataforma = p.clave().into();
        let aj = self.ajustes.clone();
        std::thread::spawn(move || {
            ajustes::guardar(&aj);
        });
        self.recargar_async(ctx);
    }

    fn cuenta(&self, clave: &str) -> Option<&Cuenta> {
        self.cuentas.iter().find(|c| c.clave == clave)
    }

    /// Textura del icono de una cuenta: cargada de forma asíncrona para no bloquear el frame.
    fn textura(&mut self, ctx: &egui::Context, clave: &str) -> Option<egui::TextureHandle> {
        let eleccion = self.iconos.get(clave).cloned().unwrap_or_default();
        let llave = format!("{clave}|{eleccion}");
        if let Some(tx) = self.texturas.get(&llave) {
            return tx.clone();
        }
        if self.texturas_pendientes.insert(llave.clone()) {
            let clave_bg = clave.to_string();
            let eleccion_bg = eleccion;
            let llave_bg = llave.clone();
            let tx = self.textura_tx.clone();
            let cx = ctx.clone();
            std::thread::spawn(move || {
                let ruta = iconos::ruta_de(&eleccion_bg)
                    .or_else(|| clave_bg.strip_prefix("steam:").and_then(steam::avatar));
                let img = ruta.and_then(|p| iconos::decodificar(&p));
                let _ = tx.send((llave_bg, img));
                cx.request_repaint();
            });
        }
        None
    }

    fn abrir_galeria(&mut self, ctx: &egui::Context, cuenta: String) {
        if self.galeria.is_empty() && self.galeria_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            let cx = ctx.clone();
            std::thread::spawn(move || {
                let cands = galeria::escanear();
                let pap = galeria::todos_papirus();
                let _ = tx.send((cands, pap));
                cx.request_repaint();
            });
            self.galeria_rx = Some(rx);
        }
        self.dialogo = Dialogo::Galeria {
            cuenta,
            buscar: String::new(),
        };
    }

    fn miniatura(&mut self, ctx: &egui::Context, ruta: &std::path::Path) -> Option<egui::TextureHandle> {
        if let Some(tx) = self.miniaturas.get(ruta) {
            return tx.clone();
        }
        let pb = ruta.to_path_buf();
        if self.miniatura_pendientes.insert(pb.clone()) {
            let tx = self.miniatura_tx.clone();
            let cx = ctx.clone();
            std::thread::spawn(move || {
                let img = galeria::rasterizar(&pb, 96).and_then(|p| iconos::decodificar(&p));
                let _ = tx.send((pb, img));
                cx.request_repaint();
            });
        }
        None
    }

    fn abrir_selector_archivo(&mut self, ctx: &egui::Context, destino: DestinoArchivo) {
        if self.archivo_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let cx = ctx.clone();
        self.archivo_rx = Some(rx);
        std::thread::spawn(move || {
            let elegido = match &destino {
                DestinoArchivo::Cuenta(_) | DestinoArchivo::Galeria(_) => iconos::elegir_imagen(),
                DestinoArchivo::Kaspersky => rfd::FileDialog::new()
                    .set_title("Elegir exportación de Kaspersky o Bitwarden")
                    .add_filter("Exportaciones", &["txt", "csv", "json"])
                    .pick_file()
                    .map(|p| p.display().to_string()),
            };
            let _ = tx.send((destino, elegido));
            cx.request_repaint();
        });
    }

    fn abrir_kaspersky(&mut self, ctx: &egui::Context) {
        self.dialogo = Dialogo::Kaspersky {
            ruta: String::new(),
            mostrar_otras: false,
            vista: Vec::new(),
            mensaje: Some((true, "Cargando cuentas existentes…".into())),
        };
        let (tx, rx) = mpsc::channel();
        let cx = ctx.clone();
        self.kaspersky_init_rx = Some(rx);
        std::thread::spawn(move || {
            let vista = kaspersky::cargar_pendientes();
            let existentes = CacheExistentes {
                epic: llavero::guardadas(),
                steam: steam::cuentas()
                    .into_iter()
                    .flat_map(|c| [c.cuenta, c.persona])
                    .collect(),
                mc: minecraft::cuentas().into_iter().map(|c| c.nombre).collect(),
            };
            let _ = tx.send((vista, existentes));
            cx.request_repaint();
        });
    }

    fn drenar_canales(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.tarea {
            if let Ok(res) = rx.try_recv() {
                if let Some(post) = res.post {
                    match post {
                        PostAccion::RenombrarMeta { vieja, nueva } => {
                            if let Some(i) = self.iconos.remove(vieja.as_str()) {
                                self.iconos.insert(nueva.clone(), i);
                                let iconos = self.iconos.clone();
                                std::thread::spawn(move || iconos::guardar(&iconos));
                            }
                            for f in self.ajustes.favoritas.iter_mut() {
                                if f == &vieja {
                                    *f = nueva.clone();
                                }
                            }
                            if let Some(col) = self.ajustes.colores.remove(vieja.as_str()) {
                                self.ajustes.colores.insert(nueva, col);
                            }
                            let aj = self.ajustes.clone();
                            std::thread::spawn(move || ajustes::guardar(&aj));
                        }
                        PostAccion::IconoListo { clave, ruta_png } => {
                            self.poner_icono(&clave, &ruta_png);
                        }
                    }
                }
                self.aviso = Some(match res.resultado {
                    Ok(m) => (true, m),
                    Err(e) => (false, e),
                });
                self.tarea = None;
                self.inicio = None;
                self.recargar_async(ctx);
            }
        }

        if let Some(rx) = &self.recarga_rx {
            if let Ok((gen, snap)) = rx.try_recv() {
                self.recarga_rx = None;
                self.recargando = false;
                if gen == self.recarga_gen {
                    self.aplicar_snapshot(snap);
                }
            }
        }

        if let Some(rx) = &self.sondeo_rx {
            if let Ok(st) = rx.try_recv() {
                self.sondeo_rx = None;
                self.tiene_tema_sistema = st.tiene_tema_sistema;
                if st.plataforma == self.plataforma && self.tarea.is_none() && !self.recargando {
                    let antes = self.juego;
                    self.juego = st.juego;
                    self.fortnite_abierto = st.fortnite;
                    self.otro_juego_abierto = st.otro_juego;
                    self.launcher = st.launcher;
                    if antes
                        && !self.juego
                        && self
                            .aviso
                            .as_ref()
                            .is_some_and(|(_, texto)| *texto == self.aviso_juego())
                    {
                        self.aviso = None;
                    }
                }
                if self.ajustes.tema == "sistema" && st.huella_tema != self.huella_tema {
                    self.huella_tema = st.huella_tema;
                    tema::aplicar(ctx, "sistema", &self.ajustes.acento);
                }
            }
        }

        if let Some(rx) = &self.version_rx {
            if let Ok(r) = rx.try_recv() {
                self.version_rx = None;
                match r {
                    Ok(Some(v)) => self.version_nueva = Some(v),
                    Ok(None) => {
                        if matches!(self.dialogo, Dialogo::Ajustes) {
                            self.aviso = Some((true, t("Jano está al día.")));
                        }
                    }
                    Err(e) => {
                        if matches!(self.dialogo, Dialogo::Ajustes) {
                            self.aviso = Some((false, e));
                        }
                    }
                }
            }
        }

        while let Ok((llave, img)) = self.textura_rx.try_recv() {
            self.texturas_pendientes.remove(&llave);
            let tx = img.map(|i| ctx.load_texture(llave.clone(), i, egui::TextureOptions::LINEAR));
            self.texturas.insert(llave, tx);
        }

        while let Ok((ruta, img)) = self.miniatura_rx.try_recv() {
            self.miniatura_pendientes.remove(&ruta);
            let tx = img.map(|i| {
                ctx.load_texture(ruta.display().to_string(), i, egui::TextureOptions::LINEAR)
            });
            self.miniaturas.insert(ruta, tx);
        }

        if let Some(rx) = &self.galeria_rx {
            if let Ok((cands, pap)) = rx.try_recv() {
                self.galeria = cands;
                self.papirus = pap;
                self.galeria_rx = None;
            }
        }

        if let Some(rx) = &self.kaspersky_init_rx {
            if let Ok((vista, existentes)) = rx.try_recv() {
                self.kaspersky_init_rx = None;
                self.kaspersky_existentes = existentes;
                if let Dialogo::Kaspersky {
                    vista: v,
                    mensaje: m,
                    ..
                } = &mut self.dialogo
                {
                    *v = vista;
                    *m = None;
                }
            }
        }

        if let Some(rx) = &self.kaspersky_analisis_rx {
            if let Ok(res) = rx.try_recv() {
                self.kaspersky_analisis_rx = None;
                if let Dialogo::Kaspersky {
                    vista, mensaje, ..
                } = &mut self.dialogo
                {
                    match res {
                        Ok((encontradas, msg)) => {
                            *vista = encontradas;
                            *mensaje = Some((true, msg));
                        }
                        Err(e) => *mensaje = Some((false, e)),
                    }
                }
            }
        }

        if let Some(rx) = &self.archivo_rx {
            if let Ok((destino, elegido)) = rx.try_recv() {
                self.archivo_rx = None;
                if let Some(ruta) = elegido.filter(|s| !s.is_empty()) {
                    match destino {
                        DestinoArchivo::Cuenta(clave) => {
                            self.poner_icono(&clave, &ruta);
                        }
                        DestinoArchivo::Galeria(clave) => {
                            let nombre = self
                                .cuenta(&clave)
                                .map(|x| x.nombre.clone())
                                .unwrap_or_default();
                            let pb = std::path::PathBuf::from(ruta);
                            self.en_fondo_post(ctx, move || match galeria::rasterizar(&pb, 256) {
                                Some(png) => ResultadoTarea {
                                    resultado: Ok(tf("Icono de «{}» cambiado.", &[&nombre])),
                                    post: Some(PostAccion::IconoListo {
                                        clave,
                                        ruta_png: png.display().to_string(),
                                    }),
                                },
                                None => ResultadoTarea {
                                    resultado: Err(t("No he podido preparar esa imagen.")),
                                    post: None,
                                },
                            });
                            if matches!(self.dialogo, Dialogo::Galeria { .. }) {
                                self.dialogo = Dialogo::Ninguno;
                            }
                        }
                        DestinoArchivo::Kaspersky => {
                            if let Dialogo::Kaspersky { ruta: r, .. } = &mut self.dialogo {
                                *r = ruta;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Ventana de la galería. Devuelve true si hay que cerrarla.
    fn ventana_galeria(&mut self, ctx: &egui::Context, clave: &str, buscar: &mut String) -> bool {
        let mut lista: Vec<galeria::Candidato> = if buscar.trim().is_empty() {
            self.galeria.clone()
        } else {
            let q = buscar.trim().to_lowercase();
            self.galeria
                .iter()
                .filter(|x| x.nombre.to_lowercase().contains(&q))
                .cloned()
                .collect()
        };
        lista.extend(galeria::buscar_papirus(&self.papirus, buscar, 60));
        let nombre = self
            .cuenta(clave)
            .map(|x| x.nombre.clone())
            .unwrap_or_default();
        let mut cerrar = false;
        let mut elegir_propia = false;
        let mut abrir_importar = false;
        let mut elegido: Option<std::path::PathBuf> = None;
        egui::Window::new(tf("Más iconos para «{}»", &[&nombre]))
            .collapsible(false)
            .resizable(false)
            .fixed_size(Vec2::new(620.0, 420.0))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(buscar)
                            .hint_text(t("Buscar: steam, minecraft, gta, among us…"))
                            .desired_width(400.0),
                    )
                    .request_focus();
                    if ui
                        .add_enabled(self.archivo_rx.is_none(), egui::Button::new(t("Imagen propia…")))
                        .clicked()
                    {
                        elegir_propia = true;
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button("Importar cuentas").clicked() {
                            abrir_importar = true;
                        }
                        if ui.button(t("Cerrar")).clicked() {
                            cerrar = true;
                        }
                    });
                });
                if self.galeria_rx.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(t("Buscando juegos y launchers en tu PC…"))
                                .color(c().tenue),
                        );
                    });
                }
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut origenes: Vec<&'static str> = Vec::new();
                        for x in &lista {
                            if !origenes.contains(&x.origen) {
                                origenes.push(x.origen);
                            }
                        }
                        for o in origenes {
                            ui.label(RichText::new(t(o)).strong().color(c().tenue));
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                for x in lista.iter().filter(|x| x.origen == o) {
                                    let tx = self.miniatura(ui.ctx(), &x.ruta);
                                    let (rect, resp) =
                                        ui.allocate_exact_size(Vec2::new(84.0, 92.0), Sense::click());
                                    if resp.hovered() {
                                        ui.painter().rect_filled(rect, 10.0, c().panel_hover);
                                    }
                                    let caja = egui::Rect::from_center_size(
                                        rect.center_top() + Vec2::new(0.0, 34.0),
                                        Vec2::splat(56.0),
                                    );
                                    match &tx {
                                        Some(tx) => {
                                            egui::Image::new((tx.id(), Vec2::splat(56.0)))
                                                .rounding(10.0)
                                                .paint_at(ui, caja);
                                        }
                                        None => {
                                            ui.painter().rect_filled(caja, 10.0, c().panel);
                                        }
                                    }
                                    let mut n = x.nombre.clone();
                                    if n.chars().count() > 12 {
                                        n = n.chars().take(11).collect::<String>() + "…";
                                    }
                                    ui.painter().text(
                                        rect.center_bottom() - Vec2::new(0.0, 10.0),
                                        Align2::CENTER_CENTER,
                                        n,
                                        FontId::proportional(11.5),
                                        c().texto,
                                    );
                                    if resp.on_hover_text(&x.nombre).clicked() {
                                        elegido = Some(x.ruta.clone());
                                    }
                                }
                            });
                            ui.add_space(6.0);
                        }
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(t("¿Falta Ubisoft, Battle.net o EA? Su icono aparece aquí cuando su launcher está instalado (Wine, Heroic, Lutris o Bottles). Si no, usa «Imagen propia…»."))
                                .size(11.5)
                                .color(c().tenue),
                        );
                    });
            });
        if elegir_propia {
            self.abrir_selector_archivo(ctx, DestinoArchivo::Galeria(clave.to_string()));
        }
        if abrir_importar {
            self.abrir_kaspersky(ctx);
            return false;
        }
        if let Some(r) = elegido {
            let clave_bg = clave.to_string();
            let nombre_bg = nombre;
            self.en_fondo_post(ctx, move || match galeria::rasterizar(&r, 256) {
                Some(png) => ResultadoTarea {
                    resultado: Ok(tf("Icono de «{}» cambiado.", &[&nombre_bg])),
                    post: Some(PostAccion::IconoListo {
                        clave: clave_bg,
                        ruta_png: png.display().to_string(),
                    }),
                },
                None => ResultadoTarea {
                    resultado: Err(t("No he podido preparar esa imagen.")),
                    post: None,
                },
            });
            cerrar = true;
        }
        cerrar
    }

    fn poner_icono(&mut self, clave: &str, eleccion: &str) {
        if eleccion == "inicial" {
            self.iconos.remove(clave);
        } else {
            self.iconos.insert(clave.to_string(), eleccion.to_string());
        }
        let iconos = self.iconos.clone();
        std::thread::spawn(move || iconos::guardar(&iconos));
        self.texturas.clear();
        self.texturas_pendientes.clear();
    }

    fn en_fondo(
        &mut self,
        ctx: &egui::Context,
        f: impl FnOnce() -> Result<String, String> + Send + 'static,
    ) {
        self.en_fondo_post(ctx, move || ResultadoTarea {
            resultado: f(),
            post: None,
        });
    }

    fn en_fondo_post(
        &mut self,
        ctx: &egui::Context,
        f: impl FnOnce() -> ResultadoTarea + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        let cx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            cx.request_repaint();
        });
        self.tarea = Some(rx);
        self.aviso = Some((true, t("Cambiando de cuenta…")));
    }

    fn aviso_juego(&self) -> String {
        match self.plataforma {
            Plataforma::Epic | Plataforma::Heroic => {
                t("Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.")
            }
            Plataforma::Steam => t("Cierra el juego de Steam antes de cambiar de cuenta."),
            Plataforma::Minecraft => t("Cierra Minecraft antes de cambiar de cuenta."),
        }
    }

    fn entrar_heroic(&mut self, ctx: &egui::Context, clave: String, abrir_despues: bool) {
        if self.tarea.is_some() {
            return;
        }
        let Some(h) = self.cuenta(&clave).and_then(|x| x.heroic.clone()) else {
            return;
        };
        if h.active {
            self.aviso = Some((true, t("Esta cuenta ya está en uso.")));
            return;
        }
        if self.otro_juego_abierto {
            self.aviso = Some((
                false,
                t("Cierra el otro juego de Epic antes de cambiar de cuenta."),
            ));
            return;
        }
        if self.fortnite_abierto {
            let nombre = h.name.clone();
            self.dialogo = Dialogo::CambiarCerrandoFortnite {
                clave,
                nombre,
                abrir_heroic: abrir_despues,
            };
            return;
        }
        let nombre = h.name;
        self.en_fondo(ctx, move || {
            let mgr = heroic::HeroicManager::new();
            if abrir_despues {
                mgr.switch_and_launch(&nombre, false)
            } else {
                mgr.switch_account(&nombre, false)
            }
        });
    }

    fn entrar(&mut self, ctx: &egui::Context, clave: String) {
        if self.tarea.is_some() {
            return;
        }
        if self.plataforma == Plataforma::Heroic {
            self.entrar_heroic(ctx, clave, true);
            return;
        }
        if self.plataforma == Plataforma::Epic {
            if self.cuenta(&clave).is_some_and(|c| c.activa) {
                self.aviso = Some((true, t("Esta cuenta ya está en uso.")));
                return;
            }
            if self.otro_juego_abierto {
                self.aviso = Some((
                    false,
                    t("Cierra el otro juego de Epic antes de cambiar de cuenta."),
                ));
                return;
            }
            if self.fortnite_abierto {
                let nombre = self
                    .cuenta(&clave)
                    .map_or_else(|| clave.clone(), |c| c.nombre.clone());
                self.dialogo = Dialogo::CambiarCerrandoFortnite {
                    clave,
                    nombre,
                    abrir_heroic: false,
                };
                return;
            }
        } else if self.juego {
            self.aviso = Some((false, self.aviso_juego()));
            return;
        }
        if let Some(m) = self.cuenta(&clave).and_then(|x| x.mc.clone()) {
            self.en_fondo(ctx, move || minecraft::cambiar(&m));
            return;
        }
        match self.cuenta(&clave).and_then(|x| x.steam.clone()) {
            Some(s) => self.en_fondo(ctx, move || steam::cambiar(&s)),
            None => self.en_fondo(ctx, move || cuentas::cambiar(&clave)),
        }
    }

    /// Escala de las tarjetas según el ajuste de tamaño.
    fn escala(&self) -> f32 {
        match self.ajustes.tamano.as_str() { "compacto" => 0.8, "grande" => 1.2, _ => 1.0 }
    }

    fn tam(&self) -> Vec2 {
        TARJETA * self.escala()
    }

    /// Color del avatar: el elegido para esa cuenta o uno estable por nombre.
    fn color_cuenta(&self, x: &Cuenta) -> Color32 {
        self.ajustes.colores.get(&x.clave).and_then(|h| tema::hex(h)).unwrap_or_else(|| color_de(&x.nombre))
    }

    fn tarjeta(&self, ui: &mut egui::Ui, x: &Cuenta, icono: Option<egui::TextureHandle>) -> egui::Response {
        let p_ = c();
        let e = self.escala();
        let (rect, resp) = ui.allocate_exact_size(self.tam(), Sense::click());
        let elegida = self.seleccion.as_deref() == Some(x.clave.as_str());
        let p = ui.painter();
        let fondo = if resp.hovered() || elegida { p_.panel_hover } else { p_.panel };
        let borde = if x.activa { Stroke::new(2.0_f32, p_.ok) } else if elegida { Stroke::new(2.0_f32, p_.acento) } else { Stroke::new(1.0_f32, p_.borde) };
        p.rect(rect, 14.0 * e, fondo, borde);
        let centro = egui::pos2(rect.center().x, rect.top() + 62.0 * e);
        if let Some(tx) = &icono {
            let caja = egui::Rect::from_center_size(centro, Vec2::splat(80.0 * e));
            egui::Image::new((tx.id(), Vec2::splat(80.0 * e))).rounding(40.0 * e).paint_at(ui, caja);
        } else {
            p.circle_filled(centro, 40.0 * e, self.color_cuenta(x));
            let inicial = x.nombre.chars().next().map(|ch| ch.to_uppercase().to_string()).unwrap_or_default();
            p.text(centro, Align2::CENTER_CENTER, inicial, FontId::proportional(34.0 * e), Color32::WHITE);
        }
        let mut nombre = x.nombre.clone();
        if nombre.chars().count() > 16 { nombre = nombre.chars().take(15).collect::<String>() + "…"; }
        p.text(egui::pos2(rect.center().x, rect.top() + 122.0 * e), Align2::CENTER_CENTER, nombre, FontId::proportional((15.0 * e).max(12.0)), p_.texto);
        let (txt, color) = if x.activa { (t(if matches!(self.plataforma, Plataforma::Epic | Plataforma::Heroic) {"Elegida en este PC"}else{"En uso ahora"}), p_.ok) } else { (x.estado.clone(), p_.tenue) };
        if x.activa { p.circle_filled(egui::pos2(rect.right() - 16.0 * e, rect.top() + 16.0 * e), 6.0, p_.ok); }
        if self.ajustes.favoritas.contains(&x.clave) { estrella(p, egui::pos2(rect.left() + 17.0 * e, rect.top() + 17.0 * e), 8.0, p_.aviso); }
        p.text(egui::pos2(rect.center().x, rect.top() + 148.0 * e), Align2::CENTER_CENTER, txt, FontId::proportional((11.5 * e).max(10.0)), color);
        resp
    }

    fn tarjeta_anadir(&self, ui: &mut egui::Ui) -> egui::Response {
        let p_ = c();
        let e = self.escala();
        let (rect, resp) = ui.allocate_exact_size(self.tam(), Sense::click());
        let p = ui.painter();
        let color = if resp.hovered() { p_.acento } else { p_.tenue };
        p.rect(rect, 14.0 * e, if resp.hovered() { p_.panel_hover } else { p_.fondo }, Stroke::new(1.5_f32, color));
        p.text(egui::pos2(rect.center().x, rect.top() + 62.0 * e), Align2::CENTER_CENTER, "+", FontId::proportional(54.0 * e), color);
        p.text(egui::pos2(rect.center().x, rect.top() + 122.0 * e), Align2::CENTER_CENTER, t("Añadir cuenta"), FontId::proportional((15.0 * e).max(12.0)), color);
        p.text(egui::pos2(rect.center().x, rect.top() + 148.0 * e), Align2::CENTER_CENTER, t("inicia sesión aquí"), FontId::proportional((11.5 * e).max(10.0)), p_.tenue);
        resp
    }

    fn ventana_ajustes(&mut self, ctx: &egui::Context) -> bool {
        // Los nombres 中文 y हिन्दी del menú necesitan sus fuentes aunque el idioma sea otro.
        if self.fuentes != (true, true) { cargar_fuentes(ctx, true, true); self.fuentes = (true, true); }
        let mut cerrar = false;
        let antes = self.ajustes.clone();
        egui::Window::new(t("Ajustes")).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.set_min_width(360.0);
            egui::Grid::new("ajustes").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label(t("Idioma"));
                egui::ComboBox::from_id_salt("idioma").selected_text(i18n::nombre_idioma(&self.ajustes.idioma)).show_ui(ui, |ui| {
                    for l in ["auto", "es", "en", "zh", "hi"] {
                        ui.selectable_value(&mut self.ajustes.idioma, l.to_string(), i18n::nombre_idioma(l));
                    }
                });
                ui.end_row();
                ui.label(t("Colores"));
                ui.horizontal(|ui| {
                    for (k, n) in [("sistema", t("Del sistema")), ("oscuro", t("Oscuro")), ("claro", t("Claro"))] {
                        ui.selectable_value(&mut self.ajustes.tema, k.to_string(), n);
                    }
                });
                ui.end_row();
                ui.label(t("Color de acento"));
                ui.horizontal(|ui| {
                    if ui.selectable_label(self.ajustes.acento.is_empty(), t("Del tema")).clicked() { self.ajustes.acento.clear(); }
                    for (n, h) in COLORES {
                        let col = tema::hex(h).unwrap_or(Color32::GRAY);
                        let sel = self.ajustes.acento.eq_ignore_ascii_case(h);
                        let b = egui::Button::new("").fill(col).min_size(Vec2::splat(22.0))
                            .stroke(Stroke::new(if sel { 3.0_f32 } else { 1.0_f32 }, if sel { c().texto } else { c().borde }));
                        if ui.add(b).on_hover_text(t(n)).clicked() { self.ajustes.acento = h.to_string(); }
                    }
                });
                ui.end_row();
                ui.label(t("Tamaño de tarjetas"));
                ui.horizontal(|ui| {
                    for (k, n) in [("compacto", t("Compacto")), ("normal", t("Normal")), ("grande", t("Grande"))] {
                        ui.selectable_value(&mut self.ajustes.tamano, k.to_string(), n);
                    }
                });
                ui.end_row();
                ui.label(t("Actualizaciones"));
                ui.checkbox(&mut self.ajustes.actualizaciones, t("Buscar versiones nuevas al abrir"));
                ui.end_row();
                ui.label("MultiMC / Prism");
                ui.add(egui::TextEdit::singleline(&mut self.ajustes.multimc_ruta).hint_text("accounts.json (opcional)"));
                ui.end_row();
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tf("Versión {}", &[actualizar::ACTUAL])).color(c().tenue));
                if self.version_rx.is_some() { ui.spinner(); } else if ui.button(t("Buscar ahora")).clicked() { self.aviso = None; self.buscar_version(ctx); }
                if ui.link("GitHub").clicked() { actualizar::abrir_url(&format!("https://github.com/{}", actualizar::REPO)); }
            });
            if self.ajustes.tema == "sistema" && !self.tiene_tema_sistema {
                ui.label(RichText::new(t("No encuentro colores del sistema (GTK o end4); uso el tema oscuro.")).size(11.5).color(c().aviso));
            }
            ui.add_space(6.0);
            if ui.button(t("Cerrar")).clicked() { cerrar = true; }
        });
        if self.ajustes != antes {
            let aj = self.ajustes.clone();
            std::thread::spawn(move || ajustes::guardar(&aj));
            if self.ajustes.idioma != antes.idioma {
                i18n::poner(&self.ajustes.idioma);
                self.poner_fuentes(ctx);
                self.recargar_async(ctx);
            }
            if self.ajustes.tema != antes.tema || self.ajustes.acento != antes.acento {
                tema::aplicar(ctx, &self.ajustes.tema, &self.ajustes.acento);
            }
        }
        cerrar
    }

    fn ventana_kaspersky(&mut self, ctx: &egui::Context) -> bool {
        let mut cerrar = false;
        let mut elegir_archivo = false;
        let mut analizar_ruta: Option<String> = None;
        let mut entrar: Option<(Plataforma, String, String)> = None;
        let (mut ruta, mut mostrar_otras, mut vista, mut mensaje) = match std::mem::replace(&mut self.dialogo, Dialogo::Ninguno) {
            Dialogo::Kaspersky { ruta, mostrar_otras, vista, mensaje } => (ruta, mostrar_otras, vista, mensaje),
            otro => {
                self.dialogo = otro;
                return false;
            }
        };

        let existentes = &self.kaspersky_existentes;
        let ya_esta = |cd: &kaspersky::CuentaDetectada| -> bool {
            let alias = cd.alias_sugerido().to_ascii_lowercase();
            let usr = cd.usuario.to_ascii_lowercase();
            match cd.plataforma {
                kaspersky::PlataformaDetectada::Epic => existentes.epic.iter().any(|x| {
                    let xl = x.to_ascii_lowercase();
                    xl == alias || xl == usr
                }),
                kaspersky::PlataformaDetectada::Steam => existentes.steam.iter().any(|x| {
                    let xl = x.to_ascii_lowercase();
                    xl == alias || xl == usr
                }),
                kaspersky::PlataformaDetectada::Minecraft => existentes.mc.iter().any(|x| {
                    let xl = x.to_ascii_lowercase();
                    xl == alias || xl == usr
                }),
                kaspersky::PlataformaDetectada::Otra(_) => false,
            }
        };

        egui::Window::new("Importar Kaspersky / Bitwarden (experimental)")
            .collapsible(false)
            .resizable(true)
            .default_width(620.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Admite Kaspersky (.txt) y Bitwarden (.csv / .json sin cifrar). Solo se detectan plataforma, nombre y correo/usuario; contraseñas, TOTP y notas se descartan al momento. Borra el archivo al terminar.")
                        .size(12.0)
                        .color(c().aviso),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut ruta).hint_text("export.txt / bitwarden.csv / bitwarden.json").desired_width(340.0));
                    if ui
                        .add_enabled(self.archivo_rx.is_none(), egui::Button::new("Elegir…"))
                        .clicked()
                    {
                        elegir_archivo = true;
                    }
                    if ui
                        .add_enabled(self.kaspersky_analisis_rx.is_none(), egui::Button::new("Analizar"))
                        .clicked()
                    {
                        analizar_ruta = Some(ruta.trim().to_string());
                    }
                    if self.kaspersky_analisis_rx.is_some() || self.kaspersky_init_rx.is_some() {
                        ui.spinner();
                    }
                });
                ui.checkbox(&mut mostrar_otras, "Mostrar también otras plataformas (solo informativo)");
                if let Some((ok, m)) = &mensaje {
                    ui.label(RichText::new(m).size(12.0).color(if *ok { c().ok } else { c().peligro }));
                }
                ui.add_space(6.0);

                let mut quitar_idx = None;
                egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                    if vista.is_empty() {
                        ui.label(RichText::new("No hay cuentas detectadas todavía.").color(c().tenue));
                    }
                    for (idx, cd) in vista.iter().enumerate() {
                        if !mostrar_otras && !cd.plataforma.soportada() {
                            continue;
                        }
                        let presente = ya_esta(cd);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("[{}]", cd.plataforma.etiqueta())).strong());
                            ui.label(cd.alias_sugerido());
                            ui.label(RichText::new(&cd.usuario).color(c().tenue));
                            if cd.plataforma.soportada() {
                                if presente {
                                    ui.label(RichText::new("✓ Añadida").color(c().ok));
                                } else {
                                    ui.label(RichText::new("Pendiente").color(c().aviso));
                                }
                                if ui.button("Copiar").clicked() {
                                    ctx.copy_text(cd.usuario.clone());
                                    mensaje = Some((true, format!("Usuario copiado: {}", cd.usuario)));
                                }
                                if ui.button("Entrar").clicked() {
                                    let pl = match cd.plataforma {
                                        kaspersky::PlataformaDetectada::Epic => Plataforma::Epic,
                                        kaspersky::PlataformaDetectada::Steam => Plataforma::Steam,
                                        kaspersky::PlataformaDetectada::Minecraft => Plataforma::Minecraft,
                                        kaspersky::PlataformaDetectada::Otra(_) => Plataforma::Epic,
                                    };
                                    entrar = Some((pl, cd.alias_sugerido(), cd.usuario.clone()));
                                }
                                if ui.button("Quitar").clicked() {
                                    quitar_idx = Some(idx);
                                }
                            }
                        });
                    }
                });
                if let Some(i) = quitar_idx {
                    vista.remove(i);
                    let copia = vista.clone();
                    std::thread::spawn(move || {
                        let _ = kaspersky::guardar_pendientes(&copia);
                    });
                }
                ui.add_space(6.0);
                if ui.button(t("Cerrar")).clicked() {
                    cerrar = true;
                }
            });

        if elegir_archivo {
            self.abrir_selector_archivo(ctx, DestinoArchivo::Kaspersky);
        }
        if let Some(r) = analizar_ruta {
            let (tx, rx) = mpsc::channel();
            let cx = ctx.clone();
            self.kaspersky_analisis_rx = Some(rx);
            mensaje = Some((true, "Analizando archivo…".into()));
            std::thread::spawn(move || {
                let res = kaspersky::leer_archivo(std::path::Path::new(&r)).map(|encontradas| {
                    let n_sop = encontradas.iter().filter(|x| x.plataforma.soportada()).count();
                    let n_tot = encontradas.len();
                    let _ = kaspersky::guardar_pendientes(&encontradas);
                    (
                        encontradas,
                        format!("{n_tot} detectadas ({n_sop} soportadas). Contraseñas descartadas. Borra el archivo al terminar."),
                    )
                });
                let _ = tx.send(res);
                cx.request_repaint();
            });
        }
        if let Some((pl, alias, usuario)) = entrar {
            ctx.copy_text(usuario.clone());
            self.cambiar_plataforma(ctx, pl);
            self.aviso = Some((true, format!("Usuario copiado ({usuario}). Inicia sesión y 2FA en la ventana oficial.")));
            self.dialogo = Dialogo::Anadir(alias);
            return false;
        }
        if !cerrar {
            self.dialogo = Dialogo::Kaspersky { ruta, mostrar_otras, vista, mensaje };
        }
        cerrar
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // Ganchos para pruebas y capturas.
        if std::env::var_os("JANO_ANADIR").is_some() { std::env::remove_var("JANO_ANADIR"); self.dialogo = Dialogo::Anadir(String::new()); }
        if std::env::var_os("JANO_AJUSTES").is_some() { std::env::remove_var("JANO_AJUSTES"); self.dialogo = Dialogo::Ajustes; }

        self.drenar_canales(ctx);

        // Sondeo de procesos y tema en segundo plano (cada 2.5 s, nunca bloqueando update()).
        let ahora = ctx.input(|i| i.time);
        if ahora - self.ultima_mirada > 2.5 && self.sondeo_rx.is_none() && self.tarea.is_none() {
            self.ultima_mirada = ahora;
            let plat = self.plataforma;
            let (tx, rx) = mpsc::channel();
            let cx = ctx.clone();
            self.sondeo_rx = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(sondear_estado_vivo(plat));
                cx.request_repaint();
            });
            ctx.request_repaint_after(std::time::Duration::from_secs(3));
        }

        let ocupado = self.tarea.is_some();
        let p_ = c();

        // Cabecera: nombre, plataformas y estado.
        egui::TopBottomPanel::top("cabecera").frame(egui::Frame::none().fill(p_.panel).inner_margin(egui::Margin::symmetric(18.0, 12.0))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Jano").size(22.0).strong());
                    ui.label(RichText::new(t(if matches!(self.plataforma, Plataforma::Epic | Plataforma::Heroic) {"Cambia la cuenta de este PC"} else {"Cambia de cuenta sin cerrar sesión"})).size(12.5).color(p_.tenue));
                });
                ui.add_space(18.0);
                // Selector de plataforma: cápsula segmentada; si no cabe, desplegable.
                let mut elegida: Option<Plataforma> = None;
                let ancho_seg = Plataforma::TODAS.len() as f32 * 106.0 + 8.0;
                if ui.available_width() - 165.0 >= ancho_seg {
                    egui::Frame::none().fill(p_.panel_hover).rounding(19.0).inner_margin(egui::Margin::same(3.0)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        ui.horizontal(|ui| {
                            for pl in Plataforma::TODAS {
                                let sel = self.plataforma == pl;
                                let (rect, resp) = ui.allocate_exact_size(Vec2::new(104.0, 32.0), Sense::click());
                                let pt = ui.painter();
                                if sel { pt.rect_filled(rect, 16.0, p_.boton); } else if resp.hovered() && !ocupado { pt.rect_filled(rect, 16.0, p_.panel); }
                                pt.circle_filled(rect.left_center() + Vec2::new(11.0, 0.0), 4.0, pl.color());
                                pt.text(rect.center() + Vec2::new(9.0, 0.0), Align2::CENTER_CENTER, pl.nombre(), FontId::proportional(14.0),
                                    if sel { p_.boton_texto } else { p_.texto });
                                if resp.clicked() && !ocupado { elegida = Some(pl); }
                            }
                        });
                    });
                } else {
                    egui::ComboBox::from_id_salt("plataforma").selected_text(RichText::new(self.plataforma.nombre()).strong()).width(150.0).show_ui(ui, |ui| {
                        for pl in Plataforma::TODAS {
                            if ui.add_enabled(!ocupado, egui::SelectableLabel::new(self.plataforma == pl, pl.nombre())).clicked() { elegida = Some(pl); }
                        }
                    });
                }
                if let Some(pl) = elegida { self.cambiar_plataforma(ctx, pl); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(t("Ajustes")).clicked() { self.dialogo = Dialogo::Ajustes; }
                    if ui.button("Importar").on_hover_text("Importar cuentas desde Kaspersky (.txt) o Bitwarden (.csv / .json)").clicked() {
                        self.abrir_kaspersky(ctx);
                    }
                    if ui.add_enabled(!ocupado && !self.recargando, egui::Button::new(t("Actualizar"))).clicked() {
                        self.aviso = None;
                        self.recargar_async(ctx);
                    }
                    if self.recargando {
                        ui.spinner();
                    }
                    ui.add_space(8.0);
                    let nombre = self.plataforma.nombre();
                    let (tx, col) = if self.launcher { (tf("{} abierto", &[nombre]), p_.ok) } else { (tf("{} cerrado", &[nombre]), p_.tenue) };
                    if ui.available_width() > 150.0 {
                        estado(ui, col, &tx);
                    } else {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 5.0, col);
                        resp.on_hover_text(tx);
                    }
                });
            });
        });

        // Barra inferior: acciones, avisos y actualizaciones.
        egui::TopBottomPanel::bottom("acciones").frame(egui::Frame::none().fill(p_.panel).inner_margin(egui::Margin::symmetric(18.0, 12.0))).show(ctx, |ui| {
            if let Some(v) = self.version_nueva.clone() {
                ui.horizontal(|ui| {
                    estado(ui, p_.acento, &tf("Hay una versión nueva: {}", &[&v.etiqueta]));
                    if self.instalacion_sistema {
                        ui.label(RichText::new(t("Actualízala con tu gestor de paquetes")).size(12.0).color(p_.tenue));
                    } else if ui.add_enabled(!ocupado, egui::Button::new(t("Instalar"))).clicked() {
                        let v2 = v.clone();
                        self.en_fondo(ctx, move || actualizar::instalar(&v2));
                        self.aviso = Some((true, t("Descargando actualización…")));
                        self.version_nueva = None;
                    }
                    if ui.button(t("Ver novedades")).clicked() { actualizar::abrir_url(&v.pagina); }
                    if ui.button(t("Ahora no")).clicked() { self.version_nueva = None; }
                });
                ui.add_space(4.0);
            }
            if let Some((ok, m)) = &self.aviso {
                ui.colored_label(if *ok { p_.ok } else { p_.peligro }, m);
                ui.add_space(4.0);
            }
            ui.horizontal_wrapped(|ui| {
                let sel = self.seleccion.clone();
                let cuenta = sel.as_deref().and_then(|k|self.cuenta(k));
                let (puede,texto,ayuda) = if self.plataforma==Plataforma::Epic {
                    let nombre=cuenta.map_or("",|x|x.nombre.as_str());
                    match boton_epic(ocupado,cuenta.map(|x|x.activa),self.juego) {
                        BotonEpic::Espera=>(false,t("Espera un momento…"),String::new()),
                        BotonEpic::Elegir=>(false,t("Elige una cuenta arriba"),String::new()),
                        BotonEpic::EnUso=>(false,t("Ya estás en esta cuenta"),String::new()),
                        BotonEpic::Cambiar=>(true,tf("Cambiar a «{}»",&[nombre]),t("Cierra Epic Games y lo vuelve a abrir con la cuenta elegida.")),
                        BotonEpic::CerrarYCambiar=>(true,tf("Cerrar y cambiar a «{}»",&[nombre]),t("Si Fortnite está abierto, te pedirá confirmación antes de cerrar la partida.")),
                    }
                } else if self.plataforma==Plataforma::Heroic {
                    let nombre=cuenta.map_or("",|x|x.nombre.as_str());
                    match boton_epic(ocupado,cuenta.map(|x|x.activa),self.juego) {
                        BotonEpic::Espera=>(false,t("Espera un momento…"),String::new()),
                        BotonEpic::Elegir=>(false,t("Elige una cuenta arriba"),String::new()),
                        BotonEpic::EnUso=>(false,t("Ya estás en esta cuenta"),String::new()),
                        BotonEpic::Cambiar=>(true,tf("Cambiar a «{}»",&[nombre]),t("Cambia la sesión en Heroic sin abrirlo.")),
                        BotonEpic::CerrarYCambiar=>(true,tf("Cerrar y cambiar a «{}»",&[nombre]),t("Si Fortnite está abierto, te pedirá confirmación antes de cerrar la partida.")),
                    }
                } else {
                    let texto=cuenta.map_or_else(||t("Elige una cuenta arriba"),|x|tf("Entrar como «{}»",&[&x.nombre]));
                    (cuenta.is_some()&&!ocupado&&!self.juego,texto,String::new())
                };
                let ancho=ui.available_width().clamp(0.,260.);
                let mut respuesta=ui.add_enabled(puede,boton_principal(texto).min_size(Vec2::new(ancho,42.)));
                if !ayuda.is_empty(){respuesta=respuesta.on_hover_text(ayuda);}
                if respuesta.clicked(){
                    if let Some(n)=sel.clone(){
                        if self.plataforma==Plataforma::Heroic {
                            self.entrar_heroic(ctx, n, false);
                        } else {
                            self.entrar(ctx, n);
                        }
                    }
                }
                if self.plataforma==Plataforma::Epic {
                    if ui.add_enabled(!ocupado,egui::Button::new(t("Guardar la cuenta actual")).min_size(Vec2::new(0.,42.))).clicked(){
                        self.dialogo=Dialogo::Guardar(String::new());
                    }
                    ui.add_enabled_ui(!ocupado,|ui|{
                        if ui.button(t("Mostrar Epic")).clicked(){
                            self.en_fondo(ctx,cuentas::mostrar_epic);
                            self.aviso=Some((true,t("Abriendo Epic Games…")));
                        }
                        ui.menu_button(t("Opciones de cierre"),|ui|{
                            ui.label(t("Epic controla quién te ve en línea."));
                            if ui.button(t("Por qué sigo apareciendo en línea")).clicked() {
                                actualizar::abrir_url(AYUDA_PRESENCIA_EPIC);ui.close_menu();
                            }
                            if ui.button(t("Ayuda para cerrar sesiones en otros dispositivos")).clicked() {
                                actualizar::abrir_url(AYUDA_SESIONES_EPIC);ui.close_menu();
                            }
                            ui.separator();
                            for (o,etiqueta) in [(procesos::Objetivo::Epic,"Forzar cierre de Epic Games"),(procesos::Objetivo::Fortnite,"Forzar cierre de Fortnite")] {
                                if ui.button(t(etiqueta)).clicked(){self.dialogo=Dialogo::ForzarCierre(o);ui.close_menu();}
                            }
                        });
                    });
                } else if self.plataforma==Plataforma::Heroic {
                    let abrir_resp = ui.add_enabled(puede, egui::Button::new(t("Cambiar y abrir Heroic")).min_size(Vec2::new(0.,42.)))
                        .on_hover_text(t("Cambia la cuenta de Heroic y lo abre al momento."));
                    if abrir_resp.clicked() {
                        if let Some(n) = sel {
                            self.entrar_heroic(ctx, n, true);
                        }
                    }
                    if ui.add_enabled(!ocupado,egui::Button::new(t("Guardar la cuenta actual")).min_size(Vec2::new(0.,42.))).clicked(){
                        self.dialogo=Dialogo::Guardar(String::new());
                    }
                    ui.add_enabled_ui(!ocupado,|ui|{
                        if ui.button(t("Mostrar Heroic")).clicked(){
                            self.en_fondo(ctx, || heroic::HeroicManager::new().launch(None));
                            self.aviso=Some((true,t("Abriendo Heroic Games Launcher…")));
                        }
                        ui.menu_button(t("Opciones de cierre"),|ui|{
                            if ui.button(t("Forzar cierre de Heroic")).clicked(){self.dialogo=Dialogo::ForzarCierreHeroic;ui.close_menu();}
                            if ui.button(t("Forzar cierre de Fortnite")).clicked(){self.dialogo=Dialogo::ForzarCierre(procesos::Objetivo::Fortnite);ui.close_menu();}
                        });
                    });
                }
                if ocupado { ui.spinner(); }
            });
            ui.add_space(2.0);
            let pie = match self.plataforma {
                Plataforma::Epic => t("El cambio es local. Jano no comprueba el estado en línea ni cierra sesiones en otros dispositivos."),
                Plataforma::Steam => t("Doble clic para entrar · clic derecho: más opciones · Steam guarda las sesiones; Jano no ve contraseñas"),
                Plataforma::Minecraft => t("Doble clic para entrar · clic derecho: más opciones · el launcher guarda las sesiones; Jano no ve tokens"),
                Plataforma::Heroic => t("Doble clic para entrar · clic derecho: más opciones · sesiones cifradas en tu llavero (aisladas de Epic)"),
            };
            ui.label(RichText::new(pie).size(11.0).color(p_.tenue));
        });

        // Cuadrícula de cuentas.
        let mut doble = None;
        let mut anadir = false;
        let mut cambiar_icono: Option<(String, String)> = None;
        let mut abrir_galeria: Option<String> = None;
        let mut elegir_icono_cuenta: Option<String> = None;
        let mut accion_fav: Option<String> = None;
        let mut accion_color: Option<(String, String)> = None;
        let mut guardar_aqui_epic: Option<String> = None;
        let mut guardar_aqui_heroic: Option<String> = None;
        egui::CentralPanel::default().frame(egui::Frame::none().fill(p_.fondo).inner_margin(18.0)).show(ctx, |ui| {
            if self.juego {
                let txt = match self.plataforma {
                    Plataforma::Epic | Plataforma::Heroic => t("Fortnite está abierto"),
                    Plataforma::Steam => t("Hay un juego de Steam abierto"),
                    Plataforma::Minecraft => t("Hay una partida de Minecraft abierta"),
                };
                egui::Frame::none().fill(p_.aviso.gamma_multiply(0.18)).stroke(Stroke::new(1.0_f32, p_.aviso)).rounding(10.0).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        estado(ui, p_.aviso, &txt);
                        ui.label(RichText::new(t(if matches!(self.plataforma, Plataforma::Epic | Plataforma::Heroic) {"· al cambiar de cuenta podrás confirmar el cierre"} else {"· ciérralo para poder cambiar de cuenta"})).size(13.0));
                    });
                });
                ui.add_space(12.0);
            }
            if self.plataforma == Plataforma::Steam && !self.steam_instalado {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| { ui.label(RichText::new(t("Steam no está instalado en este PC")).size(19.0).strong()); });
                return;
            }
            if self.plataforma == Plataforma::Minecraft && !self.mc_instalado {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| { ui.label(RichText::new(t("Minecraft no está instalado en este PC (Prism Launcher o MultiMC)")).size(19.0).strong()); });
                return;
            }
            if self.plataforma == Plataforma::Heroic && !self.heroic_instalado {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| { ui.label(RichText::new(t("Heroic Games Launcher no está instalado en este PC")).size(19.0).strong()); });
                return;
            }
            if self.cuentas.is_empty() && self.recargando {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    ui.add_space(6.0);
                    ui.label(RichText::new(t("Espera un momento…")).color(p_.tenue));
                });
                return;
            }
            if self.cuentas.is_empty() {
                let mut iniciar_epic_en_heroic: Option<String> = None;
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(t("Aún no tienes cuentas guardadas")).size(19.0).strong());
                    ui.add_space(6.0);
                    ui.label(RichText::new(t("Pulsa «Iniciar sesión» y entra con tu cuenta en la ventana oficial.")).color(p_.tenue));
                    ui.label(RichText::new(t("En cuanto entres, la cuenta se guarda aquí.")).color(p_.tenue));
                    ui.add_space(14.0);
                    if ui.add_enabled(!ocupado && !self.juego, boton_principal(t("Iniciar sesión")).min_size(Vec2::new(300.0, 40.0))).clicked() { anadir = true; }
                    if matches!(self.plataforma, Plataforma::Epic | Plataforma::Heroic) {
                        ui.add_space(6.0);
                        if ui.add_enabled(!ocupado, egui::Button::new(t("Guardar la cuenta que tengo abierta")).min_size(Vec2::new(300.0, 34.0))).clicked() {
                            self.dialogo = Dialogo::Guardar(String::new());
                        }
                    }
                    if self.plataforma == Plataforma::Heroic && !self.epic_para_heroic.is_empty() {
                        ui.add_space(18.0);
                        ui.label(RichText::new(t("Tus cuentas de Epic guardadas")).strong().size(14.0));
                        ui.label(RichText::new(t("Heroic y Epic Games usan tokens distintos: inicia sesión una vez en Heroic con la cuenta que elijas y Jano la guardará sola.")).size(11.5).color(p_.tenue));
                        ui.add_space(8.0);
                        for nombre_epic in &self.epic_para_heroic {
                            ui.horizontal(|ui| {
                                ui.add_space((ui.available_width() - 320.0).max(0.0) / 2.0);
                                ui.allocate_ui_with_layout(Vec2::new(190.0, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(nombre_epic).size(13.5));
                                });
                                if ui.add_enabled(!ocupado && !self.juego, egui::Button::new(t("Entrar en Heroic")).min_size(Vec2::new(124.0, 30.0))).clicked() {
                                    iniciar_epic_en_heroic = Some(nombre_epic.clone());
                                }
                            });
                        }
                    }
                });
                if let Some(nombre) = iniciar_epic_en_heroic {
                    let corte = Arc::new(AtomicBool::new(false));
                    let (n2, c2) = (nombre.clone(), corte.clone());
                    self.en_fondo(ctx, move || {
                        let mgr = heroic::HeroicManager::new();
                        let backup = mgr.begin_add_account()?;
                        mgr.wait_and_save_new_account(&n2, backup.as_deref(), &c2)
                    });
                    self.aviso = Some((true, tf("Abriendo {} para iniciar sesión…", &[Plataforma::Heroic.nombre()])));
                    self.inicio = Some((nombre, corte));
                }
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                let tam = self.tam();
                let por_fila = ((ui.available_width() + 14.0) / (tam.x + 14.0)).floor().max(1.0);
                let ancho = por_fila * (tam.x + 14.0) - 14.0;
                let margen = ((ui.available_width() - ancho) / 2.0).max(0.0);
                ui.horizontal(|ui| { ui.add_space(margen); ui.vertical(|ui| { ui.set_max_width(ancho + 1.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(14.0, 14.0);
                    let claves: Vec<String> = self.cuentas.iter().map(|x| x.clave.clone()).collect();
                    for (i, clave) in claves.iter().enumerate() {
                        let tx = self.textura(ui.ctx(), clave);
                        let resp = self.tarjeta(ui, &self.cuentas[i], tx);
                        let resp = resp.on_hover_text(if self.cuentas[i].activa { t("Esta es la cuenta en uso ahora") } else { t("Doble clic para entrar con esta cuenta") });
                        if resp.clicked() { self.seleccion = Some(clave.clone()); }
                        if resp.double_clicked() { doble = Some(clave.clone()); }
                        let es_steam = self.plataforma == Plataforma::Steam;
                        let es_epic = self.plataforma == Plataforma::Epic;
                        let es_mc = self.plataforma == Plataforma::Minecraft;
                        let es_heroic = self.plataforma == Plataforma::Heroic;
                        let es_fav = self.ajustes.favoritas.contains(clave);
                        let nombre = self.cuentas[i].nombre.clone();
                        resp.context_menu(|ui| {
                            if ui.button(t("Entrar con esta cuenta")).clicked() { doble = Some(clave.clone()); ui.close_menu(); }
                            ui.menu_button(t("Icono"), |ui| {
                                let defecto = if es_steam { t("Avatar de Steam (por defecto)") } else { t("Inicial (por defecto)") };
                                for (k, txt) in [("inicial", defecto), ("fortnite", "Fortnite".into()), ("rocket-league", "Rocket League".into())] {
                                    if ui.button(txt).clicked() { cambiar_icono = Some((clave.clone(), k.to_string())); ui.close_menu(); }
                                }
                                if ui.button(t("Más iconos (Steam, Ubisoft, juegos…)…")).clicked() { abrir_galeria = Some(clave.clone()); ui.close_menu(); }
                                if ui.add_enabled(self.archivo_rx.is_none(), egui::Button::new(t("Elegir imagen…"))).clicked() {
                                    elegir_icono_cuenta = Some(clave.clone());
                                    ui.close_menu();
                                }
                            });
                            if ui.button(t("Renombrar…")).clicked() { self.dialogo = Dialogo::Renombrar { clave: clave.clone(), nuevo: nombre.clone() }; ui.close_menu(); }
                            if ui.button(if es_fav { t("Quitar de favoritas") } else { t("Favorita") }).clicked() { accion_fav = Some(clave.clone()); ui.close_menu(); }
                            ui.menu_button(t("Color"), |ui| {
                                ui.horizontal(|ui| {
                                    for (n, h) in COLORES {
                                        let col = tema::hex(h).unwrap_or(Color32::GRAY);
                                        if ui.add(egui::Button::new("").fill(col).min_size(Vec2::splat(22.0))).on_hover_text(t(n)).clicked() {
                                            accion_color = Some((clave.clone(), h.to_string())); ui.close_menu();
                                        }
                                    }
                                });
                                if ui.button(t("Por defecto")).clicked() { accion_color = Some((clave.clone(), String::new())); ui.close_menu(); }
                            });
                            if es_epic && ui.add_enabled(!ocupado, egui::Button::new(t("Guardar aquí la sesión actual"))).clicked() {
                                guardar_aqui_epic = Some(clave.clone());
                                ui.close_menu();
                            }
                            if es_heroic && ui.add_enabled(!ocupado, egui::Button::new(t("Guardar aquí la sesión actual"))).clicked() {
                                guardar_aqui_heroic = Some(clave.strip_prefix("heroic:").unwrap_or(clave).to_string());
                                ui.close_menu();
                            }
                            ui.separator();
                            let borrar = if es_steam { t("Quitar de Steam…") } else if es_mc { t("Quitar del launcher…") } else { t("Borrar copia…") };
                            if ui.button(RichText::new(borrar).color(c().peligro)).clicked() { self.dialogo = Dialogo::Borrar(clave.clone()); ui.close_menu(); }
                        });
                    }
                    if self.tarjeta_anadir(ui).on_hover_text(t("Abre el inicio de sesión oficial y guarda la cuenta aquí")).clicked() { anadir = true; }
                });
                }); });
            });
        });
        if let Some((n, e)) = cambiar_icono { self.poner_icono(&n, &e); }
        if let Some(n) = abrir_galeria { self.abrir_galeria(ctx, n); }
        if let Some(clave) = elegir_icono_cuenta {
            self.abrir_selector_archivo(ctx, DestinoArchivo::Cuenta(clave));
        }
        if let Some(clave) = guardar_aqui_epic {
            self.en_fondo(ctx, move || match cuentas::sesion_actual() {
                Some(s) => cuentas::guardar(&clave, &s)
                    .map(|()| tf("Sesión actual guardada en «{}».", &[&clave])),
                None => Err(t("No hay ninguna sesión de Epic iniciada.")),
            });
        }
        if let Some(name) = guardar_aqui_heroic {
            self.en_fondo(ctx, move || {
                let mgr = heroic::HeroicManager::new();
                match mgr.current_raw_session() {
                    Some(s) => mgr
                        .save_session(&name, &s)
                        .map(|_| tf("Sesión actual guardada en «{}».", &[&name])),
                    None => Err(t("No hay ninguna sesión de Heroic iniciada.")),
                }
            });
        }
        if let Some(k) = accion_fav {
            if let Some(i) = self.ajustes.favoritas.iter().position(|x| *x == k) { self.ajustes.favoritas.remove(i); } else { self.ajustes.favoritas.push(k); }
            let aj = self.ajustes.clone();
            std::thread::spawn(move || ajustes::guardar(&aj));
            self.recargar_async(ctx);
        }
        if let Some((k, h)) = accion_color {
            if h.is_empty() { self.ajustes.colores.remove(&k); } else { self.ajustes.colores.insert(k, h); }
            let aj = self.ajustes.clone();
            std::thread::spawn(move || ajustes::guardar(&aj));
        }
        if let Some(n) = doble { self.seleccion = Some(n.clone()); self.entrar(ctx, n); }
        if anadir && !ocupado {
            if self.juego { self.aviso = Some((false, self.aviso_juego())); }
            else {
                let sugerido = if matches!(self.plataforma, Plataforma::Epic | Plataforma::Heroic) { tf("Cuenta {}", &[&(self.cuentas.len() + 1).to_string()]) } else { String::new() };
                self.dialogo = Dialogo::Anadir(sugerido);
            }
        }

        if let Some((n, corte)) = &self.inicio {
            let (n, corte) = (n.clone(), corte.clone());
            let plat = self.plataforma.nombre();
            egui::Window::new(t("Esperando a que inicies sesión")).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                let msg = if n.is_empty() { tf("Inicia sesión en la ventana de {}.", &[plat]) } else { tf("Inicia sesión en la ventana de {}. Se guardará como «{}».", &[plat, &n]) };
                ui.horizontal(|ui| { ui.spinner(); ui.label(msg); });
                let ayuda = match self.plataforma {
                    Plataforma::Epic => t("Puede tardar unos segundos en abrirse. Si te pide un código de verificación, ponlo allí."),
                    Plataforma::Steam => t("Marca «Recordarme» al entrar para que Steam guarde la sesión."),
                    Plataforma::Minecraft => t("Añade la cuenta en el launcher: Cuentas → Añadir Microsoft. Se guardará aquí sola."),
                    Plataforma::Heroic => t("Inicia sesión en Heroic. Se guardará automáticamente y si cancelas se restaurará la cuenta previa."),
                };
                ui.label(RichText::new(ayuda).size(12.0).color(c().tenue));
                ui.add_space(4.0);
                if ui.button(t("Cancelar")).clicked() { corte.store(true, Ordering::Relaxed); }
            });
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }

        // Diálogos.
        let mut cerrar = false;
        if let Dialogo::Galeria { cuenta, buscar } = &self.dialogo {
            let (cuenta, mut b) = (cuenta.clone(), buscar.clone());
            let fin = self.ventana_galeria(ctx, &cuenta, &mut b);
            if let Dialogo::Galeria { buscar, .. } = &mut self.dialogo { *buscar = b; }
            if fin { self.dialogo = Dialogo::Ninguno; }
        }
        if matches!(self.dialogo, Dialogo::Ajustes) && self.ventana_ajustes(ctx) { self.dialogo = Dialogo::Ninguno; }
        if matches!(self.dialogo, Dialogo::Kaspersky { .. }) && self.ventana_kaspersky(ctx) { self.dialogo = Dialogo::Ninguno; }
        let plataforma = self.plataforma;
        match &mut self.dialogo {
            Dialogo::Ninguno | Dialogo::Galeria { .. } | Dialogo::Ajustes | Dialogo::Kaspersky { .. } => {}
            Dialogo::CambiarCerrandoFortnite { clave, nombre, abrir_heroic } => {
                let es_heroic = clave.starts_with("heroic:");
                let abrir_despues = *abrir_heroic;
                let mut confirmar=false;
                egui::Window::new(t("Cerrar Fortnite y cambiar de cuenta")).collapsible(false).resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                        let msg = if es_heroic {
                            tf("Jano cerrará Fortnite y Heroic para abrir «{}».", &[nombre])
                        } else {
                            tf("Jano cerrará Fortnite y Epic Games para abrir «{}».", &[nombre])
                        };
                        ui.label(msg);
                        ui.label(t("Si estás en una partida, saldrás de ella."));
                        ui.horizontal(|ui|{
                            if ui.button(t("Cancelar")).clicked(){cerrar=true;}
                            if ui.add_enabled(!ocupado,egui::Button::new(t("Cerrar y cambiar"))).clicked(){confirmar=true;}
                        });
                    });
                if confirmar{
                    let clave=clave.clone();
                    cerrar=true;
                    if let Some(name) = clave.strip_prefix("heroic:") {
                        let name = name.to_string();
                        self.en_fondo(ctx, move || {
                            let mgr = heroic::HeroicManager::new();
                            if abrir_despues {
                                mgr.switch_and_launch(&name, true)
                            } else {
                                mgr.switch_account(&name, true)
                            }
                        });
                    } else {
                        self.en_fondo(ctx,move||cuentas::cambiar_con_cierre(&clave,true));
                    }
                    self.aviso=Some((true,t("Cerrando Fortnite antes del cambio…")));
                }
            }
            Dialogo::ForzarCierreHeroic => {
                let mut confirmar = false;
                egui::Window::new(tf("¿Cerrar {}?", &["Heroic"])).collapsible(false).resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                        ui.label(t("Se intentará un cierre normal primero. Si no responde, se forzará."));
                        ui.horizontal(|ui| {
                            if ui.button(t("Cancelar")).clicked() { cerrar = true; }
                            if ui.button(t("Forzar cierre")).clicked() { confirmar = true; }
                        });
                    });
                if confirmar {
                    cerrar = true;
                    self.en_fondo(ctx, || heroic::HeroicManager::new().close(true));
                    self.aviso = Some((true, tf("Cerrando {}…", &["Heroic"])));
                }
            }
            Dialogo::ForzarCierre(o) => {
                let objetivo = *o;
                let mut confirmar = false;
                egui::Window::new(tf("¿Cerrar {}?", &[objetivo.nombre()])).collapsible(false).resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                        ui.label(t("Se intentará un cierre normal primero. Si no responde, se forzará."));
                        if objetivo == procesos::Objetivo::Fortnite {
                            ui.label(t("Si estás en una partida, saldrás de ella."));
                        }
                        ui.horizontal(|ui| {
                            if ui.button(t("Cancelar")).clicked() { cerrar = true; }
                            if ui.button(t("Forzar cierre")).clicked() { confirmar = true; }
                        });
                    });
                if confirmar {
                    cerrar = true;
                    self.en_fondo(ctx, move || procesos::cerrar(objetivo));
                    self.aviso = Some((true, tf("Cerrando {}…", &[objetivo.nombre()])));
                }
            }
            Dialogo::Anadir(nombre) => {
                let mut empezar = None;
                let opcional = !matches!(plataforma, Plataforma::Epic | Plataforma::Heroic);
                egui::Window::new(tf("Iniciar sesión en {}", &[plataforma.nombre()])).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                    ui.label(match plataforma {
                        Plataforma::Epic | Plataforma::Heroic => t("¿Qué nombre le pongo a la cuenta nueva?"),
                        Plataforma::Steam => t("Nombre para la cuenta (opcional; si no, uso el de Steam):"),
                        Plataforma::Minecraft => t("Nombre para la cuenta (opcional; si no, uso el de Minecraft):"),
                    });
                    ui.add(egui::TextEdit::singleline(nombre).hint_text(t("p. ej. Pilahito"))).request_focus();
                    ui.add_space(4.0);
                    ui.label(RichText::new(tf("Se abrirá la ventana oficial de {} para que inicies sesión allí (tu contraseña nunca pasa por esta app).\nEn cuanto entres, la cuenta se guarda aquí sola.", &[plataforma.nombre()])).size(12.0).color(c().tenue));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let valido = opcional || !nombre.trim().is_empty();
                        let intro = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.add_enabled(valido, boton_principal(t("Iniciar sesión"))).clicked() || (intro && valido) { empezar = Some(nombre.trim().to_string()); }
                        if ui.button(t("Cancelar")).clicked() { cerrar = true; }
                    });
                });
                if let Some(n) = empezar {
                    if !n.is_empty() && self.cuentas.iter().any(|x| x.nombre == n) {
                        self.aviso = Some((false, tf("Ya hay una cuenta llamada «{}». Elige otro nombre.", &[&n])));
                    } else {
                        let corte = Arc::new(AtomicBool::new(false));
                        let (n2, c2) = (n.clone(), corte.clone());
                        match plataforma {
                            Plataforma::Epic => self.en_fondo(ctx, move || { cuentas::nueva()?; cuentas::esperar_y_guardar(&n2, &c2) }),
                            Plataforma::Steam => {
                                let antes: Vec<String> = self.cuentas.iter().filter_map(|x| x.steam.as_ref().map(|s| s.id.clone())).collect();
                                self.en_fondo(ctx, move || {
                                    steam::nueva()?;
                                    let s = steam::esperar_nueva(&antes, &c2)?;
                                    if !n2.is_empty() { ajustes::poner_alias(&format!("steam:{}", s.id), &n2); }
                                    Ok(tf("Sesión iniciada y guardada como «{}».", &[if n2.is_empty() { &s.persona } else { &n2 }]))
                                });
                            }
                            Plataforma::Minecraft => {
                                let antes: Vec<String> = self.cuentas.iter().filter_map(|x| x.mc.as_ref().map(|m| m.id.clone())).collect();
                                self.en_fondo(ctx, move || {
                                    minecraft::nueva()?;
                                    let m = minecraft::esperar_nueva(&antes, &c2)?;
                                    if !n2.is_empty() { ajustes::poner_alias(&format!("mc:{}", m.id), &n2); }
                                    Ok(tf("Sesión iniciada y guardada como «{}».", &[if n2.is_empty() { &m.nombre } else { &n2 }]))
                                });
                            }
                            Plataforma::Heroic => self.en_fondo(ctx, move || {
                                let mgr = heroic::HeroicManager::new();
                                let backup = mgr.begin_add_account()?;
                                mgr.wait_and_save_new_account(&n2, backup.as_deref(), &c2)
                            }),
                        }
                        self.aviso = Some((true, tf("Abriendo {} para iniciar sesión…", &[plataforma.nombre()])));
                        self.inicio = Some((n, corte));
                        cerrar = true;
                    }
                }
            }
            Dialogo::Guardar(nombre) => {
                let es_heroic = plataforma == Plataforma::Heroic;
                let mut guardar_nombre: Option<String> = None;
                egui::Window::new(t("Guardar la cuenta actual")).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                    ui.label(if es_heroic {
                        t("¿Con qué nombre guardas la cuenta que tiene Heroic abierta ahora?")
                    } else {
                        t("¿Con qué nombre guardas la cuenta que tiene Epic abierta ahora?")
                    });
                    ui.add(egui::TextEdit::singleline(nombre).hint_text(t("p. ej. Pilahito"))).request_focus();
                    ui.horizontal(|ui| {
                        let intro = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.add_enabled(!ocupado, egui::Button::new(t("Guardar"))).clicked() || (intro && !ocupado) {
                            guardar_nombre = Some(nombre.clone());
                            cerrar = true;
                        }
                        if ui.button(t("Cancelar")).clicked() { cerrar = true; }
                    });
                });
                if let Some(n) = guardar_nombre {
                    self.en_fondo(ctx, move || {
                        let limpio = n.trim().to_string();
                        if es_heroic {
                            heroic::HeroicManager::new()
                                .save_current(&n)
                                .map(|_| tf("Cuenta guardada como «{}».", &[&limpio]))
                        } else {
                            match cuentas::sesion_actual() {
                                None => Err(t("No hay ninguna sesión de Epic iniciada para guardar.")),
                                Some(s) => cuentas::guardar(&n, &s)
                                    .map(|()| tf("Cuenta guardada como «{}».", &[&limpio])),
                            }
                        }
                    });
                }
            }
            Dialogo::Renombrar { clave, nuevo } => {
                let mut renombrar_a: Option<(String, String)> = None;
                egui::Window::new(t("Renombrar cuenta")).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                    ui.add(egui::TextEdit::singleline(nuevo));
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!ocupado, egui::Button::new(t("Renombrar"))).clicked() {
                            renombrar_a = Some((clave.clone(), nuevo.clone()));
                            cerrar = true;
                        }
                        if ui.button(t("Cancelar")).clicked() { cerrar = true; }
                    });
                });
                if let Some((clave, nuevo)) = renombrar_a {
                    let limpio = nuevo.trim().to_string();
                    if clave.starts_with("steam:") || clave.starts_with("mc:") {
                        self.en_fondo(ctx, move || {
                            ajustes::poner_alias(&clave, &limpio);
                            Ok(tf("Ahora se llama «{}».", &[&limpio]))
                        });
                    } else if let Some(viejo) = clave.strip_prefix("heroic:") {
                        let viejo = viejo.to_string();
                        let nueva_clave = format!("heroic:{limpio}");
                        self.en_fondo_post(ctx, move || {
                            match heroic::HeroicManager::new().rename_account(&viejo, &limpio) {
                                Ok(()) => ResultadoTarea {
                                    resultado: Ok(tf("Ahora se llama «{}».", &[&limpio])),
                                    post: Some(PostAccion::RenombrarMeta {
                                        vieja: clave,
                                        nueva: nueva_clave,
                                    }),
                                },
                                Err(e) => ResultadoTarea {
                                    resultado: Err(e),
                                    post: None,
                                },
                            }
                        });
                    } else {
                        self.en_fondo_post(ctx, move || match cuentas::renombrar(&clave, &limpio) {
                            Ok(()) => ResultadoTarea {
                                resultado: Ok(tf("Ahora se llama «{}».", &[&limpio])),
                                post: Some(PostAccion::RenombrarMeta {
                                    vieja: clave,
                                    nueva: limpio,
                                }),
                            },
                            Err(e) => ResultadoTarea {
                                resultado: Err(e),
                                post: None,
                            },
                        });
                    }
                }
            }
            Dialogo::Borrar(clave) => {
                let clave = clave.clone();
                let nombre = self.cuentas.iter().find(|x| x.clave == clave).map(|x| x.nombre.clone()).unwrap_or_default();
                let es_steam = clave.starts_with("steam:");
                let es_mc = clave.starts_with("mc:");
                let es_heroic = clave.starts_with("heroic:");
                let mut confirmar = false;
                egui::Window::new(if es_steam { t("Quitar de Steam") } else if es_mc { t("Quitar del launcher") } else { t("Borrar copia") }).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                    if es_mc {
                        ui.label(tf("¿Quitar «{}» del launcher de Minecraft?", &[&nombre]));
                        ui.label(RichText::new(t("Se cierra el launcher. Tu cuenta de Microsoft no se borra; solo tendrás que volver a añadirla.")).size(12.0).color(c().tenue));
                    } else if es_steam {
                        ui.label(tf("¿Quitar «{}» de la lista de cuentas de Steam?", &[&nombre]));
                        ui.label(RichText::new(t("Se cierra Steam. La cuenta no se borra; solo tendrás que volver a iniciar sesión.")).size(12.0).color(c().tenue));
                    } else if es_heroic {
                        ui.label(tf("¿Borrar la copia guardada de «{}»?", &[&nombre]));
                        ui.label(RichText::new(t("La copia de Heroic no se borra en el launcher; solo tendrás que volver a iniciar sesión para guardarla.")).size(12.0).color(c().tenue));
                    } else {
                        ui.label(tf("¿Borrar la copia guardada de «{}»?", &[&nombre]));
                        ui.label(RichText::new(t("La cuenta de Epic no se borra; solo tendrás que volver a iniciar sesión para guardarla.")).size(12.0).color(c().tenue));
                    }
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!ocupado, egui::Button::new(RichText::new(t("Sí, quitar")).color(c().peligro))).clicked() { confirmar = true; }
                        if ui.button(t("Cancelar")).clicked() { cerrar = true; }
                    });
                });
                if confirmar {
                    if let Some(id) = clave.strip_prefix("mc:") {
                        let id = id.to_string();
                        self.en_fondo(ctx, move || minecraft::olvidar(&id).map(|_| t("Cuenta quitada del launcher.")));
                    } else if let Some(id) = clave.strip_prefix("steam:") {
                        let id = id.to_string();
                        self.en_fondo(ctx, move || steam::olvidar(&id).map(|_| t("Cuenta quitada de Steam.")));
                    } else if let Some(name) = clave.strip_prefix("heroic:") {
                        let name = name.to_string();
                        let nombre_bg = nombre;
                        self.en_fondo(ctx, move || {
                            heroic::HeroicManager::new()
                                .delete_account(&name)
                                .map(|()| tf("Copia de «{}» borrada.", &[&nombre_bg]))
                        });
                    } else {
                        let nombre_bg = nombre;
                        self.en_fondo(ctx, move || {
                            cuentas::borrar_copia(&clave)
                                .map(|()| tf("Copia de «{}» borrada.", &[&nombre_bg]))
                        });
                    }
                    cerrar = true;
                }
            }
        }
        if cerrar {
            self.dialogo = Dialogo::Ninguno;
        }
        if ocupado
            || self.recargando
            || self.sondeo_rx.is_some()
            || self.archivo_rx.is_some()
            || !self.texturas_pendientes.is_empty()
            || !self.miniatura_pendientes.is_empty()
            || self.kaspersky_init_rx.is_some()
            || self.kaspersky_analisis_rx.is_some()
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }
}

fn main() -> eframe::Result<()> {
    #[cfg(target_os = "windows")]
    win::attach_parent_console_if_cli();
    actualizar::limpiar_anterior();
    i18n::poner(&ajustes::cargar().idioma);
    if let Some(code) = cli::run_if_args() {
        if code != 0 {
            std::process::exit(code);
        }
        return Ok(());
    }
    eframe::run_native(
        "Jano",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_app_id("io.github.pilahito.Jano").with_title("Jano")
                .with_inner_size([800.0, 600.0]).with_min_inner_size([560.0, 420.0])
                .with_icon(Arc::new(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icono.png")).unwrap_or_default())),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::nuevo(cc)))),
    )
}
