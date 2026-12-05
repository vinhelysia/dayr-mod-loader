# Cross-compile plugin_geiger_native for 32-bit Windows (i686) and Android (arm64-v8a + armeabi-v7a)
param(
    [switch]$InstallRustTargets
)

$ErrorActionPreference = "Stop"
$CrateDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$WorkspaceRoot = Split-Path -Parent $CrateDir

if ($InstallRustTargets) {
    rustup target add i686-pc-windows-msvc aarch64-linux-android armv7-linux-androideabi
}

$installed = rustup target list --installed

# 1. Win32 32-bit (plugin_geiger_native.dll)
if ($installed -contains "i686-pc-windows-msvc") {
    Write-Host "[1/3] Building Win32 32-bit plugin_geiger_native.dll (i686-pc-windows-msvc)..."
    cargo build --release --manifest-path "$CrateDir\Cargo.toml" --target i686-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $dllSrc = "$CrateDir\target\i686-pc-windows-msvc\release\plugin_geiger_native.dll"
    $dllTargets = @("$WorkspaceRoot\geiger-launcher\assets\plugin_geiger_native.dll")
    if (Test-Path "$WorkspaceRoot\pc-runtime") {
        $dllTargets += "$WorkspaceRoot\pc-runtime\plugin_geiger_native.dll"
    }
    foreach ($dst in $dllTargets) {
        $parent = Split-Path -Parent $dst
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
        Copy-Item -Force $dllSrc $dst
        Write-Host "  -> $dst"
    }
} else {
    Write-Warning "Target i686-pc-windows-msvc is not installed. Run: .\build_cross.ps1 -InstallRustTargets"
}

# Prepare wrapper .cmd files for Cargo target linkers using Android SDK lld.exe (or NDK if preferred)
$wrapperDir = "$CrateDir\target\android_linker_wrappers"
New-Item -ItemType Directory -Force -Path $wrapperDir | Out-Null
$pyScript = "$CrateDir\lld_android_cc.py"

$arm64Cmd = "$wrapperDir\lld_aarch64.cmd"
Set-Content -Path $arm64Cmd -Encoding ASCII -Value "@echo off`r`npython `"$pyScript`" aarch64 %*`r`n"

$armv7Cmd = "$wrapperDir\lld_armv7.cmd"
Set-Content -Path $armv7Cmd -Encoding ASCII -Value "@echo off`r`npython `"$pyScript`" armv7 %*`r`n"

function Copy-AndroidPlugin($soSrc, $abi) {
    foreach ($dir in @(
        "$WorkspaceRoot\android-mod-manager\app\src\main\assets\modloader_bin\$abi",
        "$WorkspaceRoot\geiger-launcher\assets\android_native\$abi"
    )) {
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        $dst = "$dir\libplugin.geiger_native.so"
        Copy-Item -Force $soSrc $dst
        Write-Host "  -> $dst"
    }
}

# 2. Android arm64-v8a (libplugin.geiger_native.so)
if ($installed -contains "aarch64-linux-android") {
    Write-Host "[2/3] Building Android arm64-v8a libplugin.geiger_native.so..."
    $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = $arm64Cmd
    cargo build --release --manifest-path "$CrateDir\Cargo.toml" --target aarch64-linux-android
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $so64 = "$CrateDir\target\aarch64-linux-android\release\libplugin_geiger_native.so"
    Copy-AndroidPlugin $so64 "arm64-v8a"
}

# 3. Android armeabi-v7a (libplugin.geiger_native.so)
if ($installed -contains "armv7-linux-androideabi") {
    Write-Host "[3/3] Building Android armeabi-v7a libplugin.geiger_native.so..."
    $env:CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER = $armv7Cmd
    cargo build --release --manifest-path "$CrateDir\Cargo.toml" --target armv7-linux-androideabi
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $so32 = "$CrateDir\target\armv7-linux-androideabi\release\libplugin_geiger_native.so"
    Copy-AndroidPlugin $so32 "armeabi-v7a"
}
