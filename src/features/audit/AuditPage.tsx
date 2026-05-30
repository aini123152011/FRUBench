/** 历史审计页：列出写操作审计记录（来自后端 list_audit / SQLite write_audit）。 */
import { useEffect, useState } from "react";
import { Card, Table, Tag, Typography, Button, Space, Empty, App as AntApp } from "antd";
import { HistoryOutlined, ReloadOutlined } from "@ant-design/icons";
import { listAudit } from "../../api";
import type { AuditRecord } from "../../types";

const { Text } = Typography;

/** 结果标签：成功绿 / 读回不一致红 / 写失败红 / 锁回失败最高级红。 */
function ResultTag({ result }: { result: string }) {
  const map: Record<string, { color: string; label: string }> = {
    success: { color: "green", label: "成功" },
    verify_mismatch: { color: "error", label: "读回不一致" },
    write_failed: { color: "error", label: "写入失败" },
    lockback_failed: { color: "volcano", label: "锁回失败" },
  };
  const m = map[result] ?? { color: "default", label: result };
  return <Tag color={m.color} variant="filled">{m.label}</Tag>;
}

/** changed JSON 文本 → 紧凑展示（字段名列表）。 */
function ChangedSummary({ changed }: { changed: string }) {
  // 先在 try/catch 里只做解析（不构造 JSX），再在外面渲染
  let arr: { section?: string; index?: number; new?: string }[] | null = null;
  try {
    const parsed = JSON.parse(changed);
    if (Array.isArray(parsed)) arr = parsed;
  } catch {
    arr = null;
  }
  if (arr === null) {
    return <span className="mono" style={{ fontSize: 11 }}>{changed}</span>;
  }
  if (arr.length === 0) {
    return <Text type="secondary">—</Text>;
  }
  return (
    <Space size={4} wrap>
      {arr.map((c, i) => (
        <Tag key={i} variant="filled" style={{ fontSize: 11 }}>
          [{c.section},{c.index}] = {c.new}
        </Tag>
      ))}
    </Space>
  );
}

export function AuditPage() {
  const { message } = AntApp.useApp();
  const [records, setRecords] = useState<AuditRecord[]>([]);
  const [loading, setLoading] = useState(true);

  /** 拉取审计（事件处理器用；状态更新在 async 回调里）。 */
  const fetchAudit = () => {
    setLoading(true);
    listAudit(200)
      .then(setRecords)
      .catch((e: unknown) => message.error(String(e)))
      .finally(() => setLoading(false));
  };

  // 首次加载：仅在 async 回调里 setState（满足 set-state-in-effect 规则）
  useEffect(() => {
    let alive = true;
    listAudit(200)
      .then((rs) => alive && setRecords(rs))
      .catch(() => {})
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, []);

  const columns = [
    { title: "时间", dataIndex: "ts", width: 150, render: (v: string) => <span className="mono" style={{ fontSize: 12 }}>{v}</span> },
    { title: "主机", dataIndex: "host", width: 130, render: (v: string) => <span className="mono">{v}</span> },
    { title: "Profile", dataIndex: "profile", width: 130, render: (v: string) => <Tag variant="filled">{v}</Tag> },
    { title: "FRU", dataIndex: "fru_id", width: 56, align: "center" as const },
    { title: "改动字段", dataIndex: "changed", render: (v: string) => <ChangedSummary changed={v} /> },
    { title: "结果", dataIndex: "result", width: 110, render: (v: string) => <ResultTag result={v} /> },
    {
      title: "备份",
      dataIndex: "backup_path",
      width: 220,
      render: (v: string) => <Text type="secondary" className="mono" style={{ fontSize: 11 }} ellipsis={{ tooltip: v }}>{v}</Text>,
    },
  ];

  return (
    <Card
      className="paper-card"
      size="small"
      title={<Space><HistoryOutlined />历史审计</Space>}
      extra={<Button size="small" icon={<ReloadOutlined />} onClick={fetchAudit}>刷新</Button>}
    >
      <Table
        size="small"
        rowKey="id"
        loading={loading}
        columns={columns}
        dataSource={records}
        pagination={{ pageSize: 20, size: "small" }}
        locale={{ emptyText: <Empty image={Empty.PRESENTED_IMAGE_SIMPLE} description="暂无写操作记录" /> }}
        expandable={{
          rowExpandable: (r) => !!r.detail,
          expandedRowRender: (r) => <Text type="danger" style={{ fontSize: 12 }}>{r.detail}</Text>,
        }}
      />
    </Card>
  );
}
