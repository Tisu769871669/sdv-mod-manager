# 无需游戏本体或 SMAPI，在托管 Runner 和本机均可检查内嵌产物。
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $workflow = Get-Content -LiteralPath '.github/workflows/release.yml' -Encoding UTF8 -Raw
    $publish = ($workflow -split '(?m)^  release:\s*$', 2)[1]
    $condition = "    if: github.event_name == 'push' && github.ref_type == 'tag' && startsWith(github.ref_name, 'v') && !github.event.deleted"
    if (-not $publish -or ($publish -split '\r?\n') -cnotcontains $condition) {
        throw '正式发版必须限定为推送版本标签，手动试跑及删除标签不得发布。'
    }
    $source = 'smapi-mod/NpcLook'
    $bundle = 'src-tauri/resources/npc-look'
    $manifest = Get-Content -LiteralPath "$bundle/manifest.json" -Raw -Encoding UTF8 | ConvertFrom-Json
    $project = [xml](Get-Content -LiteralPath "$source/SdvModManager.NpcLook.csproj" -Raw -Encoding UTF8)
    $assembly = [Reflection.AssemblyName]::GetAssemblyName((Resolve-Path -LiteralPath "$bundle/SdvModManager.NpcLook.dll").Path)
    $version = $assembly.Version.ToString(3)
    if ($assembly.Name -cne 'SdvModManager.NpcLook' -or
        $manifest.EntryDll -cne "$($assembly.Name).dll" -or
        $manifest.Version -cne $version -or
        $project.Project.PropertyGroup.Version -cne $version -or
        (Get-FileHash -LiteralPath "$source/manifest.json").Hash -ne (Get-FileHash -LiteralPath "$bundle/manifest.json").Hash) {
        throw '内置模组项目、清单和打包 DLL 不一致，请先运行 scripts/build-npclook.ps1。'
    }
    Write-Host "发版条件和内置模组 v$version 校验通过"
} finally {
    Pop-Location
}
