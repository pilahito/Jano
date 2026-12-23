## Novedades de Jano 1.3.0

- **Soporte para Bitwarden (`.csv` y `.json` sin cifrar)** en el importador asistido, junto a Kaspersky Password Manager (`.txt`).
  - Lector CSV RFC 4180 con soporte de comillas y notas multilínea.
  - Descarta siempre contraseñas, TOTP, notas y campos extra en memoria; solo guarda `(plataforma, nombre, usuario)` pendientes de entrar en cada launcher oficial.
  - Rechaza JSON cifrados con un mensaje claro y sigue rechazando enlaces simbólicos y archivos mayores de 10 MiB.
  - Botón superior renombrado a **Importar** y selector compatible con `.txt`, `.csv` y `.json`.
- **Soporte para Windows** (`jano-windows-x86_64.exe` + `.sha256` en GitHub Releases):
  - Rutas nativas (`%APPDATA%\jano`, `%ProgramFiles(x86)%\Steam`, `%APPDATA%\PrismLauncher\accounts.json` / `MultiMC`).
  - Detección y cierre de procesos mediante `tasklist` / `taskkill` sin ventanas de consola (`CREATE_NO_WINDOW`).
  - Steam lee y actualiza `AutoLoginUser` en `HKCU\Software\Valve\Steam` mediante `reg.exe`.
  - Selectores de archivo nativos de Windows (`OpenFileDialog`) y apertura segura de URLs HTTPS con `rundll32.exe`.
  - Actualizador automático adaptado a Windows (reemplazo seguro del ejecutable en ejecución).
  - Nota: el cambio de sesión de **Epic Games** en Windows aún no está implementado (devuelve un aviso claro); Steam, Minecraft y el importador asistido sí funcionan.
- **CI y Releases multiplataforma** en GitHub Actions para Linux (`ubuntu-24.04`) y Windows (`windows-latest`).
- **README actualizado** con captura real de la aplicación y descripción clara de qué hace; el historial de novedades vive ahora en las Releases.
