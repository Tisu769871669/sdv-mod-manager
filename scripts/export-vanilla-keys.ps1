# 从《星露谷物语》官方 Content/Data/*.xnb 只读导出 V1.5 F1 所需的 26 张持久化数据表原版键清单，
# 输出为按表分行的有序 UTF-8 JSON（src-tauri/resources/vanilla_keys.json），编译期通过 include_str! 打进 exe。
param(
    [string]$GamePath = "",
    [string]$OutFile = "src-tauri/resources/vanilla_keys.json"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

function Resolve-StardewGamePath([string]$ExplicitPath) {
    if (-not [string]::IsNullOrWhiteSpace($ExplicitPath)) {
        if (Test-Path -LiteralPath (Join-Path $ExplicitPath "Content\Data\Objects.xnb") -PathType Leaf) {
            return (Resolve-Path -LiteralPath $ExplicitPath).Path
        }
        throw "指定的 GamePath 下未找到 Content\Data\Objects.xnb: $ExplicitPath"
    }

    if (-not [string]::IsNullOrWhiteSpace($env:SDV_REAL_GAME_DIR)) {
        if (Test-Path -LiteralPath (Join-Path $env:SDV_REAL_GAME_DIR "Content\Data\Objects.xnb") -PathType Leaf) {
            return (Resolve-Path -LiteralPath $env:SDV_REAL_GAME_DIR).Path
        }
    }

    $Candidates = New-Object System.Collections.Generic.List[string]
    $RegPath = "HKCU:\Software\Valve\Steam"
    if (Test-Path $RegPath) {
        $SteamRoot = (Get-ItemProperty -Path $RegPath -Name "SteamPath" -ErrorAction SilentlyContinue).SteamPath
        if (-not [string]::IsNullOrWhiteSpace($SteamRoot)) {
            $Candidates.Add($SteamRoot)
        }
    }
    $Candidates.Add("D:\Steam")
    $Candidates.Add("C:\Program Files (x86)\Steam")
    $Candidates.Add("E:\SteamLibrary")
    $Candidates.Add("D:\SteamLibrary")

    $ExpandedRoots = New-Object System.Collections.Generic.List[string]
    foreach ($Root in $Candidates) {
        if (-not [string]::IsNullOrWhiteSpace($Root) -and (Test-Path -LiteralPath $Root)) {
            $ExpandedRoots.Add($Root)
            $Vdf = [System.IO.Path]::Combine($Root, "steamapps", "libraryfolders.vdf")
            if (Test-Path -LiteralPath $Vdf -PathType Leaf) {
                $Raw = Get-Content -LiteralPath $Vdf -Raw -Encoding UTF8
                foreach ($Match in [regex]::Matches($Raw, '"(?:path|\d+)"\s+"([^"]+)"')) {
                    $ExpandedRoots.Add(($Match.Groups[1].Value -replace '\\\\', '\'))
                }
            }
        }
    }

    foreach ($Root in $ExpandedRoots) {
        if (-not (Test-Path -LiteralPath $Root)) {
            continue
        }
        $GameDir = [System.IO.Path]::Combine($Root, "steamapps", "common", "Stardew Valley")
        if (Test-Path -LiteralPath ([System.IO.Path]::Combine($GameDir, "Content", "Data", "Objects.xnb")) -PathType Leaf) {
            return (Resolve-Path -LiteralPath $GameDir).Path
        }
    }
    throw "未能自动探测星露谷游戏目录，请通过 -GamePath 参数显式传入，例如：`n  powershell -ExecutionPolicy Bypass -File scripts/export-vanilla-keys.ps1 -GamePath 'D:\Steam\steamapps\common\Stardew Valley'"
}

$ResolvedGamePath = Resolve-StardewGamePath $GamePath
$TargetFile = if ([System.IO.Path]::IsPathRooted($OutFile)) { $OutFile } else { Join-Path $RepoRoot $OutFile }
$TargetDir = Split-Path -Parent $TargetFile
New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null

# 在系统临时目录构建一次性无窗口读取工具，结束后彻底清理临时目录，绝不污染工作区与游戏目录
$TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("sdv-export-vanilla-keys-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TempDir | Out-Null

try {
    $Csproj = @"
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <OutputType>Exe</OutputType>
    <TargetFramework>net6.0</TargetFramework>
    <ImplicitUsings>enable</ImplicitUsings>
    <Nullable>enable</Nullable>
    <RollForward>LatestMajor</RollForward>
    <CheckEolTargetFramework>false</CheckEolTargetFramework>
  </PropertyGroup>
  <ItemGroup>
    <Reference Include="Stardew Valley">
      <HintPath>$ResolvedGamePath\Stardew Valley.dll</HintPath>
      <Private>false</Private>
    </Reference>
    <Reference Include="StardewValley.GameData">
      <HintPath>$ResolvedGamePath\StardewValley.GameData.dll</HintPath>
      <Private>false</Private>
    </Reference>
    <Reference Include="MonoGame.Framework">
      <HintPath>$ResolvedGamePath\MonoGame.Framework.dll</HintPath>
      <Private>false</Private>
    </Reference>
    <Reference Include="xTile">
      <HintPath>$ResolvedGamePath\xTile.dll</HintPath>
      <Private>false</Private>
    </Reference>
  </ItemGroup>
</Project>
"@

    $ProgramCs = @'
using System.Collections;
using System.Diagnostics;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;
using Microsoft.Xna.Framework.Content;

// 空服务容器：仅只读反序列化 Data/*.xnb 数据字典与列表，无需初始化显卡窗口设备
sealed class EmptyServices : IServiceProvider
{
    public object? GetService(Type serviceType) => null;
}

static class Program
{
    // V1.5 F1 采纳的全部 26 张原版存档关联数据表（核心 15 表 + 1.6 扩展 11 表）
    private static readonly string[] Tables = new[]
    {
        "Data/Objects",
        "Data/BigCraftables",
        "Data/Weapons",
        "Data/Tools",
        "Data/Boots",
        "Data/Hats",
        "Data/Shirts",
        "Data/Pants",
        "Data/Furniture",
        "Data/Crops",
        "Data/FruitTrees",
        "Data/Buildings",
        "Data/Locations",
        "Data/Characters",
        "Data/AdditionalFarms",
        "Data/Trinkets",
        "Data/Mannequins",
        "Data/Fences",
        "Data/FloorsAndPaths",
        "Data/AdditionalWallpaperFlooring",
        "Data/WildTrees",
        "Data/GiantCrops",
        "Data/FarmAnimals",
        "Data/Pets",
        "Data/Machines",
        "Data/FishPondData",
    };

    public static int Main(string[] args)
    {
        if (args.Length < 2)
        {
            Console.Error.WriteLine("用法: ExportVanillaKeys <GamePath> <OutJsonPath>");
            return 1;
        }

        string gameDir = Path.GetFullPath(args[0]);
        string outPath = Path.GetFullPath(args[1]);
        string contentDir = Path.Combine(gameDir, "Content");

        // 只读按需从游戏根目录加载非系统托管程序集
        AppDomain.CurrentDomain.AssemblyResolve += (_, ev) =>
        {
            string shortName = new AssemblyName(ev.Name).Name ?? "";
            if (string.IsNullOrEmpty(shortName) || shortName.StartsWith("System.", StringComparison.OrdinalIgnoreCase))
            {
                return null;
            }
            string candidate = Path.Combine(gameDir, shortName + ".dll");
            return File.Exists(candidate) ? Assembly.LoadFrom(candidate) : null;
        };

        return RunExport(gameDir, contentDir, outPath);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static int RunExport(string gameDir, string contentDir, string outPath)
    {
        using var cm = new ContentManager(new EmptyServices(), contentDir);
        var result = new SortedDictionary<string, List<string>>(StringComparer.Ordinal);
        int totalKeys = 0;

        foreach (string table in Tables)
        {
            object asset = cm.Load<object>(table);
            var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var keys = new List<string>();

            if (asset is IDictionary dict)
            {
                foreach (DictionaryEntry entry in dict)
                {
                    string k = Convert.ToString(entry.Key)?.Trim() ?? "";
                    if (k.Length > 0 && seen.Add(k))
                    {
                        keys.Add(k);
                    }
                }
            }
            else if (asset is IEnumerable list && asset is not string)
            {
                foreach (object? item in list)
                {
                    if (item is null) continue;
                    var type = item.GetType();
                    var prop = type.GetProperty("Id", BindingFlags.Public | BindingFlags.Instance)
                        ?? type.GetProperty("ID", BindingFlags.Public | BindingFlags.Instance);
                    var fld = type.GetField("Id", BindingFlags.Public | BindingFlags.Instance)
                        ?? type.GetField("ID", BindingFlags.Public | BindingFlags.Instance);
                    object? rawVal = prop is not null ? prop.GetValue(item) : fld?.GetValue(item);
                    string k = Convert.ToString(rawVal)?.Trim() ?? "";
                    if (k.Length > 0 && seen.Add(k))
                    {
                        keys.Add(k);
                    }
                }
            }
            else
            {
                throw new InvalidOperationException($"无法从数据表 {table} 提取键集合（实际类型: {asset.GetType().FullName}）");
            }

            keys.Sort(StringComparer.OrdinalIgnoreCase);
            result[table] = keys;
            totalKeys += keys.Count;
        }

        var jsonOpts = new JsonSerializerOptions
        {
            Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
            WriteIndented = false,
        };

        // 按「每张表一行」写出紧凑 UTF-8（无 BOM）JSON：既保持 ~21.5 KiB 极小体积，又方便游戏大版本更新时逐表 git diff
        var sb = new StringBuilder();
        sb.Append("{\n");
        int idx = 0;
        foreach (var kv in result)
        {
            idx++;
            sb.Append("  ");
            sb.Append(JsonSerializer.Serialize(kv.Key, jsonOpts));
            sb.Append(": ");
            sb.Append(JsonSerializer.Serialize(kv.Value, jsonOpts));
            if (idx < result.Count) sb.Append(',');
            sb.Append('\n');
        }
        sb.Append("}\n");

        File.WriteAllText(outPath, sb.ToString(), new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));

        string gameVer = FileVersionInfo.GetVersionInfo(Path.Combine(gameDir, "Stardew Valley.dll")).ProductVersion ?? "unknown";
        Console.WriteLine($"已从游戏版本 [{gameVer}] 只读导出 {result.Count} 张表、共 {totalKeys} 个原版键 -> {outPath}");
        return 0;
    }
}
'@

    $ProjFile = Join-Path $TempDir "ExportVanillaKeys.csproj"
    $ProgFile = Join-Path $TempDir "Program.cs"
    [System.IO.File]::WriteAllText($ProjFile, $Csproj, [System.Text.UTF8Encoding]::new($false))
    [System.IO.File]::WriteAllText($ProgFile, $ProgramCs, [System.Text.UTF8Encoding]::new($false))

    Write-Host "[1/2] 正在编译并运行无头 XNB 原版键导出器（只读访问 $ResolvedGamePath\Content）..." -ForegroundColor Cyan
    $PrevPath = $env:PATH
    try {
        $env:PATH = "$ResolvedGamePath;$PrevPath"
        & dotnet run --project $ProjFile -c Release -- $ResolvedGamePath $TargetFile
        if ($LASTEXITCODE -ne 0) {
            throw "原版键清单导出失败（退出码: $LASTEXITCODE）"
        }
    } finally {
        $env:PATH = $PrevPath
    }

    $FileInfo = Get-Item -LiteralPath $TargetFile
    Write-Host ("[2/2] 导出完成: {0} ({1:N1} KiB)" -f $OutFile, ($FileInfo.Length / 1KB)) -ForegroundColor Green
} finally {
    if (Test-Path -LiteralPath $TempDir) {
        Remove-Item -LiteralPath $TempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
