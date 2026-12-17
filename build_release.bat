@echo off
setlocal
pushd "%~dp0" || exit /b 1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0build_release.ps1"
set "result=%errorlevel%"
popd
if /i not "%~1"=="--no-pause" pause
exit /b %result%
