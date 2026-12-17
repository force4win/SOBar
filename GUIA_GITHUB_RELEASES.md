# Guía completa para subir SOBar a GitHub y publicar Releases

Al terminar tendrás el código en GitHub y una página de descarga con SOBar.exe, un ZIP para Windows x64 y su suma SHA-256. Quien descargue el ZIP podrá usar la barra sin instalar Rust.

Toda la compilación se realiza en tu equipo. Si solo quieres preparar los archivos, empieza en la sección 4.1. Puedes crear el repositorio y publicar más tarde.

## 1. Preparar el proyecto

Abre PowerShell en la carpeta del proyecto. Ejecuta los bloques en orden y detente si un comando falla.

```powershell
Set-Location (git rev-parse --show-toplevel)
git status -sb
git remote -v
git tag --list
git ls-files
git check-ignore config.json target/release/SOBar.exe
rustc -vV
cargo --version
```

El proyecto ya tiene Git y la rama `main`. El último comando de Git debe mostrar ambos archivos ignorados. Revisa también el historial antes de hacer público el repositorio. El archivo `.gitignore` no elimina archivos de commits anteriores.

Conserva `Cargo.lock` y `src/default.json`. Revisa que los ejemplos de la plantilla sean aptos para distribución. No subas credenciales, rutas personales ni tu `config.json`. Si falta alguna herramienta, instala [Git](https://git-scm.com/downloads/win) o [Rust](https://rustup.rs/) y consulta los requisitos de Windows en el [README](README.md).

## 2. Elegir la versión y verificar el código

Esta guía usa la versión `0.1.0` de [Cargo.toml](Cargo.toml). El script obtiene la versión del campo `version` en `[package]`. Para una nueva publicación, actualiza ese campo antes de compilar.

Cierra la barra desde **Inicio → Salir** para liberar el ejecutable. Ejecuta lo siguiente. El primer comando actualiza la entrada del paquete local en `Cargo.lock` si cambiaste la versión.

```powershell
cargo build --release
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
git diff -- Cargo.toml Cargo.lock
```

Si faltan herramientas, ejecuta `rustup component add rustfmt clippy`. Cuando todo pase, registra los archivos revisados.

```powershell
git add -- Cargo.toml Cargo.lock GUIA_GITHUB_RELEASES.md build_release.bat build_release.ps1 README.md .gitignore
git diff --cached --stat
git commit -m "Documentar la publicación y preparar la versión de SOBar"
git status --short
```

Si ya habías guardado esos cambios en un commit, continúa. Antes de etiquetar, comprueba que no queden cambios pendientes que deban entrar en la versión.

## 3. Crear el repositorio y subir la rama

1. Entra en [github.com/new](https://github.com/new) y elige tu cuenta o tu organización.
2. Escribe **SOBar**. Si quieres descargas abiertas, selecciona **Public**. En un repositorio privado solo podrán descargar quienes tengan acceso.
3. Crea el repositorio vacío. Deja sin marcar la creación de README, licencia y .gitignore. Puedes añadir después una licencia acorde con los permisos que quieras conceder.
4. Copia la URL HTTPS. En la misma terminal ejecuta el bloque y pega esa URL cuando se solicite.

```powershell
$url = Read-Host "URL HTTPS del repositorio de GitHub"
git remote add origin $url
git remote -v
git push -u origin main
```

Si ya existe `origin`, comprueba su dirección y omite `git remote add` cuando sea correcta. Completa la autenticación que muestre Git. Verifica en GitHub que aparezcan el README, la carpeta src y esta guía.

[Instrucciones oficiales para subir un repositorio local](https://docs.github.com/es/migrations/importing-source-code/using-the-command-line-to-import-source-code/adding-locally-hosted-code-to-github).

## 4. Ruta manual desde PowerShell y la web

### 4.1. Generar los archivos en Windows x64

Haz doble clic en **build_release.bat** o ejecuta desde PowerShell el siguiente comando.

```powershell
.\build_release.bat --no-pause
if ($LASTEXITCODE -ne 0) { throw 'No se generó una nueva versión' }
```

El BAT ejecuta el script local build_release.ps1, comprueba la plataforma, lee la versión de Cargo.toml, ejecuta las pruebas y compila en Release. No inicia la aplicación ni publica nada. Cargo puede descargar dependencias si faltan en la caché.

Con la versión 0.1.0 encontrarás estos archivos en la carpeta **dist/v0.1.0/**.

- **SOBar.exe** permite la descarga directa sin descomprimir el ZIP.
- **SOBar-v0.1.0-Windows-x64.zip** incluye SOBar.exe, README.md y LICENSE si existe.
- **SOBar-v0.1.0-Windows-x64.zip.sha256** contiene la suma de comprobación del ZIP.

La carpeta dist está excluida de Git. Repetir el proceso con la misma versión reemplaza ese paquete local. Si falla, revisa el error antes de subir archivos de una ejecución anterior. Prueba el ZIP siguiendo la sección 5.

### 4.2. Publicar la etiqueta

Abre PowerShell en el proyecto y consulta el commit y las etiquetas.

```powershell
$meta = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
$version = ($meta.packages | Where-Object name -eq 'SOBar').version
if (!$version) { throw 'No se pudo leer la versión' }
$tag = "v$version"
git status --short
git log -1 --oneline
git tag --list $tag
git ls-remote --tags origin "refs/tags/$tag"
```
Si las dos consultas de etiqueta están vacías y no hubo errores, ejecuta lo siguiente.

```powershell
git tag -a $tag -m "SOBar $tag"
git push origin $tag
```

### 4.3. Adjuntar los archivos

1. En el repositorio abre **Releases → Draft a new release** o **Create a new release**.
2. Elige la etiqueta existente, por ejemplo `v0.1.0`. Escribe **SOBar v0.1.0** como título si esa es tu versión.
3. Describe los cambios y adjunta `SOBar.exe`, el ZIP y el archivo `.zip.sha256` generados en `dist/v<versión>/`.
4. Revisa la vista previa. Marca *pre-release* únicamente para versiones preliminares. Pulsa **Publish release**.

Puedes adaptar estas notas para la primera versión.

> Barra flotante para Windows x64 con accesos a programas y scripts. Permite mover, redimensionar y guardar la barra. Descarga SOBar.exe, guárdalo en una carpeta con permisos de escritura y ábrelo. Para añadir un programa, selecciona Inicio → Añadir acceso → Examinar. El acceso Respaldo Diario es un ejemplo y requiere una ruta válida.

Continúa en la sección 5. [Guía oficial de Releases](https://docs.github.com/es/repositories/releasing-projects-on-github/managing-releases-in-a-repository).

## 5. Verificar la descarga

En **Releases → Assets** descarga el ZIP que contiene **Windows-x64** y su archivo SHA-256. GitHub también ofrece dos archivos *Source code* con el código fuente. Para ejecutar la barra usa el ZIP de Windows.

Desde la carpeta de descargas, ajusta la versión y comprueba la integridad antes de extraer.

```powershell
$zip = 'SOBar-v0.1.0-Windows-x64.zip'
$esperado = ((Get-Content "$zip.sha256" -Raw) -split '\s+')[0]
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $esperado) {
    throw 'El ZIP no coincide con el hash publicado'
}
Expand-Archive -Path $zip -DestinationPath ./SOBar-prueba
```

Abre la carpeta extraída, ejecuta la aplicación y prueba añadir un acceso, mover la barra y reiniciar. El hash comprueba que coincide con el archivo publicado. La firma digital del ejecutable es un proceso adicional.

El enlace directo funcionará cuando la última Release incluya el archivo con el nombre exacto `SOBar.exe`. Si ya publicaste la versión del ejemplo, usa una nueva versión antes de crear la siguiente etiqueta.

```markdown
[Descargar SOBar para Windows](https://github.com/force4win/SOBar/releases/latest/download/SOBar.exe)
```

## 6. Siguientes versiones y problemas habituales

Para corregir un error, por ejemplo, pasa de 0.1.0 a 0.1.1. Para añadir funciones compatibles, usa 0.2.0. Actualiza Cargo.toml, ejecuta las comprobaciones de la sección 2, confirma los cambios del código y Cargo.lock, y sube main. Después repite la sección 4.

| Problema | Qué revisar |
| --- | --- |
| Git rechaza la subida de main | Ejecuta `git fetch origin` y revisa `git log --oneline --graph --all`. Si GitHub ya contiene archivos, integra los cambios antes de subir. Evita forzar la subida. |
| La etiqueta ya existe | Revisa el commit con `git show v0.1.0`. Conserva las versiones publicadas y usa una etiqueta nueva para correcciones. |
| Windows impide reemplazar el EXE | Cierra la barra desde Inicio → Salir, también si está oculta en la bandeja. |
| Solo aparecen archivos de código fuente | Edita la Release y adjunta `SOBar.exe`, el ZIP y su suma. |
