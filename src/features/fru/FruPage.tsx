/** FRU 读写页：槽位选择 + 三区全字段编辑 + 命令预演 + 三态结果。 */
import { useMemo, useState } from "react";
import {
  Card, Row, Col, Form, Input, Select, Button, Space, Tag, Flex, Tooltip, Typography, Divider,
} from "antd";
import { ReloadOutlined, ExperimentOutlined, EditOutlined, LinkOutlined } from "@ant-design/icons";
import { initialAreas, isDirty, isEmpty, type FruArea } from "./fruData";
import { WriteWizard } from "./WriteWizard";
import { useAppStore } from "../../stores/appStore";
import type { FieldEditDto, FruField } from "../../types";

const { Text } = Typography;

function FieldItem({ f, onChange }: { f: FruField; onChange: (key: string, v: string) => void }) {
  const dirty = isDirty(f);
  const empty = isEmpty(f);
  return (
    <Form.Item
      style={{ marginBottom: 12 }}
      label={
        <Space size={4} wrap>
          <span style={{ fontSize: 13 }}>{f.key}</span>
          <Text type="secondary" className="mono" style={{ fontSize: 10.5 }}>[{f.section},{f.index}]</Text>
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
        <Input
          className="mono"
          value={f.current}
          disabled={f.readonly}
          placeholder={empty ? "（未写入）" : ""}
          onChange={(e) => onChange(f.key, e.target.value)}
        />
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

function AreaCard({ area, onChange }: { area: FruArea; onChange: (key: string, v: string) => void }) {
  const dirtyN = area.fields.filter(isDirty).length;
  return (
    <Card
      className="paper-card"
      size="small"
      style={{ marginBottom: 14 }}
      title={<Space size={8}><Tag color="green" style={{ fontWeight: 700, marginInlineEnd: 0 }}>{area.badge}</Tag>{area.title}</Space>}
      extra={dirtyN > 0 ? <Tag color="warning" variant="filled">{dirtyN} 处改动</Tag> : <Text type="secondary" style={{ fontSize: 12 }}>无改动</Text>}
    >
      <Row gutter={20}>
        {area.fields.map((f) => (
          <Col span={12} key={f.key}>
            <FieldItem f={f} onChange={onChange} />
          </Col>
        ))}
      </Row>
    </Card>
  );
}

export function FruPage() {
  const { current } = useAppStore();
  const [areas, setAreas] = useState<FruArea[]>(initialAreas);
  const [wizardOpen, setWizardOpen] = useState(false);
  // 每次打开向导自增，作为 key 让向导重挂载、复位为预演阶段
  const [wizardKey, setWizardKey] = useState(0);
  const openWizard = () => {
    setWizardKey((k) => k + 1);
    setWizardOpen(true);
  };

  const onChange = (key: string, v: string) =>
    setAreas((prev) =>
      prev.map((a) => ({ ...a, fields: a.fields.map((f) => (f.key === key ? { ...f, current: v } : f)) })),
    );

  // dirty 派生
  const dirtyEdits: FieldEditDto[] = useMemo(
    () =>
      areas
        .flatMap((a) => a.fields)
        .filter(isDirty)
        .map((f) => ({ section: f.section, index: f.index, value: f.current })),
    [areas],
  );

  const conn = {
    host: current?.host ?? "10.20.30.40",
    user: current?.user ?? "Administrator",
    password: "demo",
    cipher: current?.cipher ?? 3,
  };
  const profileId = current?.profileId ?? "openbmc-ax";
  const fruId = current?.fruId ?? 0;

  return (
    <div>
      <Card className="paper-card" size="small" style={{ marginBottom: 14 }} styles={{ body: { padding: "10px 12px" } }}>
        <Flex align="center" gap={10} wrap="wrap">
          <Tag color="green" variant="filled" icon={<LinkOutlined />}>{conn.host} · {profileId}</Tag>
          <Divider type="vertical" />
          <Text type="secondary">FRU 槽位</Text>
          <Select
            size="small"
            style={{ width: 240 }}
            defaultValue={0}
            options={[
              { value: 0, label: "ID 0 — Builtin FRU（主板）" },
              { value: 1, label: "ID 1 — BMC Board" },
              { value: 2, label: "ID 2 — PSU 1" },
            ]}
          />
          <Button size="small" icon={<ReloadOutlined />} onClick={() => setAreas(initialAreas())}>读取</Button>
          <div style={{ flex: 1 }} />
          <Button
            type="primary"
            danger={dirtyEdits.length > 0}
            disabled={dirtyEdits.length === 0}
            icon={<ExperimentOutlined />}
            onClick={openWizard}
          >
            预演并写入（{dirtyEdits.length} 处改动）
          </Button>
        </Flex>
      </Card>

      {areas.map((a) => (
        <AreaCard key={a.key} area={a} onChange={onChange} />
      ))}

      <WriteWizard
        key={wizardKey}
        open={wizardOpen}
        conn={conn}
        profileId={profileId}
        fruId={fruId}
        edits={dirtyEdits}
        onClose={() => setWizardOpen(false)}
      />
    </div>
  );
}
