<#
.SYNOPSIS
Puts a rendered equation on the Windows clipboard as SVG, PNG and bitmap.

.DESCRIPTION
Called by LyX as the "svg -> eqclip" converter. Apps pick the best format
they understand: vector SVG where supported, transparent PNG next, and a
bitmap on a white background as the universal fallback.
#>
param(
    [Parameter(Mandatory)][string]$Svg,
    [string]$Stamp,
    [int]$Zoom = 4
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

$svgPath = (Resolve-Path -LiteralPath $Svg).Path
$pngPath = [IO.Path]::ChangeExtension($svgPath, '.eqclip.png')

# rsvg-convert ships with LyX and is on PATH when LyX runs this script.
$rsvg = Get-Command rsvg-convert -ErrorAction SilentlyContinue
if (-not $rsvg) {
    $rsvg = Get-ChildItem "$env:ProgramFiles\LyX*\bin\rsvg-convert.exe" -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1
}
if (-not $rsvg) { throw 'rsvg-convert.exe not found (it ships with LyX).' }
$rsvgExe = if ($rsvg.Source) { $rsvg.Source } else { $rsvg.FullName }

& $rsvgExe -f png -z $Zoom -o $pngPath $svgPath
if ($LASTEXITCODE -ne 0) { throw "rsvg-convert failed with exit code $LASTEXITCODE." }

$svgBytes = [IO.File]::ReadAllBytes($svgPath)
$pngBytes = [IO.File]::ReadAllBytes($pngPath)

# Flatten onto white for apps that only take a plain bitmap (no alpha).
$source = [Drawing.Image]::FromStream((New-Object IO.MemoryStream(, $pngBytes)))
$flat = New-Object Drawing.Bitmap $source.Width, $source.Height
$graphics = [Drawing.Graphics]::FromImage($flat)
$graphics.Clear([Drawing.Color]::White)
$graphics.DrawImage($source, 0, 0, $source.Width, $source.Height)
$graphics.Dispose()

$data = New-Object Windows.Forms.DataObject
$data.SetData('image/svg+xml', $false, (New-Object IO.MemoryStream(, $svgBytes)))
$data.SetData('PNG', $false, (New-Object IO.MemoryStream(, $pngBytes)))
$data.SetData([Windows.Forms.DataFormats]::Bitmap, $true, $flat)

# Copy (not reference) the data so it outlives this process; retry if busy.
[Windows.Forms.Clipboard]::SetDataObject($data, $true, 10, 100)

if ($Stamp) {
    Set-Content -LiteralPath $Stamp -Value "Copied $svgPath at $(Get-Date -Format o)" -Encoding ascii
}
