import { invoke } from "@tauri-apps/api/core";

export const PRIVILEGE_REQUIRED_PREFIX = "PRIVILEGE_REQUIRED:";

export interface StructuredAppError {
  code: string;
  message?: string;
  reasons?: string;
}

export interface IpcInvokeResult<T> {
  ok: true;
  data: T;
}

export interface IpcInvokeError {
  ok: false;
  error: unknown;
  message: string;
  privilegeRequired: boolean;
}

export interface MigrateEditorConfigResult {
  configJson: string;
  migrated: boolean;
  warnings: string[];
}

/**
 * Centralized Type-Safe Tauri IPC command registry.
 * Maps each backend `#[tauri::command]` name to its strongly-typed args and return value.
 */
export interface TauriCommandMap {
  // Settings
  get_all_settings: { args: undefined; result: Record<string, unknown> };
  set_setting: { args: { key: string; value: unknown }; result: void };
  delete_setting: { args: { key: string }; result: void };

  // Sing-box lifecycle
  start_singbox: { args: { profilePath: string }; result: void };
  stop_singbox: { args: undefined; result: void };
  restart_singbox: { args: { profilePath: string }; result: void };
  get_singbox_status: { args: undefined; result: string };

  // Profiles
  read_text_file: { args: { path: string }; result: string };
  write_text_file: { args: { path: string; content: string }; result: void };
  delete_file: { args: { path: string }; result: void };

  // Editor
  get_editor_file_path: { args: undefined; result: string };
  format_editor_config: { args: { content: string }; result: string };
  migrate_editor_config: { args: { content: string }; result: MigrateEditorConfigResult };

  // Tray panel
  tray_panel_hide: { args: undefined; result: void };
  tray_panel_resize: { args: { height: number; mode: "card" | "panel" }; result: void };
  tray_panel_action: { args: { action: Record<string, unknown> }; result: unknown };
}

type CommandsWithoutArgs = {
  [K in keyof TauriCommandMap]: TauriCommandMap[K]["args"] extends undefined ? K : never;
}[keyof TauriCommandMap];

type CommandsWithArgs = Exclude<keyof TauriCommandMap, CommandsWithoutArgs>;

/**
 * Extracts a human-readable error message from an unknown thrown value.
 */
export function formatError(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "object" && err !== null && "message" in err && typeof err.message === "string") {
    return err.message;
  }
  return String(err);
}

/**
 * Returns true if an IPC error indicates that privileged elevation is required.
 * Supports both structured `{ code: "PRIVILEGE_REQUIRED" }` errors and legacy string prefixes.
 */
export function isPrivilegeRequiredError(err: unknown): boolean {
  if (typeof err === "object" && err !== null && "code" in err && err.code === "PRIVILEGE_REQUIRED") {
    return true;
  }
  return formatError(err).startsWith(PRIVILEGE_REQUIRED_PREFIX);
}

/**
 * Strongly-typed wrapper around Tauri's `invoke`, enforcing command names, argument shapes,
 * and return types against `TauriCommandMap`.
 */
export function typedInvoke<K extends CommandsWithoutArgs>(
  command: K
): Promise<TauriCommandMap[K]["result"]>;
export function typedInvoke<K extends CommandsWithArgs>(
  command: K,
  args: TauriCommandMap[K]["args"]
): Promise<TauriCommandMap[K]["result"]>;
export function typedInvoke<K extends keyof TauriCommandMap>(
  command: K,
  args?: TauriCommandMap[K]["args"]
): Promise<TauriCommandMap[K]["result"]> {
  return args === undefined
    ? invoke<TauriCommandMap[K]["result"]>(command)
    : invoke<TauriCommandMap[K]["result"]>(command, args as Record<string, unknown>);
}

/**
 * Invokes a raw Tauri IPC command and returns a discriminated result with normalized error details.
 */
export async function safeInvoke<T>(
  command: string,
  args?: Record<string, unknown>
): Promise<IpcInvokeResult<T> | IpcInvokeError> {
  try {
    const data = await invoke<T>(command, args);
    return { ok: true, data };
  } catch (error: unknown) {
    return {
      ok: false,
      error,
      message: formatError(error),
      privilegeRequired: isPrivilegeRequiredError(error)
    };
  }
}
