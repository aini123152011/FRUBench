import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// FRUBench 前端构建配置（Vite + React）。
// Tauri 通过 1420 端口加载开发服务器，固定端口避免与默认设置冲突。
export default defineConfig({
  plugins: [react()],
  // 防止 Vite 隐藏 Rust 端错误
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  // 产物输出目录，与 tauri.conf.json 的 frontendDist 对应
  build: {
    outDir: "dist",
    target: "esnext",
  },
});
