<p align="center"><img src="assets/icono.png" width="96" alt="Icono de Jano"></p>

# Jano

Cambia de cuenta local de **Epic Games**, **Heroic Games Launcher**, **Steam** y **Minecraft** (Prism Launcher / MultiMC) en **Linux** y **Windows**, sin perder sesiones ni escribir tu contraseña en la app.

*Switch locally saved Epic Games, Heroic, Steam and Minecraft accounts on Linux and Windows.*

<p align="center"><img src="assets/captura.png" width="880" alt="Ventana principal de Jano"></p>

## Qué hace

- **Epic Games (Linux y Windows)**:
  - En Linux guarda la sesión cifrada en Secret Service vía `oo7` / D-Bus (compatible con entradas previas de `secret-tool`).
  - En Windows cifra con **DPAPI** el bloque `[RememberMe]` de `GameUserSettings.ini` en `%APPDATA%\jano\vault\titan-epic-cuentas\` (sin el límite de 2560 bytes de Credential Manager) y lo intercambia de forma atómica con respaldo `.bak`.
  - Protege Fortnite y otros juegos de Epic antes de modificar ninguna sesión.
- **Heroic Games Launcher (Linux y Windows)**: guarda el JSON completo en crudo de `legendaryConfig/legendary/user.json` cifrado en un namespace separado (`jano-heroic-cuentas`). Actualiza únicamente `userInfo` en `store/config.json`, limpia `store_cache/legendary_library.json`, detecta nativo/AppImage/Flatpak (Linux), `Heroic.exe` (Windows) o `JANO_HEROIC_CONFIG`, cierra de forma segura y permite lanzar juegos con `heroic://launch/legendary/<APP_NAME>`.
- **Steam (Linux y Windows)**: detecta Steam nativo o Flatpak (Linux) y `SteamPath` desde el Registro (Windows). Actualiza atómicamente `loginusers.vdf` (con `.bak`) y `AutoLoginUser` en `registry.vdf` / `HKCU`.
- **Minecraft (Linux y Windows)**: mueve la marca local de cuenta activa en Prism Launcher (nativo o Flatpak) o MultiMC (`accounts.json`) con escritura atómica y respaldo `.bak`. Permite ruta personalizada en Ajustes o mediante `JANO_MINECRAFT_ACCOUNTS`.
- **Importador asistido de Kaspersky y Bitwarden**: lee exportaciones `.txt`, `.csv` y `.json` sin cifrar descartando contraseñas, TOTP y notas en memoria.
- **Iconos y personalización**: selector nativo multiplataforma (`rfd` con `xdg-portal` en Linux y diálogo Win32 en Windows), renderizado SVG en memoria (`resvg` + `tiny-skia`), temas oscuro/claro/del sistema (GTK4, end4 o Registro de Windows) e idiomas `es`, `en`, `zh`, `hi`.
- **Actualizaciones verificadas**: comprueba SHA-256 en Rust puro. En instalaciones del sistema (`/usr/bin`, `/usr/local/bin`, `/opt`, `/app`, `Program Files`, `Windows` o directorios sin escritura) oculta «Instalar» e indica actualizar mediante el gestor de paquetes. En Windows renombra el ejecutable activo a `jano.exe.old` y lo limpia al iniciar.

## Requisitos

### Linux
- Wayland o X11.
- Servicio de llavero compatible con Freedesktop Secret Service (GNOME Keyring / KWallet) para Epic Games y Heroic. No requiere `secret-tool`, `zenity` ni `rsvg-convert`.
- Opcional: `xdg-desktop-portal`, `7z` (icono de Fortnite), fuentes Noto CJK / Noto Devanagari.

### Windows (x86_64)
- Windows 10 / 11 de 64 bits.
- Sin dependencias externas: DPAPI, Registro, ToolHelp32 y selectores nativos integrados directamente.
- Sin ventana de consola en modo GUI; adjunta automáticamente la consola padre al invocar comandos CLI (`jano list --json`, `jano status --json`, `jano --help`).

## Instalación

### Arch Linux (AUR)
```sh
paru -S jano-bin   # o usando packaging/aur/PKGBUILD con makepkg -si
```

### GitHub Releases
- **Linux**: `jano-linux-x86_64` o `jano-linux-x86_64.tar.gz` (con `.desktop`, icono y `LICENSE`).
- **Windows**: `jano-windows-x86_64.exe` o `jano-windows-x86_64.zip` (con `jano.exe` y `LICENSE`).

Todos los artefactos incluyen su suma `.sha256` verificable en **[Releases](https://github.com/pilahito/Jano/releases)**.

### Compilar desde fuente
```sh
cargo build --release --locked
```

## Variables de entorno

- `JANO_EPIC_CONFIG`: ruta personalizada a `GameUserSettings.ini` (o su carpeta) en Windows.
- `JANO_HEROIC_CONFIG`: carpeta de configuración personalizada de Heroic.
- `JANO_MINECRAFT_ACCOUNTS`: ruta absoluta personalizada a `accounts.json` de Prism Launcher / MultiMC.
- `JANO_FORTNITE`: ruta personalizada de instalación de Fortnite (para extraer su icono).

## CLI unificada

```sh
jano list [--platform epic|heroic|steam|minecraft|all] [--json]
jano switch <epic|heroic|steam|minecraft> <CUENTA> [--launch] [--game <APP_NAME>] [--json]
jano status [--json]
jano --help
jano --version
```

Compatibilidad retroactiva mantenida:
```sh
jano lista
jano cambiar <NOMBRE>
jano heroic lista
jano heroic cambiar <NOMBRE>
jano heroic abrir [APP_NAME]
```

## Privacidad

Jano no envía credenciales a ningún servidor propio. La comprobación de versiones usa la API pública de GitHub y puede desactivarse en Ajustes. Al importar desde Kaspersky o Bitwarden, las contraseñas, códigos 2FA/TOTP y notas se descartan en memoria y nunca se escriben en disco.

## Licencia

MIT. Epic Games, Heroic Games Launcher, Fortnite, Rocket League, Steam, Minecraft, Kaspersky y Bitwarden son marcas de sus respectivos dueños; Jano no está afiliado a ellos.
