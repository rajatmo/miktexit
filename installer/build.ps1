# Builds dist\miktexit-<version>-x64.msi.
#
# Needs Rust and WiX 5 with its UI extension:
#   dotnet tool install --global wix --version 5.0.2
#   wix extension add --global WixToolset.UI.wixext/5.0.2
#
# Run from anywhere:  powershell -File installer\build.ps1
#
# Signing is optional. With a code-signing certificate, set
#   MIKTEXIT_SIGN_PFX          path of the .pfx file, or
#   MIKTEXIT_SIGN_PFX_BASE64   the .pfx file itself in base64 (for CI secrets)
#   MIKTEXIT_SIGN_PASSWORD     its password
# and the two programs and the installer are signed and time-stamped.
# Without them nothing is signed and Windows SmartScreen warns about the
# installer on other machines.

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# The version is the workspace's, so the installer cannot drift from the programs.
$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $version) { throw 'No version found in Cargo.toml' }

# ---- signing ---------------------------------------------------------------

$pfx = $env:MIKTEXIT_SIGN_PFX
$decoded = $null
if (-not $pfx -and $env:MIKTEXIT_SIGN_PFX_BASE64) {
    $decoded = Join-Path ([IO.Path]::GetTempPath()) "miktexit-sign-$PID.pfx"
    [IO.File]::WriteAllBytes($decoded, [Convert]::FromBase64String($env:MIKTEXIT_SIGN_PFX_BASE64))
    $pfx = $decoded
}

$signtool = $null
if ($pfx) {
    $onPath = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($onPath) {
        $signtool = $onPath.Source
    } else {
        # It comes with the Windows SDK, which is not on PATH by default.
        $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue |
            Sort-Object FullName | Select-Object -Last 1 -ExpandProperty FullName
    }
    if (-not $signtool) { throw 'A certificate was given but signtool.exe was not found (it is part of the Windows SDK)' }
}

function Add-Signature([string[]]$files) {
    if (-not $pfx) { return }
    & $signtool sign /fd SHA256 /td SHA256 /tr http://timestamp.digicert.com /f $pfx /p $env:MIKTEXIT_SIGN_PASSWORD @files
    if ($LASTEXITCODE -ne 0) { throw "signing failed: $files" }
}

# ---- build -----------------------------------------------------------------

try {
    cargo build --release -p miktexit -p miktexit-cli
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
    # The programs are signed before they go into the installer.
    Add-Signature "$root\target\release\miktexit.exe", "$root\target\release\miktexit-cli.exe"

    New-Item -ItemType Directory -Force dist | Out-Null
    $msi = Join-Path $root "dist\miktexit-$version-x64.msi"
    Push-Location installer
    try {
        wix build miktexit.wxs -arch x64 -ext WixToolset.UI.wixext `
            -d "Version=$version" -d "BinDir=$root\target\release" `
            -pdbtype none -o $msi
        if ($LASTEXITCODE -ne 0) { throw 'wix build failed' }
    }
    finally { Pop-Location }
    Add-Signature $msi

    $signed = if ($pfx) { 'signed' } else { 'not signed' }
    Write-Host "Built $msi ($signed)"
}
finally {
    if ($decoded) { Remove-Item $decoded -Force -ErrorAction SilentlyContinue }
}
