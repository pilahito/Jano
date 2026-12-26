//! Interfaz de línea de comandos unificada de Jano (con salida estructurada `--json`
//! y compatibilidad retroactiva con los comandos legacy).
use crate::{actualizar, ajustes, cuentas, heroic, llavero, minecraft, procesos, steam};
use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;

#[derive(Debug, Parser, PartialEq, Eq)]
#[command(
    name = "jano",
    version = actualizar::ACTUAL,
    about = "Cambia de cuenta local de Epic Games, Heroic, Steam y Minecraft.",
    long_about = "Sin subcomandos abre la interfaz gráfica.\n\nComandos legacy compatibles:\n  jano lista\n  jano cambiar <NOMBRE>\n  jano heroic lista\n  jano heroic cambiar <NOMBRE>\n  jano heroic abrir [APP_NAME]"
)]
pub struct Cli {
    /// Comprueba si Epic Games Launcher, Fortnite u otro juego de Epic están abiertos.
    #[arg(long = "comprobar-juegos")]
    pub comprobar_juegos: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand, PartialEq, Eq)]
pub enum Commands {
    /// Lista las cuentas guardadas/detectadas.
    List {
        /// Plataforma a consultar.
        #[arg(long, value_enum, default_value_t = PlatformFilter::All)]
        platform: PlatformFilter,
        /// Emite exclusivamente JSON válido por stdout.
        #[arg(long)]
        json: bool,
    },
    /// Cambia de cuenta en una plataforma respetando protecciones de juegos activos.
    Switch {
        /// Plataforma objetivo.
        #[arg(value_enum)]
        platform: PlatformArg,
        /// Nombre, alias o identificador de la cuenta.
        account: String,
        /// Abre el launcher tras cambiar de cuenta (cuando aplica).
        #[arg(long)]
        launch: bool,
        /// En Heroic, lanza directamente un juego de Legendary tras el cambio.
        #[arg(long, value_name = "APP_NAME")]
        game: Option<String>,
        /// Emite exclusivamente JSON válido por stdout.
        #[arg(long)]
        json: bool,
    },
    /// Muestra la cuenta activa real por cada plataforma detectada.
    Status {
        /// Emite exclusivamente JSON válido por stdout.
        #[arg(long)]
        json: bool,
    },
    /// [Legacy] Lista las cuentas de Epic guardadas en el llavero.
    Lista,
    /// [Legacy] Cambia a la cuenta de Epic indicada.
    Cambiar {
        /// Nombre de la cuenta de Epic.
        nombre: String,
    },
    /// [Legacy] Subcomandos clásicos de Heroic (`lista`, `cambiar`, `abrir`).
    Heroic {
        #[command(subcommand)]
        action: HeroicLegacyAction,
    },
}

#[derive(Debug, Subcommand, PartialEq, Eq)]
pub enum HeroicLegacyAction {
    /// Lista las cuentas de Heroic guardadas en el llavero.
    Lista,
    /// Cambia la cuenta activa de Heroic.
    Cambiar { nombre: String },
    /// Abre Heroic (o un juego concreto de Legendary).
    Abrir { app_name: Option<String> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum PlatformArg {
    Epic,
    Heroic,
    Steam,
    Minecraft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum PlatformFilter {
    Epic,
    Heroic,
    Steam,
    Minecraft,
    All,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AccountEntry {
    pub platform: String,
    pub name: String,
    pub active: bool,
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlatformStatus {
    pub platform: String,
    pub installed: bool,
    pub launcher_running: bool,
    pub game_running: bool,
    pub active: Option<AccountEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SwitchResult {
    pub ok: bool,
    pub platform: String,
    pub name: String,
    pub message: String,
    pub launched: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ErrorOutput {
    pub ok: bool,
    pub error: String,
}

pub fn parse_args<I, T>(iter: I) -> Result<Cli, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    Cli::try_parse_from(iter)
}

fn emit_error(json: bool, msg: &str) -> i32 {
    if json {
        let out = ErrorOutput {
            ok: false,
            error: msg.to_string(),
        };
        if let Ok(s) = serde_json::to_string_pretty(&out) {
            println!("{s}");
        } else {
            println!("{{\"ok\":false,\"error\":\"Error interno al serializar JSON\"}}");
        }
    } else {
        eprintln!("{msg}");
    }
    1
}

fn collect_epic_accounts(strict: bool) -> Result<Vec<AccountEntry>, String> {
    let active_id = match llavero::leer_res(&llavero::EPIC) {
        Ok(s) => s.map(|x| cuentas::info(&x).cuenta_id).unwrap_or_default(),
        Err(e) if strict => return Err(e),
        Err(_) => String::new(),
    };
    let names = match llavero::guardadas_en_res(llavero::MIO) {
        Ok(n) => n,
        Err(e) if strict => return Err(e),
        Err(_) => Vec::new(),
    };
    let mut out = Vec::new();
    for name in names.into_iter().filter(|n| n != cuentas::COPIA_ORIGINAL) {
        let id = cuentas::sesion_de(&name)
            .map(|s| cuentas::info(&s).cuenta_id)
            .unwrap_or_default();
        let active = !id.is_empty() && id == active_id;
        out.push(AccountEntry {
            platform: "epic".into(),
            display_name: name.clone(),
            name,
            active,
        });
    }
    Ok(out)
}

fn collect_heroic_accounts(strict: bool) -> Result<Vec<AccountEntry>, String> {
    let mgr = heroic::HeroicManager::new();
    if strict {
        let names = llavero::guardadas_en_res(heroic::KEYRING_SERVICE)?;
        let active_id = mgr.active_account_id().unwrap_or_default();
        let mut out = Vec::new();
        for name in names.into_iter().filter(|n| n != heroic::COPIA_ORIGINAL) {
            let meta = mgr
                .get_session(&name)
                .and_then(|raw| heroic::session::parse_user_meta(&raw))
                .unwrap_or_default();
            let active = !meta.account_id.is_empty() && meta.account_id == active_id;
            let display_name = if meta.display_name.is_empty() {
                name.clone()
            } else {
                meta.display_name
            };
            out.push(AccountEntry {
                platform: "heroic".into(),
                name,
                active,
                display_name,
            });
        }
        return Ok(out);
    }
    Ok(mgr
        .list_accounts()
        .into_iter()
        .map(|h| {
            let display_name = if h.display_name.is_empty() {
                h.name.clone()
            } else {
                h.display_name
            };
            AccountEntry {
                platform: "heroic".into(),
                name: h.name,
                active: h.active,
                display_name,
            }
        })
        .collect())
}

fn collect_steam_accounts() -> Vec<AccountEntry> {
    let active_user = steam::activa();
    let aliases = ajustes::alias();
    steam::cuentas()
        .into_iter()
        .map(|s| {
            let clave = format!("steam:{}", s.id);
            let display_name = aliases.get(&clave).cloned().unwrap_or_else(|| {
                if s.persona.is_empty() {
                    s.cuenta.clone()
                } else {
                    s.persona.clone()
                }
            });
            AccountEntry {
                platform: "steam".into(),
                name: s.cuenta.clone(),
                active: !active_user.is_empty() && active_user.eq_ignore_ascii_case(&s.cuenta),
                display_name,
            }
        })
        .collect()
}

fn collect_minecraft_accounts() -> Vec<AccountEntry> {
    let aliases = ajustes::alias();
    minecraft::cuentas()
        .into_iter()
        .map(|m| {
            let clave = format!("mc:{}", m.id);
            let display_name = aliases.get(&clave).cloned().unwrap_or_else(|| m.nombre.clone());
            AccountEntry {
                platform: "minecraft".into(),
                name: m.nombre,
                active: m.activa,
                display_name,
            }
        })
        .collect()
}

fn collect_accounts(filter: PlatformFilter) -> Result<Vec<AccountEntry>, String> {
    match filter {
        PlatformFilter::Epic => collect_epic_accounts(true),
        PlatformFilter::Heroic => collect_heroic_accounts(true),
        PlatformFilter::Steam => Ok(collect_steam_accounts()),
        PlatformFilter::Minecraft => Ok(collect_minecraft_accounts()),
        PlatformFilter::All => {
            let mut all = Vec::new();
            all.extend(collect_epic_accounts(false)?);
            all.extend(collect_heroic_accounts(false)?);
            all.extend(collect_steam_accounts());
            all.extend(collect_minecraft_accounts());
            Ok(all)
        }
    }
}

fn collect_statuses() -> Vec<PlatformStatus> {
    let heroic_mgr = heroic::HeroicManager::new();
    let epic_active = collect_epic_accounts(false)
        .ok()
        .and_then(|v| v.into_iter().find(|a| a.active));
    let heroic_active = collect_heroic_accounts(false)
        .ok()
        .and_then(|v| v.into_iter().find(|a| a.active));
    let steam_active = collect_steam_accounts().into_iter().find(|a| a.active);
    let mc_active = collect_minecraft_accounts().into_iter().find(|a| a.active);

    vec![
        PlatformStatus {
            platform: "epic".into(),
            installed: cfg!(any(target_os = "linux", target_os = "windows")),
            launcher_running: cuentas::launcher_abierto(),
            game_running: cuentas::juego_abierto(),
            active: epic_active,
        },
        PlatformStatus {
            platform: "heroic".into(),
            installed: heroic_mgr.is_installed(),
            launcher_running: heroic_mgr.is_running(),
            game_running: heroic_mgr.is_game_running(),
            active: heroic_active,
        },
        PlatformStatus {
            platform: "steam".into(),
            installed: steam::instalado(),
            launcher_running: steam::abierto(),
            game_running: steam::juego_abierto(),
            active: steam_active,
        },
        PlatformStatus {
            platform: "minecraft".into(),
            installed: minecraft::instalado(),
            launcher_running: minecraft::abierto(),
            game_running: minecraft::juego_abierto(),
            active: mc_active,
        },
    ]
}

fn do_switch(
    platform: PlatformArg,
    account: &str,
    launch: bool,
    game: Option<&str>,
) -> Result<SwitchResult, String> {
    match platform {
        PlatformArg::Epic => {
            // `cuentas::cambiar` ya protege contra Fortnite y otros juegos de Epic y abre el launcher.
            let msg = cuentas::cambiar(account)?;
            Ok(SwitchResult {
                ok: true,
                platform: "epic".into(),
                name: account.to_string(),
                message: msg,
                launched: true,
            })
        }
        PlatformArg::Heroic => {
            let mgr = heroic::HeroicManager::new();
            let mut msg = mgr.switch_account(account, false)?;
            let mut launched = false;
            if launch || game.is_some() {
                let open_msg = mgr.launch(game)?;
                msg = format!("{msg} {open_msg}");
                launched = true;
            }
            Ok(SwitchResult {
                ok: true,
                platform: "heroic".into(),
                name: account.to_string(),
                message: msg,
                launched,
            })
        }
        PlatformArg::Steam => {
            let aliases = ajustes::alias();
            let found = steam::cuentas()
                .into_iter()
                .find(|s| {
                    let alias = aliases.get(&format!("steam:{}", s.id)).map(String::as_str);
                    s.cuenta.eq_ignore_ascii_case(account)
                        || s.persona.eq_ignore_ascii_case(account)
                        || s.id == account
                        || alias.is_some_and(|a| a.eq_ignore_ascii_case(account))
                })
                .ok_or_else(|| format!("No existe la cuenta de Steam «{account}»."))?;
            let msg = steam::cambiar(&found)?;
            Ok(SwitchResult {
                ok: true,
                platform: "steam".into(),
                name: found.cuenta,
                message: msg,
                launched: true,
            })
        }
        PlatformArg::Minecraft => {
            let aliases = ajustes::alias();
            let found = minecraft::cuentas()
                .into_iter()
                .find(|m| {
                    let alias = aliases.get(&format!("mc:{}", m.id)).map(String::as_str);
                    m.nombre.eq_ignore_ascii_case(account)
                        || m.id == account
                        || alias.is_some_and(|a| a.eq_ignore_ascii_case(account))
                })
                .ok_or_else(|| format!("No existe la cuenta de Minecraft «{account}»."))?;
            let msg = minecraft::cambiar(&found)?;
            Ok(SwitchResult {
                ok: true,
                platform: "minecraft".into(),
                name: found.nombre,
                message: msg,
                launched: true,
            })
        }
    }
}

/// Ejecuta la CLI si se pasaron argumentos. Devuelve `Some(exit_code)` si terminó en modo CLI,
/// o `None` si debe abrirse la ventana gráfica.
pub fn run_if_args() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() <= 1 {
        return None;
    }

    let cli = match parse_args(&args) {
        Ok(c) => c,
        Err(e) => {
            let code = e.exit_code();
            let _ = e.print();
            return Some(code);
        }
    };

    if cli.comprobar_juegos {
        println!(
            "Epic Games Launcher: {}",
            procesos::abierto(procesos::Objetivo::Epic)
        );
        println!(
            "Fortnite: {}",
            procesos::abierto(procesos::Objetivo::Fortnite)
        );
        println!("Juego de Epic abierto: {}", cuentas::juego_abierto());
        return Some(0);
    }

    let cmd = cli.command?;
    let code = match cmd {
        Commands::List { platform, json } => match collect_accounts(platform) {
            Ok(entries) => {
                if json {
                    match serde_json::to_string_pretty(&entries) {
                        Ok(s) => println!("{s}"),
                        Err(e) => return Some(emit_error(true, &e.to_string())),
                    }
                } else {
                    for e in entries {
                        let mark = if e.active { "★" } else { " " };
                        if e.display_name == e.name || e.display_name.is_empty() {
                            println!("{mark} [{}] {}", e.platform, e.name);
                        } else {
                            println!("{mark} [{}] {} ({})", e.platform, e.name, e.display_name);
                        }
                    }
                }
                0
            }
            Err(err) => emit_error(json, &err),
        },
        Commands::Switch {
            platform,
            account,
            launch,
            game,
            json,
        } => match do_switch(platform, &account, launch, game.as_deref()) {
            Ok(res) => {
                if json {
                    match serde_json::to_string_pretty(&res) {
                        Ok(s) => println!("{s}"),
                        Err(e) => return Some(emit_error(true, &e.to_string())),
                    }
                } else {
                    println!("{}", res.message);
                }
                0
            }
            Err(err) => emit_error(json, &err),
        },
        Commands::Status { json } => {
            let statuses = collect_statuses();
            if json {
                match serde_json::to_string_pretty(&statuses) {
                    Ok(s) => println!("{s}"),
                    Err(e) => return Some(emit_error(true, &e.to_string())),
                }
            } else {
                for st in statuses {
                    let active = st
                        .active
                        .as_ref()
                        .map(|a| a.display_name.as_str())
                        .unwrap_or("—");
                    let inst = if st.installed { "instalado" } else { "no detectado" };
                    let juego = if st.game_running { " · juego activo" } else { "" };
                    println!("{}: {active} ({inst}{juego})", st.platform);
                }
            }
            0
        }
        Commands::Lista => match collect_epic_accounts(true) {
            Ok(entries) => {
                for e in entries {
                    let marca = if e.active { "★" } else { " " };
                    println!("{marca} {}", e.name);
                }
                0
            }
            Err(err) => emit_error(false, &err),
        },
        Commands::Cambiar { nombre } => match cuentas::cambiar(&nombre) {
            Ok(m) => {
                println!("{m}");
                0
            }
            Err(e) => emit_error(false, &e),
        },
        Commands::Heroic { action } => {
            let mgr = heroic::HeroicManager::new();
            match action {
                HeroicLegacyAction::Lista => match collect_heroic_accounts(true) {
                    Ok(entries) => {
                        for e in entries {
                            let marca = if e.active { "★" } else { " " };
                            if e.display_name.is_empty() || e.display_name == e.name {
                                println!("{marca} {}", e.name);
                            } else {
                                println!("{marca} {} ({})", e.name, e.display_name);
                            }
                        }
                        0
                    }
                    Err(err) => emit_error(false, &err),
                },
                HeroicLegacyAction::Cambiar { nombre } => match mgr.switch_account(&nombre, false) {
                    Ok(m) => {
                        println!("{m}");
                        0
                    }
                    Err(e) => emit_error(false, &e),
                },
                HeroicLegacyAction::Abrir { app_name } => match mgr.launch(app_name.as_deref()) {
                    Ok(m) => {
                        println!("{m}");
                        0
                    }
                    Err(e) => emit_error(false, &e),
                },
            }
        }
    };
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_unified_list_switch_and_status() {
        let cli = parse_args(["jano", "list", "--platform", "heroic", "--json"]).unwrap();
        assert_eq!(
            cli.command,
            Some(Commands::List {
                platform: PlatformFilter::Heroic,
                json: true,
            })
        );

        let cli = parse_args([
            "jano", "switch", "heroic", "Secundaria", "--launch", "--game", "Fortnite", "--json",
        ])
        .unwrap();
        assert_eq!(
            cli.command,
            Some(Commands::Switch {
                platform: PlatformArg::Heroic,
                account: "Secundaria".into(),
                launch: true,
                game: Some("Fortnite".into()),
                json: true,
            })
        );

        let cli = parse_args(["jano", "status", "--json"]).unwrap();
        assert_eq!(cli.command, Some(Commands::Status { json: true }));
    }

    #[test]
    fn parses_legacy_commands() {
        assert_eq!(
            parse_args(["jano", "lista"]).unwrap().command,
            Some(Commands::Lista)
        );
        assert_eq!(
            parse_args(["jano", "cambiar", "Pilahito"]).unwrap().command,
            Some(Commands::Cambiar {
                nombre: "Pilahito".into()
            })
        );
        assert_eq!(
            parse_args(["jano", "heroic", "lista"]).unwrap().command,
            Some(Commands::Heroic {
                action: HeroicLegacyAction::Lista
            })
        );
        assert_eq!(
            parse_args(["jano", "heroic", "cambiar", "Alt"])
                .unwrap()
                .command,
            Some(Commands::Heroic {
                action: HeroicLegacyAction::Cambiar {
                    nombre: "Alt".into()
                }
            })
        );
        assert_eq!(
            parse_args(["jano", "heroic", "abrir", "Sugar"])
                .unwrap()
                .command,
            Some(Commands::Heroic {
                action: HeroicLegacyAction::Abrir {
                    app_name: Some("Sugar".into())
                }
            })
        );
        assert!(parse_args(["jano", "--comprobar-juegos"])
            .unwrap()
            .comprobar_juegos);
    }

    #[test]
    fn serializes_json_outputs_consistently() {
        let entry = AccountEntry {
            platform: "heroic".into(),
            name: "Principal".into(),
            active: true,
            display_name: "DavidHeroic".into(),
        };
        let v: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&entry).unwrap()).unwrap();
        assert_eq!(v["platform"], "heroic");
        assert_eq!(v["name"], "Principal");
        assert_eq!(v["active"], true);
        assert_eq!(v["display_name"], "DavidHeroic");

        let err = ErrorOutput {
            ok: false,
            error: "Juego activo".into(),
        };
        let ve: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&err).unwrap()).unwrap();
        assert_eq!(ve["ok"], false);
        assert_eq!(ve["error"], "Juego activo");
    }
}
