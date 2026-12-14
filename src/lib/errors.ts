import { IpcError } from "./tauri-bridge";
import { ERROR_HINT } from "./labels";

/** 将 IpcError / 任意异常转为友好的中文提示。 */
export function errorMessage(err: unknown): string {
  if (err instanceof IpcError) {
    const hint = ERROR_HINT[err.code];
    if (err.message && err.message !== err.code) return err.message;
    return hint ?? err.message;
  }
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  return "未知错误";
}

export function errorCode(err: unknown): string | null {
  return err instanceof IpcError ? err.code : null;
}

export function errorHint(err: unknown): string | null {
  const code = errorCode(err);
  if (!code) return null;
  const hint = ERROR_HINT[code];
  if (!hint) return null;
  return err instanceof IpcError && err.message === hint ? null : hint;
}
