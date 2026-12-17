$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$hostInfo = rustc -vV
if ($LASTEXITCODE -ne 0 -or $hostInfo -notcontains "host: $target") {
    throw "Se requiere Rust para $target."
}
$meta = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'Revisa Cargo.toml y Cargo.lock.' }
$version = ($meta.packages | Where-Object name -eq 'rust-taskbar-launcher').version
if (!$version) { throw 'No se pudo determinar la version.' }
$name = "SOBarCodex-v$version-Windows-x64.zip"
Write-Host "Preparando $name"
# No reutilizar los binarios si falla una prueba o la compilacion.
$env:CARGO_BUILD_TARGET = $null
cargo test --locked --release
if ($LASTEXITCODE -ne 0) { throw 'Fallaron las pruebas.' }
cargo build --locked --release
if ($LASTEXITCODE -ne 0) { throw 'Fallo la compilacion. Si el EXE esta en uso, cierra la barra.' }

$out = New-Item -ItemType Directory -Force -Path "dist/v$version"
$work = New-Item -ItemType Directory -Path "target/pack-$([guid]::NewGuid())"
$zip = Join-Path $work.FullName $name
$exe = Join-Path $work.FullName 'SOBarCodex.exe'
Copy-Item -LiteralPath (Join-Path $meta.target_directory 'release/rust-taskbar-launcher.exe') -Destination $exe
$files = @($exe, "$PSScriptRoot/README.md")
if (Test-Path -LiteralPath 'LICENSE' -PathType Leaf) { $files += "$PSScriptRoot/LICENSE" }
Compress-Archive -LiteralPath $files -DestinationPath $zip -CompressionLevel Optimal
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
"$hash  $name" | Set-Content -LiteralPath "$zip.sha256" -Encoding ascii
foreach ($file in @($zip, "$zip.sha256")) {
    Move-Item -LiteralPath $file -Destination (Join-Path $out.FullName (Split-Path $file -Leaf)) -Force
}
Remove-Item -LiteralPath $exe
Remove-Item -LiteralPath $work.FullName
Write-Host "Archivos para subir manualmente:"
Write-Host (Join-Path $out.FullName $name)
Write-Host (Join-Path $out.FullName "$name.sha256")
