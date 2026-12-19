# SOBar

Lanzador de programas y scripts para Windows escrito en Rust. La barra permite abrir aplicaciones, ejecutar scripts y administrar accesos desde una ventana de configuración. El menú **Inicio** incluye las opciones de posición, bandeja y salida.

## Usar el paquete descargado

Guarda el ejecutable descargado directamente o extrae todo el ZIP en una carpeta con permisos de escritura y abre **SOBar.exe**. La primera ejecución crea `config.json`. Para actualizar, cierra la barra desde Inicio → Salir y reemplaza el ejecutable conservando tu configuración.

## Crear el ZIP de distribución en tu equipo

Ejecuta **build_release.bat** para probar, compilar y empaquetar la versión indicada en Cargo.toml. El ejecutable independiente, el ZIP y la suma SHA-256 del ZIP para subir manualmente a GitHub Releases quedan en `dist/v<versión>/`. Consulta la [guía de publicación](GUIA_GITHUB_RELEASES.md) en el repositorio.

## Icono de SOBar · `icon5`

Para cambiar el icono, reemplaza [assets/icon5.png](assets/icon5.png) por una imagen cuadrada con transparencia. Cierra SOBar y ejecuta `build_release.bat`.

Cargo genera automáticamente los nueve tamaños y los recursos de Windows en la carpeta de compilación. El ejecutable incluye el icono de las ventanas y de la bandeja. Si el SDK de Windows está en otra ubicación, configura la variable `RC` con la ruta completa de `rc.exe`.

## Inicio rápido para desarrollo

1. Instala Rust estable con Cargo mediante [rustup](https://rustup.rs/). Para la cadena de herramientas MSVC, instala las herramientas de compilación de Visual Studio con desarrollo de escritorio en C++ y el SDK de Windows.
2. Abre una terminal nueva y comprueba la instalación con `rustc --version` y `cargo --version`. El proyecto usa la edición 2024 de Rust.
3. Haz doble clic en **build_run.bat** o ejecuta el siguiente comando desde la raíz del proyecto en PowerShell.

```powershell
.\build_run.bat
```

La primera compilación puede necesitar Internet para descargar dependencias. La barra se abre flotante y desbloqueada en la posición guardada. Al ejecutar desde el script, la terminal espera hasta que selecciones **Inicio → Salir**. Para abrir la barra sin consola, usa directamente el ejecutable Release.

El script cambia a la carpeta del proyecto, ejecuta `cargo run --locked` con el `config.json` de la raíz y vuelve al directorio original. Cargo compila en modo desarrollo si hay cambios y ejecuta el binario solo si la compilación tiene éxito. La pausa final permite leer el resultado al abrir el script con doble clic.

Para compilar y ejecutar la versión optimizada, usa `--release`. El ejecutable queda en `target\release\SOBar.exe` con la configuración estándar de Cargo.

```powershell
.\build_run.bat --release
```

Puedes añadir `--no-pause` en ambos modos y en cualquier orden. Por ejemplo, para ejecutar la versión optimizada sin esperar una tecla, usa `.\build_run.bat --release --no-pause`. En desarrollo, usa el siguiente comando.

```powershell
.\build_run.bat --no-pause
$LASTEXITCODE
```

El código de salida es 0 si todo salió bien. Un valor distinto de 0 indica que falló la preparación, la compilación o la ejecución.

## Uso de la barra

- **Mover** — Arrastra los seis puntos junto a Inicio o un espacio vacío de la barra.
- **Redimensionar** — Arrastra cualquier borde o esquina. El logotipo de SOBar es el botón Inicio. Con más altura, los accesos se distribuyen en filas. Usa la rueda si no caben todos.
- **Horizontal o vertical** — Inicio → Cambiar a barra vertical intercambia el ancho y el alto y coloca los accesos en columna. La misma opción permite volver a horizontal. También ocurre al redimensionar la barra a menos de 160 puntos de ancho.
- **Guardar y bloquear** — Windows comunica el final del movimiento o cambio de tamaño y la barra guarda los valores en config.json. Desde Inicio puedes bloquear o desbloquear ambos ajustes y restablecer el tamaño y la posición iniciales.
- **Añadir** — Usa Inicio → Añadir acceso → Examinar. Selecciona un programa o script, revisa el nombre y pulsa Guardar cambios. También puedes soltar archivos .exe, .bat o .cmd directamente desde el Explorador sobre la barra. Se agregan sin ejecutarse. Si sueltas varios, se añaden los admitidos y un aviso indica los demás.
- **Ejecutar** — Pulsa el acceso. En modo compacto se muestra su icono, o una inicial si el programa no tiene. Pasa el puntero encima para consultar el nombre, el tipo y la ruta. El ejemplo Respaldo Diario requiere que sustituyas la ruta por la de un script existente.
- **Administrar** — Haz clic derecho sobre un acceso o abre Inicio → Configuración. Marca o desmarca la casilla para mostrar u ocultar cada acceso. Escribe un argumento por campo, sin añadir comillas para los espacios. Eliminar solo quita el acceso de la lista. Confirma y guarda los cambios. Cancelar descarta la edición.
- **Icono** — Cada programa muestra su propio icono y cada script una imagen de consola. Para cambiarlo, usa Configuración → Elegir imagen y selecciona un archivo .png o .ico. Al guardar, SOBar crea una copia en la carpeta `icons`, junto a `config.json`, así que puedes mover o borrar el original. Usar el predeterminado restablece el icono. Si copias tu configuración a otro equipo, lleva también esa carpeta.
- **Ordenar** — Arrastra un acceso sobre otro o usa Subir y Bajar en Configuración. Los cambios directos sobre la barra se guardan automáticamente.
- **Bandeja** — Inicio → Ocultar en bandeja mantiene el programa activo. Un clic en el icono lo restaura. El clic derecho permite mostrar, ocultar o salir.
- **Iniciar con Windows** — Inicio → Iniciar con Windows abre la barra al entrar en tu sesión. Está desactivado por defecto y se guarda en la clave `Run` de tu usuario. Si mueves el ejecutable, actívalo de nuevo.
- **Apariencia** — En Configuración → Apariencia eliges uno de los nueve temas (Noche, SOBar, Grafito, Bosque, Ciruela, Cielo, Menta, Contraste y Frutiger Aero) o tus propios colores, con o sin brillo de cristal, además de la opacidad y el tamaño de letra. La ventana muestra el resultado antes de guardar.
- **Una sola barra** — Si abres SOBar cuando ya está en marcha, se muestra la barra existente.
- **Recargar** — Para editar el archivo manualmente usa Inicio → Abrir config.json y después Recargar config.json. Si el archivo es inválido, la barra conserva la configuración que estaba usando. El guardado usa un archivo temporal y comprueba si los valores del archivo han cambiado desde la última carga.

Solo ejecuta programas y scripts de confianza. Los scripts usan cmd.exe y se rechazan los caracteres especiales de la consola como `&`, `|`, `%`, `!`, `^`, `<`, `>` y las comillas dobles en rutas o argumentos de scripts. El lanzador informa de errores al iniciar un proceso. El resultado posterior del proceso se consulta en la propia aplicación o consola.

## Configuración

El programa elige el archivo en este orden.

1. La ruta indicada con `SOBar.exe --config "C:\ruta\config.json"`.
2. `config.json` en el directorio de trabajo, si ya existe.
3. `config.json` en la carpeta del ejecutable. Si no existe, se crea allí.

`build_run.bat` siempre usa la raíz del proyecto.

Edita el archivo en UTF-8 y vuelve a ejecutar el programa. Se admite UTF-8 con o sin BOM. Usa comillas dobles, duplica las barras invertidas de las rutas y evita comentarios o comas finales. Este ejemplo completo define un único acceso.

```json
{
  "position": {
    "mode": "floating", "x": 100, "y": 100, "width": 360, "height": 52,
    "always_on_top": true, "locked": false
  },
  "appearance": {
    "opacity": 0.92, "background_hex": "#1E1E2E",
    "text_hex": "#CDD6F4", "accent_hex": "#89B4FA", "font_size": 14.0
  },
  "items": [
    {
      "id": "notepad", "name": "Bloc de notas", "kind": "program",
      "path": "C:\\Windows\\System32\\notepad.exe",
      "args": [], "working_dir": null,
      "show_console": false, "enabled": true
    }
  ]
}
```

### Referencia de campos

Se comprueban los tipos de datos y los valores de mode y kind al cargar. Se comprueban las rutas explícitas y el directorio de trabajo al ejecutar.

| Campo | Tipo y uso previsto |
| --- | --- |
| `position.mode` | `floating`. Los antiguos modos de anclaje se cargan como flotantes desbloqueados. |
| `position.x`, `position.y` | Coordenadas enteras con signo para el modo flotante. |
| `position.monitor` | Opcional. Nombre del monitor, que la barra guarda al moverla. Puedes omitirlo. |
| `position.width`, `position.height` | Ancho y alto en puntos. Los archivos antiguos pueden usar `thickness` como alto. |
| `position.always_on_top` | Booleano que mantiene la barra sobre otras ventanas. |
| `position.locked` | Booleano que bloquea el movimiento y el cambio de tamaño. |
| `appearance.opacity` | Número entre 0 y 1 recomendado para la opacidad. |
| `appearance.background_hex`, `text_hex`, `accent_hex` | Colores de fondo, texto y acento en formato `#RRGGBB`. |
| `appearance.font_size` | Número positivo recomendado para el tamaño de letra. |
| `items[].id`, `name` | Identificador de texto y nombre visible. Usa un identificador distinto por elemento. |
| `items[].kind` | `program` para programas o `bat` para scripts de Windows. |
| `items[].path` | Ruta del programa o script. |
| `items[].icon` | Opcional. Ruta de una imagen .png o .ico. Las rutas relativas parten de la carpeta de `config.json`. Al guardar desde Configuración apunta a la copia en `icons`. |
| `items[].args` | Lista de cadenas, una por argumento. Usa `[]` si no hay argumentos. |
| `items[].working_dir` | Directorio de trabajo opcional. Admite una ruta o `null`. |
| `items[].show_console` | Booleano que indica si se desea mostrar la consola. |
| `items[].enabled` | Booleano que determina si el acceso aparecerá en la barra. |

El tamaño inicial es de 360 × 52 puntos y el mínimo es de 52 × 48. La barra vuelve al monitor donde se guardó o, si no está conectado, al más cercano. La posición se ajusta a su área de trabajo, descontando la barra de tareas.

## Desarrollo

Ejecuta estos comandos desde la raíz del proyecto.

| Comando | Resultado |
| --- | --- |
| `cargo run --locked` | Compila y ejecuta sin la pausa del script. Sin un `config.json` en la raíz, lo crea junto al ejecutable de desarrollo. |
| `cargo test --locked` | Prueba la configuración, la posición por monitor, los archivos soltados y la ejecución de programas y scripts. |
| `cargo fmt --check` | Comprueba el formato. |
| `cargo clippy --locked --all-targets -- -D warnings` | Analiza el código y considera los avisos como errores. |
| `cargo build --release --locked` | Genera el ejecutable optimizado en `target\release\SOBar.exe` con la configuración estándar de Cargo. |

Si faltan las herramientas de análisis, ejecuta `rustup component add rustfmt clippy`.

### Archivos principales

| Archivo | Responsabilidad |
| --- | --- |
| `Cargo.toml`, `Cargo.lock` | Dependencias y versiones resueltas. Se usan Serde y serde_json. eframe con Glow dibuja la interfaz y windows-sys da acceso a las funciones de Windows. |
| `build_run.bat` | Compilación y ejecución en Windows. |
| `src/main.rs` | Inicio de la ventana y gestión de errores. |
| `src/config.rs` | Modelo de datos, carga, creación y pruebas unitarias. |
| `src/default.json` | Plantilla incorporada al compilar. Sus cambios solo afectan a configuraciones nuevas. |
| `config.json`, `icons/` | Configuración e iconos locales excluidos por `.gitignore`. |
| `src/ui.rs`, `src/launcher.rs` | Interfaz de la barra y ejecución de procesos. |
| `src/theme.rs` | Temas, colores derivados y botones comunes. |
| `src/icon.rs`, `assets/console.png` | Carga de iconos e imagen predeterminada de los scripts. |
| src/editor.rs, src/native.rs | Edición visual, menús, iconos, monitores, inicio con Windows y bandeja. |
| `.github/workflows/ci.yml` | Formato, análisis y pruebas en cada cambio de `main` y cada pull request. |

## Solución de problemas

- **Cargo no aparece en la terminal.** Reinicia la terminal tras instalar Rust y comprueba la ruta con `where.exe cargo`.
- **Falta link.exe.** Revisa la instalación de las herramientas de C++ y del SDK de Windows.
- **Error al cargar el JSON.** El programa conserva el archivo defectuoso. Corrige la línea y columna indicadas o renombra el archivo como copia de seguridad y vuelve a iniciar para regenerarlo.
- **Acceso denegado.** Comprueba que tengas permiso de escritura en la carpeta del proyecto.
- **Sin conexión.** Si ya tienes las dependencias en caché, usa `cargo run --locked --offline`.

## Plan de desarrollo

El [plan de trabajo](plan_de_trabajo_barra_de_inicio_en_rust.md) recoge las cinco fases implementadas.
