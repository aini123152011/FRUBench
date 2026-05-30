/** 回写恢复向导：整块写回 BMC 的预演确认（fru write）。执行待真机联调。 */
import { useEffect, useState } from "react";
import { Modal, Steps, Tag, Space, Flex, Button, Typography, Spin, Alert } from "antd";
import {
  RollbackOutlined, WarningOutlined, EditOutlined, AlertOutlined,
} from "@ant-design/icons";
import { buildRestorePlan } from "../../api";
import type { Connection, PlanStep } from "../../types";

const { Text, Paragraph } = Typography;

/** 把命令文本中的 ******** 高亮为脱敏样式。 */
function renderCmd(text: string) {
  const parts = text.split("********");
  return (
    <div className="cmd-block">
      {parts.map((p, i) => (
        <span key={i}>
          {p}
          {i < parts.length - 1 && <span className="pw">********</span>}
        </span>
      ))}
    </div>
  );
}

export function RestoreWizard({
  open, conn, fruId, backupName, onClose,
}: {
  open: boolean;
  conn: Connection;
  fruId: number;
  backupName: string;
  onClose: () => void;
}) {
  const [steps, setSteps] = useState<PlanStep[] | null>(null);
  const [err, setErr] = useState<string | null>(null);

  // 拉取脱敏预演（父用 key 重挂载复位；状态仅在 async 回调里设置）
  useEffect(() => {
    let alive = true;
    buildRestorePlan(conn, fruId, backupName)
      .then((s) => alive && (setSteps(s), setErr(null)))
      .catch((e: unknown) => alive && (setSteps(null), setErr(String(e))));
    return () => {
      alive = false;
    };
  }, [conn, fruId, backupName]);

  const visibleSteps = open ? steps : null;

  return (
    <Modal
      open={open}
      width={720}
      onCancel={onClose}
      maskClosable={false}
      title={
        <Space>
          <RollbackOutlined />
          回写恢复 · 预演确认
          <Text type="secondary" style={{ fontSize: 12, fontWeight: 400 }}>{conn.host} · fru_id {fruId}</Text>
        </Space>
      }
      footer={
        <Flex justify="space-between" align="center">
          <Text type="secondary" style={{ fontSize: 12 }}>整块写回会覆盖当前 FRU 全部内容 · 密码已脱敏</Text>
          <Space>
            <Button onClick={onClose}>关闭</Button>
            <Button type="primary" danger icon={<WarningOutlined />} disabled title="真机执行待联调">
              确认回写（待真机）
            </Button>
          </Space>
        </Flex>
      }
    >
      <div style={{ maxHeight: "56vh", overflow: "auto", paddingRight: 4 }}>
        <Alert
          style={{ marginBottom: 14 }}
          type="warning"
          showIcon
          icon={<AlertOutlined />}
          message="整块写回是高危操作"
          description={
            <Paragraph style={{ marginBottom: 0 }}>
              将用备份 <Text strong className="mono">{backupName}</Text> 整块覆盖 fru_id {fruId} 的当前内容。
              下方为脱敏预演命令；真实执行（接 ipmitool）待真机联调，当前仅展示预演。
            </Paragraph>
          }
        />
        {err && <Text type="danger">{err}</Text>}
        {!visibleSteps && !err && <Spin />}
        {visibleSteps && (
          <Steps
            direction="vertical"
            size="small"
            items={visibleSteps.map((s) => ({
              status: "wait" as const,
              icon: <EditOutlined />,
              title: (
                <Space size={6}>
                  {s.desc}
                  <Tag color="gold" variant="filled" style={{ fontSize: 10 }}>整块写回</Tag>
                </Space>
              ),
              description: (
                <div style={{ paddingBottom: 6 }}>
                  {s.commands.map((c, i) => (
                    <div key={i} style={{ marginTop: i ? 4 : 6 }}>{renderCmd(c)}</div>
                  ))}
                </div>
              ),
            }))}
          />
        )}
      </div>
    </Modal>
  );
}
