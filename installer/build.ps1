# Builds dist\miktexit-<version>-x64.msi.
#
# Needs Rust and WiX 5 with its UI extension:
#   dotnet tool install --global wix --version 5.0.2
#   wix extension add --global WixToolset.UI.wixext/5.0.2
#
# Run from anywhere:  powershell -File installer\build.ps1

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# The version is the workspace's, so the installer cannot drift from the programs.
$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $version) { throw 'No version found in Cargo.toml' }

cargo build --release -p miktexit -p miktexit-cli
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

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

Write-Host "Built $msi"
