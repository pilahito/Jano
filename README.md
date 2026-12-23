<p align="center"><img src="assets/icono.png" width="96" alt=""></p>

# Jano

Cambia de cuenta local de **Epic Games**, **Steam** y **Minecraft** (Prism Launcher / MultiMC) en Linux, al estilo de TcNo Account Switcher.
*Switch locally saved Epic Games, Steam and Minecraft accounts on Linux.*

## Novedades de 1.2.2

- Detección y cierre seguro por `/proc` + `pidfd` extendidos también a **Steam** y **Minecraft** (sin `pgrep`/`pkill`).
- Escrituras atómicas (`temporal + sync_all + rename`) en `ajustes.json`, `alias.json`, `registry.vdf`, `loginusers.vdf` y `accounts.json`, respetando `XDG_CONFIG_HOME` y añadiendo ruta opcional de MultiMC/Prism en Ajustes (además de `JANO_MINECRAFT_ACCOUNTS`).
- Actualizador endurecido: URLs `https://` estrictas y verificación SHA-256 en Rust puro (sin `sha256sum`).
- **Importador asistido de Kaspersky (`.txt`, experimental)**: detecta cuentas de Epic, Steam y Minecraft descartando las contraseñas en memoria para entrar mediante la ventana oficial de cada launcher.
- Flujo de CI en GitHub Actions (`cargo clippy --all-targets -- -D warnings` y `cargo test --locked`).

## Novedades de 1.2.1

- Apertura y cambio de cuenta de Epic con comprobación del proceso y de su ventana cuando Hyprland permite detectarla. **Mostrar Epic** permite reintentar la apertura sin cambiar de cuenta.
- Cierre dirigido de Epic o Fortnite con confirmación; intenta cerrar la ventana antes de un cierre forzado. El cierre forzado identifica los procesos mediante identificadores del kernel, no por coincidencias amplias de texto. Cerrar Epic no cierra Fortnite por accidente.
- Si Fortnite sigue abierto, el cambio de cuenta solicita confirmación y no modifica las credenciales hasta que se haya cerrado; si hay otro juego de Epic abierto, no permite el cambio.
- La etiqueta **Elegida en este PC** refleja la selección local. No verifica la presencia en línea, no controla el estado de los servidores de Epic ni cierra sesiones de otros dispositivos.
- Detección de las rutas estándar de Prism Launcher / MultiMC. Si usas una instalación personalizada, define `JANO_MINECRAFT_ACCOUNTS=/ruta/accounts.json` al lanzar Jano.

## Qué hace

- **Epic Games**: guarda la sesión de cada cuenta cifrada en tu llavero (Secret Service / GNOME Keyring / KWallet) y la intercambia con el launcher cerrado.
- **Steam**: usa las cuentas que Steam ya recuerda (`loginusers.vdf`) y marca cuál debe entrar sola. Jano no guarda nada de Steam.
- **Minecraft**: cambia la marca local de cuenta activa de Prism Launcher o MultiMC, manteniendo el resto de la configuración.
- **Iniciar sesión desde la app**: abre la ventana oficial de inicio de sesión y, en cuanto entras, la cuenta queda guardada. Tu contraseña nunca pasa por Jano.
- **Iconos por cuenta**: inicial, avatar de Steam, Fortnite, Rocket League, una galería con los juegos y launchers que tengas instalados, o una imagen tuya.
- **Colores del sistema**: sigue tu tema GTK 4 / libadwaita o el de end4 (Material You), en vivo. También modo oscuro y claro.
- **Idiomas**: español, English, 中文 y हिन्दी.
- **Actualizaciones**: avisa de versiones nuevas publicadas en GitHub e instala solo si pulsas «Instalar», tras comprobar su SHA-256.

## Requisitos

- Linux con Wayland o X11.
- `secret-tool` (paquete `libsecret`) para las cuentas de Epic.
- Opcional: `7z` (icono de Fortnite), `rsvg-convert` (iconos SVG), `zenity` (elegir imagen), fuentes Noto CJK / Noto Devanagari (chino e hindi).
- El launcher de Epic debe poder abrirse con el comando `EpicGamesLauncher`.

## Compilar

```sh
cargo build --release
./target/release/jano
```

Terminal: `jano lista` (cuentas de Epic) y `jano cambiar NOMBRE`.

## Privacidad

Jano no envía credenciales a servidores propios. La comprobación de versiones usa la API pública de GitHub y se puede desactivar en Ajustes. Las sesiones de Epic se guardan en el llavero local; las credenciales de Minecraft y Steam no se incluyen en la distribución.

## Limitaciones

- Ubisoft Connect, Battle.net y EA app todavía no tienen cambio de cuenta.
- La apertura y el cierre de ventana usan Hyprland cuando está disponible; no se ha verificado físicamente en todos los entornos Linux ni se comprueba presencia remota de Epic.
- El hindi se ve con la fuente del sistema, pero egui no hace *shaping* complejo: algunas ligaduras del devanagari pueden verse separadas.

## Licencia

MIT. Epic Games, Fortnite, Rocket League y Steam son marcas de sus dueños; Jano no está afiliado a ellos.
