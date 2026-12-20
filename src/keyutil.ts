// 快捷键工具：KeyboardEvent → 组合键字符串（与后端/配置存储格式一致）

export const MODIFIER_KEYS = ["Control", "Shift", "Alt", "Meta"];

export function eventToCombo(ev: KeyboardEvent): string {
  const mods: string[] = [];
  if (ev.ctrlKey) mods.push("Ctrl");
  if (ev.altKey) mods.push("Alt");
  if (ev.shiftKey) mods.push("Shift");
  if (ev.metaKey) mods.push("Super");
  let k = ev.key;
  if (MODIFIER_KEYS.includes(k)) return mods.join("+");
  if (k === " ") k = "Space";
  else if (k.length === 1) k = k.toUpperCase();
  return [...mods, k].join("+");
}
