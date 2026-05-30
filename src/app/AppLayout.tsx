/** 桌面三段外壳：应用栏 + 侧栏导航 + 内容区 + 底部状态栏。 */
import { useState, type ReactNode } from "react";
import { Menu, Button, Tag, Tooltip, theme as antdTheme } from "antd";
import {
  BulbOutlined,
  BulbFilled,
  SettingOutlined,
  MenuFoldOutlined,
  MenuUnfoldOutlined,
  LinkOutlined,
  CheckCircleFilled,
} from "@ant-design/icons";
import { useAppStore } from "../stores/appStore";
import { NAV_GROUPS, PAGE_TITLES } from "./navConfig";

export function AppLayout({
  page,
  onNavigate,
  children,
}: {
  page: string;
  onNavigate: (key: string) => void;
  children: ReactNode;
}) {
  const [collapsed, setCollapsed] = useState(false);
  const { theme, toggleTheme, connected, current } = useAppStore();
  const { token } = antdTheme.useToken();

  // 应用栏/侧栏底色（三段层次，按主题）
  const headerBg = theme === "dark" ? "#2a2620" : "#3f6b50";
  const siderBg = theme === "dark" ? "#221d18" : "#faf6ee";

  // 菜单项：按功能域分组（antd Menu type:'group'，收缩时分组标题自动隐藏）
  const items = NAV_GROUPS.map((g) => ({
    type: "group" as const,
    label: g.group,
    children: g.entries.map((e) => ({
      key: e.key,
      icon: e.icon,
      label: collapsed ? (
        e.label
      ) : (
        <span style={{ display: "flex", justifyContent: "space-between" }}>
          <span>{e.label}</span>
          {e.pr && <span style={{ fontSize: 10, opacity: 0.5, fontFamily: "JetBrains Mono" }}>{e.pr}</span>}
        </span>
      ),
    })),
  }));

  return (
    <div className="shell" style={{ background: token.colorBgLayout }} data-theme={theme}>
      {/* 应用栏 */}
      <div className="appbar" style={{ background: headerBg }}>
        <span className="mark">❦</span>
        <span className="nm">FRUBench</span>
        <Tag variant="filled" style={{ background: "rgba(255,255,255,.15)", color: "#eef3ec", fontSize: 11 }}>
          v0.1.0
        </Tag>
        <div style={{ flex: 1 }} />
        <Tooltip title={theme === "dark" ? "切换到亮色" : "切换到暗色"}>
          <Button
            type="text"
            size="small"
            style={{ color: "#eef3ec" }}
            icon={theme === "dark" ? <BulbFilled /> : <BulbOutlined />}
            onClick={toggleTheme}
          />
        </Tooltip>
        <Tooltip title="设置">
          <Button type="text" size="small" style={{ color: "#eef3ec" }} icon={<SettingOutlined />} onClick={() => onNavigate("settings")} />
        </Tooltip>
      </div>

      {/* 主体：侧栏 + 内容 */}
      <div className="body">
        <div
          style={{
            width: collapsed ? 80 : 216,
            flex: "none",
            background: siderBg,
            borderInlineEnd: `1px solid ${token.colorBorder}`,
            transition: "width .18s",
            display: "flex",
            flexDirection: "column",
          }}
        >
          <Menu
            mode="inline"
            theme={theme === "dark" ? "dark" : "light"}
            selectedKeys={[page]}
            items={items}
            inlineCollapsed={collapsed}
            onClick={(e) => onNavigate(e.key)}
            style={{ flex: 1, borderInlineEnd: 0, background: "transparent", paddingTop: 8 }}
          />
          <div style={{ borderTop: `1px solid ${token.colorBorder}`, padding: 6 }}>
            <Button
              type="text"
              block
              icon={collapsed ? <MenuUnfoldOutlined /> : <MenuFoldOutlined />}
              onClick={() => setCollapsed(!collapsed)}
            />
          </div>
        </div>

        <div className="content-main">
          <div className="content-head" style={{ borderBottom: `1px solid ${token.colorBorder}`, background: token.colorBgContainer }}>
            <span className="t">{PAGE_TITLES[page]}</span>
          </div>
          <div className="content-scroll">{children}</div>
        </div>
      </div>

      {/* 底部状态栏 */}
      <div
        className="statusbar"
        style={{ background: token.colorBgContainer, color: token.colorTextSecondary, borderTop: `1px solid ${token.colorBorder}` }}
      >
        <span className="seg">
          <LinkOutlined />
          {current ? `${current.host} · ${current.profileId}` : "未连接"}
        </span>
        {connected && (
          <span className="seg" style={{ color: token.colorSuccess }}>
            <CheckCircleFilled />
            已连接
          </span>
        )}
        <span className="seg">ipmitool 1.8.19 · PATH</span>
        <div style={{ flex: 1 }} />
        {current && <span className="seg">FRU {current.fruId} · cipher {current.cipher}</span>}
      </div>
    </div>
  );
}
