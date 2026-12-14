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
            if ($LASTEXITCODE -ne 0) { throw "Locked frontend dependency installation failed" }
        }
        npm run build
        if ($LASTEXITCODE -ne 0) { throw "Frontend build failed" }
    }

    if (-not (Test-Path -LiteralPath "dist/index.html" -PathType Leaf)) {
        throw "Missing dist/index.html. Run the frontend build first."
    }

    Write-Host "[2/3] Building Rust + Tauri v2 release binary..." -ForegroundColor Cyan
    Push-Location "src-tauri"
    try {
        cargo build --locked --release --features custom-protocol
        if ($LASTEXITCODE -ne 0) { throw "Cargo release build failed" }
    } finally {
        Pop-Location
    }

    Write-Host "[3/3] Assembling portable package in $OutDir..." -ForegroundColor Cyan
    $TargetDir = if ([System.IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path $RepoRoot $OutDir }
    New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $TargetDir "data") | Out-Null

    $Metadata = cargo metadata --manifest-path src-tauri/Cargo.toml --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw "Cannot locate Cargo target directory" }
    $ExeSrc = Join-Path $Metadata.target_directory "release\sdv-mod-manager.exe"
    $ExeDst = Join-Path $TargetDir "SDV-Mod-Manager.exe"
    if (-not (Test-Path $ExeSrc)) {
        throw "Release executable not found at $ExeSrc"
    }
    Copy-Item -LiteralPath $ExeSrc -Destination $ExeDst -Force
    if ((Get-FileHash -LiteralPath $ExeSrc).Hash -ne (Get-FileHash -LiteralPath $ExeDst).Hash) {
        throw "Portable executable verification failed"
    }
    $Info = Get-Item $ExeDst
    Write-Host ("Portable build ready: {0} ({1:N2} MB)" -f $Info.FullName, ($Info.Length / 1MB)) -ForegroundColor Green
} finally {
    Pop-Location
}
