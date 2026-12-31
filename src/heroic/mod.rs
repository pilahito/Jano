//! Soporte para Heroic Games Launcher desacoplado de `egui`.
//! Guarda sesiones completas en crudo de `user.json` cifradas en un namespace propio del llavero
//! (`jano-heroic-cuentas`), separado del Epic Games Launcher oficial.
pub mod paths;
pub mod process;
pub mod session;

use crate::i18n::{t, tf};
use crate::llavero;
use paths::HeroicPaths;
use session::UserMeta;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Namespace separado del llavero para no colisionar con el launcher oficial de Epic.
pub const KEYRING_SERVICE: &str = "jano-heroic-cuentas";
pub const COPIA_ORIGINAL: &str = "_copia-original";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroicAccount {
    pub name: String,
    pub account_id: String,
    pub display_name: String,
    pub active: bool,
}

pub struct HeroicManager {
    paths: Option<HeroicPaths>,
}

fn keyring_attrs(name: &str) -> [(&'static str, &str); 2] {
    [("service", KEYRING_SERVICE), ("username", name)]
}

fn pick_name_for(account_id: &str, saved: &[(String, String)]) -> String {
    saved
        .iter()
        .find(|(n, id)| n != COPIA_ORIGINAL && !account_id.is_empty() && id == account_id)
        .map(|(n, _)| n.clone())
        .unwrap_or_else(|| {
            format!(
                "sin-nombre-{}",
                account_id.chars().take(6).collect::<String>()
            )
        })
}

impl Default for HeroicManager {
    fn default() -> Self {
        Self::new()
    }
}

impl HeroicManager {
    pub fn new() -> Self {
        Self {
            paths: paths::detect(),
        }
    }

    pub fn is_installed(&self) -> bool {
        self.paths.is_some()
    }

    pub fn is_running(&self) -> bool {
        process::is_heroic_running()
    }

    /// Reutiliza la detección por PID de juegos de Epic/Fortnite del kernel de Jano.
    pub fn is_game_running(&self) -> bool {
        crate::procesos::juego()
    }

    pub fn current_raw_session(&self) -> Option<String> {
        let p = self.paths.as_ref()?;
        session::read_raw_user_json(&p.user_json)
    }

    pub fn current_meta(&self) -> Option<UserMeta> {
        self.current_raw_session()
            .and_then(|raw| session::parse_user_meta(&raw))
    }

    pub fn active_account_id(&self) -> Option<String> {
        self.current_meta().map(|m| m.account_id)
    }

    pub fn get_session(&self, name: &str) -> Option<String> {
        llavero::leer(&keyring_attrs(name))
    }

    pub fn saved_names(&self) -> Vec<String> {
        llavero::guardadas_en(KEYRING_SERVICE)
    }

    pub fn list_accounts(&self) -> Vec<HeroicAccount> {
        let active_id = self.active_account_id().unwrap_or_default();
        self.saved_names()
            .into_iter()
            .filter(|n| n != COPIA_ORIGINAL)
            .map(|name| {
                let meta = self
                    .get_session(&name)
                    .and_then(|raw| session::parse_user_meta(&raw))
                    .unwrap_or_default();
                let active = !meta.account_id.is_empty() && meta.account_id == active_id;
                HeroicAccount {
                    name,
                    account_id: meta.account_id,
                    display_name: meta.display_name,
                    active,
                }
            })
            .collect()
    }

    pub fn save_session(&self, name: &str, raw_json: &str) -> Result<UserMeta, String> {
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_control) {
            return Err(t("Pon un nombre para la cuenta."));
        }
        let meta = session::validate_user_json(raw_json)?;
        llavero::escribir(
            &format!("Heroic Games — {name} (Jano)"),
            &keyring_attrs(name),
            raw_json,
        )?;
        Ok(meta)
    }

    pub fn save_current(&self, name: &str) -> Result<UserMeta, String> {
        let raw = self
            .current_raw_session()
            .ok_or_else(|| t("No hay ninguna sesión de Heroic iniciada para guardar."))?;
        self.save_session(name, &raw)
    }

    fn save_original_backup(&self) {
        if self.get_session(COPIA_ORIGINAL).is_none() {
            if let Some(raw) = self.current_raw_session() {
                let _ = self.save_session(COPIA_ORIGINAL, &raw);
            }
        }
    }

    fn autosave_active(&self) -> Option<String> {
        let raw = self.current_raw_session()?;
        let meta = session::parse_user_meta(&raw)?;
        let saved: Vec<(String, String)> = self
            .saved_names()
            .into_iter()
            .map(|n| {
                let id = self
                    .get_session(&n)
                    .and_then(|x| session::parse_user_meta(&x).map(|m| m.account_id))
                    .unwrap_or_default();
                (n, id)
            })
            .collect();
        let name = pick_name_for(&meta.account_id, &saved);
        self.save_session(&name, &raw).ok().map(|_| name)
    }

    pub fn rename_account(&self, old_name: &str, new_name: &str) -> Result<(), String> {
        let new_name = new_name.trim();
        if new_name == old_name {
            return Ok(());
        }
        if new_name.is_empty() || new_name.contains(char::is_control) {
            return Err(t("Pon un nombre para la cuenta."));
        }
        if self.saved_names().iter().any(|n| n == new_name) {
            return Err(tf(
                "Ya hay una cuenta llamada «{}». Elige otro nombre.",
                &[new_name],
            ));
        }
        let raw = self
            .get_session(old_name)
            .ok_or_else(|| tf("No existe la cuenta «{}».", &[old_name]))?;
        self.save_session(new_name, &raw)?;
        llavero::borrar(&keyring_attrs(old_name))
    }

    pub fn delete_account(&self, name: &str) -> Result<(), String> {
        if name == COPIA_ORIGINAL {
            return Err(t("La copia original no se borra desde aquí."));
        }
        llavero::borrar(&keyring_attrs(name))
    }

    fn ensure_games_safe_for_switch(&self, close_fortnite: bool) -> Result<(), String> {
        use crate::procesos::{self, Objetivo};
        if procesos::otro_juego() {
            return Err(t(
                "Cierra el otro juego de Epic antes de cambiar de cuenta.",
            ));
        }
        if procesos::abierto(Objetivo::Fortnite) {
            if !close_fortnite {
                return Err(t(
                    "Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.",
                ));
            }
            let msg = || {
                t("Fortnite no respondió al cierre. Usa «Forzar cierre de Fortnite» y vuelve a intentarlo.")
            };
            if procesos::pedir_cierre_ventanas(Objetivo::Fortnite)
                .ok()
                .filter(|n| *n > 0)
                .is_none()
            {
                return Err(msg());
            }
            let deadline = Instant::now() + Duration::from_secs(12);
            while procesos::abierto(Objetivo::Fortnite) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(150));
            }
            if procesos::abierto(Objetivo::Fortnite) {
                return Err(msg());
            }
        }
        if self.is_game_running() {
            return Err(t(
                "Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.",
            ));
        }
        Ok(())
    }

    pub fn switch_account(&self, name: &str, close_fortnite: bool) -> Result<String, String> {
        let paths = self
            .paths
            .as_ref()
            .ok_or_else(|| t("Heroic Games Launcher no está instalado en este PC"))?;
        let target_raw = self
            .get_session(name)
            .ok_or_else(|| tf("No existe la cuenta «{}».", &[name]))?;
        self.ensure_games_safe_for_switch(close_fortnite)?;
        process::close_heroic(false)?;
        if self.is_game_running() {
            return Err(t(
                "Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.",
            ));
        }
        self.save_original_backup();
        self.autosave_active();
        session::apply_session(paths, &target_raw)?;
        Ok(tf("«{}» elegida en Heroic.", &[name]))
    }

    pub fn switch_and_launch(&self, name: &str, close_fortnite: bool) -> Result<String, String> {
        let msg = self.switch_account(name, close_fortnite)?;
        match self.launch(None) {
            Ok(open_msg) => Ok(format!("{msg} {open_msg}")),
            Err(e) => Err(format!("{msg} {e}")),
        }
    }

    pub fn launch(&self, app_name: Option<&str>) -> Result<String, String> {
        let paths = self
            .paths
            .as_ref()
            .ok_or_else(|| t("Heroic Games Launcher no está instalado en este PC"))?;
        process::launch_heroic(paths.kind, app_name)?;
        Ok(t("Abriendo Heroic Games Launcher…"))
    }

    pub fn close(&self, allow_force: bool) -> Result<String, String> {
        let closed = process::close_heroic(allow_force)?;
        Ok(tf(
            if closed {
                "{} se ha cerrado."
            } else {
                "{} ya estaba cerrado."
            },
            &["Heroic"],
        ))
    }

    /// Prepara Heroic para añadir una nueva cuenta:
    /// guarda respaldo temporal de `user.json`, lo retira y abre Heroic.
    pub fn begin_add_account(&self) -> Result<Option<PathBuf>, String> {
        let paths = self
            .paths
            .as_ref()
            .ok_or_else(|| t("Heroic Games Launcher no está instalado en este PC"))?;
        if self.is_game_running() {
            return Err(t(
                "Cierra Fortnite (o el juego de Epic) antes de cambiar de cuenta.",
            ));
        }
        process::close_heroic(false)?;
        self.save_original_backup();
        self.autosave_active();
        let backup = session::prepare_add_account_backup(&paths.user_json)?;
        if let Err(e) = process::launch_heroic(paths.kind, None) {
            if let Some(bak) = backup.as_deref() {
                let _ = session::restore_add_account_backup(&paths.user_json, bak);
            }
            return Err(e);
        }
        Ok(backup)
    }

    /// Espera a que aparezca un `user.json` válido tras iniciar sesión en Heroic y lo guarda en el llavero.
    /// Si el usuario cancela, expira el tiempo o algo falla antes de guardar, restaura el backup temporal.
    pub fn wait_and_save_new_account(
        &self,
        name: &str,
        backup: Option<&Path>,
        cancel: &AtomicBool,
    ) -> Result<String, String> {
        struct RestoreGuard<'a> {
            user_json: &'a Path,
            backup: Option<&'a Path>,
            armed: bool,
        }
        impl Drop for RestoreGuard<'_> {
            fn drop(&mut self) {
                if self.armed {
                    if let Some(bak) = self.backup {
                        let _ = session::restore_add_account_backup(self.user_json, bak);
                    }
                }
            }
        }

        let paths = self
            .paths
            .as_ref()
            .ok_or_else(|| t("Heroic Games Launcher no está instalado en este PC"))?;
        let mut guard = RestoreGuard {
            user_json: &paths.user_json,
            backup,
            armed: backup.is_some(),
        };
        let name = name.trim();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(15 * 60) {
            if cancel.load(Ordering::Relaxed) {
                return Err(t(
                    "Inicio de sesión cancelado. Se restauró la cuenta previa.",
                ));
            }
            if let Some(raw) = session::read_raw_user_json(&paths.user_json) {
                if let Some(meta) = session::parse_user_meta(&raw) {
                    let existing = self
                        .saved_names()
                        .into_iter()
                        .filter(|n| n != COPIA_ORIGINAL && n != name)
                        .find(|n| {
                            self.get_session(n)
                                .and_then(|x| session::parse_user_meta(&x).map(|m| m.account_id))
                                .as_deref()
                                == Some(meta.account_id.as_str())
                        });
                    let result = match existing {
                        Some(other) => {
                            self.save_session(&other, &raw)?;
                            Ok(tf(
                                "Esa cuenta ya estaba guardada como «{}»: la he actualizado.",
                                &[&other],
                            ))
                        }
                        None => {
                            self.save_session(name, &raw)?;
                            Ok(tf("Sesión iniciada y guardada como «{}».", &[name]))
                        }
                    };
                    guard.armed = false;
                    if let Some(bak) = backup {
                        session::remove_add_account_backup(bak);
                    }
                    return result;
                }
            }
            if crate::procesos::dormir_cancelable(Duration::from_secs(2), cancel) {
                return Err(t(
                    "Inicio de sesión cancelado. Se restauró la cuenta previa.",
                ));
            }
        }
        Err(t(
            "Pasaron 15 minutos sin iniciar sesión. Vuelve a intentarlo.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyring_service_is_isolated_from_epic() {
        assert_ne!(KEYRING_SERVICE, crate::llavero::MIO);
        assert_ne!(KEYRING_SERVICE, crate::llavero::EPIC[0].1);
    }

    #[test]
    fn pick_name_reuses_existing_account_ignoring_original_backup() {
        let saved = vec![
            (COPIA_ORIGINAL.to_string(), "acc-1".to_string()),
            ("Principal".to_string(), "acc-1".to_string()),
        ];
        assert_eq!(pick_name_for("acc-1", &saved), "Principal");
        assert_eq!(pick_name_for("abcdef123456", &saved), "sin-nombre-abcdef");
    }
}
