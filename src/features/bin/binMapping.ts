/**
 * 离线 bin 的 FruImageDto ↔ AreaModel 映射：让 bin 页复用 AreaEditor。
 *
 * - 标准三区按位置序映射字段名（§1.3）；超出已知标签的按「自定义字段 N」兜底。
 * - 区级属性（Chassis Type / 制造日期 / Language）作为 section=null 的类型化字段，
 *   编辑经 onMetaChange 回填到 DTO 草稿。
 * - Internal Use / MultiRecord 以只读 hex 卡片展示。
 * - dirty 对比：current 取自草稿 DTO，original 取自原始 DTO。
 */
import type { AreaModel, AreaFieldModel } from "../fru/areaModel";
import type { FruImageDto, FieldDto } from "../../types";

type AreaKey = "chassis" | "board" | "product";

/** 各标准区字段的中文标签（按位置序，§1.3）。 */
const LABELS: Record<AreaKey, string[]> = {
  chassis: ["Chassis Part Number", "Chassis Serial"],
  board: ["Board Mfg", "Board Product", "Board Serial", "Board Part Number", "Board FRU File ID"],
  product: ["Product Manufacturer", "Product Name", "Product Part Number", "Product Version", "Product Serial", "Product Asset Tag", "Product FRU File ID"],
};
const SECTION: Record<AreaKey, "c" | "b" | "p"> = { chassis: "c", board: "b", product: "p" };
const BADGE: Record<AreaKey, string> = { chassis: "C", board: "B", product: "P" };
const TITLE: Record<AreaKey, string> = { chassis: "机箱 Chassis", board: "主板 Board", product: "产品 Product" };

/** 取某区字段数组（DTO）。 */
function fieldsOf(img: FruImageDto | null, key: AreaKey): FieldDto[] | null {
  if (!img) return null;
  const a = img[key];
  return a ? a.fields : null;
}

/** 一个标准区的字段集（含区级类型化字段）映射为 AreaFieldModel[]。 */
function areaFieldModels(draft: FruImageDto, original: FruImageDto, key: AreaKey): AreaFieldModel[] {
  const cur = fieldsOf(draft, key) ?? [];
  const old = fieldsOf(original, key);
  const out: AreaFieldModel[] = [];

  // 区级类型化字段（section=null），current 取自草稿、original 取自原始
  if (key === "chassis" && draft.chassis) {
    out.push({
      key: "Chassis Type", kind: "chassisType", section: null, index: 0,
      original: String(original.chassis?.chassis_type ?? draft.chassis.chassis_type),
      current: String(draft.chassis.chassis_type),
    });
  }
  if (key === "board" && draft.board) {
    out.push({
      key: "Board Mfg Date", kind: "mfgDate", section: null, index: 0,
      original: String(original.board?.mfg_minutes ?? draft.board.mfg_minutes),
      current: String(draft.board.mfg_minutes),
    });
    out.push({
      key: "Field Language", kind: "langEnum", section: null, index: 0,
      original: String(original.board?.lang ?? draft.board.lang),
      current: String(draft.board.lang),
    });
  }
  if (key === "product" && draft.product) {
    out.push({
      key: "Field Language", kind: "langEnum", section: null, index: 0,
      original: String(original.product?.lang ?? draft.product.lang),
      current: String(draft.product.lang),
    });
  }

  // 文本字段（按位置序，保留 §1.3 的 section/index 定位）
  cur.forEach((f, i) => {
    out.push({
      key: LABELS[key][i] ?? `自定义字段 ${i}`,
      kind: "text",
      section: SECTION[key],
      index: i,
      original: old?.[i]?.value ?? f.value,
      current: f.value,
    });
  });
  return out;
}

/** 把 FruImageDto（草稿 + 原始）映射为区模型列表，供 AreaEditor 渲染。 */
export function imageToAreas(draft: FruImageDto, original: FruImageDto): AreaModel[] {
  const areas: AreaModel[] = [];
  (["chassis", "board", "product"] as AreaKey[]).forEach((key) => {
    if (!draft[key]) return;
    areas.push({
      key,
      badge: BADGE[key],
      title: TITLE[key],
      tone: "green",
      fields: areaFieldModels(draft, original, key),
    });
  });
  // 不透明区：只读 hex
  if (draft.internal_use && draft.internal_use.length > 0) {
    areas.push({
      key: "internal", badge: "INT", title: "Internal Use（不透明 · 只读）", tone: "default",
      fields: [{ key: "原始字节", kind: "hexReadonly", section: null, index: 0, original: hex(draft.internal_use), current: hex(draft.internal_use), readonly: true }],
    });
  }
  if (draft.multirecord && draft.multirecord.length > 0) {
    areas.push({
      key: "multirecord", badge: "MR", title: "MultiRecord（不透明 · 只读）", tone: "default",
      fields: [{ key: "原始字节", kind: "hexReadonly", section: null, index: 0, original: hex(draft.multirecord), current: hex(draft.multirecord), readonly: true }],
    });
  }
  return areas;
}

/** 字节数组 → 空格分隔的两位十六进制串。 */
function hex(bytes: number[]): string {
  return bytes.map((b) => b.toString(16).padStart(2, "0")).join(" ");
}

/** 把某区某文本字段的新值写回 DTO 草稿（按 index 定位，返回新对象，不可变更新）。 */
export function applyFieldChange(draft: FruImageDto, areaKey: string, index: number, value: string): FruImageDto {
  const key = areaKey as AreaKey;
  if (key !== "chassis" && key !== "board" && key !== "product") return draft;
  const next = structuredClone(draft);
  const a = next[key];
  if (a && a.fields[index]) a.fields[index] = { ...a.fields[index], value };
  return next;
}

/** 把区级属性（chassis_type / mfg_minutes / lang）写回 DTO 草稿。 */
export function applyMetaChange(
  draft: FruImageDto,
  areaKey: string,
  meta: "chassis_type" | "mfg_minutes" | "lang",
  value: number,
): FruImageDto {
  const next = structuredClone(draft);
  if (areaKey === "chassis" && next.chassis && meta === "chassis_type") {
    next.chassis.chassis_type = value;
  } else if (areaKey === "board" && next.board) {
    if (meta === "mfg_minutes") next.board.mfg_minutes = value;
    else if (meta === "lang") next.board.lang = value;
  } else if (areaKey === "product" && next.product && meta === "lang") {
    next.product.lang = value;
  }
  return next;
}
