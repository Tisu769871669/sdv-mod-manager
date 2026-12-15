// 全局浮层开关（命令面板 / 快捷键速查 / 首次引导），任何组件都能打开。
import { useSyncExternalStore } from "react";

export interface UiState {
  palette: boolean;
  hotkeys: boolean;
  onboarding: boolean;
}

let state: UiState = { palette: false, hotkeys: false, onboarding: false };
const subs = new Set<() => void>();

export function setUi(patch: Partial<UiState>) {
  state = { ...state, ...patch };
  subs.forEach((f) => f());
}

export function useUi(): UiState {
  return useSyncExternalStore(
    (cb) => {
      subs.add(cb);
      return () => subs.delete(cb);
    },
    () => state,
  );
}
