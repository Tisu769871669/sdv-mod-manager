// 只调用模拟后端，无需启动桌面应用、游戏或浏览器。
import assert from "node:assert/strict";
import { createServer } from "vite";

const server = await createServer({
  configFile: false,
  envDir: false,
  server: { middlewareMode: true, hmr: false },
  optimizeDeps: { noDiscovery: true },
});
try {
  const { mockInvoke: invoke } = await server.ssrLoadModule("/src/lib/mock-backend.ts");
  const set = (data) => invoke("mock_v16_save_guard", data);
  const check = async (reason) => {
    const status = await invoke("get_save_guard_status");
    assert.equal(status.guard_reason, reason);
    assert.equal(status.guard_ready, reason === "ready");
    assert.ok(status.hint_zh);
    assert.equal(status.builtin_suite_key, reason === "not_installed" ? null : "uid:SdvModManager.NpcLook");
    return status.builtin_suite_key;
  };
  await set({ builtin_version: null });
  await check("not_installed");
  await set({ builtin_version: "1.1.0", builtin_enabled: false });
  await check("disabled");
  await set({ builtin_enabled: true });
  await check("version_too_low");
  await set({ builtin_version: "1.2.1", bisect_active: true, not_ready: "dll_missing" });
  await check("bisect_paused");
  await set({ bisect_active: false });
  await check("dll_missing");
  assert.equal((await invoke("install_npc_look_mod")).action, "repaired");
  await check("ready");
  await set({ builtin_enabled: false, not_ready: "dll_missing" });
  assert.equal((await invoke("install_npc_look_mod")).action, "repaired_and_enabled");
  await check("ready");
  for (const reason of ["manifest_missing", "manifest_corrupt", "manifest_unsupported", "manifest_bisect_stale", "manifest_broken"]) {
    await set({ not_ready: reason });
    await check(reason === "manifest_broken" ? "manifest_corrupt" : reason);
    await invoke("sync_save_guard", { force_rescan: true });
    await check("ready");
  }
  await set({ not_ready: "switch_unknown" });
  await check("switch_unknown");
  await set({ not_ready: "switch_off" });
  const suite_key = await check("switch_off");
  const { configs } = await invoke("get_mod_configs", { suite_key });
  const { unique_id, raw_json } = configs[0];
  assert.equal(JSON.parse(raw_json).EnableSaveGuard, false);
  await set({ not_ready: "dll_missing" });
  await invoke("install_npc_look_mod");
  await check("switch_off");
  await invoke("save_mod_config", { unique_id, entries: { EnableSaveGuard: true } });
  await check("ready");
  console.log("模拟后端 12 种保护状态、DLL 修复与设置跳转通过");
} finally {
  await server.close();
}
