param([string]$Compiler)
if (!$Compiler) {
    $Compiler = Join-Path $PSScriptRoot '../target/install/inno/ISCC.exe'
    if (!(Test-Path -LiteralPath $Compiler -PathType Leaf)) {
        $Compiler = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
    }
}
$ErrorActionPreference = "Stop"
$relative = "windows-x64/CDM-v2.12.36.20-WHQL-Certified.zip"
$archive = Join-Path 'drivers' $relative
$digest = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash
if ((Get-Content drivers/SHA256SUMS.txt) -notcontains "$digest  $relative") {
    throw "Unexpected FTDI Desktop driver archive"
}
Expand-Archive -LiteralPath $archive -DestinationPath target/install/cdm-desktop -Force
$runtime = (Get-FileHash target/install/cdm-desktop/amd64/FTD2XX64.dll).Hash
$version = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$payload = [IO.Path]::GetFullPath((Join-Path $PWD "target/setup-$([guid]::NewGuid())"))
Expand-Archive dist/YaesuServer-Windows-x64.zip $payload
if ((Get-FileHash "$payload/ftd2XX.dll").Hash -ne $runtime) {
    throw "D2XX runtime does not match the Desktop driver"
}
New-Item -ItemType File -Path "$payload/installed.flag" | Out-Null
python tests/installed.py $payload
if ($LASTEXITCODE) { throw "Installed configuration test failed" }
& $Compiler /Q "/DAppVersion=$version" "/DPayload=$payload" packaging/windows.iss
if ($LASTEXITCODE) { throw "Inno Setup failed" }
