//! Lectura/escritura segura de `user.json`, actualización parcial de `store/config.json`
//! y limpieza de `store_cache/legendary_library.json`.
use super::paths::HeroicPaths;
use crate::ajustes::{escribir_atomico_con_backup, escribir_atomico_privado};
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserMeta {
    pub account_id: String,
    pub display_name: String,
}

/// Parsea solo `account_id` y `displayName` para metadatos sin descartar el JSON original.
pub fn parse_user_meta(raw_json: &str) -> Option<UserMeta> {
    let v: Value = serde_json::from_str(raw_json).ok()?;
    let obj = v.as_object()?;
    let account_id = obj
        .get("account_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let display_name = obj
        .get("displayName")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Some(UserMeta {
        account_id,
        display_name,
    })
}

pub fn validate_user_json(raw_json: &str) -> Result<UserMeta, String> {
    parse_user_meta(raw_json).ok_or_else(|| "El archivo user.json de Heroic no es válido.".into())
}

fn reject_symlink(path: &Path) -> Result<(), String> {
    if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!(
            "No se sobrescribe un enlace simbólico: {}",
            path.display()
        ));
    }
    Ok(())
}

fn backup_path(path: &Path, suffix: &str) -> Result<PathBuf, String> {
    let mut name = path
        .file_name()
        .ok_or("Ruta sin nombre de archivo")?
        .to_os_string();
    name.push(suffix);
    Ok(path.with_file_name(name))
}

fn write_atomic_raw(path: &Path, data: &[u8], private: bool) -> Result<(), String> {
    escribir_atomico_privado(path, data, private)
}

/// Escritura atómica (temporal en el mismo directorio + `sync_all` + `rename`)
/// creando respaldo `.bak` del archivo previo si existe.
pub fn write_atomic_with_backup(path: &Path, data: &[u8], private: bool) -> Result<(), String> {
    escribir_atomico_con_backup(path, data, private)
}

/// Lee el JSON completo en crudo de `user.json` sin re-serializarlo.
pub fn read_raw_user_json(path: &Path) -> Option<String> {
    if fs::symlink_metadata(path)
        .ok()
        .is_some_and(|m| m.file_type().is_symlink())
    {
        return None;
    }
    fs::read_to_string(path).ok().filter(|s| !s.is_empty())
}

/// Actualiza únicamente `userInfo` (`account_id` y `displayName`) dentro de `store/config.json`,
/// preservando el resto de preferencias del usuario.
pub fn update_store_config_user_info(path: &Path, meta: &UserMeta) -> Result<bool, String> {
    if !path.exists() {
        return Ok(false);
    }
    reject_symlink(path)?;
    let raw = fs::read_to_string(path).map_err(|e| format!("store/config.json: {e}"))?;
    let updated = patch_config_user_info(&raw, meta)?;
    write_atomic_with_backup(path, updated.as_bytes(), false)?;
    Ok(true)
}

/// Función pura que actualiza `userInfo.account_id` y `userInfo.displayName` sin perder otros campos.
pub fn patch_config_user_info(raw_config: &str, meta: &UserMeta) -> Result<String, String> {
    let mut value: Value =
        serde_json::from_str(raw_config).map_err(|e| format!("store/config.json: {e}"))?;
    let root = value
        .as_object_mut()
        .ok_or("store/config.json no contiene un objeto JSON")?;
    let user_info = match root.get_mut("userInfo").and_then(Value::as_object_mut) {
        Some(obj) => obj,
        None => {
            root.insert("userInfo".into(), Value::Object(Map::new()));
            root.get_mut("userInfo")
                .and_then(Value::as_object_mut)
                .ok_or("No se pudo crear userInfo en store/config.json")?
        }
    };
    user_info.insert("account_id".into(), Value::String(meta.account_id.clone()));
    user_info.insert(
        "displayName".into(),
        Value::String(meta.display_name.clone()),
    );
    serde_json::to_string_pretty(&value).map_err(|e| e.to_string())
}

/// Elimina `store_cache/legendary_library.json` si existe para evitar caché desactualizada.
pub fn clear_library_cache(cache_path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(cache_path) {
        Ok(md) if md.file_type().is_symlink() => Err(format!(
            "No se elimina un enlace simbólico: {}",
            cache_path.display()
        )),
        Ok(md) if md.is_file() => {
            fs::remove_file(cache_path).map_err(|e| format!("legendary_library.json: {e}"))?;
            Ok(true)
        }
        Ok(_) => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("legendary_library.json: {e}")),
    }
}

/// Aplica una sesión cruda completa de Heroic:
/// 1. Valida que sea un `user.json` válido.
/// 2. Escribe `user.json` en crudo de forma atómica creando `user.json.bak`.
/// 3. Actualiza `userInfo` en `store/config.json` preservando el resto.
/// 4. Limpia `store_cache/legendary_library.json` si existe.
pub fn apply_session(paths: &HeroicPaths, raw_user_json: &str) -> Result<UserMeta, String> {
    let meta = validate_user_json(raw_user_json)?;
    write_atomic_with_backup(&paths.user_json, raw_user_json.as_bytes(), true)?;
    update_store_config_user_info(&paths.store_config, &meta)?;
    clear_library_cache(&paths.library_cache)?;
    Ok(meta)
}

/// Crea respaldo temporal de `user.json` y lo retira para que Heroic muestre el login oficial.
pub fn prepare_add_account_backup(user_json: &Path) -> Result<Option<PathBuf>, String> {
    reject_symlink(user_json)?;
    if !user_json.is_file() {
        return Ok(None);
    }
    let bak = backup_path(user_json, ".add-bak")?;
    let previous = fs::read(user_json).map_err(|e| e.to_string())?;
    write_atomic_raw(&bak, &previous, true)?;
    fs::remove_file(user_json).map_err(|e| e.to_string())?;
    Ok(Some(bak))
}

/// Restaura el respaldo temporal de `user.json` cuando el usuario cancela el inicio de sesión.
pub fn restore_add_account_backup(user_json: &Path, backup: &Path) -> Result<(), String> {
    if !backup.is_file() {
        return Ok(());
    }
    let previous = fs::read(backup).map_err(|e| e.to_string())?;
    write_atomic_raw(user_json, &previous, true)?;
    let _ = fs::remove_file(backup);
    Ok(())
}

/// Borra el respaldo temporal tras guardar correctamente la nueva cuenta.
pub fn remove_add_account_backup(backup: &Path) {
    if backup.is_file() {
        let _ = fs::remove_file(backup);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heroic::paths::HeroicKind;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_root(label: &str) -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "jano-heroic-session-{label}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    const USER_A: &str = r#"{"account_id":"acc-aaa","displayName":"CuentaAlfa","access_token":"tok-a","future_legendary_field":{"nested":[1,2,3],"flag":true}}"#;
    const USER_B: &str = r#"{"account_id":"acc-bbb","displayName":"CuentaBeta","access_token":"tok-b","extra_field":"preserve-me"}"#;
    const STORE_CFG: &str = r#"{
  "language": "es",
  "darkTrayIcon": true,
  "userInfo": {
    "account_id": "acc-aaa",
    "displayName": "CuentaAlfa",
    "epic_custom_extra": 42
  },
  "settings": {
    "defaultInstallPath": "/games",
    "checkUpdatesInterval": 10
  }
}"#;

    #[test]
    fn parses_meta_and_rejects_invalid() {
        let meta = parse_user_meta(USER_A).unwrap();
        assert_eq!(meta.account_id, "acc-aaa");
        assert_eq!(meta.display_name, "CuentaAlfa");
        assert!(parse_user_meta("no es json").is_none());
        assert!(parse_user_meta(r#"{"displayName":"SinId"}"#).is_none());
        assert!(parse_user_meta(r#"{"account_id":"   "}"#).is_none());
        assert!(parse_user_meta("[]").is_none());
    }

    #[test]
    fn atomic_write_creates_backup_and_leaves_no_tmp() {
        let root = temp_root("atomic");
        let file = root.join("legendaryConfig/legendary/user.json");
        write_atomic_with_backup(&file, USER_A.as_bytes(), true).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), USER_A);
        assert!(!root
            .join("legendaryConfig/legendary/user.json.bak")
            .exists());

        write_atomic_with_backup(&file, USER_B.as_bytes(), true).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), USER_B);
        assert_eq!(
            fs::read_to_string(root.join("legendaryConfig/legendary/user.json.bak")).unwrap(),
            USER_A
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&file).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let entries: Vec<String> = fs::read_dir(file.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string()))
            .collect();
        assert!(!entries.iter().any(|n| n.ends_with(".tmp")));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn updates_only_user_info_and_preserves_rest() {
        let meta = UserMeta {
            account_id: "acc-bbb".into(),
            display_name: "CuentaBeta".into(),
        };
        let patched = patch_config_user_info(STORE_CFG, &meta).unwrap();
        let v: Value = serde_json::from_str(&patched).unwrap();
        assert_eq!(v["userInfo"]["account_id"], "acc-bbb");
        assert_eq!(v["userInfo"]["displayName"], "CuentaBeta");
        assert_eq!(v["userInfo"]["epic_custom_extra"], 42);
        assert_eq!(v["language"], "es");
        assert_eq!(v["darkTrayIcon"], true);
        assert_eq!(v["settings"]["defaultInstallPath"], "/games");
        assert_eq!(v["settings"]["checkUpdatesInterval"], 10);

        assert!(patch_config_user_info("{corrupt", &meta).is_err());
    }

    #[test]
    fn apply_session_updates_files_and_clears_cache() {
        let root = temp_root("apply");
        let paths = HeroicPaths::from_dir(root.clone(), HeroicKind::Native);
        fs::create_dir_all(paths.user_json.parent().unwrap()).unwrap();
        fs::create_dir_all(paths.store_config.parent().unwrap()).unwrap();
        fs::create_dir_all(paths.library_cache.parent().unwrap()).unwrap();

        fs::write(&paths.user_json, USER_A).unwrap();
        fs::write(&paths.store_config, STORE_CFG).unwrap();
        fs::write(&paths.library_cache, r#"{"library":[]}"#).unwrap();

        let meta = apply_session(&paths, USER_B).unwrap();
        assert_eq!(meta.account_id, "acc-bbb");
        // Se conserva el JSON completo en crudo (incluido extra_field).
        assert_eq!(fs::read_to_string(&paths.user_json).unwrap(), USER_B);
        assert_eq!(
            fs::read_to_string(root.join("legendaryConfig/legendary/user.json.bak")).unwrap(),
            USER_A
        );

        let updated_cfg: Value =
            serde_json::from_str(&fs::read_to_string(&paths.store_config).unwrap()).unwrap();
        assert_eq!(updated_cfg["userInfo"]["account_id"], "acc-bbb");
        assert_eq!(updated_cfg["userInfo"]["displayName"], "CuentaBeta");
        assert_eq!(updated_cfg["language"], "es");
        assert!(root.join("store/config.json.bak").is_file());

        // Caché eliminada.
        assert!(!paths.library_cache.exists());
        // Llamar de nuevo sin caché no falla.
        assert!(!clear_library_cache(&paths.library_cache).unwrap());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn add_account_backup_and_restore_roundtrip() {
        let root = temp_root("add-bak");
        let user_json = root.join("legendaryConfig/legendary/user.json");
        fs::create_dir_all(user_json.parent().unwrap()).unwrap();
        fs::write(&user_json, USER_A).unwrap();

        let bak = prepare_add_account_backup(&user_json).unwrap().unwrap();
        assert!(!user_json.exists());
        assert_eq!(fs::read_to_string(&bak).unwrap(), USER_A);

        restore_add_account_backup(&user_json, &bak).unwrap();
        assert_eq!(fs::read_to_string(&user_json).unwrap(), USER_A);
        assert!(!bak.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_targets() {
        let root = temp_root("symlink");
        let real = root.join("real.json");
        let link = root.join("user.json");
        fs::write(&real, USER_A).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();

        assert!(write_atomic_with_backup(&link, USER_B.as_bytes(), true).is_err());
        assert!(prepare_add_account_backup(&link).is_err());
        assert!(read_raw_user_json(&link).is_none());
        assert!(clear_library_cache(&link).is_err());
        assert_eq!(fs::read_to_string(&real).unwrap(), USER_A);

        let _ = fs::remove_dir_all(&root);
    }
}
