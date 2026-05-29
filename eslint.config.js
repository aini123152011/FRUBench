import js from "@eslint/js";
import tseslint from "@typescript-eslint/eslint-plugin";
import tsparser from "@typescript-eslint/parser";
import reactHooks from "eslint-plugin-react-hooks";

// FRUBench 前端 ESLint 配置（flat config）。
export default [
  {
    ignores: ["dist/**", "src-tauri/**", "node_modules/**"],
  },
  js.configs.recommended,
  {
    files: ["src/**/*.{ts,tsx}"],
    languageOptions: {
      parser: tsparser,
      parserOptions: {
        ecmaVersion: "latest",
        sourceType: "module",
        ecmaFeatures: { jsx: true },
      },
      // 浏览器全局对象（前端运行在 WebView 中）
      globals: {
        document: "readonly",
        window: "readonly",
        console: "readonly",
      },
    },
    plugins: {
      "@typescript-eslint": tseslint,
      "react-hooks": reactHooks,
    },
    rules: {
      ...tseslint.configs.recommended.rules,
      ...reactHooks.configs.recommended.rules,
      // TypeScript 自身负责未定义检查，关闭 ESLint 的 no-undef 以免与类型系统重复
      "no-undef": "off",
      // 禁止 any：来自后端 IPC 的数据应经 zod 校验，而非用 any 绕过
      "@typescript-eslint/no-explicit-any": "error",
    },
  },
];
