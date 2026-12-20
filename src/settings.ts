// 设置页逻辑：快捷键捕获、主题实时预览、隐私名单、数据管理

import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AppConfig,
  getBootstrap,
  saveConfig,
  clearHistory,
  ignoreCurrentApp,
  openDataDir,
  onConfigUpdated,
  pickBackground,
  clearBackground,
} from "./api";
import { applyThemeVars } from "./theme";
import { eventToCombo, MODIFIER_KEYS } from "./keyutil";
import "./styles.css";

let config: AppConfig;

const $ = <T extends HTMLElement = HTMLElement>(sel: string) =>
  document.getElementById(sel.replace(/^#/, "")) as T;

function toast(msg: string, ok = true) {
  const t = $("#toast");
  t.textContent = msg;
  t.className = "toast show " + (ok ? "ok" : "err");
  window.clearTimeout((t as unknown as { _t?: number })._t);
  (t as unknown as { _t?: number })._t = window.setTimeout(
    () => (t.className = "toast"),
    2200
  );
}

// ---------------- 保存 ----------------

let saveTimer: number | undefined;
/** 防抖保存（滑杆/取色器高频触发） */
function commit() {
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(async () => {
    try {
      await saveConfig(config);
      toast("已保存");
    } catch (e) {
      toast(`保存失败：${e}`, false);
    }
  }, 350);
}

/** 立即保存（快捷键等），失败则回滚到后端状态 */
async function saveNow(): Promise<boolean> {
  try {
    await saveConfig(config);
    return true;
  } catch (e) {
    toast(`保存失败：${e}`, false);
    const [, cfg] = await getBootstrap();
    config = cfg;
    syncControlsFromConfig();
    return false;
  }
}

// ---------------- 主题 ----------------

const SWATCHES = ["#7c6cff", "#3b82f6", "#10b981", "#f59e0b", "#ec4899", "#ef4444", "#06b6d4", "#84cc16"];

const THEMES = [
  { name: "紫罗兰", accent: "#7c6cff", bg: "#181820", text: "#eceaf6" },
  { name: "深海蓝", accent: "#3b82f6", bg: "#0f1720", text: "#e2e8f0" },
  { name: "薄荷绿", accent: "#10b981", bg: "#0d1b16", text: "#d9f2e6" },
  { name: "暖橙", accent: "#f59e0b", bg: "#1c1510", text: "#f5e8d8" },
  { name: "樱花粉", accent: "#ec4899", bg: "#1d1218", text: "#f7dcea" },
  { name: "浅色", accent: "#2563eb", bg: "#f5f5f7", text: "#1f2328" },
];

function applyThemeLocal() {
  applyThemeVars(config.theme);
  markActive();
}

function markActive() {
  document.querySelectorAll<HTMLElement>(".swatch").forEach((s) => {
    s.classList.toggle("active", s.dataset.color === config.theme.accent);
  });
  document.querySelectorAll<HTMLElement>(".preset").forEach((p) => {
    const t = THEMES[Number(p.dataset.i)];
    p.classList.toggle(
      "active",
      t && t.accent === config.theme.accent && t.bg === config.theme.bg_color
    );
  });
}

function syncControlsFromConfig() {
  ($("#hotkey") as HTMLInputElement).value = config.hotkey;
  ($("#sc-paste") as HTMLInputElement).value = config.shortcuts.paste;
  ($("#sc-copy") as HTMLInputElement).value = config.shortcuts.copy;
  ($("#sc-pin") as HTMLInputElement).value = config.shortcuts.pin;
  ($("#sc-delete") as HTMLInputElement).value = config.shortcuts.delete;
  ($("#max-history") as HTMLInputElement).value = String(config.max_history);
  ($("#autostart") as HTMLInputElement).checked = config.autostart;
  ($("#ignore-apps") as HTMLTextAreaElement).value = config.ignore_apps.join("\n");
  ($("#accent") as HTMLInputElement).value = config.theme.accent;
  ($("#bg-color") as HTMLInputElement).value = config.theme.bg_color;
  ($("#text-color") as HTMLInputElement).value = config.theme.text_color;
  ($("#opacity") as HTMLInputElement).value = String(config.theme.opacity);
  ($("#opacity-val") as HTMLElement).textContent = `${Math.round(config.theme.opacity * 100)}%`;
  ($("#blur") as HTMLInputElement).value = String(config.theme.blur);
  ($("#blur-val") as HTMLElement).textContent = `${config.theme.blur}px`;
  ($("#radius") as HTMLInputElement).value = String(config.theme.radius);
  ($("#radius-val") as HTMLElement).textContent = `${config.theme.radius}px`;
  ($("#font") as HTMLInputElement).value = String(config.theme.font_size);
  ($("#font-val") as HTMLElement).textContent = `${config.theme.font_size}px`;
  ($("#custom-css-editor") as HTMLTextAreaElement).value = config.theme.custom_css;
  applyThemeLocal();
}

// ---------------- 快捷键捕获 ----------------

/** 把输入框变成"按下即捕获"的快捷键输入 */
function bindCapture(
  inputId: string,
  get: () => string,
  set: (v: string) => void,
  requireModifier: boolean
) {
  const input = $(inputId) as HTMLInputElement;
  input.value = get();
  input.addEventListener("keydown", (ev) => {
    ev.preventDefault();
    if (ev.key === "Escape") {
      input.blur();
      return;
    }
    if (MODIFIER_KEYS.includes(ev.key)) return; // 仅修饰键，等待完整组合
    const hasMod = ev.ctrlKey || ev.altKey || ev.shiftKey || ev.metaKey;
    if (requireModifier && !hasMod) return;
    const combo = eventToCombo(ev);
    if (!combo) return;
    input.value = combo;
    set(combo);
    saveNow();
  });
  input.addEventListener("blur", () => {
    input.value = get();
  });
}

// ---------------- 初始化 ----------------

async function init() {
  // 启动瞬间后端状态可能未就绪（setup 竞态），带重试
  let cfg: AppConfig | null = null;
  for (let i = 0; i < 6 && !cfg; i++) {
    try {
      cfg = (await getBootstrap())[1];
    } catch {
      await new Promise((r) => setTimeout(r, 400));
    }
  }
  if (!cfg) {
    console.error("初始化失败：后端状态未就绪");
    return;
  }
  config = cfg;
  syncControlsFromConfig();

  // ---- 主题预设 ----
  const $presets = $("#theme-presets");
  $presets.innerHTML = THEMES.map(
    (t, i) => `<button class="preset" data-i="${i}" title="${t.name}"></button>`
  ).join("");
  // 用 JS 直接写 style，避免发布版 CSP 拦截内联 style 属性
  $presets.querySelectorAll<HTMLElement>(".preset").forEach((el) => {
    const t = THEMES[Number(el.dataset.i)];
    el.style.background = `linear-gradient(135deg, ${t.accent}, ${t.bg})`;
  });
  $presets.addEventListener("click", (ev) => {
    const p = (ev.target as HTMLElement).closest(".preset") as HTMLElement | null;
    if (!p) return;
    const t = THEMES[Number(p.dataset.i)];
    if (!t) return;
    config.theme.accent = t.accent;
    config.theme.bg_color = t.bg;
    config.theme.text_color = t.text;
    syncControlsFromConfig();
    commit();
    toast(`已应用「${t.name}」主题`);
  });

  // ---- 主题色预设（色块）----
  const $swatches = $("#swatches");
  $swatches.innerHTML = SWATCHES.map(
    (c) => `<button class="swatch" data-color="${c}" title="${c}"></button>`
  ).join("");
  // 用 JS 直接写 style，避免发布版 CSP 拦截内联 style 属性
  $swatches.querySelectorAll<HTMLElement>(".swatch").forEach((el) => {
    el.style.backgroundColor = el.dataset.color || "#888";
  });
  $swatches.addEventListener("click", (ev) => {
    const s = (ev.target as HTMLElement).closest(".swatch") as HTMLElement | null;
    if (!s || !s.dataset.color) return;
    config.theme.accent = s.dataset.color;
    ($("#accent") as HTMLInputElement).value = s.dataset.color;
    applyThemeLocal();
    commit();
  });

  // ---- 全局呼出快捷键（需修饰键）----
  bindCapture("hotkey", () => config.hotkey, (v) => (config.hotkey = v), true);

  // ---- 弹窗内操作快捷键（可单键）----
  bindCapture("sc-paste", () => config.shortcuts.paste, (v) => (config.shortcuts.paste = v), false);
  bindCapture("sc-copy", () => config.shortcuts.copy, (v) => (config.shortcuts.copy = v), false);
  bindCapture("sc-pin", () => config.shortcuts.pin, (v) => (config.shortcuts.pin = v), false);
  bindCapture("sc-delete", () => config.shortcuts.delete, (v) => (config.shortcuts.delete = v), false);

  // ---- 历史上限 ----
  const $max = $("#max-history") as HTMLInputElement;
  $max.addEventListener("change", () => {
    const v = Math.min(1000, Math.max(20, Number($max.value) || 200));
    $max.value = String(v);
    config.max_history = v;
    commit();
  });

  // ---- 开机自启 ----
  const $auto = $("#autostart") as HTMLInputElement;
  $auto.addEventListener("change", async () => {
    config.autostart = $auto.checked;
    if (await saveNow()) {
      toast($auto.checked ? "已开启开机自启" : "已关闭开机自启");
    }
  });

  // ---- 忽略名单 ----
  const $ignore = $("#ignore-apps") as HTMLTextAreaElement;
  $ignore.addEventListener("change", () => {
    config.ignore_apps = $ignore.value
      .split("\n")
      .map((s) => s.trim())
      .filter(Boolean);
    commit();
  });
  $("#add-ignore").addEventListener("click", async () => {
    try {
      const exe = await ignoreCurrentApp();
      const lines = $ignore.value
        .split("\n")
        .map((s) => s.trim())
        .filter(Boolean);
      if (!lines.includes(exe)) lines.push(exe);
      $ignore.value = lines.join("\n");
      config.ignore_apps = lines;
      commit();
      toast(`已忽略 ${exe}`);
    } catch (e) {
      toast(String(e), false);
    }
  });

  // ---- 颜色选择器 ----
  const $accent = $("#accent") as HTMLInputElement;
  $accent.addEventListener("input", () => {
    config.theme.accent = $accent.value;
    applyThemeLocal();
    commit();
  });
  const $bg = $("#bg-color") as HTMLInputElement;
  $bg.addEventListener("input", () => {
    config.theme.bg_color = $bg.value;
    applyThemeLocal();
    commit();
  });
  const $text = $("#text-color") as HTMLInputElement;
  $text.addEventListener("input", () => {
    config.theme.text_color = $text.value;
    applyThemeLocal();
    commit();
  });

  // ---- 背景图片 ----
  $("#pick-bg").addEventListener("click", async () => {
    const path = await open({
      multiple: false,
      filters: [{ name: "图片", extensions: ["png", "jpg", "jpeg", "webp", "gif", "bmp"] }],
    });
    if (typeof path !== "string") return;
    try {
      await pickBackground(path);
      toast("已设置背景图");
    } catch (e) {
      toast(String(e), false);
    }
  });
  $("#clear-bg").addEventListener("click", async () => {
    try {
      await clearBackground();
      toast("已清除背景图");
    } catch (e) {
      toast(String(e), false);
    }
  });

  // ---- 滑杆 ----
  const bindSlider = (id: string, valId: string, fmt: (v: number) => string) => {
    const el = $(id) as HTMLInputElement;
    const val = $(valId);
    el.addEventListener("input", () => {
      val.textContent = fmt(Number(el.value));
    });
    el.addEventListener("change", () => {
      const v = Number(el.value);
      if (id === "opacity") config.theme.opacity = v;
      if (id === "blur") config.theme.blur = v;
      if (id === "radius") config.theme.radius = v;
      if (id === "font") config.theme.font_size = v;
      applyThemeLocal();
      commit();
    });
  };
  bindSlider("opacity", "opacity-val", (v) => `${Math.round(v * 100)}%`);
  bindSlider("blur", "blur-val", (v) => `${v}px`);
  bindSlider("radius", "radius-val", (v) => `${v}px`);
  bindSlider("font", "font-val", (v) => `${v}px`);

  // ---- 自定义 CSS ----
  const $cssEditor = $("#custom-css-editor") as HTMLTextAreaElement;
  $("#apply-css").addEventListener("click", () => {
    config.theme.custom_css = $cssEditor.value;
    applyThemeLocal();
    commit();
    toast("已应用自定义 CSS");
  });
  $("#reset-theme").addEventListener("click", () => {
    config.theme = {
      accent: "#7c6cff",
      bg_color: "#181820",
      text_color: "#eceaf6",
      opacity: 0.84,
      blur: 22,
      radius: 14,
      font_size: 13,
      custom_css: "",
      bg_image: null,
    };
    syncControlsFromConfig();
    commit();
    toast("已恢复默认外观");
  });

  // ---- 数据 ----
  $("#open-data").addEventListener("click", () => {
    openDataDir();
  });
  $("#clear-history").addEventListener("click", async () => {
    if (window.confirm("确定清空全部剪切板历史？此操作不可恢复。")) {
      await clearHistory();
      toast("已清空历史");
    }
  });

  // 托盘菜单等外部改动 → 同步回界面（不整体重刷，避免打断用户正在编辑的输入）
  onConfigUpdated((c) => {
    config = c;
    applyThemeLocal();
    ($("#autostart") as HTMLInputElement).checked = c.autostart;
  });

  // Esc 关闭设置窗口（输入框内不拦截）
  window.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape") {
      const tag = document.activeElement?.tagName;
      if (tag !== "INPUT" && tag !== "TEXTAREA") {
        getCurrentWindow().hide();
      }
    }
  });
}

init();
