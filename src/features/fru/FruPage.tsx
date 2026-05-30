/** FRU 读写页：槽位选择 + 全区全字段编辑（AreaEditor）+ 命令预演 + 三态结果。 */
import { useEffect, useMemo, useState } from "react";
import { Card, Select, Button, Tag, Flex, Typography, Divider } from "antd";
import { ReloadOutlined, ExperimentOutlined, LinkOutlined } from "@ant-design/icons";
import { initialAreasFor } from "./fruData";
import { AreaEditor } from "./AreaEditor";
import { deriveEdits, type AreaModel, type AreaFieldModel } from "./areaModel";
import { WriteWizard } from "./WriteWizard";
import { useAppStore } from "../../stores/appStore";

const { Text } = Typography;

export function FruPage() {
  const { current } = useAppStore();
  const profileId = current?.profileId ?? "openbmc-ax";
  const fruId = current?.fruId ?? 0;

  const [areas, setAreas] = useState<AreaModel[]>(() => initialAreasFor(profileId));
  const [wizardOpen, setWizardOpen] = useState(false);
  // 每次打开向导自增，作为 key 让向导重挂载、复位为预演阶段
  const [wizardKey, setWizardKey] = useState(0);

  // profile 变化时重载区模型（OEM 区随之增减）
  useEffect(() => {
    setAreas(initialAreasFor(profileId));
  }, [profileId]);

  const openWizard = () => {
    setWizardKey((k) => k + 1);
    setWizardOpen(true);
  };

  /** 字段值变更（按区 key + 字段 key 定位）。 */
  const onFieldChange = (areaKey: string, field: AreaFieldModel, value: string) =>
    setAreas((prev) =>
      prev.map((a) =>
        a.key !== areaKey
          ? a
          : { ...a, fields: a.fields.map((f) => (f.key === field.key ? { ...f, current: value } : f)) },
      ),
    );

  /** 区级属性变更（Chassis Type / 制造日期 / Language）：演示态无需额外处理——
   *  这些控件的值即对应字段 current，已由 onFieldChange 写入。故不传 onMetaChange。 */

  // dirty 派生（仅标准 section 字段进写入契约）
  const dirtyEdits = useMemo(() => deriveEdits(areas), [areas]);

  const conn = {
    host: current?.host ?? "10.20.30.40",
    user: current?.user ?? "Administrator",
    password: "demo",
    cipher: current?.cipher ?? 3,
  };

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
          <Button size="small" icon={<ReloadOutlined />} onClick={() => setAreas(initialAreasFor(profileId))}>读取</Button>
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

      <AreaEditor areas={areas} onFieldChange={onFieldChange} />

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
