/** FRU 读写页的示例数据与字段分区定义。 */
import type { FruField } from "../../types";

export interface FruArea {
  key: "chassis" | "board" | "product";
  badge: string;
  title: string;
  fields: FruField[];
}

/** 演示用初始数据（含空值/未写入字段，全部展示）。落地时由 fru print 读取填充。 */
export function initialAreas(): FruArea[] {
  return [
    {
      key: "chassis",
      badge: "C",
      title: "机箱 Chassis",
      fields: [
        { key: "Chassis Part Number", section: "c", index: 0, original: "R2208-CHS", current: "R2208-CHS" },
        { key: "Chassis Serial", section: "c", index: 1, original: "CN-CHS-0001", current: "CN-CHS-0042" },
      ],
    },
    {
      key: "board",
      badge: "B",
      title: "主板 Board",
      fields: [
        { key: "Board Mfg", section: "b", index: 0, original: "ACME", current: "ACME", readonly: true },
        { key: "Board Product", section: "b", index: 1, original: "MB-X99", current: "MB-X99" },
        { key: "Board Serial", section: "b", index: 2, original: "SN-BRD-7781", current: "SN-BRD-7781" },
        { key: "Board Part Number", section: "b", index: 3, original: "PN-44-2201", current: "PN-44-2201" },
        { key: "Board FRU File ID", section: "b", index: 4, original: "", current: "" },
        { key: "Board Extra 1", section: "b", index: 5, original: "", current: "" },
      ],
    },
    {
      key: "product",
      badge: "P",
      title: "产品 Product",
      fields: [
        { key: "Product Manufacturer", section: "p", index: 0, original: "ACME", current: "ACME" },
        { key: "Product Name", section: "p", index: 1, original: "Server-G5", current: "Server-G5" },
        { key: "Product Part Number", section: "p", index: 2, original: "SVR-G5-A1", current: "SVR-G5-A1" },
        { key: "Product Version", section: "p", index: 3, original: "", current: "" },
        { key: "Product Serial", section: "p", index: 4, original: "PSN-99812", current: "PSN-99877" },
        { key: "Product Asset Tag", section: "p", index: 5, original: "", current: "ASSET-0099" },
        { key: "Product FRU File ID", section: "p", index: 6, original: "", current: "" },
      ],
    },
  ];
}

/** 派生：是否改动（当前值≠原值且非只读）。 */
export const isDirty = (f: FruField) => !f.readonly && f.current !== f.original;
/** 派生：是否空字段（原值与当前值都空）。 */
export const isEmpty = (f: FruField) => f.original === "" && f.current === "";
