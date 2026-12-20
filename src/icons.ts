// 内联 SVG 图标（stroke 风格，颜色跟随 currentColor，可被自定义 CSS 覆盖）

const svg = (inner: string) =>
  `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${inner}</svg>`;

export const ICONS = {
  search: svg('<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>'),
  text: svg('<path d="M4 6h16M4 12h16M4 18h10"/>'),
  image: svg(
    '<rect x="3" y="5" width="18" height="14" rx="2"/><circle cx="8.5" cy="10" r="1.5"/><path d="m21 15-4.5-4.5L6 21"/>'
  ),
  files: svg(
    '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>'
  ),
  pin: svg(
    '<path d="m12 3 2.4 4.9 5.1.7-3.7 3.6.9 5.1L12 14.8l-4.7 2.5.9-5.1L4.5 8.6l5.1-.7z"/>'
  ),
  copy: svg('<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/>'),
  trash: svg('<path d="M4 7h16M9 7V5h6v2m-8 0 1 13h8l1-13"/>'),
  empty: svg(
    '<rect x="6" y="3" width="14" height="18" rx="2"/><path d="M3 7h3M3 11h3M3 15h3M3 19h3"/>'
  ),
};
