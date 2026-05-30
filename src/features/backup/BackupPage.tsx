/** 备份/恢复页：集中列出历史备份 bin → 查看（decode 只读）→ 回写恢复（预演确认）。 */
import { useEffect, useMemo, useState } from "react";
import {
  Row, Col, Card, Table, Input, Button, Space, Tag, Typography, Empty, Spin, App as AntApp,
} from "antd";
import {
  SaveOutlined, ReloadOutlined, SearchOutlined, EyeOutlined, RollbackOutlined, FileOutlined,
} from "@ant-design/icons";
import { listBackups, readBackup, decodeFruBin } from "../../api";
import { AreaEditor } from "../fru/AreaEditor";
import { imageToAreas } from "../bin/binMapping";
import { RestoreWizard } from "./RestoreWizard";
import { useAppStore } from "../../stores/appStore";
import type { BackupFile, FruImageDto } from "../../types";

const { Text } = Typography;

/** UNIX 秒 → 本地时间字符串（0/未知显示 —）。 */
function fmtTime(sec: number): string {
  if (!sec) return "—";
  return new Date(sec * 1000).toLocaleString();
}

/** 字节大小 → 人类可读。 */
function fmtSize(n: number): string {
  if (n < 1024) return `${n} B`;
  return `${(n / 1024).toFixed(1)} KB`;
}

export function BackupPage() {
  const { message } = AntApp.useApp();
  const { current } = useAppStore();
  const [files, setFiles] = useState<BackupFile[]>([]);
  const [loading, setLoading] = useState(true);
  const [keyword, setKeyword] = useState("");
  const [selected, setSelected] = useState<BackupFile | null>(null);
  const [image, setImage] = useState<FruImageDto | null>(null);
  const [viewing, setViewing] = useState(false);
  const [restoreOpen, setRestoreOpen] = useState(false);
  const [restoreKey, setRestoreKey] = useState(0);

  // 首次加载备份列表（仅在 async 回调里 setState）
  useEffect(() => {
    let alive = true;
    listBackups()
      .then((fs) => alive && setFiles(fs))
      .catch(() => {})
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, []);

  const refresh = () => {
    setLoading(true);
    listBackups()
      .then(setFiles)
      .catch((e: unknown) => message.error(String(e)))
      .finally(() => setLoading(false));
  };

  // 查看：读字节 → decode → 只读区视图
  const view = async (f: BackupFile) => {
    setSelected(f);
    setImage(null);
    setViewing(true);
    try {
      const bytes = await readBackup(f.path);
      const img = await decodeFruBin(bytes);
      setImage(img);
    } catch (e) {
      message.error(`解析备份失败：${String(e)}`);
      setImage(null);
    } finally {
      setViewing(false);
    }
  };

  const openRestore = () => {
    setRestoreKey((k) => k + 1);
    setRestoreOpen(true);
  };

  const filtered = useMemo(
    () => files.filter((f) => f.name.toLowerCase().includes(keyword.trim().toLowerCase())),
    [files, keyword],
  );

  const areas = useMemo(() => (image ? imageToAreas(image, image) : []), [image]);

  const columns = [
    { title: "备份文件", dataIndex: "name", render: (v: string) => <span className="mono" style={{ fontSize: 12 }}>{v}</span> },
    { title: "大小", dataIndex: "size", width: 84, render: (v: number) => <Text type="secondary" style={{ fontSize: 12 }}>{fmtSize(v)}</Text> },
    { title: "时间", dataIndex: "modified", width: 168, render: (v: number) => <Text type="secondary" style={{ fontSize: 12 }}>{fmtTime(v)}</Text> },
    {
      title: "操作",
      width: 80,
      render: (_: unknown, f: BackupFile) => (
        <Button size="small" icon={<EyeOutlined />} onClick={() => view(f)}>查看</Button>
      ),
    },
  ];

  return (
    <Row gutter={16} wrap={false}>
      <Col flex="auto" style={{ minWidth: 0 }}>
        <Card
          className="paper-card"
          size="small"
          title={<Space><SaveOutlined />历史备份</Space>}
          extra={<Button size="small" icon={<ReloadOutlined />} onClick={refresh}>刷新</Button>}
        >
          <Input
            allowClear
            prefix={<SearchOutlined />}
            placeholder="按文件名检索（主机 / fru_id / 时间戳）"
            value={keyword}
            onChange={(e) => setKeyword(e.target.value)}
            style={{ marginBottom: 12 }}
          />
          <Table
            size="small"
            rowKey="path"
            loading={loading}
            columns={columns}
            dataSource={filtered}
            pagination={{ pageSize: 12, size: "small" }}
            rowClassName={(f) => (selected?.path === f.path ? "recent-item" : "")}
            locale={{
              emptyText: (
                <Empty
                  image={Empty.PRESENTED_IMAGE_SIMPLE}
                  description="暂无备份。FRU 写入/批量刷写会在写前自动备份整块 bin，备份永不自动删除。"
                />
              ),
            }}
          />
        </Card>
      </Col>

      <Col flex="460px">
        <Card
          className="paper-card"
          size="small"
          title={<Space><FileOutlined />{selected ? <span className="mono" style={{ fontSize: 12 }}>{selected.name}</span> : "备份详情"}</Space>}
          extra={
            selected && image ? (
              <Button size="small" danger icon={<RollbackOutlined />} onClick={openRestore}>回写恢复</Button>
            ) : null
          }
        >
          {!selected && (
            <Empty image={Empty.PRESENTED_IMAGE_SIMPLE} description="选择左侧备份后在此查看其字段内容" />
          )}
          {selected && viewing && (
            <div style={{ textAlign: "center", padding: "40px 0" }}><Spin /></div>
          )}
          {selected && !viewing && image && (
            <div style={{ maxHeight: "calc(100vh - 230px)", overflow: "auto", paddingRight: 4 }}>
              <Tag color="green" variant="filled" style={{ marginBottom: 10 }}>只读 · 解析自备份 bin</Tag>
              <AreaEditor areas={areas} onFieldChange={() => {}} readonly />
            </div>
          )}
          {selected && !viewing && !image && (
            <Empty image={Empty.PRESENTED_IMAGE_SIMPLE} description="该备份无法解析为 FRU 结构" />
          )}
        </Card>
      </Col>

      {selected && (
        <RestoreWizard
          key={restoreKey}
          open={restoreOpen}
          conn={{
            host: current?.host ?? "10.20.30.40",
            user: current?.user ?? "Administrator",
            password: "demo",
            cipher: current?.cipher ?? 3,
          }}
          fruId={current?.fruId ?? 0}
          backupName={selected.name}
          onClose={() => setRestoreOpen(false)}
        />
      )}
    </Row>
  );
}
