# Changelog

Todos los cambios notables de Jano se documentan en este archivo.

## [Sin publicar]

### Corregido
- **Cambiar de cuenta con Fortnite colgado:** al confirmar «Cerrar y cambiar», si el juego no tiene ventana o no responde en 12 segundos, Jano termina el proceso en vez de rendirse (Epic y Heroic).

## [1.4.2]

### Añadido
- **Personalización de interfaz y fondos de juegos** (`src/fondos.rs`, `src/ajustes.rs`, `src/main.rs`):
  - Modo de fondo de ventana: **Ninguno**, **Aleatorio** (entre los juegos detectados en tu PC), **Juego concreto** (selector visual con búsqueda por nombre) o **Imagen propia…**.
  - Detección local de fondos y portadas de **Steam** (`library_hero.jpg` / `header.jpg` con resolución del nombre real desde `appmanifest_*.acf`), **Heroic** (`images-cache` detectando JPEG/PNG/WebP por firma mágica aunque no tengan extensión) y **Lutris** (`banners` / `coverart`).
  - **Rotación automática** configurable (`Solo al abrir`, `30 s`, `1 min`, `5 min`) y botón rápido **Otro fondo** en la cabecera cuando está en modo aleatorio.
  - Controles de **Intensidad del fondo**, **Tarjetas translúcidas** y **Redondeo de tarjetas** (`6–24 px`), con encuadre *cover* que evita deformaciones.
  - Registro de diagnóstico en `~/.config/jano/ultimo-error.log` mediante `panic::set_hook` (sin tokens ni secretos).
- Traducciones completas de las nuevas opciones en `es`, `en`, `zh` y `hi`.

### Corregido
- **Cierre y cancelación seguros de Jano** (`src/main.rs`): implementación de `eframe::App::on_exit` y `Drop` para cancelar flujos de inicio de sesión pendientes y esperar brevemente a que terminen guardados (`ajustes.json`, `iconos.json`, `alias.json`) y la restauración del respaldo temporal de Heroic (`user.json.add-bak`).
- **Adiós colapsos / spinners infinitos**: todos los canales `mpsc` manejan ahora `TryRecvError::Disconnected`, las tareas en segundo plano se protegen con `catch_unwind`, y la carga de texturas/miniaturas limita la concurrencia a 4 hilos simultáneos.
- **Detección real de Fortnite lanzado por Proton (`eglv2`)** (`src/procesos.rs`): reconoce procesos `python3` ejecutando `proton` con `FortniteBootstrapper.exe` / `-epicapp=` sin confundir `CrashReportClient.exe`.
- **Cierre de procesos más fiable**: `poll()` reintenta ante `EINTR`, `cerrar()` manda `SIGTERM` a todos los PIDs en paralelo antes de escalar a `SIGKILL`, `pedir_cierre_tipo()` y `heroic::process::signal_pids()` toleran `ESRCH`/errores por PID individual, Steam Flatpak usa `flatpak run ... -shutdown` sin procesos zombis, y las esperas de login responden en ~150 ms al cancelar.
- **Llavero D-Bus (`oo7`) y persistencia atómica**: operaciones D-Bus serializadas con reintento ante fallos transitorios, `iconos::guardar()` ahora es atómico, escrituras de `ajustes.json`/`alias.json`/`iconos.json` serializadas con `Mutex`, y directorios temporales únicos RAII al extraer iconos con `7z`.
- **Decodificación de imágenes sin extensión**: `iconos::decodificar()` y `galeria::escanear()` reconocen imágenes de `heroic/images-cache` por su firma mágica.
- **Diálogo Renombrar**: validación de nombre vacío, tecla `Enter` y actualización automática de la tarjeta seleccionada.

## [1.4.1]

### Añadido
- **Detección de Heroic antes del primer arranque** (`src/heroic/paths.rs`): detecta el binario `heroic` en `PATH`, instalaciones Flatpak y `Heroic.exe` en Windows aunque todavía no exista la carpeta de configuración.
- **Acceso rápido desde cuentas Epic en Heroic**: la pestaña de Heroic muestra tus cuentas de Epic guardadas con botón **Entrar en Heroic** y aviso explicativo en `es`, `en`, `zh` y `hi`.

### Corregido
- **Interfaz 100% asíncrona (adiós «no responde» en Hyprland/Wayland)**: todas las operaciones bloqueantes (llavero `oo7`/D-Bus, sondeo periódico de procesos `/proc` y tema, selector de archivos `rfd::FileDialog`, cambio/cierre/renombrado/borrado de cuentas, carga de galería/iconos y ventana de Kaspersky/Bitwarden) se ejecutan ahora en hilos secundarios con canales `mpsc` y `ctx.request_repaint()`.
- `abrir_selector_archivo` reutiliza `iconos::elegir_imagen()` para los filtros de imagen.

## [1.4.0]

### Añadido
- **Soporte nativo completo para Windows (`x86_64-pc-windows-msvc`)**:
  - Almacén cifrado con **DPAPI** (`CryptProtectData` / `CryptUnprotectData` + `LocalFree`) en `%APPDATA%\jano\vault\<servicio>\<cuenta>.dpapi` sin el límite de 2560 bytes de Credential Manager.
  - Escritura atómica con `MoveFileExW` (`MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH`) rechazando symlinks y reparse points.
  - **Epic Games en Windows**: lectura/intercambio atómico (con `.bak`) del bloque `[RememberMe]` en `GameUserSettings.ini` (override `JANO_EPIC_CONFIG`) y detección de `EpicGamesLauncher.exe` por Registro/rutas estándar.
  - **Heroic en Windows**: rutas `JANO_HEROIC_CONFIG` / `%APPDATA%\heroic`, detección de `Heroic.exe` y lanzamiento directo `heroic://launch/legendary/<APP_NAME>`.
  - **Steam en Windows**: lectura de `SteamPath` desde el Registro y actualización directa de `AutoLoginUser` / `RememberPassword` vía Win32 API (sin `reg.exe`).
  - **Minecraft en Windows**: prioridad `JANO_MINECRAFT_ACCOUNTS` > ruta personalizada > `%APPDATA%\PrismLauncher\accounts.json` > MultiMC.
  - Procesos con `CreateToolhelp32Snapshot` / `QueryFullProcessImageNameW`, cierre por fases (`WM_CLOSE` → `TerminateProcess` solo forzado), foco de ventanas (`ShowWindow` + `SetForegroundWindow`), lanzamiento desacoplado (`DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP`) y consola adjunta en modo CLI (`AttachConsole`).
  - Tema del sistema leyendo `AppsUseLightTheme` y `DWM\AccentColor`.
  - Autoupdater consciente de rutas de sistema de Windows (`Program Files`, `Program Files (x86)`, `Windows`), reemplazo seguro con `jano.exe.old` y limpieza automática al reiniciar.
- **CI/Release multiplataforma `1.4.0`**: `ubuntu-22.04` + `windows-latest`, añadiendo `jano-windows-x86_64.zip` y `.sha256`.
- **Soporte completo para Heroic Games Launcher** (`src/heroic/`):
  - Autodetección por prioridad: `JANO_HEROIC_CONFIG`, nativo (`$XDG_CONFIG_HOME/heroic` o `~/.config/heroic`) y Flatpak (`~/.var/app/com.heroicgameslauncher.hgl/config/heroic`).
  - Almacenamiento del JSON completo en crudo de `legendaryConfig/legendary/user.json` cifrado en un namespace separado del llavero (`jano-heroic-cuentas`).
  - Escritura atómica con respaldo `.bak` (`0o600` en Unix), actualización exclusiva de `userInfo` en `store/config.json` y limpieza de `store_cache/legendary_library.json`.
  - Detección robusta de procesos de Heroic (nativo, `heroic-bin`, Electron, AppImage y Flatpak) excluyendo juegos hijos (Wine, Proton, umu, Fortnite y `legendary`).
  - Cierre seguro por fases (`SIGTERM` primero al proceso principal usando `pidfd_open`/`pidfd_send_signal`) y lanzamiento desacoplado nativo con `libc::setsid()` vía `pre_exec`.
  - Pestaña Heroic en `egui` con insignia activa, **Cambiar**, **Cambiar y abrir Heroic**, **Mostrar Heroic**, **Guardar la cuenta actual**, **Opciones de cierre** y flujo **Añadir cuenta** con backup y restauración automática.
  - Traducciones completas en `es`, `en`, `zh` y `hi`.
- **CLI unificada** (`src/cli.rs` con `clap`): `list`, `switch` (`--launch`, `--game`), `status`, soporte `--json` estricto por `stdout`, códigos de salida distintos de cero en errores y compatibilidad retroactiva (`lista`, `cambiar`, `heroic lista|cambiar|abrir`).
- **Distribución y empaquetado**:
  - `assets/jano.desktop` y `packaging/aur/PKGBUILD` (`jano-bin`).
  - `.github/workflows/release.yml` actualizado a `ubuntu-22.04`, `Swatinem/rust-cache@v2`, `softprops/action-gh-release@v2`, artefacto `jano-linux-x86_64.tar.gz` y sumas `.sha256` sin prefijos de carpeta.

### Cambiado
- **Escritura atómica con respaldo `.bak` compartida** (`ajustes::escribir_atomico_con_backup`) aplicada también a `loginusers.vdf` / `registry.vdf` (Steam), `accounts.json` (Prism/MultiMC) y `src/heroic/session.rs`.
- **Autodetección Flatpak ampliada**: soporte para Steam Flatpak (`~/.var/app/com.valvesoftware.Steam/.local/share/Steam`) y fallback explícito para Prism Launcher Flatpak.
- **Autoupdater consciente del sistema**: detecta rutas del sistema (`/usr/bin`, `/usr/local/bin`, `/opt`, `/app`) o binarios/directorios sin permiso de escritura, ocultando el botón «Instalar» e indicando actualizar con el gestor de paquetes.
- **Migración a crates nativos de Rust**:
  - `oo7` (`async-std` + `native_crypto`) + `futures-lite` en lugar de `secret-tool` (manteniendo compatibilidad exacta con `titan-epic-cuentas`, `jano-heroic-cuentas` y `xdg:schema`).
  - `rfd` (`xdg-portal`, sin GTK3) en lugar de `zenity` y diálogos PowerShell.
  - `resvg` + `tiny-skia` en lugar de `rsvg-convert` para renderizado SVG en memoria.
  - Soporte añadido para imágenes `.webp` en `image` y selector de iconos.

## [1.3.0]
- Importador asistido de **Bitwarden** (`.csv` y `.json` sin cifrar) junto a Kaspersky (`.txt`).
- Soporte nativo para **Windows** (`jano-windows-x86_64.exe` + `.sha256`).
- Captura real en `README.md` y workflows CI/Release multiplataforma.

## [1.2.2]
- Detección de procesos de Steam/Minecraft, escritura atómica, actualizador SHA-256 en Rust puro e importador de Kaspersky.

## [1.2.1]
- Cierre dirigido por PID/`pidfd`, cambio local y reapertura segura de Epic Games Launcher.
