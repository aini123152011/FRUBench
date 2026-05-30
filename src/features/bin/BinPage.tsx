/** 离线 bin 编辑页：导入 bin → 解析全区字段（AreaEditor）→ 编辑 → 导出/整块写回。 */
import { useMemo, useState } from "react";
import { Card, Button, Space, Tag, Flex, Empty, App as AntApp, Alert } from "antd";
import { ImportOutlined, ExportOutlined, FileOutlined, InboxOutlined } from "@ant-design/icons";
import { open, save } from "@tauri-apps/plugin-dialog";
import { readFile, writeFile } from "@tauri-apps/plugin-fs";
import { decodeFruBin, encodeFruBin } from "../../api";
import { AreaEditor } from "../fru/AreaEditor";
import type { FruImageDto } from "../../types";
import { imageToAreas, applyFieldChange, applyMetaChange } from "./binMapping";

/** 统计草稿与原始的字段级差异数（含区级属性）。 */
function countDirty(draft: FruImageDto | null, original: FruImageDto | null): number {
  if (!draft || !original) return 0;
  let n = 0;
  for (const key of ["chassis", "board", "product"] as const) {
    const cur = draft[key]?.fields;
    const old = original[key]?.fields;
    if (cur && old) cur.forEach((f, i) => { if (old[i] && f.value !== old[i].value) n += 1; });
  }
  // 区级属性差异
  if (draft.chassis && original.chassis && draft.chassis.chassis_type !== original.chassis.chassis_type) n += 1;
  if (draft.board && original.board) {
    if (draft.board.mfg_minutes !== original.board.mfg_minutes) n += 1;
    if (draft.board.lang !== original.board.lang) n += 1;
  }
  if (draft.product && original.product && draft.product.lang !== original.product.lang) n += 1;
  return n;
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

  const dirtyCount = useMemo(() => countDirty(draft, original), [draft, original]);
  const areas = useMemo(
    () => (draft && original ? imageToAreas(draft, original) : []),
    [draft, original],
  );

  if (!draft || !original) {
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

      <AreaEditor
        areas={areas}
        onFieldChange={(areaKey, field, value) => {
          // 仅标准文本字段（section 非 null，有 index）走字段回写；区级属性走 onMetaChange。
          if (field.section !== null) setDraft((d) => (d ? applyFieldChange(d, areaKey, field.index, value) : d));
        }}
        onMetaChange={(areaKey, meta, value) => setDraft((d) => (d ? applyMetaChange(d, areaKey, meta, value) : d))}
      />
    </div>
  );
}
