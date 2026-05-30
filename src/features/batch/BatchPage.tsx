/** 批量刷写页：导入 CSV → 预览（明文警示）→ 并发执行（实时进度）→ 逐机结果/重试。 */
import { useEffect, useRef, useState } from "react";
import {
  Card, Button, Space, Tag, Flex, Typography, Empty, Table, Alert, InputNumber, Progress, App as AntApp,
} from "antd";
import {
  ImportOutlined, ClusterOutlined, PlayCircleOutlined, InboxOutlined, WarningOutlined,
  DownloadOutlined,
} from "@ant-design/icons";
import { open, save } from "@tauri-apps/plugin-dialog";
import { readTextFile, writeTextFile } from "@tauri-apps/plugin-fs";
import { parseBatchCsv, executeBatch, onBatchProgress, batchCsvTemplate } from "../../api";
import type { BatchPreviewRow, ItemOutcome } from "../../types";

const { Text, Paragraph } = Typography;

/** 结局标签（与历史审计一致的分色）。 */
function ResultTag({ result }: { result: string }) {
  const map: Record<string, { color: string; label: string }> = {
    success: { color: "green", label: "成功" },
    verify_mismatch: { color: "error", label: "读回不一致" },
    write_failed: { color: "error", label: "写入失败" },
    lockback_failed: { color: "volcano", label: "锁回失败" },
    error: { color: "error", label: "错误" },
  };
  const m = map[result] ?? { color: "default", label: result };
  return <Tag color={m.color} variant="filled">{m.label}</Tag>;
}

export function BatchPage() {
  const { message } = AntApp.useApp();
  const [csvText, setCsvText] = useState<string | null>(null);
  const [path, setPath] = useState<string | null>(null);
  const [rows, setRows] = useState<BatchPreviewRow[]>([]);
  const [concurrency, setConcurrency] = useState(3);
  const [running, setRunning] = useState(false);
  const [outcomes, setOutcomes] = useState<Record<string, ItemOutcome>>({});
  const [done, setDone] = useState(0);
  const unlistenRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    return () => {
      unlistenRef.current?.();
    };
  }, []);

  const onImport = async () => {
    try {
      const sel = await open({ multiple: false, filters: [{ name: "CSV", extensions: ["csv"] }] });
      if (!sel || typeof sel !== "string") return;
      const text = await readTextFile(sel);
      const preview = await parseBatchCsv(text);
      setCsvText(text);
      setPath(sel);
      setRows(preview);
      setOutcomes({});
      setDone(0);
      message.success(`已解析 ${preview.length} 台`);
    } catch (e) {
      message.error(`导入失败：${String(e)}`);
    }
  };

  // 下载示例 CSV 模板（与后端解析契约同源）
  const onDownloadTemplate = async () => {
    try {
      const dest = await save({ defaultPath: "frubench-batch-template.csv", filters: [{ name: "CSV", extensions: ["csv"] }] });
      if (!dest) return;
      const text = await batchCsvTemplate();
      await writeTextFile(dest, text);
      message.success(`模板已保存：${dest}`);
    } catch (e) {
      message.error(`保存模板失败：${String(e)}`);
    }
  };

  const onExecute = async () => {
    if (!csvText) return;
    setRunning(true);
    setOutcomes({});
    setDone(0);
    // 订阅进度事件（实时更新逐机状态）
    unlistenRef.current = await onBatchProgress((o) => {
      setOutcomes((prev) => ({ ...prev, [o.host]: o }));
      setDone((n) => n + 1);
    });
    try {
      const all = await executeBatch(csvText, concurrency);
      const map: Record<string, ItemOutcome> = {};
      all.forEach((o) => (map[o.host] = o));
      setOutcomes(map);
      const ok = all.filter((o) => o.result === "success").length;
      message.success(`批量完成：${ok}/${all.length} 成功`);
    } catch (e) {
      message.error(`批量执行失败：${String(e)}`);
    } finally {
      setRunning(false);
      unlistenRef.current?.();
      unlistenRef.current = null;
    }
  };

  if (rows.length === 0) {
    return (
      <Card className="paper-card" size="small" title={<Space><ClusterOutlined />批量刷写</Space>}>
        <Empty image={<InboxOutlined style={{ fontSize: 48, color: "#bbb" }} />} description="导入 CSV 以批量刷写一批主机">
          <Space>
            <Button type="primary" icon={<ImportOutlined />} onClick={onImport}>导入 CSV</Button>
            <Button icon={<DownloadOutlined />} onClick={onDownloadTemplate}>下载模板</Button>
          </Space>
        </Empty>

        <Alert
          style={{ marginTop: 20 }}
          type="info"
          showIcon
          message="CSV 列说明"
          description={
            <div>
              <Paragraph style={{ marginBottom: 8 }}>
                必填列：<Text strong className="mono">host, user, password, profile, fru_id</Text>。
                字段列形如 <Text strong className="mono">c1 / b2 / p4</Text>（区+位置序，映射标准字段定位）；
                空单元格表示该机不改该字段。
              </Paragraph>
              <Table
                size="small"
                pagination={false}
                rowKey="col"
                columns={[
                  { title: "列名", dataIndex: "col", width: 110, render: (v: string) => <span className="mono">{v}</span> },
                  { title: "含义", dataIndex: "meaning" },
                ]}
                dataSource={[
                  { col: "host", meaning: "BMC 主机地址（必填）" },
                  { col: "user", meaning: "登录用户名（必填）" },
                  { col: "password", meaning: "明文密码（必填，仅内存执行时取用，用后请删除该 CSV）" },
                  { col: "profile", meaning: "BMC profile id，如 openbmc-ax / ibmc（必填）" },
                  { col: "fru_id", meaning: "FRU 槽位号，如 0（必填）" },
                  { col: "c0 / c1", meaning: "机箱 Chassis 字段（料号 / 序列号）" },
                  { col: "b0…b6", meaning: "主板 Board 字段（厂商 / 产品 / 序列号 / 料号…）" },
                  { col: "p0…p8", meaning: "产品 Product 字段（厂商 / 名称 / 序列号 / 资产标签…）" },
                ]}
              />
              <Paragraph type="warning" style={{ marginTop: 8, marginBottom: 0 }}>
                <WarningOutlined /> 模板含明文密码占位，请填入真实密码后导入；执行完毕及时删除该 CSV，避免明文泄露。
              </Paragraph>
            </div>
          }
        />
      </Card>
    );
  }

  const hasPlaintext = rows.some((r) => r.has_password);
  const failed = Object.values(outcomes).filter((o) => o.result !== "success");

  const columns = [
    { title: "主机", dataIndex: "host", render: (v: string) => <span className="mono">{v}</span> },
    { title: "用户", dataIndex: "user", width: 110 },
    { title: "Profile", dataIndex: "profile_id", width: 130, render: (v: string) => <Tag variant="filled">{v}</Tag> },
    { title: "FRU", dataIndex: "fru_id", width: 56, align: "center" as const },
    { title: "改动数", dataIndex: "edit_count", width: 70, align: "center" as const },
    {
      title: "密码",
      dataIndex: "has_password",
      width: 80,
      render: (v: boolean) => (v ? <Tag color="orange" variant="filled">●●●●</Tag> : <Tag variant="filled">无</Tag>),
    },
    {
      title: "状态",
      width: 120,
      render: (_: unknown, r: BatchPreviewRow) => {
        const o = outcomes[r.host];
        if (o) return <ResultTag result={o.result} />;
        if (running) return <Tag variant="filled">等待/执行中</Tag>;
        return <Text type="secondary">未执行</Text>;
      },
    },
  ];

  return (
    <div>
      <Card className="paper-card" size="small" style={{ marginBottom: 14 }} styles={{ body: { padding: "10px 12px" } }}>
        <Flex align="center" gap={10} wrap="wrap">
          <Tag color="green" variant="filled" icon={<ClusterOutlined />}>{path}（{rows.length} 台）</Tag>
          <Button size="small" icon={<ImportOutlined />} disabled={running} onClick={onImport}>重新导入</Button>
          <div style={{ flex: 1 }} />
          <Text type="secondary">并发</Text>
          <InputNumber size="small" min={1} max={16} value={concurrency} disabled={running} onChange={(v) => setConcurrency(v ?? 3)} style={{ width: 64 }} />
          <Button type="primary" danger icon={<PlayCircleOutlined />} loading={running} onClick={onExecute}>
            执行批量刷写
          </Button>
        </Flex>
      </Card>

      {hasPlaintext && (
        <Alert
          style={{ marginBottom: 14 }}
          type="warning"
          showIcon
          icon={<WarningOutlined />}
          message="CSV 含明文密码"
          description="该 CSV 内联了明文密码，仅在执行时于内存取用，不写入日志/审计。执行完成后请及时删除该 CSV 文件，避免明文密码泄露。"
        />
      )}

      {running && (
        <Progress percent={Math.round((done / rows.length) * 100)} status="active" style={{ marginBottom: 14 }} />
      )}

      {!running && failed.length > 0 && (
        <Alert
          style={{ marginBottom: 14 }}
          type="error"
          showIcon
          message={`${failed.length} 台未成功`}
          description="失败项需人工核查（读回不一致/锁回失败等不自动重试）。修正后可重新导入并再次执行，或单独处理失败主机。"
        />
      )}

      <Card className="paper-card" size="small">
        <Table
          size="small"
          rowKey="host"
          columns={columns}
          dataSource={rows}
          pagination={{ pageSize: 20, size: "small" }}
          expandable={{
            rowExpandable: (r) => !!outcomes[r.host]?.detail,
            expandedRowRender: (r) => <Text type="danger" style={{ fontSize: 12 }}>{outcomes[r.host]?.detail}</Text>,
          }}
        />
      </Card>
    </div>
  );
}
