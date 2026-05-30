/** 侧栏导航配置（按功能域分组）。 */
import {
  ApiOutlined,
  DatabaseOutlined,
  ProfileOutlined,
  FileOutlined,
  ClusterOutlined,
  HistoryOutlined,
  SettingOutlined,
  SaveOutlined,
} from "@ant-design/icons";
import type { ReactNode } from "react";

export interface NavEntry {
  key: string;
  label: string;
  icon: ReactNode;
  pr?: string;
}

export interface NavGroup {
  group: string;
  entries: NavEntry[];
}

/** 四个功能域。 */
export const NAV_GROUPS: NavGroup[] = [
  {
    group: "单机操作",
    entries: [
      { key: "conn", label: "连接管理", icon: <ApiOutlined /> },
      { key: "fru", label: "FRU 读写", icon: <DatabaseOutlined /> },
    ],
  },
  {
    group: "批量",
    entries: [{ key: "batch", label: "批量刷写", icon: <ClusterOutlined />, pr: "PR5" }],
  },
  {
    group: "数据",
    entries: [
      { key: "bin", label: "离线 bin 编辑", icon: <FileOutlined />, pr: "PR4" },
      { key: "backup", label: "备份/恢复", icon: <SaveOutlined />, pr: "PR3" },
      { key: "audit", label: "历史审计", icon: <HistoryOutlined />, pr: "PR3" },
    ],
  },
  {
    group: "系统",
    entries: [
      { key: "profile", label: "BMC 适配", icon: <ProfileOutlined /> },
      { key: "settings", label: "设置", icon: <SettingOutlined /> },
    ],
  },
];

export const PAGE_TITLES: Record<string, string> = {
  conn: "连接管理",
  fru: "FRU 读写",
  batch: "批量刷写",
  bin: "离线 bin 编辑",
  backup: "备份 / 恢复",
  audit: "历史审计",
  profile: "BMC 适配",
  settings: "设置",
};
