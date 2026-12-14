# Build portable single-file Windows executable into .\dist-portable\
# Preserves existing .\dist-portable\data\ user data directory across upgrades.
param(
    [string]$OutDir = "dist-portable",
    [switch]$SkipFrontend
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

try {
    if (-not $SkipFrontend) {
        Write-Host "[1/3] Building frontend dist/..." -ForegroundColor Cyan
        if (-not (Test-Path "node_modules")) {
            npm ci
            if ($LASTEXITCODE -ne 0) { npm install }
        }
        npm run build
        if ($LASTEXITCODE -ne 0) { throw "Frontend build failed" }
    }

    Write-Host "[2/3] Building Rust + Tauri v2 release binary..." -ForegroundColor Cyan
    Push-Location "src-tauri"
    try {
        cargo build --release --features custom-protocol
        if ($LASTEXITCODE -ne 0) { throw "Cargo release build failed" }
    } finally {
        Pop-Location
    }

    Write-Host "[3/3] Assembling portable package in $OutDir..." -ForegroundColor Cyan
    $TargetDir = if ([System.IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path $RepoRoot $OutDir }
    New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $TargetDir "data") | Out-Null

    $ExeSrc = Join-Path $RepoRoot "src-tauri\target\release\sdv-mod-manager.exe"
    $ExeDst = Join-Path $TargetDir "SDV-Mod-Manager.exe"
    if (-not (Test-Path $ExeSrc)) {
        throw "Release executable not found at $ExeSrc"
    }
    Copy-Item -Force $ExeSrc $ExeDst
    $Info = Get-Item $ExeDst
    Write-Host ("Portable build ready: {0} ({1:N2} MB)" -f $Info.FullName, ($Info.Length / 1MB)) -ForegroundColor Green
} finally {
    Pop-Location
}
