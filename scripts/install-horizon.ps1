param(
    [string]$HorizonDir = $(Join-Path $env:APPDATA "horizon")
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$DistHmod = Join-Path $Root "dist\horizon_atlas.hmod"
$DistBridge = Join-Path $Root "dist\journeymap-webmap-bridge.exe"

if (-not (Test-Path $DistHmod)) {
    throw "Missing $DistHmod. Run scripts\build-all.ps1 first."
}

$ModsDir = Join-Path $HorizonDir "horizon-mods"
New-Item -ItemType Directory -Force -Path $ModsDir | Out-Null

$DestHmod = Join-Path $ModsDir "horizon_atlas.hmod"
Copy-Item -Force $DistHmod $DestHmod

$ModsListFile = Join-Path $HorizonDir "horizon-mods.txt"
$Utf8NoBom = [System.Text.UTF8Encoding]::new($false)
$Lines = @()
if (Test-Path $ModsListFile) {
    $Lines = [System.IO.File]::ReadAllLines($ModsListFile) | Where-Object { $_ -notmatch '^mod\.horizon_atlas:' }
}
$Updated = @($Lines) + @("mod.horizon_atlas:true")
[System.IO.File]::WriteAllText($ModsListFile, ($Updated -join "`n") + "`n", $Utf8NoBom)

$DataDir = Join-Path $HorizonDir "horizon-mod-data\horizon_atlas"
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null

Write-Host "Installed .hmod: $DestHmod"
Write-Host "Enabled mod.horizon_atlas:true in: $ModsListFile"
Write-Host ""
Write-Host "Como jogar no Horizon:"
Write-Host "  1. Abra o Horizon Nightly 2026-11-22 (f1bb66f) e entre em um mundo."
Write-Host "  2. No jogo: [J] Mapa em tela cheia | [M] Minimapa | [B] Novo Waypoint."
Write-Host "  3. (Opcional) Execute o servidor WebMap nativo e abra http://127.0.0.1:8080:"
Write-Host "     `"$DistBridge`""
