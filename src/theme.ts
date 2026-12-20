// 主题工具：把主题配置应用到 CSS 变量（主弹窗与设置页共用）

import type { ThemeConfig } from "./api";
import { convertFileSrc } from "@tauri-apps/api/core";

export function hexToRgb(hex: string): string {
  let h = hex.replace("#", "").trim();
  if (h.length === 3) h = h.split("").map((c) => c + c).join("");
  if (h.length !== 6) return "24, 24, 32";
  const n = parseInt(h, 16);
  if (Number.isNaN(n)) return "24, 24, 32";
  return `${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}`;
}

function applyTo(t: ThemeConfig, st: CSSStyleDeclaration, includeDerived = false) {
  st.setProperty("--accent", t.accent);
  st.setProperty("--bg-rgb", hexToRgb(t.bg_color));
  st.setProperty("--text", t.text_color);
  st.setProperty("--opacity", String(t.opacity));
  st.setProperty("--blur", `${t.blur}px`);
  st.setProperty("--radius", `${t.radius}px`);
  st.setProperty("--font-size", `${t.font_size}px`);
  // 背景图：无 → none；有 → url(asset) + 半透明暗色遮罩保证文字可读
  st.setProperty(
    "--bg-image",
    t.bg_image ? `url("${convertFileSrc(t.bg_image)}")` : "none"
  );
  st.setProperty("--bg-tint", t.bg_image ? "rgba(0, 0, 0, 0.42)" : "transparent");
  if (includeDerived) {
    // 派生色一并写在预览面板上，隔离设置页自身的固定深色配色
    st.setProperty("--text-dim", "color-mix(in srgb, var(--text) 58%, transparent)");
    st.setProperty("--border", "color-mix(in srgb, var(--text) 10%, transparent)");
    st.setProperty("--hover", "color-mix(in srgb, var(--text) 7%, transparent)");
    st.setProperty("--hover-strong", "color-mix(in srgb, var(--text) 13%, transparent)");
    st.setProperty("--track", "color-mix(in srgb, var(--text) 16%, transparent)");
  }
}

export function applyThemeVars(t: ThemeConfig) {
  applyTo(t, document.documentElement.style);
  // 设置页里的实时预览面板：用真实主题变量（不受设置页固定配色影响）
  const pv = document.getElementById("preview-panel");
  if (pv) applyTo(t, pv.style, true);
  const el = document.getElementById("custom-css") as HTMLStyleElement | null;
  if (el) el.textContent = t.custom_css;
}
