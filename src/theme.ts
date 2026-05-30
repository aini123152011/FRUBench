/**
 * C「暖纸档案」主题令牌，映射到 Ant Design ConfigProvider。
 * 亮色：墨绿主色 + 暖米白纸张；暗色：暖调深色。配合 global.css 还原纸张质感与衬线标题。
 */
import { theme as antdTheme, type ThemeConfig } from "antd";

const SERIF = '"Fraunces", "Newsreader", serif';
const MONO = '"JetBrains Mono", "Cascadia Code", Consolas, monospace';

export const FONT_SERIF = SERIF;
export const FONT_MONO = MONO;

/** 亮色（暖纸）。 */
export const lightTheme: ThemeConfig = {
  algorithm: antdTheme.defaultAlgorithm,
  token: {
    colorPrimary: "#3f6b50", // 墨绿
    colorError: "#9c3424", // 封蜡红
    colorWarning: "#a9772a",
    colorSuccess: "#3f6b50",
    colorBgLayout: "#ece5d8", // 暖米白背景
    colorBgContainer: "#fffdf8", // 卡片纸张
    colorBorder: "#ddd3c0",
    colorBorderSecondary: "#e6ddca",
    colorText: "#33302a",
    colorTextSecondary: "#6f6657",
    borderRadius: 10,
    fontFamily: '"Newsreader", -apple-system, "Microsoft YaHei", serif',
    fontSize: 14,
  },
  components: {
    Layout: { headerBg: "#3f6b50", bodyBg: "#ece5d8", siderBg: "#faf6ee" },
    Menu: { itemSelectedBg: "#3f6b50", itemSelectedColor: "#fbf7ec" },
  },
};

/** 暗色（暖调深色）。 */
export const darkTheme: ThemeConfig = {
  algorithm: antdTheme.darkAlgorithm,
  token: {
    colorPrimary: "#6aa17e",
    colorError: "#d9695a",
    colorWarning: "#d4a24a",
    colorSuccess: "#6aa17e",
    colorBgLayout: "#1a1814",
    colorBgContainer: "#241f1a",
    colorBorder: "#3a342c",
    colorText: "#e8e0d0",
    colorTextSecondary: "#a89c87",
    borderRadius: 10,
    fontFamily: '"Newsreader", -apple-system, "Microsoft YaHei", serif',
    fontSize: 14,
  },
  components: {
    Layout: { headerBg: "#2a2620", bodyBg: "#1a1814", siderBg: "#221d18" },
    Menu: { itemSelectedBg: "#3f6b50", itemSelectedColor: "#fbf7ec" },
  },
};
