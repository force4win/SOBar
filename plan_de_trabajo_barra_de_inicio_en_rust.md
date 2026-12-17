# Plan de Trabajo: Barra de Inicio / Lanzador en Rust para Windows

Este documento contiene el esquema de configuración (`config.json`) y los **prompts incrementales** listos para copiar y pegar en una IA generativa de código (Cursor, Claude Code, GitHub Copilot, etc.).

**Regla de oro:** Envía un solo prompt a la vez. Verifica que el proyecto compile (`cargo run`) y cumpla el criterio de éxito antes de pasar a la siguiente fase.

---

## 1. Esquema exacto de `config.json`

Guarda este archivo como referencia en la raíz de tu proyecto. La IA se encargará de generarlo automáticamente si no existe al iniciar la aplicación.

```json
{
  "position": {
    "mode": "bottom",
    "x": 100,
    "y": 100,
    "thickness": 48,
    "always_on_top": true,
    "locked": true
  },
  "appearance": {
    "opacity": 0.92,
    "background_hex": "#1E1E2E",
    "text_hex": "#CDD6F4",
    "accent_hex": "#89B4FA",
    "font_size": 14.0
  },
  "items": [
    {
      "id": "notepad",
      "name": "Bloc de notas",
      "kind": "program",
      "path": "C:\\Windows\\System32\\notepad.exe",
      "args": [],
      "working_dir": null,
      "show_console": false,
      "enabled": true
    },
    {
      "id": "explorer",
      "name": "Explorador",
      "kind": "program",
      "path": "C:\\Windows\\explorer.exe",
      "args": ["C:\\"],
      "working_dir": null,
      "show_console": false,
      "enabled": true
    },
    {
      "id": "script_ejemplo",
      "name": "Respaldo Diario",
      "kind": "bat",
      "path": "C:\\Mis Scripts\\respaldo.bat",
      "args": ["--auto"],
      "working_dir": "C:\\Mis Scripts",
      "show_console": true,
      "enabled": true
    }
  ]
}
```

### Descripción de campos clave
* **`position.mode`**: Valores permitidos: `"top"`, `"bottom"`, `"left"`, `"right"`, `"floating"`.
* **`position.x` / `position.y`**: Solo se usan cuando `mode` es `"floating"`.
* **`position.locked`**: Si es `false`, permite arrastrar la barra con el mouse en modo flotante.
* **`items[].kind`**: `"program"` (para `.exe` o comandos del sistema) o `"bat"` (para scripts `.bat` / `.cmd`).
* **`items[].show_console`**: Si es `true`, abre la ventana de `cmd` al ejecutar el `.bat`. Si es `false`, lo ejecuta en segundo plano sin ventana negra.

---

## 2. Arquitectura del proyecto

```text
rust-taskbar-launcher/
├── Cargo.toml
├── config.json         # Se autogenera si no existe
└── src/
    ├── main.rs         # Punto de entrada y configuración de ventana eframe
    ├── config.rs       # Estructuras serde, lectura y guardado de config.json
    ├── launcher.rs     # Ejecución no bloqueante de .exe y .bat en Windows
    └── ui.rs           # Renderizado de la barra, menú contextual y ajustes
```

---

## 3. Prompts por fases

### Fase 1: Configuración y modelo de datos
> **Objetivo:** Crear la base del proyecto y validar la lectura/escritura de `config.json`.

**Prompt para copiar:**
```text
Rol: Eres un desarrollador senior en Rust especializado en aplicaciones de escritorio para Windows.
Objetivo: Vamos a construir una barra de inicio/lanzador flotante para Windows en Rust usando `eframe`/`egui`, `serde` y `serde_json`.

Arquitectura modular obligatoria:
- src/main.rs
- src/config.rs
- src/launcher.rs
- src/ui.rs

Tarea (SOLO Fase 1):
1. Configura `Cargo.toml` con las dependencias mínimas necesarias (`eframe`, `serde`, `serde_json`).
2. Crea `src/config.rs` con estructuras `Serialize`/`Deserialize` que representen exactamente este esquema JSON:
   - `position`: `mode` (`top`, `bottom`, `left`, `right`, `floating`), `x`, `y`, `thickness`, `always_on_top`, `locked`.
   - `appearance`: `opacity`, `background_hex`, `text_hex`, `accent_hex`, `font_size`.
   - `items`: lista de objetos con `id`, `name`, `kind` (`program` o `bat`), `path`, `args` (Vec<String>), `working_dir` (Option<String>), `show_console` (bool), `enabled` (bool).
3. Implementa `Config::load_or_create_default(path)` para que si `config.json` no existe, cree uno válido con ejemplos de Windows (`notepad.exe` y un `.bat` de ejemplo).
4. Haz un `src/main.rs` temporal que solo cargue la configuración y la imprima en consola para verificar que funciona.

No avances a la Fase 2 hasta que yo confirme que compila correctamente.
```

---

### Fase 2: Ventana flotante y posicionable
> **Objetivo:** Lograr una ventana sin bordes, siempre encima y ubicada en el borde o coordenada elegida.

**Prompt para copiar:**
```text
La Fase 1 compila y carga `config.json` correctamente.

Tarea (SOLO Fase 2):
Configura la ventana principal en `src/main.rs` y crea una estructura básica en `src/ui.rs` usando `eframe`:
1. La ventana debe ser sin barra de título ni bordes (`with_decorations(false)`), sin barra de tareas intrusiva si es posible, y respetar `always_on_top`.
2. Calcula el tamaño y la posición inicial de la ventana según `config.position.mode`:
   - `top` / `bottom`: barra horizontal a lo ancho de la pantalla (con alto = `thickness`).
   - `left` / `right`: barra vertical a lo alto de la pantalla (con ancho = `thickness`).
   - `floating`: usa `x` e `y` del archivo de configuración.
3. Si `config.position.locked` es `false`, permite arrastrar la ventana con el mouse y actualiza las coordenadas en memoria.
4. Aplica el color de fondo y opacidad desde `config.appearance`.
5. Por ahora, dibuja solo un texto simple indicando el modo actual y un botón "Salir" para poder cerrarla fácilmente.

Mantén el código limpio y explica brevemente cómo calcular las dimensiones del monitor principal en Windows. No implementes todavía la ejecución de programas.
```

---

### Fase 3: Ejecución segura de programas (`.exe`) y scripts (`.bat`)
> **Objetivo:** Lanzar procesos en segundo plano sin congelar la interfaz y manejando rutas con espacios.

**Prompt para copiar:**
```text
La Fase 2 funciona correctamente: la ventana se posiciona donde se le indica y se cierra con el botón Salir.

Tarea (SOLO Fase 3):
Crea `src/launcher.rs` para ejecutar los elementos definidos en `config.json`:
1. Implementa una función pública `launch_item(item: &LauncherItem) -> Result<(), String>`.
2. Debe validar primero si la ruta existe (cuando sea una ruta de archivo explícita) y devolver un error legible si no se encuentra.
3. Ejecuta los procesos de forma independiente (sin llamar a `.wait()` ni `.output()`) para no congelar nunca la GUI.
4. Para `kind == "program"`: usa `std::process::Command::new(&item.path)` pasando `args` y `working_dir` (si existe).
5. Para `kind == "bat"`: usa `cmd /C` pasando la ruta del script de forma segura aunque contenga espacios en el nombre o carpetas, respetando `working_dir` y `args`.
6. En Windows, utiliza `std::os::windows::process::CommandExt` con `creation_flags`:
   - Si `show_console` es `false`, oculta la ventana negra (`CREATE_NO_WINDOW = 0x08000000`).
   - Si `show_console` es `true`, permite que se abra la consola normalmente.
7. Incluye un test unitario o instrucción clara para probar un `.exe` y un `.bat` con espacios en la ruta.

No modifiques aún el diseño completo de `src/ui.rs`, solo conecta la llamada para probarla.
```

---

### Fase 4: Interfaz completa de la barra e interacción
> **Objetivo:** Renderizar todos los botones, adaptarlos a horizontal/vertical y añadir menú rápido de "Inicio".

**Prompt para copiar:**
```text
La Fase 3 funciona: tanto los `.exe` como los `.bat` se ejecutan correctamente sin bloquear la interfaz.

Tarea (SOLO Fase 4):
Completa `src/ui.rs` para que se comporte como una verdadera barra de inicio:
1. Muestra un botón principal **"Inicio"** al principio de la barra que abra un menú desplegable (`popup` o menú contextual) con las opciones:
   - Recargar `config.json` (aplicando cambios sin reiniciar la app).
   - Abrir `config.json` con el editor predeterminado de Windows.
   - Bloquear / Desbloquear posición.
   - Cambiar rápidamente posición (`Arriba`, `Abajo`, `Izquierda`, `Derecha`, `Flotante`).
   - Salir.
2. Renderiza un botón por cada elemento de `config.items` donde `enabled == true`.
   - En modo horizontal (`top`, `bottom`, `floating`), ordena los botones en fila (`ui.horizontal`).
   - En modo vertical (`left`, `right`), ordena los botones en columna (`ui.vertical`).
3. Al pasar el mouse por un botón, muestra un tooltip con la ruta completa y el tipo (`Programa` o `Script .bat`).
4. Si `launch_item` devuelve un error, muestra una notificación o barra temporal de aviso en la propia UI en lugar de cerrar el programa.
5. Asegúrate de optimizar el consumo de CPU (sin solicitar repintado continuo en reposo).
```

---

### Fase 5: Panel visual de configuración y bandeja del sistema (Opcional)
> **Objetivo:** Permitir editar la barra desde la misma app sin tener que tocar el JSON a mano.

**Prompt para copiar:**
```text
La Fase 4 funciona muy bien y la barra ya es usable para el día a día.

Tarea (Opcional - Fase 5):
1. Agrega una ventana secundaria o panel modal de **"Configuración"** accesible desde el menú "Inicio" que permita:
   - Añadir un nuevo programa (`.exe`) o script (`.bat`).
   - Editar nombre, ruta, argumentos, directorio de trabajo y la opción `show_console`.
   - Activar/desactivar, reordenar o eliminar elementos de la lista.
   - Guardar todos los cambios directamente en `config.json`.
2. (Opcional) Añade un botón "Examinar..." usando el crate `rfd` para seleccionar archivos `.exe` o `.bat` con el explorador nativo de Windows.
3. Añade un manejo seguro de errores al guardar para no corromper `config.json` si algo falla.
```

---

## 4. Recomendación rápida para compilar sin consola en Windows
Cuando termines y quieras generar el ejecutable final limpio (sin que aparezca una ventana negra de consola detrás de tu barra), pídele a la IA que agregue esta línea al inicio de `src/main.rs`:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
```

Y luego compila con:
```bash
cargo build --release
```
El ejecutable final estará en `target/release/`.