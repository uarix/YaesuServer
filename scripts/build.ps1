param([string]$OutputDir = 'bin')
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $PWD 'target' }
New-Item -Force -ItemType Directory $env:CARGO_TARGET_DIR, $OutputDir | Out-Null
$env:CARGO_TARGET_DIR = (Resolve-Path $env:CARGO_TARGET_DIR).Path
$env:YAESU_ICON_OBJ = Join-Path $env:CARGO_TARGET_DIR 'icon.obj'
$rc = (Get-Item "C:/Program Files (x86)/Windows Kits/10/bin/*/x64/rc.exe" | Sort-Object FullName | Select-Object -Last 1).FullName
$cvt = (Get-Item "C:/Program Files*/Microsoft Visual Studio/2022/*/VC/Tools/MSVC/*/bin/Hostx64/x64/cvtres.exe" | Sort-Object FullName | Select-Object -Last 1).FullName
Push-Location desktop/assets
try {
    & $rc /nologo /fo "$env:CARGO_TARGET_DIR/icon.res" icon.rc
    if ($LASTEXITCODE) { throw 'rc failed' }
    & $cvt /NOLOGO /MACHINE:X64 "/OUT:$env:YAESU_ICON_OBJ" "$env:CARGO_TARGET_DIR/icon.res"
    if ($LASTEXITCODE) { throw 'cvtres failed' }
} finally {
    Pop-Location
}
foreach ($manifest in 'Cargo.toml','desktop/Cargo.toml') {
    cargo +1.93.1 build --locked --manifest-path $manifest --release
    if ($LASTEXITCODE) { throw "cargo failed for $manifest" }
}
$release = (Resolve-Path "$env:CARGO_TARGET_DIR/release").Path
if ($release -ne (Resolve-Path $OutputDir).Path) {
    Copy-Item "$release/YaesuServer.exe","$release/RadioService.exe" $OutputDir -Force
}
Copy-Item drivers/windows-x64/*.dll $OutputDir -Force
Copy-Item -Recurse -Force locales $OutputDir
