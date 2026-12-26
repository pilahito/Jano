//! Helpers nativos de Windows (Registro, UTF-16 y consola).
//! Compilado únicamente en `target_os = "windows"`.
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, KEY_READ,
    KEY_WRITE, REG_DWORD, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
};

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn os_to_wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

pub fn from_wide_nul(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn reg_read_string(root: HKEY, subkey: &str, value_name: &str) -> Option<String> {
    let subkey_w = to_wide(subkey);
    let val_w = to_wide(value_name);
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: `subkey_w` termina en nulo y `key` recibe el handle si la llamada devuelve ERROR_SUCCESS.
    if unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut key) } != ERROR_SUCCESS {
        return None;
    }
    let mut ty: REG_VALUE_TYPE = 0;
    let mut size: u32 = 0;
    let query_res = unsafe {
        RegQueryValueExW(
            key,
            val_w.as_ptr(),
            std::ptr::null(),
            &mut ty,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if query_res != ERROR_SUCCESS || size == 0 || !matches!(ty, REG_SZ | REG_EXPAND_SZ) {
        unsafe { RegCloseKey(key) };
        return None;
    }
    let mut bytes = vec![0u8; size as usize];
    let query_res = unsafe {
        RegQueryValueExW(
            key,
            val_w.as_ptr(),
            std::ptr::null(),
            &mut ty,
            bytes.as_mut_ptr(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(key) };
    if query_res != ERROR_SUCCESS {
        return None;
    }
    let words: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let s = from_wide_nul(&words);
    (!s.is_empty()).then_some(s)
}

pub fn reg_read_dword(root: HKEY, subkey: &str, value_name: &str) -> Option<u32> {
    let subkey_w = to_wide(subkey);
    let val_w = to_wide(value_name);
    let mut key: HKEY = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut key) } != ERROR_SUCCESS {
        return None;
    }
    let mut ty: REG_VALUE_TYPE = 0;
    let mut data: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let res = unsafe {
        RegQueryValueExW(
            key,
            val_w.as_ptr(),
            std::ptr::null(),
            &mut ty,
            (&mut data as *mut u32).cast::<u8>(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(key) };
    (res == ERROR_SUCCESS && ty == REG_DWORD).then_some(data)
}

pub fn reg_write_string(
    root: HKEY,
    subkey: &str,
    value_name: &str,
    value: &str,
) -> Result<(), String> {
    let subkey_w = to_wide(subkey);
    let val_w = to_wide(value_name);
    let data_w = to_wide(value);
    let mut key: HKEY = std::ptr::null_mut();
    let open_res = unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_WRITE, &mut key) };
    if open_res != ERROR_SUCCESS {
        return Err(format!("No se pudo abrir la clave de registro: {open_res}"));
    }
    let bytes: Vec<u8> = data_w.iter().flat_map(|w| w.to_le_bytes()).collect();
    let set_res = unsafe {
        RegSetValueExW(
            key,
            val_w.as_ptr(),
            0,
            REG_SZ,
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    };
    unsafe { RegCloseKey(key) };
    if set_res == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("No se pudo escribir en el registro: {set_res}"))
    }
}

pub fn reg_write_dword(
    root: HKEY,
    subkey: &str,
    value_name: &str,
    value: u32,
) -> Result<(), String> {
    let subkey_w = to_wide(subkey);
    let val_w = to_wide(value_name);
    let mut key: HKEY = std::ptr::null_mut();
    let open_res = unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_WRITE, &mut key) };
    if open_res != ERROR_SUCCESS {
        return Err(format!("No se pudo abrir la clave de registro: {open_res}"));
    }
    let bytes = value.to_le_bytes();
    let set_res = unsafe {
        RegSetValueExW(
            key,
            val_w.as_ptr(),
            0,
            REG_DWORD,
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    };
    unsafe { RegCloseKey(key) };
    if set_res == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("No se pudo escribir DWORD en el registro: {set_res}"))
    }
}

pub fn reg_enum_subkeys(root: HKEY, subkey: &str) -> Vec<String> {
    let subkey_w = to_wide(subkey);
    let mut key: HKEY = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut key) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut index: u32 = 0;
    loop {
        let mut name_buf = [0u16; 256];
        let mut name_len = name_buf.len() as u32;
        let res = unsafe {
            RegEnumKeyExW(
                key,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if res != ERROR_SUCCESS {
            break;
        }
        out.push(String::from_utf16_lossy(&name_buf[..name_len as usize]));
        index += 1;
    }
    unsafe { RegCloseKey(key) };
    out
}

pub fn attach_parent_console_if_cli() {
    if std::env::args_os().len() > 1 {
        use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        // SAFETY: `ATTACH_PARENT_PROCESS` solicita adjuntar la consola del proceso padre si existe.
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}
