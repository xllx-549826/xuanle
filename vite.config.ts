import { defineConfig } from "vite";

// Vite 配置（Tauri 约定：固定 1420 端口）
export default defineConfig({
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    target: "es2021",
    rollupOptions: {
      // 两个入口：主弹窗 + 设置页
      input: {
        main: "index.html",
        settings: "settings.html",
      },
    },
  },
});
