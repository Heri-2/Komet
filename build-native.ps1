param([switch]$Test, [switch]$InstallToolchain, [ValidatePattern('^[A-Za-z0-9_-]+\.exe$')][string]$OutputName = 'Komet.exe')
$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot 'dist\rust-toolchain'
$localCargo = Join-Path $root 'cargo\bin\cargo.exe'
if ($InstallToolchain -and !(Test-Path -LiteralPath $localCargo)) {
    New-Item -ItemType Directory -Force $root | Out-Null
    $installer = Join-Path $root 'rustup-init.exe'
    curl.exe --fail --location --retry 2 --output $installer https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe
    if ($LASTEXITCODE) { throw 'Could not download rustup' }
    $env:RUSTUP_HOME = Join-Path $root 'rustup'
    $env:CARGO_HOME = Join-Path $root 'cargo'
    & $installer -y --no-modify-path --default-host x86_64-pc-windows-gnu --default-toolchain stable --profile minimal
    if ($LASTEXITCODE) { throw 'Could not install Rust stable' }
}

$llvm = Get-ChildItem -LiteralPath $root -Directory -ErrorAction SilentlyContinue |
    Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'bin\x86_64-w64-mingw32-clang.exe') } |
    Select-Object -First 1
if ($InstallToolchain -and !$llvm) {
    $version = '20261202'
    $asset = "llvm-mingw-$version-ucrt-x86_64.zip"
    $archive = Join-Path $root $asset
    curl.exe --fail --location --retry 2 --output $archive "https://github.com/mstorsjo/llvm-mingw/releases/download/$version/$asset"
    if ($LASTEXITCODE) { throw 'Could not download LLVM MinGW' }
    Expand-Archive -LiteralPath $archive -DestinationPath $root
    $llvm = Get-Item -LiteralPath (Join-Path $root "llvm-mingw-$version-ucrt-x86_64")
}
if (Test-Path -LiteralPath $localCargo) {
    $env:RUSTUP_HOME = Join-Path $root 'rustup'
    $env:CARGO_HOME = Join-Path $root 'cargo'
    $cargo = $localCargo
} else {
    $cargo = (Get-Command cargo -ErrorAction Stop).Source
}
$target = 'x86_64-pc-windows-gnullvm'
if ($InstallToolchain -and (Test-Path -LiteralPath $localCargo)) {
    & (Join-Path (Split-Path $localCargo) 'rustup.exe') target add $target
    if ($LASTEXITCODE) { throw 'Could not install the Rust GNU LLVM target' }
}
if ($llvm) {
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER = Join-Path $llvm.FullName 'bin\x86_64-w64-mingw32-clang.exe'
    $env:KOMET_WINDRES = Join-Path $llvm.FullName 'bin\x86_64-w64-mingw32-windres.exe'
} else {
    $clang = Get-Command x86_64-w64-mingw32-clang.exe -ErrorAction SilentlyContinue
    if (!$clang) { throw 'LLVM MinGW is required. Run this script with -InstallToolchain.' }
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER = $clang.Source
    $env:KOMET_WINDRES = (Get-Command x86_64-w64-mingw32-windres.exe).Source
}
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS = '-C target-feature=+crt-static'

$manifest = Join-Path $PSScriptRoot 'native\Cargo.toml'
$env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'dist\native-target'
if ($Test) {
    & $cargo test --locked --manifest-path $manifest --target $target
    if ($LASTEXITCODE) { throw 'Native tests failed' }
}
& $cargo build --release --locked --manifest-path $manifest --target $target
if ($LASTEXITCODE) { throw 'Native release build failed' }
$output = Join-Path (Join-Path $PSScriptRoot 'dist') $OutputName
Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR "$target\release\komet.exe") -Destination $output -Force
Get-Item -LiteralPath $output
