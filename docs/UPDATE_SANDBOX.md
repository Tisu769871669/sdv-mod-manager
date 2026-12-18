# 自更新沙盒（只给开发者用）

在不发 GitHub Release 的情况下，把管家自更新完整走一遍：
检查 → 下载 → 校验 SHA-256 → 替换 → 重启 → 回到上一版。

做法：
- 编一个**打开 `update-sandbox` feature 的「旧版」测试包**，让它去问一个本地的假 `releases/latest`；
- 假 Release 里放的是一个正常编出来的「新版」便携包。

> 正式包不会读下面这两个环境变量。
> - `update-sandbox` 默认关闭，`scripts/build-portable.ps1` 只开 `custom-protocol`。`release.yml` 调的就是这个脚本，`ci.yml` 只对它做 `cargo check`，不打包。
> - 没开 feature 时，读环境变量的代码（`src-tauri/src/app_update.rs` 里的 `apply_update_sandbox_env`）和「覆盖当前版本号」的字段根本不会编译进去。

## 两个环境变量（只在 `update-sandbox` 构建里生效）

| 变量 | 作用 |
| :--- | :--- |
| `SDV_MM_UPDATE_API_URL` | 用它代替 `https://api.github.com/repos/Tisu769871669/sdv-mod-manager/releases/latest`。设置了它，下载地址也允许用 `http://127.0.0.1:端口/…` 或 `http://localhost:端口/…`（否则只认 `https://`） |
| `SDV_MM_UPDATE_CURRENT_VERSION` | 把管家自报的当前版本改成这个值，比如 `1.5.99`；前面的 `v` 会去掉 |

两个变量都只在管家启动时读一次。`restart_app` 拉起的新进程会继承同一组环境变量：
- 正式的新版不认它们；
- 回到上一版后重新启动的沙盒旧版又会认它们，所以回退后显示的还是 `1.5.99`。

## 1. 构建「新版」：正常的 1.6.0 便携包

在 Windows 上，于仓库根目录执行：

```powershell
./scripts/build-portable.ps1 -OutDir dist-new
# 得到 dist-new\SDV-Mod-Manager.exe（版本 1.6.0，没有 update-sandbox）
```

算出它的大小和 SHA-256（小写十六进制），后面填进 JSON：

```powershell
(Get-Item dist-new\SDV-Mod-Manager.exe).Length
(Get-FileHash dist-new\SDV-Mod-Manager.exe -Algorithm SHA256).Hash.ToLower()
```

## 2. 构建「旧版」测试包：带 `update-sandbox`

前端 `dist/` 上一步已经编好；如果没有，先运行 `npm run build`。

```powershell
cd src-tauri
cargo build --locked --release --features custom-protocol,update-sandbox
cd ..
$target = (cargo metadata --manifest-path src-tauri/Cargo.toml --no-deps --format-version 1 | ConvertFrom-Json).target_directory
```

**放到一个临时文件夹里**。便携版的数据目录 `data\` 就在 exe 旁边，升级前的备份也会写在那里：

```powershell
$sandbox = "$env:TEMP\sdv-mm-update-sandbox"
New-Item -ItemType Directory -Force -Path $sandbox | Out-Null
Copy-Item "$target\release\sdv-mod-manager.exe" "$sandbox\SDV-Mod-Manager.exe" -Force
```

- **不要**放进正式版目录 `D:\云服务器\SDV-Mod-Manager\`，也不要放进任何你日常在用的管家目录。替换、`.exe.old`、`data\app_update_backup\` 都会写在 exe 所在的文件夹里。
- 测试管家**不要设置游戏目录**；要设的话，指向一个复制出来的 `Mods` 副本。否则进存档保护会往真实 `Mods\SdvModManager.NpcLook\` 里写 `save-guard.json`，启动体检、音乐边播边读也可能改到真实模组。
- 首次启动时引导里的「游戏位置」可以直接跳过。

## 3. 本地假 Release

建一个文件夹（比如 `C:\sdv-fake-release\`），放两样东西：
- 第 1 步编出来的新版 `SDV-Mod-Manager.exe`；
- 一个名叫 `latest` 的 JSON 文件（没有扩展名也可以，管家不看 Content-Type）。

字段和 `app_update.rs` 里 `parse_latest_release` 的读法一致：
- `tag_name` 必填，`v1.6.0` 和 `1.6.0` 都行；
- `assets` 里优先挑名字是 `SDV-Mod-Manager.exe` 的那个；
- `digest` 必须是 `sha256:` 加 64 位小写十六进制，缺了会拒绝下载；
- `size` 要和文件实际字节数一致。

```json
{
  "tag_name": "v1.6.0",
  "name": "v1.6.0",
  "published_at": "2026-12-18T02:00:00Z",
  "html_url": "http://127.0.0.1:8765/",
  "body": "## [1.6.0] - 2026-12-18\n\n沙盒测试用的更新说明。\n\n### Added\n- **管家自更新**：测试一下替换和回退。",
  "assets": [
    {
      "name": "SDV-Mod-Manager.exe",
      "size": 12345678,
      "browser_download_url": "http://127.0.0.1:8765/SDV-Mod-Manager.exe",
      "digest": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    }
  ]
}
```

把 `size` 和 `digest` 换成第 1 步算出来的值。想测「校验失败」时，故意改错 `digest` 里的一位就行。

起本地服务：

```powershell
cd C:\sdv-fake-release
python -m http.server 8765 --bind 127.0.0.1
```

## 4. 启动测试包，走一遍

```powershell
$env:SDV_MM_UPDATE_API_URL = "http://127.0.0.1:8765/latest"
$env:SDV_MM_UPDATE_CURRENT_VERSION = "1.5.99"
& "$env:TEMP\sdv-mm-update-sandbox\SDV-Mod-Manager.exe"
```

1. 「设置 → 关于管家与版本更新」应显示 `v1.5.99`。点「检查管家更新」，应发现 v1.6.0，底部状态条出现胶囊。启动时的自动检查也会在约 3 秒后自己去问一次。
2. 打开更新说明 →「立即更新」：能看到下载进度，下完自动校验 SHA-256。
3. 「替换并重启」：exe 旁边出现 `SDV-Mod-Manager.exe.old`，`data\app_update_backup\` 里有升级前的数据库和设置。管家重启后显示 `v1.6.0`。
4. 「回到上一版（v1.5.99）」：换回沙盒旧版，数据库和 `settings.json` 都还原到升级前。重启后又显示 `v1.5.99`。

测完：关掉 http 服务，删掉 `%TEMP%\sdv-mm-update-sandbox\`，关掉这个 PowerShell 窗口（环境变量随窗口失效）。
