// 与 Rust 后端通信的封装 + 共享类型

import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type EntryKind = "text" | "image" | "files";

export interface Entry {
  id: number;
  ts: number;
  kind: EntryKind;
  text?: string | null;
  preview?: string | null;
  image_path?: string | null;
  thumb_path?: string | null;
  file_paths?: string[] | null;
  pinned: boolean;
}

export interface ThemeConfig {
  accent: string;
  bg_color: string;
  text_color: string;
  opacity: number;
  blur: number;
  radius: number;
  font_size: number;
  custom_css: string;
  bg_image: string | null;
}

export interface Shortcuts {
  paste: string;
  copy: string;
  pin: string;
  delete: string;
}

export interface AppConfig {
  hotkey: string;
  max_history: number;
  ignore_apps: string[];
  autostart: boolean;
  theme: ThemeConfig;
  shortcuts: Shortcuts;
}

// ---------------- 命令 ----------------

export const getBootstrap = () => invoke<[Entry[], AppConfig]>("get_bootstrap");
export const hideWindow = () => invoke("hide_window");
export const showSettings = () => invoke("show_settings");
export const pasteEntry = (id: number) => invoke("paste_entry", { id });
export const copyEntry = (id: number) => invoke("copy_entry", { id });
export const togglePin = (id: number) => invoke("toggle_pin", { id });
export const deleteEntry = (id: number) => invoke("delete_entry", { id });
export const clearHistory = () => invoke("clear_history");
export const saveConfig = (config: AppConfig) => invoke("save_config", { config });
export const ignoreCurrentApp = () => invoke<string>("ignore_current_app");
export const openDataDir = () => invoke("open_data_dir");
export const pickBackground = (path: string) =>
  invoke<string>("pick_background", { path });
export const clearBackground = () => invoke("clear_background");

// ---------------- 事件 ----------------

export const onHistoryUpdated = (cb: (entries: Entry[]) => void): Promise<UnlistenFn> =>
  listen<Entry[]>("history-updated", (e) => cb(e.payload));

export const onConfigUpdated = (cb: (config: AppConfig) => void): Promise<UnlistenFn> =>
  listen<AppConfig>("config-updated", (e) => cb(e.payload));

export { convertFileSrc };
