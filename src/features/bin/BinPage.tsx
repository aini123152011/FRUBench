/** 离线 bin 编辑页：导入 bin → 解析三区字段 → 编辑 → 导出/整块写回。 */
import { useMemo, useState } from "react";
import {
  Card, Button, Space, Tag, Flex, Typography, Empty, Input, Row, Col, Tooltip, App as AntApp, Alert,
} from "antd";
import {
  ImportOutlined, ExportOutlined, EditOutlined, FileOutlined, InboxOutlined,
} from "@ant-design/icons";
import { open, save } from "@tauri-apps/plugin-dialog";
import { readFile, writeFile } from "@tauri-apps/plugin-fs";
import { decodeFruBin, encodeFruBin } from "../../api";
import type { FieldDto, FruImageDto } from "../../types";

const { Text, Paragraph } = Typography;

/** 区字段的中文标签（按位置序，对应 §1.3）。 */
const LABELS: Record<"chassis" | "board" | "product", string[]> = {
  chassis: ["Chassis Part Number", "Chassis Serial"],
  board: ["Board Mfg", "Board Product", "Board Serial", "Board Part Number", "Board FRU File ID"],
  product: ["Product Manufacturer", "Product Name", "Product Part Number", "Product Version", "Product Serial", "Product Asset Tag", "Product FRU File ID"],
};
const AREA_BADGE = { chassis: "C", board: "B", product: "P" } as const;
const AREA_TITLE = { chassis: "机箱 Chassis", board: "主板 Board", product: "产品 Product" } as const;

type AreaKey = "chassis" | "board" | "product";

/** 取某区字段数组（DTO）。 */
function areaFields(img: FruImageDto | null, key: AreaKey): FieldDto[] | null {
  if (!img) return null;
  const a = img[key];
  return a ? a.fields : null;
}

export function BinPage() {
  const { message } = AntApp.useApp();
  const [path, setPath] = useState<string | null>(null);
  const [original, setOriginal] = useState<FruImageDto | null>(null);
  const [draft, setDraft] = useState<FruImageDto | null>(null);
  const [busy, setBusy] = useState(false);

  // 导入：选文件 → 读字节 → 解析
  const onImport = async () => {
    try {
      const sel = await open({ multiple: false, filters: [{ name: "FRU bin", extensions: ["bin"] }] });
      if (!sel || typeof sel !== "string") return;
      setBusy(true);
      const bytes = await readFile(sel);
      const img = await decodeFruBin(bytes);
      setPath(sel);
      setOriginal(img);
      setDraft(structuredClone(img));
      message.success(`已解析：${sel}`);
    } catch (e) {
      message.error(`导入失败：${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const setField = (key: AreaKey, idx: number, value: string) => {
    setDraft((d) => {
      if (!d) return d;
      const next = structuredClone(d);
      const a = next[key];
      if (a && a.fields[idx]) a.fields[idx] = { ...a.fields[idx], value };
      return next;
    });
  };

  // 导出：重建字节 → 另存
  const onExport = async () => {
    if (!draft) return;
    try {
      const dest = await save({ defaultPath: path ?? "fru.bin", filters: [{ name: "FRU bin", extensions: ["bin"] }] });
      if (!dest) return;
      setBusy(true);
      const bytes = await encodeFruBin(draft);
      await writeFile(dest, bytes);
      message.success(`已导出：${dest}`);
    } catch (e) {
      message.error(`导出失败：${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  // dirty 数（与解析原值比较）
  const dirtyCount = useMemo(() => {
    if (!draft || !original) return 0;
    let n = 0;
    for (const key of ["chassis", "board", "product"] as AreaKey[]) {
      const cur = areaFields(draft, key);
      const old = areaFields(original, key);
      if (!cur || !old) continue;
      cur.forEach((f, i) => {
        if (old[i] && f.value !== old[i].value) n += 1;
      });
    }
    return n;
  }, [draft, original]);

  if (!draft) {
    return (
      <Card className="paper-card" size="small" title={<Space><FileOutlined />离线 bin 编辑</Space>}>
        <Empty
          image={<InboxOutlined style={{ fontSize: 48, color: "#bbb" }} />}
          description="导入一个 FRU .bin 文件以解析、编辑、导出"
        >
          <Button type="primary" icon={<ImportOutlined />} loading={busy} onClick={onImport}>导入 bin</Button>
        </Empty>
      </Card>
    );
  }

  return (
    <div>
      <Card className="paper-card" size="small" style={{ marginBottom: 14 }} styles={{ body: { padding: "10px 12px" } }}>
        <Flex align="center" gap={10} wrap="wrap">
          <Tag color="green" variant="filled" icon={<FileOutlined />}>{path}</Tag>
          <Button size="small" icon={<ImportOutlined />} loading={busy} onClick={onImport}>重新导入</Button>
          <div style={{ flex: 1 }} />
          <Button icon={<ExportOutlined />} loading={busy} disabled={dirtyCount === 0} onClick={onExport}>
            导出 bin（{dirtyCount} 处改动）
          </Button>
        </Flex>
      </Card>

      <Alert
        style={{ marginBottom: 14 }}
        type="info"
        showIcon
        message="离线编辑只改本地 bin 文件并重算 checksum，不触碰任何设备。整块写回 BMC 在 FRU 读写页用「整块写」（PR4 后续接入）。"
      />

      {(["chassis", "board", "product"] as AreaKey[]).map((key) => {
        const cur = areaFields(draft, key);
        const old = areaFields(original, key);
        if (!cur) return null;
        const dn = cur.filter((f, i) => old?.[i] && f.value !== old[i].value).length;
        return (
          <Card
            key={key}
            className="paper-card"
            size="small"
            style={{ marginBottom: 14 }}
            title={<Space size={8}><Tag color="blue" style={{ fontWeight: 700, marginInlineEnd: 0 }}>{AREA_BADGE[key]}</Tag>{AREA_TITLE[key]}</Space>}
            extra={dn > 0 ? <Tag color="warning" variant="filled">{dn} 处改动</Tag> : <Text type="secondary" style={{ fontSize: 12 }}>无改动</Text>}
          >
            <Row gutter={20}>
              {cur.map((f, i) => {
                const label = LABELS[key][i] ?? `自定义字段 ${i}`;
                const dirty = old?.[i] ? f.value !== old[i].value : false;
                return (
                  <Col span={12} key={i}>
                    <div style={{ marginBottom: 12 }}>
                      <div style={{ marginBottom: 4 }}>
                        <Space size={4} wrap>
                          <span style={{ fontSize: 13 }}>{label}</span>
                          <Text type="secondary" className="mono" style={{ fontSize: 10.5 }}>[{key[0]},{i}]</Text>
                          {dirty && <Tag color="warning" variant="filled" icon={<EditOutlined />} style={{ fontSize: 10, lineHeight: "16px" }}>已改</Tag>}
                          {f.type_code !== 3 && (
                            <Tooltip title="非 8-bit ASCII 字段（导出统一按 ASCII 重写）">
                              <Tag variant="filled" style={{ fontSize: 10, lineHeight: "16px" }}>type {f.type_code}</Tag>
                            </Tooltip>
                          )}
                        </Space>
                      </div>
                      <div className={dirty ? "fru-dirty" : ""}>
                        <Input className="mono" value={f.value} onChange={(e) => setField(key, i, e.target.value)} />
                      </div>
                      {dirty && old?.[i] && (
                        <div style={{ marginTop: 3 }}>
                          <Text type="secondary" style={{ fontSize: 11 }}>原值 </Text>
                          <Text delete type="secondary" className="mono" style={{ fontSize: 11 }}>{old[i].value || "（空）"}</Text>
                        </div>
                      )}
                    </div>
                  </Col>
                );
              })}
            </Row>
            {cur.length === 0 && <Paragraph type="secondary" style={{ fontSize: 12, margin: 0 }}>该区无字段。</Paragraph>}
          </Card>
        );
      })}
    </div>
  );
}
