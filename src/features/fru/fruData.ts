/** FRU 读写页的演示数据：按 profile 生成区模型（含标准三区 + iBMC OEM 区 + 不透明区只读 hex）。 */
import type { AreaModel } from "./areaModel";

/** 是否华为 OEM 写方式的 profile（ibmc / openubmc）——决定是否展示 OEM 区 5/6。 */
function isHuaweiOem(profileId: string): boolean {
  return profileId === "ibmc" || profileId === "openubmc";
}

/** 标准三区（§1.3 全字段，含空值/未写入字段）。chassis 含 Chassis Type，board 含制造日期/Language。 */
function standardAreas(): AreaModel[] {
  return [
    {
      key: "chassis",
      badge: "C",
      title: "机箱 Chassis",
      tone: "green",
      fields: [
        // Chassis Type 为区级属性（非 fru edit field 字段），section 置 null。
        { key: "Chassis Type", kind: "chassisType", section: null, index: 0, original: "23", current: "23" },
        { key: "Chassis Part Number", kind: "text", section: "c", index: 0, original: "R2208-CHS", current: "R2208-CHS" },
        { key: "Chassis Serial", kind: "text", section: "c", index: 1, original: "CN-CHS-0001", current: "CN-CHS-0042" },
      ],
    },
    {
      key: "board",
      badge: "B",
      title: "主板 Board",
      tone: "green",
      fields: [
        { key: "Board Mfg Date", kind: "mfgDate", section: null, index: 0, original: "15800000", current: "15800000" },
        { key: "Field Language", kind: "langEnum", section: null, index: 0, original: "0", current: "0" },
        { key: "Board Mfg", kind: "text", section: "b", index: 0, original: "ACME", current: "ACME", readonly: true },
        { key: "Board Product", kind: "text", section: "b", index: 1, original: "MB-X99", current: "MB-X99" },
        { key: "Board Serial", kind: "text", section: "b", index: 2, original: "SN-BRD-7781", current: "SN-BRD-7781" },
        { key: "Board Part Number", kind: "text", section: "b", index: 3, original: "PN-44-2201", current: "PN-44-2201" },
        { key: "Board FRU File ID", kind: "text", section: "b", index: 4, original: "", current: "" },
        { key: "Board Extra 1", kind: "text", section: "b", index: 5, original: "", current: "" },
      ],
    },
    {
      key: "product",
      badge: "P",
      title: "产品 Product",
      tone: "green",
      fields: [
        { key: "Product Manufacturer", kind: "text", section: "p", index: 0, original: "ACME", current: "ACME" },
        { key: "Product Name", kind: "text", section: "p", index: 1, original: "Server-G5", current: "Server-G5" },
        { key: "Product Part Number", kind: "text", section: "p", index: 2, original: "SVR-G5-A1", current: "SVR-G5-A1" },
        { key: "Product Version", kind: "text", section: "p", index: 3, original: "", current: "" },
        { key: "Product Serial", kind: "text", section: "p", index: 4, original: "PSN-99812", current: "PSN-99877" },
        { key: "Product Asset Tag", kind: "text", section: "p", index: 5, original: "", current: "ASSET-0099" },
        { key: "Product FRU File ID", kind: "text", section: "p", index: 6, original: "", current: "" },
      ],
    },
  ];
}

/**
 * 华为 OEM 区（§1.4 area 5 Overview / area 6 System Info）。
 * OEM raw 写走 0x30 0x90，不走标准 fru edit field，故 section 置 null（仅展示/演示，真机读写留后续）。
 */
function huaweiOemAreas(): AreaModel[] {
  return [
    {
      key: "oem-overview",
      badge: "OEM",
      title: "华为概览 Overview（area 5）",
      tone: "gold",
      fields: [
        { key: "Vendor / BMC Version / Build", kind: "text", section: null, index: 0, original: "Huawei · 6.21 · b042", current: "Huawei · 6.21 · b042", readonly: true },
      ],
    },
    {
      key: "oem-system",
      badge: "OEM",
      title: "华为系统信息 System Info（area 6）",
      tone: "gold",
      fields: [
        { key: "Manufacturer", kind: "text", section: null, index: 0, original: "Huawei", current: "Huawei" },
        { key: "Product", kind: "text", section: null, index: 1, original: "TaiShan-2280", current: "TaiShan-2280" },
        { key: "Version", kind: "text", section: null, index: 2, original: "V5", current: "V5" },
        { key: "Serial", kind: "text", section: null, index: 3, original: "2102-SYS-0007", current: "2102-SYS-0007" },
      ],
    },
  ];
}

/** 不透明区（Internal Use / MultiRecord）——只读 hex，演示用。 */
function opaqueAreas(): AreaModel[] {
  return [
    {
      key: "internal",
      badge: "INT",
      title: "Internal Use（不透明 · 只读）",
      tone: "default",
      fields: [
        { key: "原始字节", kind: "hexReadonly", section: null, index: 0, original: "01 aa bb cc 00 00 00 00", current: "01 aa bb cc 00 00 00 00", readonly: true },
      ],
    },
    {
      key: "multirecord",
      badge: "MR",
      title: "MultiRecord（不透明 · 只读）",
      tone: "default",
      fields: [
        { key: "原始字节", kind: "hexReadonly", section: null, index: 0, original: "c0 00 06 01 02 03 04 05 06", current: "c0 00 06 01 02 03 04 05 06", readonly: true },
      ],
    },
  ];
}

/**
 * 按 profile 生成初始区模型（演示值）。
 * - 标准三区恒在；
 * - ibmc/openubmc 追加 OEM 区 5/6；
 * - 末尾追加不透明区（Internal Use / MultiRecord）只读 hex 卡片。
 *
 * 落地真机时由 fru print 解析 + iBMC OEM raw 读取填充。
 */
export function initialAreasFor(profileId: string): AreaModel[] {
  const areas = standardAreas();
  if (isHuaweiOem(profileId)) areas.push(...huaweiOemAreas());
  areas.push(...opaqueAreas());
  return areas;
}
