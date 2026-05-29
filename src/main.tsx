import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";

// FRUBench 前端入口
const rootElement = document.getElementById("root");
if (!rootElement) {
  throw new Error("未找到根节点 #root");
}

ReactDOM.createRoot(rootElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
