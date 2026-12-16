# 编译内置 SMAPI 模组 SdvModManager.NpcLook (Release)，
# 并将 SdvModManager.NpcLook.dll 与 manifest.json 输出到 src-tauri/resources/npc-look/ 供管家打包内嵌。
param(
    [string]$GamePath = "",
    [string]$OutDir = "src-tauri/resources/npc-look"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

try {
    $ProjectPath = "smapi-mod/NpcLook/SdvModManager.NpcLook.csproj"
    $ManifestSrc = "smapi-mod/NpcLook/manifest.json"

    if (-not (Test-Path -LiteralPath $ProjectPath -PathType Leaf)) {
        throw "未找到模组项目文件: $ProjectPath"
    }

    Write-Host "[1/2] 正在编译 SdvModManager.NpcLook (Release, net6.0)..." -ForegroundColor Cyan
    $BuildArgs = @(
        "build",
        $ProjectPath,
        "-c", "Release",
        "-p:EnableModDeploy=false",
        "-p:EnableModZip=false"
    )
    if (-not [string]::IsNullOrWhiteSpace($GamePath)) {
        $BuildArgs += "-p:GamePath=$GamePath"
    }

    & dotnet @BuildArgs
    if ($LASTEXITCODE -ne 0) {
        throw "SdvModManager.NpcLook Release 编译失败 (退出码: $LASTEXITCODE)"
    }

    Write-Host "[2/2] 正在复制产物到 $OutDir ..." -ForegroundColor Cyan
    $TargetDir = if ([System.IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path $RepoRoot $OutDir }
    New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null

    $DllSrc = "smapi-mod/NpcLook/bin/Release/net6.0/SdvModManager.NpcLook.dll"
    if (-not (Test-Path -LiteralPath $DllSrc -PathType Leaf)) {
        throw "未找到编译产物: $DllSrc"
    }

    $DllDst = Join-Path $TargetDir "SdvModManager.NpcLook.dll"
    $ManifestDst = Join-Path $TargetDir "manifest.json"

    Copy-Item -LiteralPath $DllSrc -Destination $DllDst -Force
    Copy-Item -LiteralPath $ManifestSrc -Destination $ManifestDst -Force

    if ((Get-FileHash -LiteralPath $DllSrc).Hash -ne (Get-FileHash -LiteralPath $DllDst).Hash) {
        throw "SdvModManager.NpcLook.dll 复制校验失败"
    }
    if ((Get-FileHash -LiteralPath $ManifestSrc).Hash -ne (Get-FileHash -LiteralPath $ManifestDst).Hash) {
        throw "manifest.json 复制校验失败"
    }

    $DllInfo = Get-Item -LiteralPath $DllDst
    Write-Host ("NpcLook 资源已就绪: {0} ({1:N1} KB), manifest.json" -f $OutDir, ($DllInfo.Length / 1KB)) -ForegroundColor Green
} finally {
    Pop-Location
}
