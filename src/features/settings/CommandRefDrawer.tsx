/** 命令清单 Drawer：应用内展示分节分 profile 的完整 ipmitool 命令（脱敏，替代指向 docs 的死链）。 */
import { useEffect, useState } from "react";
import { Drawer, Collapse, Typography, Tag, Space, Spin, App as AntApp } from "antd";
import { ApiOutlined } from "@ant-design/icons";
import { commandReference } from "../../api";
import type { CommandRefSection } from "../../types";

const { Text, Paragraph } = Typography;

export function CommandRefDrawer({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { message } = AntApp.useApp();
  const [sections, setSections] = useState<CommandRefSection[] | null>(null);

  // 打开时拉取（状态仅在 async 回调里设置）
  useEffect(() => {
    if (!open) return;
    let alive = true;
    commandReference()
      .then((s) => alive && setSections(s))
      .catch((e: unknown) => alive && message.error(String(e)));
    return () => {
      alive = false;
    };
  }, [open, message]);

  return (
    <Drawer
      open={open}
      onClose={onClose}
      width={680}
      title={<Space><ApiOutlined />完整命令清单</Space>}
    >
      <Paragraph type="secondary" style={{ fontSize: 12 }}>
        以下命令的连接参数用 <Text code className="mono">&lt;host&gt;</Text> 等占位，密码一律脱敏为
        <Text code className="mono"> ********</Text>；与工具实际执行同一构造逻辑。
      </Paragraph>
      {!sections ? (
        <div style={{ textAlign: "center", padding: "40px 0" }}><Spin /></div>
      ) : (
        <Collapse
          defaultActiveKey={sections.map((_, i) => String(i))}
          items={sections.map((sec, i) => ({
            key: String(i),
            label: <Text strong>{sec.title}</Text>,
            children: (
              <div>
                <Paragraph type="secondary" style={{ fontSize: 12, marginBottom: 10 }}>{sec.desc}</Paragraph>
                {sec.items.map((it, j) => (
                  <div key={j} style={{ marginBottom: 10 }}>
                    <Tag variant="filled" style={{ fontSize: 11, marginBottom: 4 }}>{it.label}</Tag>
                    <div className="cmd-block">{renderCmd(it.command)}</div>
                  </div>
                ))}
              </div>
            ),
          }))}
        />
      )}
    </Drawer>
  );
}

/** 把命令文本中的 ******** 高亮为脱敏样式。 */
function renderCmd(text: string) {
  const parts = text.split("********");
  return parts.map((p, i) => (
    <span key={i}>
      {p}
      {i < parts.length - 1 && <span className="pw">********</span>}
    </span>
  ));
}
