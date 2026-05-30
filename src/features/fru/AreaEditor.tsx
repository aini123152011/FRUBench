/**
 * 区编辑器：FRU 读写页与离线 bin 页共用的区卡片 + 两列字段 + dirty 对比 + 类型化控件。
 *
 * 与 profile 无关：上层把数据归一为 AreaModel[] 传入；字段值变更经 onFieldChange 回填，
 * 区级属性（Chassis Type / 制造日期 / Language）经 onMetaChange 回填。
 */
import { Card, Row, Col, Form, Input, Select, DatePicker, Space, Tag, Tooltip, Typography } from "antd";
import { EditOutlined } from "@ant-design/icons";
import {
  CHASSIS_TYPES, FIELD_LANGUAGES, chassisTypeLabel,
  minutesToDate, dateToMinutes, isFieldDirty, isFieldEmpty,
  type AreaModel, type AreaFieldModel,
} from "./areaModel";

const { Text } = Typography;

/** 区级属性变更键。 */
export type MetaKey = "chassis_type" | "mfg_minutes" | "lang";

/** 字段值变更回调：传整个字段对象，调用方可按 key（FRU 页）或 index（bin 页）定位。 */
export type FieldChangeFn = (areaKey: string, field: AreaFieldModel, value: string) => void;

const TONE_COLOR: Record<NonNullable<AreaModel["tone"]>, string> = {
  green: "green",
  gold: "gold",
  default: "default",
};

/** 单字段控件（按 kind 渲染）。 */
function FieldControl({
  field, areaKey, onFieldChange, onMetaChange,
}: {
  field: AreaFieldModel;
  areaKey: string;
  onFieldChange: FieldChangeFn;
  onMetaChange?: (areaKey: string, meta: MetaKey, value: number) => void;
}) {
  const f = field;
  if (f.kind === "chassisType") {
    const cur = Number(f.current);
    const base = CHASSIS_TYPES.map((t) => ({ value: t.value, label: chassisTypeLabel(t.value) }));
    // 当前值不在枚举内时补一条「未知」项，避免显示为空
    const opts = base.some((o) => o.value === cur)
      ? base
      : [...base, { value: cur, label: chassisTypeLabel(cur) }];
    return (
      <Select
        className="mono"
        style={{ width: "100%" }}
        value={cur}
        disabled={f.readonly}
        options={opts}
        onChange={(v: number) => {
          onFieldChange(areaKey, f, String(v));
          onMetaChange?.(areaKey, "chassis_type", v);
        }}
      />
    );
  }
  if (f.kind === "mfgDate") {
    return (
      <DatePicker
        showTime
        style={{ width: "100%" }}
        className="mono"
        disabled={f.readonly}
        value={minutesToDate(Number(f.current))}
        placeholder="未指定"
        onChange={(d) => {
          const mins = dateToMinutes(d);
          onFieldChange(areaKey, f, String(mins));
          onMetaChange?.(areaKey, "mfg_minutes", mins);
        }}
      />
    );
  }
  if (f.kind === "langEnum") {
    return (
      <Select
        className="mono"
        style={{ width: "100%" }}
        value={Number(f.current)}
        disabled={f.readonly}
        options={FIELD_LANGUAGES}
        onChange={(v: number) => {
          onFieldChange(areaKey, f, String(v));
          onMetaChange?.(areaKey, "lang", v);
        }}
      />
    );
  }
  if (f.kind === "hexReadonly") {
    return <Input.TextArea className="mono" value={f.current} readOnly autoSize={{ minRows: 1, maxRows: 4 }} />;
  }
  // text
  return (
    <Input
      className="mono"
      value={f.current}
      disabled={f.readonly}
      placeholder={isFieldEmpty(f) ? "（未写入）" : ""}
      onChange={(e) => onFieldChange(areaKey, f, e.target.value)}
    />
  );
}

/** 单字段行：标签（含 dirty/空/只读标识）+ 控件 + 原值对比。 */
function FieldItem({
  field, areaKey, onFieldChange, onMetaChange,
}: {
  field: AreaFieldModel;
  areaKey: string;
  onFieldChange: FieldChangeFn;
  onMetaChange?: (areaKey: string, meta: MetaKey, value: number) => void;
}) {
  const f = field;
  const dirty = isFieldDirty(f);
  const empty = isFieldEmpty(f);
  // 标准字段标注其 [section,index] 定位；OEM/区级/不透明字段不标。
  const locTag = f.section ? `[${f.section},${f.index}]` : null;
  return (
    <Form.Item
      style={{ marginBottom: 12 }}
      label={
        <Space size={4} wrap>
          <span style={{ fontSize: 13 }}>{f.key}</span>
          {locTag && <Text type="secondary" className="mono" style={{ fontSize: 10.5 }}>{locTag}</Text>}
          {dirty && <Tag color="warning" variant="filled" icon={<EditOutlined />} style={{ fontSize: 10, lineHeight: "16px" }}>已改</Tag>}
          {empty && (
            <Tooltip title="空字段：标准 fru edit field 只能改已存在的非空字段；新增需整块写或 OEM raw">
              <Tag variant="filled" style={{ fontSize: 10, lineHeight: "16px" }}>空 · 需整块写</Tag>
            </Tooltip>
          )}
          {f.readonly && <Tag variant="filled" style={{ fontSize: 10, lineHeight: "16px" }}>只读</Tag>}
        </Space>
      }
    >
      <div className={dirty ? "fru-dirty" : empty ? "fru-empty" : ""}>
        <FieldControl field={f} areaKey={areaKey} onFieldChange={onFieldChange} onMetaChange={onMetaChange} />
      </div>
      {dirty && (
        <div style={{ marginTop: 3 }}>
          <Text type="secondary" style={{ fontSize: 11 }}>原值 </Text>
          <Text delete type="secondary" className="mono" style={{ fontSize: 11 }}>{f.original || "（空）"}</Text>
        </div>
      )}
    </Form.Item>
  );
}

/** 一张区卡片。不透明区（仅 hexReadonly 字段）单列展示，其余两列。 */
function AreaCard({
  area, onFieldChange, onMetaChange,
}: {
  area: AreaModel;
  onFieldChange: FieldChangeFn;
  onMetaChange?: (areaKey: string, meta: MetaKey, value: number) => void;
}) {
  const dirtyN = area.fields.filter(isFieldDirty).length;
  const allHex = area.fields.length > 0 && area.fields.every((f) => f.kind === "hexReadonly");
  const span = allHex ? 24 : 12;
  return (
    <Card
      className="paper-card"
      size="small"
      style={{ marginBottom: 14 }}
      title={<Space size={8}><Tag color={TONE_COLOR[area.tone ?? "green"]} style={{ fontWeight: 700, marginInlineEnd: 0 }}>{area.badge}</Tag>{area.title}</Space>}
      extra={dirtyN > 0 ? <Tag color="warning" variant="filled">{dirtyN} 处改动</Tag> : <Text type="secondary" style={{ fontSize: 12 }}>{allHex ? "只读" : "无改动"}</Text>}
    >
      <Row gutter={20}>
        {area.fields.map((f) => (
          <Col span={span} key={f.key}>
            <FieldItem field={f} areaKey={area.key} onFieldChange={onFieldChange} onMetaChange={onMetaChange} />
          </Col>
        ))}
      </Row>
    </Card>
  );
}

/** 区编辑器主组件：渲染一组区卡片。readonly=true 时所有字段只读（用于备份查看）。 */
export function AreaEditor({
  areas, onFieldChange, onMetaChange, readonly = false,
}: {
  areas: AreaModel[];
  onFieldChange: FieldChangeFn;
  onMetaChange?: (areaKey: string, meta: MetaKey, value: number) => void;
  readonly?: boolean;
}) {
  // 只读模式：把每个字段标 readonly（不改原数据，仅渲染时强制），控件随之禁用。
  const view = readonly
    ? areas.map((a) => ({ ...a, fields: a.fields.map((f) => ({ ...f, readonly: true })) }))
    : areas;
  return (
    <>
      {view.map((a) => (
        <AreaCard key={a.key} area={a} onFieldChange={onFieldChange} onMetaChange={onMetaChange} />
      ))}
    </>
  );
}
