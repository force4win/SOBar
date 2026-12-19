@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "result=1"
set "profile="
set "noPause="
:options
if "%~1"=="" goto :run
if /i "%~1"=="--release" (
    set "profile=--release"
) else if /i "%~1"=="--no-pause" (
    set "noPause=1"
) else (
    echo Uso: build_run.bat [--release] [--no-pause] 1>&2
    exit /b 2
)
shift
goto :options

:run
pushd "%~dp0" || goto :finish
where cargo.exe >nul 2>&1
if errorlevel 1 (
    echo No se encontro Cargo. Instala Rust y vuelve a abrir la terminal. 1>&2
    goto :restore
)
echo Compilando y ejecutando SOBar...
cargo.exe run --locked %profile% -- --config "%CD%\config.json"
set "result=%errorlevel%"
:restore
popd
:finish
if not "%result%"=="0" echo No se pudo completar la ejecucion. Codigo %result%. 1>&2
if not defined noPause pause
exit /b %result%
