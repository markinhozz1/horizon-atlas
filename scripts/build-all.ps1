param(
    [string]$HorizonSrc = $env:HORIZON_SRC,
    [switch]$SkipTests
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($HorizonSrc)) {
    throw "Set -HorizonSrc or `$env:HORIZON_SRC pointing to a Horizon checkout at commit f1bb66f353cf67f2aa4665293fc75c8d91186fc7."
}

$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
$BasePath = "$CargoBin;$env:PATH"
$env:PATH = $BasePath

$Root = Split-Path -Parent $PSScriptRoot
$DistDir = Join-Path $Root "dist"
$ModDir = Join-Path $Root "mod"
$CoreDirFwd = (Join-Path $Root "crates\journeymap-webmap-core").Replace("\", "/")
$ExpectedCommit = "f1bb66f353cf67f2aa4665293fc75c8d91186fc7"
$Stage = Join-Path $HorizonSrc "mods\horizon-atlas"

if (-not (Test-Path (Join-Path $HorizonSrc "crates\horizon-mod-api\Cargo.toml"))) {
    throw "Horizon checkout not found at '$HorizonSrc'. Set -HorizonSrc or `$env:HORIZON_SRC."
}

$Head = (git -C $HorizonSrc rev-parse HEAD).Trim()
if ($Head -ne $ExpectedCommit) {
    throw "Horizon checkout is at $Head, expected $ExpectedCommit."
}

Push-Location $Root
try {
    if (-not $SkipTests) {
        Write-Host "==> Running workspace tests..."
        & cargo test --workspace
        if ($LASTEXITCODE -ne 0) { throw "cargo test failed with exit code $LASTEXITCODE" }

        Write-Host "==> Running clippy..."
        & cargo clippy --workspace --all-targets -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw "cargo clippy failed with exit code $LASTEXITCODE" }
    }

    Write-Host "==> Building release journeymap-webmap-bridge.exe..."
    & cargo build --release -p journeymap-webmap-bridge
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed with exit code $LASTEXITCODE" }
}
finally {
    Pop-Location
}

Write-Host "==> Staging WASM mod into $Stage..."
New-Item -ItemType Directory -Force -Path $Stage | Out-Null
foreach ($sub in @("src", "assets")) {
    $destSub = Join-Path $Stage $sub
    if (Test-Path $destSub) {
        Remove-Item -Recurse -Force $destSub
    }
}
foreach ($item in @("src", "assets", "Cargo.toml", "horizon-mod.toml", "icon.png")) {
    $srcItem = Join-Path $ModDir $item
    if (Test-Path $srcItem) {
        Copy-Item -Recurse -Force $srcItem $Stage
    }
}

$StageCargoToml = Join-Path $Stage "Cargo.toml"
$CargoText = [System.IO.File]::ReadAllText($StageCargoToml)
$CargoText = $CargoText.Replace(
    'journeymap-webmap-core = { path = "../crates/journeymap-webmap-core", default-features = false }',
    "journeymap-webmap-core = { path = `"$CoreDirFwd`", default-features = false }"
)
$Utf8NoBom = [System.Text.UTF8Encoding]::new($false)
[System.IO.File]::WriteAllText($StageCargoToml, $CargoText, $Utf8NoBom)

$Tool = Get-Command "cargo-horizon-mod" -ErrorAction SilentlyContinue
if (-not $Tool) {
    throw "cargo-horizon-mod not found in PATH ($CargoBin)."
}

Push-Location $Stage
try {
    Write-Host "==> Building Horizon WASM mod (.hmod)..."
    & cargo-horizon-mod build --wasm
    if ($LASTEXITCODE -ne 0) { throw "cargo-horizon-mod build --wasm failed with exit code $LASTEXITCODE" }
}
finally {
    Pop-Location
}

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

$BuiltHmod = Join-Path $Stage "target\horizon-mod\horizon_atlas.hmod"
if (-not (Test-Path $BuiltHmod)) {
    throw "Built .hmod not found at $BuiltHmod"
}
$DistHmod = Join-Path $DistDir "horizon_atlas.hmod"
Copy-Item -Force $BuiltHmod $DistHmod

$StagedManifest = Join-Path $Stage "horizon-mod.toml"
if (Test-Path $StagedManifest) {
    Copy-Item -Force $StagedManifest (Join-Path $ModDir "horizon-mod.toml")
}

$BuiltBridge = Join-Path $Root "target\release\journeymap-webmap-bridge.exe"
if (-not (Test-Path $BuiltBridge)) {
    throw "Built bridge executable not found at $BuiltBridge"
}
$DistBridge = Join-Path $DistDir "journeymap-webmap-bridge.exe"
Copy-Item -Force $BuiltBridge $DistBridge

Write-Host "==> Verifying .hmod with cargo-horizon-mod check --json..."
$CheckJson = & cargo-horizon-mod check $DistHmod --json
if ($LASTEXITCODE -ne 0) {
    Write-Host $CheckJson
    throw "cargo-horizon-mod check failed with exit code $LASTEXITCODE"
}
$CheckParsed = $CheckJson | ConvertFrom-Json
if (-not $CheckParsed.ok) {
    Write-Host $CheckJson
    throw "cargo-horizon-mod check reported ok=false"
}

Write-Host "OK: $DistHmod"
Write-Host "OK: $DistBridge"
