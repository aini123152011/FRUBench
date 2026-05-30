/**
 * 全局应用状态（Zustand）。
 * 当前连接为跨页全局态，供 FRU 读写 / 批量复用；**密码不长期持有**（仅在发起 IPC 时临时传入，
 * 这里只存连接的非敏感信息 + 当前会话是否已连接）。主题（亮/暗）也在此。
 */
import { create } from "zustand";

/** 一条最近连接记录（不含密码）。 */
export interface RecentConn {
  host: string;
  user: string;
  profileId: string;
  cipher: number;
  at: string;
}

/** 当前连接（非敏感）。 */
export interface CurrentConn {
  host: string;
  user: string;
  profileId: string;
  cipher: number;
  fruId: number;
}

interface AppStore {
  theme: "light" | "dark";
  toggleTheme: () => void;

  /** 当前连接（已连接时非空）。 */
  current: CurrentConn | null;
  connected: boolean;
  setCurrent: (c: CurrentConn) => void;
  setConnected: (v: boolean) => void;

  recent: RecentConn[];
  pushRecent: (r: RecentConn) => void;
}

export const useAppStore = create<AppStore>((set) => ({
  theme: "light",
  toggleTheme: () => set((s) => ({ theme: s.theme === "light" ? "dark" : "light" })),

  current: null,
  connected: false,
  setCurrent: (c) => set({ current: c }),
  setConnected: (v) => set({ connected: v }),

  recent: [],
  pushRecent: (r) =>
    set((s) => ({
      // 去重（按 host+user），最新置顶，最多保留 10 条
      recent: [r, ...s.recent.filter((x) => !(x.host === r.host && x.user === r.user))].slice(0, 10),
    })),
}));
