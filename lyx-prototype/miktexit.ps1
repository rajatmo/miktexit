<#
.SYNOPSIS
Starts miktexit: LyX configured as a single-equation editor on MiKTeX.

.DESCRIPTION
With no arguments, creates a new equation file in Documents\miktexit and
opens it. Every equation is therefore saved and can be re-opened later.

.PARAMETER Path
An existing equation (.lyx) to open instead of creating a new one.

.PARAMETER Source
Start in LaTeX source mode (type raw LaTeX) instead of WYSIWYG mode.
#>
param(
    [string]$Path,
    [switch]$Source,
    [string]$UserDir = (Join-Path $env:APPDATA 'miktexit'),
    [string]$Library = (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'miktexit')
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path (Join-Path $UserDir 'preferences'))) {
    & (Join-Path $PSScriptRoot 'install.ps1') -UserDir $UserDir
}
$lyx = Join-Path (Get-Content (Join-Path $UserDir 'miktexit-lyxdir.txt') -TotalCount 1) 'bin\LyX.exe'

if (-not $Path) {
    New-Item -ItemType Directory -Force $Library | Out-Null
    $template = if ($Source) { 'Equation_(LaTeX_source).lyx' } else { 'Equation.lyx' }
    $Path = Join-Path $Library ("eq-{0}.lyx" -f (Get-Date -Format 'yyyyMMdd-HHmmss'))
    Copy-Item (Join-Path $UserDir "templates\$template") $Path
}

# Select the placeholder so typing replaces it straight away.
Start-Process -FilePath $lyx -ArgumentList @(
    '-userdir', "`"$UserDir`"",
    '-x', '"command-sequence buffer-begin; char-right; inset-select-all"',
    "`"$Path`""
)
