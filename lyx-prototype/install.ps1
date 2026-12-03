<#
.SYNOPSIS
Installs the miktexit configuration into its own LyX user directory.

.DESCRIPTION
miktexit runs stock LyX with a dedicated user directory, so a normal LyX
installation and its settings are left alone. Requires LyX 2.5 and MiKTeX.

.PARAMETER UserDir
Where the miktexit LyX user directory lives. Default: %APPDATA%\miktexit

.PARAMETER Force
Overwrite an existing preferences file (a backup is kept).
#>
param(
    [string]$UserDir = (Join-Path $env:APPDATA 'miktexit'),
    [string]$LyXDir,
    [switch]$Force
)

$ErrorActionPreference = 'Stop'
$repo = $PSScriptRoot

# --- MiKTeX is the only supported TeX distribution --------------------------
$latex = Get-Command latex -ErrorAction SilentlyContinue
$banner = if ($latex) { (& $latex.Source --version | Select-Object -First 1) } else { '' }
if ($banner -notmatch 'MiKTeX') {
    throw "miktexit needs MiKTeX, and 'latex' on PATH is not MiKTeX's (found: '$banner'). Install MiKTeX from https://miktex.org."
}
foreach ($tool in 'dvisvgm') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "MiKTeX tool '$tool' was not found on PATH." }
}

# --- Locate LyX --------------------------------------------------------------
if (-not $LyXDir) {
    $LyXDir = Get-ChildItem "$env:ProgramFiles\LyX*", "${env:ProgramFiles(x86)}\LyX*" -Directory -ErrorAction SilentlyContinue |
        Where-Object { Test-Path (Join-Path $_.FullName 'bin\LyX.exe') } |
        Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $LyXDir -or -not (Test-Path (Join-Path $LyXDir 'bin\LyX.exe'))) {
    throw 'LyX was not found. Install LyX 2.5 from https://www.lyx.org or pass -LyXDir.'
}
$resources = Join-Path $LyXDir 'Resources'
$rsvg = Join-Path $LyXDir 'bin\rsvg-convert.exe'

# --- Copy configuration ------------------------------------------------------
foreach ($sub in 'ui', 'bind', 'templates', 'scripts', 'images') {
    New-Item -ItemType Directory -Force (Join-Path $UserDir $sub) | Out-Null
}
Copy-Item (Join-Path $repo 'lyx\ui\*') (Join-Path $UserDir 'ui') -Force
Copy-Item (Join-Path $repo 'lyx\bind\*') (Join-Path $UserDir 'bind') -Force
Copy-Item (Join-Path $repo 'templates\*.lyx') (Join-Path $UserDir 'templates') -Force
Copy-Item (Join-Path $repo 'scripts\copy-equation.ps1') (Join-Path $UserDir 'scripts') -Force

# --- Toolbars: LyX's own definitions minus the document-oriented ones --------
# Dropping them (rather than switching them off) keeps LyX from touching the
# toolbar state it stores in the registry for a normal LyX session.
$drop = 'standard', 'view/update', 'extra', 'review', 'vcs', 'table', 'ipa', 'documentation',
        'toolbar-toggle_math', 'toolbar-toggle_table', 'toolbar-toggle_review'
$skipping = $false
$toolbars = foreach ($line in Get-Content (Join-Path $resources 'ui\stdtoolbars.inc')) {
    if (-not $skipping -and $line -match '^\s*Toolbar\s+"([^"]+)"' -and $drop -contains $Matches[1]) {
        $skipping = $true
        continue
    }
    if ($skipping) {
        if ($line -match '^\s*End\s*$') { $skipping = $false }
        continue
    }
    $line
}
# LyX reads its config files as UTF-8 without a byte-order mark.
$noBom = New-Object Text.UTF8Encoding $false
[IO.File]::WriteAllLines((Join-Path $UserDir 'ui\miktexit-toolbars.inc'), [string[]]$toolbars, $noBom)

# --- Toolbar icons (LyX wants PNG or SVGZ, named after the command) ----------
foreach ($icon in Get-ChildItem (Join-Path $repo 'lyx\images\*.svg')) {
    $png = Join-Path $UserDir ("images\{0}.png" -f $icon.BaseName)
    & $rsvg -f png -w 64 -h 64 -o $png $icon.FullName
    if ($LASTEXITCODE -ne 0) { throw "Could not render icon $($icon.Name)." }
}

# --- Preferences -------------------------------------------------------------
$prefs = Join-Path $UserDir 'preferences'
if ((Test-Path $prefs) -and -not $Force) {
    Write-Warning "Kept existing $prefs (use -Force to replace it)."
} else {
    if (Test-Path $prefs) { Copy-Item $prefs "$prefs.bak" -Force }
    $scripts = (Join-Path $UserDir 'scripts') -replace '\\', '/'
    $text = (Get-Content (Join-Path $repo 'lyx\preferences.in') -Raw).Replace('@SCRIPTS@', $scripts)
    [IO.File]::WriteAllText($prefs, $text, $noBom)
}

Set-Content -LiteralPath (Join-Path $UserDir 'miktexit-lyxdir.txt') -Value $LyXDir -Encoding utf8
Write-Host "miktexit installed to $UserDir (LyX: $LyXDir, $banner)"
