/** Hook 编辑器：单个 Hook 的 IPMI raw / Redfish 两种表单切换。 */
import { Card, Radio, Switch, Space, Input, Select, Row, Col, Button, Alert, Tag, Typography, InputNumber } from "antd";
import { DeleteOutlined, AlertOutlined } from "@ant-design/icons";
import type { Hook, HookAction } from "../../types";

const { Text } = Typography;

/** IPMI raw 命令序列：内部用多行文本编辑（每行一条，空格分隔字节）。 */
function rawToText(commands: string[][]): string {
  return commands.map((c) => c.join(" ")).join("\n");
}
function textToRaw(text: string): string[][] {
  return text
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => l.split(/\s+/));
}

export function HookEditor({
  hook,
  onChange,
  onRemove,
}: {
  hook: Hook;
  onChange: (h: Hook) => void;
  onRemove: () => void;
}) {
  const setAction = (action: HookAction) => onChange({ ...hook, action });

  // 切换接口类型时给默认值
  const switchKind = (kind: "ipmi_raw" | "redfish") => {
    if (kind === hook.action.kind) return;
    if (kind === "ipmi_raw") {
      setAction({ kind: "ipmi_raw", commands: [] });
    } else {
      setAction({ kind: "redfish", method: "POST", action_url: "", etag_url: null, body: "", insecure: false });
    }
  };

  return (
    <Card
      size="small"
      style={{ marginBottom: 10 }}
      title={
        <Space wrap size={8}>
          <Radio.Group
            size="small"
            optionType="button"
            buttonStyle="solid"
            value={hook.phase}
            onChange={(e) => onChange({ ...hook, phase: e.target.value })}
            options={[{ label: "Pre 解锁", value: "Pre" }, { label: "Post 锁回", value: "Post" }]}
          />
          <Radio.Group
            size="small"
            value={hook.action.kind}
            onChange={(e) => switchKind(e.target.value)}
            options={[{ label: "IPMI raw", value: "ipmi_raw" }, { label: "Redfish", value: "redfish" }]}
          />
        </Space>
      }
      extra={<Button size="small" type="text" danger icon={<DeleteOutlined />} onClick={onRemove} />}
    >
      <div style={{ marginBottom: 12 }}>
        <Space size={8} wrap>
          <Switch size="small" checked={hook.must_run_on_failure} onChange={(v) => onChange({ ...hook, must_run_on_failure: v })} />
          <Text style={{ fontSize: 13 }}>失败时仍执行（must_run_on_failure）</Text>
          {hook.must_run_on_failure && <Tag color="volcano" variant="filled" icon={<AlertOutlined />}>关键路径</Tag>}
        </Space>
      </div>

      <div style={{ marginBottom: 12 }}>
        <Space size={8} wrap>
          <Text style={{ fontSize: 13 }}>适用槽位</Text>
          <Radio.Group
            size="small"
            value={hook.applies_to_fru === null || hook.applies_to_fru === undefined ? "all" : "one"}
            onChange={(e) => onChange({ ...hook, applies_to_fru: e.target.value === "all" ? null : 0 })}
            options={[{ label: "所有槽位", value: "all" }, { label: "指定 fru_id", value: "one" }]}
          />
          {hook.applies_to_fru !== null && hook.applies_to_fru !== undefined && (
            <InputNumber
              size="small"
              min={0}
              style={{ width: 90 }}
              value={hook.applies_to_fru}
              onChange={(v) => onChange({ ...hook, applies_to_fru: v ?? 0 })}
              addonBefore="fru"
            />
          )}
          <Text type="secondary" style={{ fontSize: 11 }}>（HuaKun 主板0走 Redfish、BMC板1走 GPIO）</Text>
        </Space>
      </div>

      {hook.action.kind === "ipmi_raw" ? (
        <div>
          <Text type="secondary" style={{ fontSize: 11 }}>IPMI raw 命令序列（每行一条，base 参数 -H/-U/-P 自动注入）</Text>
          <Input.TextArea
            className="mono"
            rows={3}
            style={{ marginTop: 4 }}
            value={rawToText(hook.action.commands)}
            placeholder={"0x3a 0x16 0x00\n0x3a 0x11 0x03 148"}
            onChange={(e) => setAction({ kind: "ipmi_raw", commands: textToRaw(e.target.value) })}
          />
        </div>
      ) : (
        <div>
          <Row gutter={10}>
            <Col span={6}>
              <Text type="secondary" style={{ fontSize: 11 }}>方法</Text>
              <Select
                style={{ width: "100%", marginTop: 4 }}
                value={hook.action.method}
                onChange={(v) => setAction({ ...(hook.action as Extract<HookAction, { kind: "redfish" }>), method: v })}
                options={["GET", "POST", "PATCH", "PUT"].map((m) => ({ value: m, label: m }))}
              />
            </Col>
            <Col span={18}>
              <Text type="secondary" style={{ fontSize: 11 }}>写操作 URL（action 端点）</Text>
              <Input
                className="mono"
                style={{ marginTop: 4 }}
                value={hook.action.action_url}
                placeholder="https://<bmc>/redfish/v1/Chassis/1/Oem/.../writeRegister"
                onChange={(e) => setAction({ ...(hook.action as Extract<HookAction, { kind: "redfish" }>), action_url: e.target.value })}
              />
            </Col>
          </Row>
          <div style={{ marginTop: 10 }}>
            <Text type="secondary" style={{ fontSize: 11 }}>ETag 资源 URL（可选，GET 取 ETag → 写请求带 If-Match；留空则不带）</Text>
            <Input
              className="mono"
              style={{ marginTop: 4 }}
              value={hook.action.etag_url ?? ""}
              placeholder="https://<bmc>/redfish/v1/Chassis/1"
              onChange={(e) => setAction({ ...(hook.action as Extract<HookAction, { kind: "redfish" }>), etag_url: e.target.value || null })}
            />
          </div>
          <div style={{ marginTop: 10 }}>
            <Text type="secondary" style={{ fontSize: 11 }}>请求体（JSON）</Text>
            <Input.TextArea
              className="mono"
              rows={2}
              style={{ marginTop: 4 }}
              value={hook.action.body ?? ""}
              placeholder='{"Value": 0}'
              onChange={(e) => setAction({ ...(hook.action as Extract<HookAction, { kind: "redfish" }>), body: e.target.value })}
            />
          </div>
          <Space size="large" wrap style={{ marginTop: 10 }}>
            <Space size={6}>
              <Switch
                size="small"
                checked={hook.action.insecure}
                onChange={(v) => setAction({ ...(hook.action as Extract<HookAction, { kind: "redfish" }>), insecure: v })}
              />
              <Text style={{ fontSize: 13 }}>允许自签证书</Text>
              {hook.action.insecure && <Tag color="orange" variant="filled">跳过证书校验</Tag>}
            </Space>
          </Space>
          <Alert style={{ marginTop: 10 }} type="info" showIcon message="Redfish 仅用于解锁/锁回写保护，不读写 FRU 数据。带 Oem 的 action 端点不能直接取 ETag，故 ETag 由独立资源 URL 提供。" />
        </div>
      )}
    </Card>
  );
}
