import React from "react";
import ReactDOM from "react-dom/client";
import { ConfigProvider, App as AntApp } from "antd";
import zhCN from "antd/locale/zh_CN";
import { App } from "./App";
import { useAppStore } from "./stores/appStore";
import { lightTheme, darkTheme } from "./theme";
import "./global.css";

/** 主题随 store 切换的根容器。 */
function Root() {
  const theme = useAppStore((s) => s.theme);
  return (
    <ConfigProvider locale={zhCN} theme={theme === "dark" ? darkTheme : lightTheme}>
      <AntApp>
        <App />
      </AntApp>
    </ConfigProvider>
  );
}

const rootElement = document.getElementById("root");
if (!rootElement) {
  throw new Error("未找到根节点 #root");
}

ReactDOM.createRoot(rootElement).render(
  <React.StrictMode>
    <Root />
  </React.StrictMode>,
);
