<p align="center"><img src="assets/icono.png" width="96" alt="Icono de Jano"></p>

# Jano

Cambia de cuenta local de **Epic Games**, **Steam** y **Minecraft** (Prism Launcher / MultiMC) en **Linux** y **Windows**, sin perder sesiones ni escribir tu contraseña en la app.

*Switch locally saved Epic Games, Steam and Minecraft accounts on Linux and Windows.*

<p align="center"><img src="assets/captura.png" width="880" alt="Ventana principal de Jano"></p>

## Qué hace

- **Epic Games (Linux)**: guarda la sesión de cada cuenta cifrada en el llavero del sistema (Secret Service / GNOME Keyring / KWallet) y la intercambia con el launcher cerrado. Comprueba que no haya juegos abiertos antes de cambiar.
- **Steam (Linux y Windows)**: usa las cuentas que Steam ya recuerda (`loginusers.vdf`) y cambia la cuenta de entrada automática (`registry.vdf` en Linux, registro `HKCU` en Windows). Jano no guarda credenciales de Steam.
- **Minecraft (Linux y Windows)**: mueve la marca local de cuenta activa en Prism Launcher o MultiMC (`accounts.json`) conservando el resto de la configuración. Permite elegir ruta personalizada en Ajustes o mediante `JANO_MINECRAFT_ACCOUNTS`.
- **Importador asistido de Kaspersky y Bitwarden**: lee exportaciones de **Kaspersky Password Manager** (`.txt`) y **Bitwarden** (`.csv` / `.json` sin cifrar), detecta tus cuentas de Epic, Steam y Minecraft y descarta contraseñas, TOTP y notas en memoria para que inicies sesión (y 2FA) directamente en cada launcher oficial.
- **Iniciar sesión desde la app**: abre la ventana oficial del launcher y guarda la cuenta en cuanto entras. Tu contraseña nunca pasa por Jano.
- **Iconos y personalización**: inicial, avatar de Steam, Fortnite, Rocket League, galería local o imagen propia; temas oscuro, claro y colores del sistema en Linux; idiomas español, English, 中文 y हिन्दी.
- **Actualizaciones verificadas**: avisa de nuevas versiones en [Releases](https://github.com/pilahito/Jano/releases) y solo instala si pulsas «Instalar», tras comprobar la suma SHA-256.

> Las novedades y cambios de cada versión se publican en la pestaña **[Releases](https://github.com/pilahito/Jano/releases)** de GitHub.

## Requisitos

### Linux
- Wayland o X11.
- `secret-tool` (paquete `libsecret`) para las cuentas de Epic Games.
- Opcional: `7z` (icono de Fortnite), `rsvg-convert` (iconos SVG), `zenity` (selector de archivos), fuentes Noto CJK / Noto Devanagari.
- El launcher de Epic debe poder lanzarse con `EpicGamesLauncher`.

### Windows
- Binario `jano-windows-x86_64.exe` disponible en [Releases](https://github.com/pilahito/Jano/releases).
- Steam y Minecraft (Prism Launcher / MultiMC) están soportados de forma nativa.
- El cambio de sesión de Epic Games en Windows aún no está implementado; la importación asistida sí funciona.

## Descargar o compilar

Puedes descargar el binario para Linux o Windows desde **[Releases](https://github.com/pilahito/Jano/releases)**, o compilar desde fuente:

```sh
cargo build --release
./target/release/jano
```

Desde terminal (Linux): `jano lista` (cuentas de Epic) y `jano cambiar NOMBRE`.

## Privacidad

Jano no envía credenciales a ningún servidor propio. La comprobación de versiones usa la API pública de GitHub y puede desactivarse en Ajustes. Al importar desde Kaspersky o Bitwarden, las contraseñas, códigos 2FA/TOTP y notas se descartan en el acto y nunca se escriben en disco.

## Licencia

MIT. Epic Games, Fortnite, Rocket League, Steam, Minecraft, Kaspersky y Bitwarden son marcas de sus respectivos dueños; Jano no está afiliado a ellos.
