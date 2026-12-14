# Builds a release and installs it in this project's app folder, as the setup
# does on other PCs. Your settings stay. All temp and build files stay in the
# project's folder.
param()
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$env:TEMP = Join-Path $root '.tmp'; $env:TMP = $env:TEMP
# The owner's Rust; elsewhere the usual one is used.
if (Test-Path 'E:\Rust\cargo\bin') {
    $env:RUSTUP_HOME = 'E:\Rust\rustup'; $env:CARGO_HOME = 'E:\Rust\cargo'
    $env:Path = "E:\Rust\cargo\bin;$env:Path"
}
New-Item -ItemType Directory -Force $env:TEMP | Out-Null

# Komet, the Start menu, is carried inside the app and written beside it by
# the setup. Built separately: Komet\build-native.ps1.
$komet = Join-Path (Split-Path $root) 'Komet\dist\Komet.exe'
Remove-Item Env:PIXELPERCH_KOMET -ErrorAction SilentlyContinue
if (Test-Path $komet) {
    $env:PIXELPERCH_KOMET = $komet
} else {
    Write-Host "Komet is not built: the Start menu option will stay off until one is put beside the app."
}

Push-Location $root
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
} finally { Pop-Location }

$appDir = Join-Path $root 'app'
$setup = Start-Process (Join-Path $root 'target\release\pixelperch.exe') -ArgumentList '--install-to', "`"$appDir`"" -PassThru -Wait:$false
if (-not $setup.WaitForExit(60000) -or $setup.ExitCode -ne 0) { throw "installing failed" }
Write-Host "Installed to $appDir\pixelperch.exe"
