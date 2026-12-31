## Novedades de Jano 1.4.2

### Personalización de interfaz y fondos de juegos
- **Fondos de ventana**: elige **Ninguno**, **Aleatorio** (entre tus juegos detectados en este PC), **Juego concreto** (selector visual con búsqueda por nombre) o **Imagen propia…**.
- **Detección local sin internet**: encuentra fondos y portadas en **Steam** (`library_hero.jpg` / `header.jpg` con nombres reales desde `appmanifest_*.acf`), **Heroic** (`images-cache` detectando JPEG/PNG/WebP por firma mágica aunque no tengan extensión) y **Lutris** (`banners` / `coverart`).
- **Rotación automática** (`Solo al abrir`, `30 s`, `1 min`, `5 min`) y botón rápido **Otro fondo** en la cabecera.
- **Estilo a tu gusto**: intensidad del fondo, **tarjetas translúcidas** y **redondeo de tarjetas** (`6–24 px`), con encuadre *cover* que nunca deforma la imagen.
- **Galería de iconos mejorada**: ahora también detecta y decodifica las imágenes sin extensión de `heroic/images-cache`.
- Traducciones completas en `es`, `en`, `zh` y `hi`.

### Estabilidad y cierre seguro
- **Cierre limpio de Jano** (`on_exit` y `Drop`): cancela esperas de inicio de sesión pendientes y espera brevemente a que terminen los guardados (`ajustes.json`, `iconos.json`, `alias.json`) y la restauración del respaldo temporal de Heroic (`user.json.add-bak`).
- **Sin spinners infinitos ni colapsos silenciosos**: todos los canales `mpsc` gestionan `Disconnected`, los hilos de fondo capturan pánicos con `catch_unwind` y dejan registro sin secretos en `~/.config/jano/ultimo-error.log`, y las miniaturas/texturas limitan la concurrencia a 4 hilos.
- **Detección real de Fortnite vía Proton (`eglv2`)**: reconoce `python3 ... proton ... FortniteBootstrapper.exe` / `-epicapp=` sin confundir `CrashReportClient.exe`.
- **Cierre de launchers y juegos más fiable**: `poll()` reintenta ante `EINTR`, `cerrar()` señala todos los PIDs en paralelo antes de escalar a `SIGKILL`, tolerancia a `ESRCH`, soporte `flatpak run ... -shutdown` en Steam sin procesos zombis, y cancelación de login en ~150 ms.
- **Llavero D-Bus (`oo7`) y archivos más seguros**: operaciones D-Bus serializadas con reintento ante errores transitorios, escritura atómica y serializada en `iconos.json` / `ajustes.json` / `alias.json`, y temporales únicos RAII al extraer iconos con `7z`.
- **Diálogo Renombrar**: validación de nombre vacío, soporte de `Enter` y actualización de la tarjeta seleccionada.
