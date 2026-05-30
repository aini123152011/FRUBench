/**
 * FRU 区编辑共享模型与工具：区/字段类型声明、Chassis Type 枚举、制造日期换算。
 *
 * FRU 读写页（演示值）与离线 bin 页（decode_fru_bin DTO）都映射到这套与 profile 无关的
 * 区模型，由 AreaEditor 统一渲染。字段定位契约见 docs/REQUIREMENTS.md §1.3（标准 section/index）
 * 与 §1.4（华为 OEM area/field）。
 */
import dayjs, { type Dayjs } from "dayjs";
import type { FieldEditDto } from "../../types";

/** 字段控件类型。AreaEditor 按此渲染对应 antd 控件。 */
export type FieldKind =
  | "text" // 裸文本（序列号/料号/资产标签等）
  | "chassisType" // Chassis Type 枚举下拉（u8）
  | "mfgDate" // Board 制造日期（mfg_minutes 自 1996-01-01 的分钟数）
  | "langEnum" // Field Language 下拉（lang 字节）
  | "hexReadonly"; // 不透明区只读 hex（Internal Use / MultiRecord）

/** 一个可编辑/展示的字段。 */
export interface AreaFieldModel {
  /** 面向用户的字段名（如 "Board Serial"）。 */
  key: string;
  kind: FieldKind;
  /** 标准 section（c/b/p）；OEM/区级/不透明字段为 null（不进 fru edit field 契约）。 */
  section: "c" | "b" | "p" | null;
  /** 位置序（§1.3/§1.4）。section 为 null 时仅作展示用途。 */
  index: number;
  /** 原值（读取时的值，用于 dirty 对比）。 */
  original: string;
  /** 当前值（编辑中）。 */
  current: string;
  /** 只读（如 Board Mfg 等不建议改的字段、或不透明区）。 */
  readonly?: boolean;
}

/** 一张区卡片。 */
export interface AreaModel {
  /** 区标识（chassis/board/product/oem-overview/oem-system/internal/multirecord…）。 */
  key: string;
  /** 角标（C/B/P/OEM/INT/MR）。 */
  badge: string;
  /** 标题（中文 + 英文）。 */
  title: string;
  /** 卡片角标颜色（暖纸档案：标准区 green，OEM gold，不透明区 default）。 */
  tone?: "green" | "gold" | "default";
  fields: AreaFieldModel[];
}

// ===== Chassis Type 枚举（IPMI Platform Management FRU §SMBIOS System Enclosure or Chassis Types） =====

/** Chassis Type 枚举项（值为 u8）。取常用子集 + 兜底显示原值。 */
export const CHASSIS_TYPES: { value: number; label: string }[] = [
  { value: 0x01, label: "Other" },
  { value: 0x02, label: "Unknown" },
  { value: 0x03, label: "Desktop" },
  { value: 0x04, label: "Low Profile Desktop" },
  { value: 0x05, label: "Pizza Box" },
  { value: 0x06, label: "Mini Tower" },
  { value: 0x07, label: "Tower" },
  { value: 0x08, label: "Portable" },
  { value: 0x09, label: "Laptop" },
  { value: 0x0a, label: "Notebook" },
  { value: 0x0d, label: "All in One" },
  { value: 0x11, label: "Main Server Chassis" },
  { value: 0x12, label: "Expansion Chassis" },
  { value: 0x17, label: "Rack Mount Chassis" },
  { value: 0x1c, label: "Blade" },
  { value: 0x1d, label: "Blade Enclosure" },
];

/** 取 Chassis Type 显示文本：「名称 (0x17)」；未知值仅显示十六进制。 */
export function chassisTypeLabel(value: number): string {
  const hit = CHASSIS_TYPES.find((t) => t.value === value);
  const hex = `0x${value.toString(16).padStart(2, "0")}`;
  return hit ? `${hit.label} (${hex})` : `未知 (${hex})`;
}

// ===== Field Language 枚举（FRU 区 lang 字节，0=English） =====

/** Language 枚举（常用子集）。 */
export const FIELD_LANGUAGES: { value: number; label: string }[] = [
  { value: 0, label: "English (0)" },
  { value: 25, label: "Chinese (25)" },
  { value: 16, label: "Japanese (16)" },
];

/** 取 Language 显示文本，未知值兜底显示原值。 */
export function languageLabel(value: number): string {
  const hit = FIELD_LANGUAGES.find((l) => l.value === value);
  return hit ? hit.label : `Lang ${value}`;
}

// ===== 制造日期换算（mfg_minutes 自 1996-01-01 00:00 UTC 起的分钟数；0=未指定） =====

/**
 * FRU 制造时间纪元的绝对毫秒戳：1996-01-01 00:00 UTC。
 * 用绝对时间戳做换算（与本地时区无关），保证 dateToMinutes(minutesToDate(m)) === m 往返不变；
 * DatePicker 仍按用户本地时区展示该绝对时刻，符合直觉。
 */
const FRU_EPOCH_MS = Date.UTC(1996, 0, 1, 0, 0, 0);
const MS_PER_MIN = 60_000;

/** 分钟数 → Dayjs；0/无效返回 null（未指定）。 */
export function minutesToDate(minutes: number): Dayjs | null {
  if (!minutes || minutes <= 0) return null;
  return dayjs(FRU_EPOCH_MS + minutes * MS_PER_MIN);
}

/** Dayjs → 分钟数（自纪元）；null 返回 0（未指定）。负值钳为 0。 */
export function dateToMinutes(d: Dayjs | null): number {
  if (!d) return 0;
  const mins = Math.round((d.valueOf() - FRU_EPOCH_MS) / MS_PER_MIN);
  return mins > 0 ? mins : 0;
}

// ===== dirty 派生 =====

/** 是否改动（当前值≠原值且非只读）。 */
export const isFieldDirty = (f: AreaFieldModel) => !f.readonly && f.current !== f.original;

/** 是否空字段（原值与当前值都空，且为文本字段）。 */
export const isFieldEmpty = (f: AreaFieldModel) =>
  f.kind === "text" && f.original === "" && f.current === "";

/** 从区列表派生出标准字段编辑 DTO（仅 section 非 null 的 dirty 字段，保持 WriteWizard 契约）。 */
export function deriveEdits(areas: AreaModel[]): FieldEditDto[] {
  return areas
    .flatMap((a) => a.fields)
    .filter((f) => f.section !== null && isFieldDirty(f))
    .map((f) => ({ section: f.section as "c" | "b" | "p", index: f.index, value: f.current }));
}
