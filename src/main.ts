// 主弹窗逻辑：渲染列表、搜索、键盘/滚轮导航、粘贴/复制/置顶/删除

import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Entry,
  AppConfig,
  getBootstrap,
  hideWindow,
  pasteEntry,
  copyEntry,
  togglePin,
  deleteEntry,
  onHistoryUpdated,
  onConfigUpdated,
  convertFileSrc,
} from "./api";
import { ICONS } from "./icons";
import { applyThemeVars } from "./theme";
import { eventToCombo } from "./keyutil";
import "./styles.css";

const $search = document.getElementById("search") as HTMLInputElement;
const $list = document.getElementById("list") as HTMLDivElement;
const $empty = document.getElementById("empty") as HTMLDivElement;
const $footer = document.getElementById("footer") as HTMLDivElement;

let entries: Entry[] = [];
let config: AppConfig | null = null;
let selected = 0;
let query = "";

// ---------------- 工具 ----------------

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function fmtTime(ts: number): string {
  const d = new Date(ts);
  const diff = Date.now() - ts;
  if (diff < 60_000) return "刚刚";
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)} 分钟前`;
  const pad = (n: number) => String(n).padStart(2, "0");
  const hm = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  const today = new Date().toDateString() === d.toDateString();
  if (today) return `今天 ${hm}`;
  const yest = new Date(Date.now() - 86_400_000).toDateString() === d.toDateString();
  if (yest) return `昨天 ${hm}`;
  return `${d.getMonth() + 1}-${d.getDate()} ${hm}`;
}

function filtered(): Entry[] {
  if (!query) return entries;
  const q = query.toLowerCase();
  return entries.filter((e) => {
    if (e.preview && e.preview.toLowerCase().includes(q)) return true;
    if (e.file_paths && e.file_paths.some((p) => p.toLowerCase().includes(q))) return true;
    return false;
  });
}

// ---------------- 渲染 ----------------

function thumbHtml(e: Entry): string {
  if (e.kind === "image" && e.thumb_path) {
    return `<img loading="lazy" src="${convertFileSrc(e.thumb_path)}" alt="" />`;
  }
  return ICONS[e.kind];
}

function entryHtml(e: Entry, i: number): string {
  const cls = ["entry"];
  if (i === selected) cls.push("selected");
  if (e.pinned) cls.push("pinned");
  return `
  <div class="${cls.join(" ")}" data-id="${e.id}">
    <div class="thumb">${thumbHtml(e)}</div>
    <div class="body">
      <div class="preview">${escapeHtml(e.preview ?? "")}</div>
      <div class="meta">${fmtTime(e.ts)}</div>
    </div>
    <div class="actions">
      <button class="${e.pinned ? "pin-on" : ""}" data-action="pin" title="置顶/取消置顶">${ICONS.pin}</button>
      <button data-action="copy" title="仅复制（不粘贴）">${ICONS.copy}</button>
      <button data-action="del" title="删除">${ICONS.trash}</button>
    </div>
  </div>`;
}

function render() {
  const items = filtered();
  if (items.length > 0 && selected >= items.length) {
    selected = items.length - 1;
  }
  if (items.length === 0) {
    $list.hidden = true;
    $empty.hidden = false;
    if (entries.length === 0) {
      $empty.innerHTML = `
        <div class="empty-icon">${ICONS.empty}</div>
        <div>还没有复制记录</div>
        <div class="empty-sub">复制任意文字 / 图片 / 文件后，按</div>
        <div><kbd>${escapeHtml(config?.hotkey ?? "Ctrl+Shift+V")}</kbd></div>`;
    } else {
      $empty.innerHTML = `<div>没有匹配的记录</div>`;
    }
    return;
  }
  $empty.hidden = true;
  $list.hidden = false;
  $list.innerHTML = items.map(entryHtml).join("");
}

function renderFooter() {
  const sc = config?.shortcuts;
  if (!sc || !config) return;
  const k = (s: string) => `<kbd>${escapeHtml(s)}</kbd>`;
  $footer.innerHTML = `
    <span class="grp"><span>${k(config.hotkey)} 呼出</span></span>
    <span class="grp">
      <span>${k(sc.paste)} 粘贴</span>
      <span>${k(sc.copy)} 仅复制</span>
      <span>${k(sc.pin)} 置顶</span>
      <span>${k(sc.delete)} 删除</span>
    </span>`;
}

function scrollToSelected() {
  const el = $list.querySelector(".entry.selected");
  el?.scrollIntoView({ block: "nearest" });
}

// ---------------- 动作 ----------------

async function doPaste(id: number) {
  await pasteEntry(id);
}
async function doCopy(id: number) {
  await copyEntry(id);
}
async function doPin(id: number) {
  await togglePin(id);
}
async function doDelete(id: number) {
  await deleteEntry(id);
}

function selectedId(): number | null {
  const items = filtered();
  if (!items.length) return null;
  return items[Math.min(selected, items.length - 1)].id;
}

// ---------------- 事件 ----------------

$list.addEventListener("click", (ev) => {
  const btn = (ev.target as HTMLElement).closest("[data-action]") as HTMLElement | null;
  const row = (ev.target as HTMLElement).closest(".entry") as HTMLElement | null;
  if (!row) return;
  const id = Number(row.dataset.id);
  if (btn) {
    const act = btn.dataset.action;
    if (act === "pin") doPin(id);
    else if (act === "copy") doCopy(id);
    else if (act === "del") doDelete(id);
    return;
  }
  doPaste(id);
});

// 鼠标悬停即选中（跟手）
$list.addEventListener("mousemove", (ev) => {
  const row = (ev.target as HTMLElement).closest(".entry") as HTMLElement | null;
  if (!row) return;
  const id = Number(row.dataset.id);
  const idx = filtered().findIndex((e) => e.id === id);
  if (idx >= 0 && idx !== selected) {
    selected = idx;
    updateSelectionOnly();
  }
});

// 滚轮选择
let wheelRaf = 0;
$list.addEventListener(
  "wheel",
  (ev) => {
    const items = filtered();
    if (!items.length) return;
    ev.preventDefault();
    const dir = ev.deltaY > 0 ? 1 : -1;
    selected = Math.max(0, Math.min(items.length - 1, selected + dir));
    updateSelectionOnly();
    if (!wheelRaf) {
      wheelRaf = requestAnimationFrame(() => {
        wheelRaf = 0;
        scrollToSelected();
      });
    }
  },
  { passive: false }
);

// 只更新高亮，不重建 DOM（滚轮/悬停高频调用）
function updateSelectionOnly() {
  const items = filtered();
  $list.querySelectorAll<HTMLElement>(".entry").forEach((el) => {
    const id = Number(el.dataset.id);
    const idx = items.findIndex((e) => e.id === id);
    el.classList.toggle("selected", idx === selected);
  });
}

$search.addEventListener("input", () => {
  query = $search.value;
  selected = 0;
  render();
});

window.addEventListener("keydown", async (ev) => {
  const inSearch = document.activeElement === $search;
  const items = filtered();

  if (ev.key === "Escape") {
    await hideWindow();
    return;
  }
  if (ev.key === "ArrowDown" && items.length) {
    ev.preventDefault();
    selected = Math.min(selected + 1, items.length - 1);
    render();
    scrollToSelected();
    return;
  }
  if (ev.key === "ArrowUp" && items.length) {
    ev.preventDefault();
    selected = Math.max(selected - 1, 0);
    render();
    scrollToSelected();
    return;
  }
  // 快速粘贴第 N 条（不在搜索框输入时生效）
  if (!inSearch && !ev.ctrlKey && !ev.altKey && !ev.metaKey && /^[1-9]$/.test(ev.key)) {
    const idx = Number(ev.key) - 1;
    if (items[idx]) {
      ev.preventDefault();
      await doPaste(items[idx].id);
      return;
    }
  }

  // 可自定义的操作快捷键
  const combo = eventToCombo(ev);
  const sc = config?.shortcuts;
  if (!sc) return;
  const id = selectedId();
  if (combo === sc.paste && id != null) {
    ev.preventDefault();
    await doPaste(id);
  } else if (combo === sc.copy && id != null) {
    ev.preventDefault();
    await doCopy(id);
  } else if (combo === sc.pin && id != null) {
    ev.preventDefault();
    await doPin(id);
  } else if (combo === sc.delete && id != null) {
    ev.preventDefault();
    await doDelete(id);
  }
});

// ---------------- 状态同步 ----------------

async function refresh() {
  // 启动瞬间 Rust 状态可能尚未初始化（setup 竞态），带重试
  let data: [Entry[], AppConfig] | null = null;
  for (let i = 0; i < 6 && !data; i++) {
    try {
      data = await getBootstrap();
    } catch {
      await new Promise((r) => setTimeout(r, 400));
    }
  }
  if (!data) {
    console.error("加载失败：后端状态未就绪");
    return;
  }
  const [list, cfg] = data;
  entries = list;
  config = cfg;
  applyThemeVars(cfg.theme);
  query = "";
  $search.value = "";
  selected = 0;
  render();
  renderFooter();
}

onHistoryUpdated((list) => {
  entries = list;
  render();
});

onConfigUpdated((cfg) => {
  config = cfg;
  applyThemeVars(cfg.theme);
  renderFooter();
});

// 每次获得焦点（呼出）时重新拉取数据并聚焦搜索框
const win = getCurrentWindow();
win.onFocusChanged(async ({ payload }) => {
  if (payload) {
    await refresh();
    $search.focus();
  }
});

// 注入搜索图标
(document.getElementById("search-icon") as HTMLElement).innerHTML = ICONS.search;

// 启动时也渲染一次（窗口可能已经可见）
refresh();
