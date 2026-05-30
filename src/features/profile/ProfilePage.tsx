/** BMC 适配页：列表（内置可调 Hook/cipher，字段写方式锁定 + 自定义全可编辑）+ 编辑抽屉。 */
import { useEffect, useState } from "react";
import {
  Card, Table, Button, Space, Tag, Alert, Drawer, Form, Input, InputNumber, Select,
  Divider, Typography, Tooltip, Modal, App as AntApp,
} from "antd";
import {
  ProfileOutlined, PlusOutlined, CopyOutlined, EditOutlined, DeleteOutlined, LockOutlined, ApiOutlined,
  UndoOutlined,
} from "@ant-design/icons";
import { listProfiles, addProfile, updateProfile, deleteProfile, resetProfile } from "../../api";
import { HookEditor } from "./HookEditor";
import type { Hook, Profile } from "../../types";

const { Text, Paragraph } = Typography;

function emptyProfile(): Profile {
  return {
    id: "",
    display_name: "",
    field_write: "StandardFieldEdit",
    supports_block_write: true,
    default_cipher: 3,
    hooks: [],
    builtin: false,
  };
}

export function ProfilePage() {
  const { message } = AntApp.useApp();
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [draft, setDraft] = useState<Profile>(emptyProfile());
  const [isNew, setIsNew] = useState(true);

  const reload = () => listProfiles().then(setProfiles).catch(() => setProfiles([]));
  useEffect(() => { reload(); }, []);

  const openClone = async (src: Profile) => {
    // 克隆：本地构造草稿（id 待用户改），保存时调 cloneProfile
    setDraft({ ...src, id: `${src.id}-copy`, display_name: `${src.display_name} 副本`, builtin: false });
    setIsNew(true);
    setDrawerOpen(true);
  };
  const openEdit = (p: Profile) => { setDraft({ ...p }); setIsNew(false); setDrawerOpen(true); };
  const openNew = () => { setDraft(emptyProfile()); setIsNew(true); setDrawerOpen(true); };

  const save = async () => {
    try {
      if (isNew) await addProfile(draft);
      else await updateProfile(draft);
      message.success("已保存");
      setDrawerOpen(false);
      reload();
    } catch (e) {
      message.error(String(e));
    }
  };

  const confirmDelete = (p: Profile) =>
    Modal.confirm({
      title: "删除自定义 Profile？",
      content: p.display_name,
      okText: "删除",
      okButtonProps: { danger: true },
      cancelText: "取消",
      onOk: async () => {
        try { await deleteProfile(p.id); message.success("已删除"); reload(); }
        catch (e) { message.error(String(e)); }
      },
    });

  const confirmReset = (p: Profile) =>
    Modal.confirm({
      title: "恢复为出厂默认？",
      content: `${p.display_name} 的 Hook、默认 cipher 等将还原到内置默认值。`,
      okText: "恢复默认",
      cancelText: "取消",
      onOk: async () => {
        try { await resetProfile(p.id); message.success("已恢复默认"); reload(); }
        catch (e) { message.error(String(e)); }
      },
    });

  const columns = [
    {
      title: "名称",
      dataIndex: "display_name",
      render: (v: string, r: Profile) => (
        <Space size={6}>
          <Text strong>{v}</Text>
          {r.builtin ? <Tag variant="filled" icon={<LockOutlined />}>内置</Tag> : <Tag color="blue" variant="filled">自定义</Tag>}
        </Space>
      ),
    },
    { title: "ID", dataIndex: "id", render: (v: string) => <span className="mono" style={{ fontSize: 12 }}>{v}</span> },
    {
      title: "字段写方式",
      dataIndex: "field_write",
      render: (v: string) => <span className="mono" style={{ fontSize: 11.5 }}>{v === "HuaweiOemRaw" ? "OEM raw 0x30 0x90" : "fru edit field"}</span>,
    },
    { title: "默认 Cipher", dataIndex: "default_cipher", width: 96, align: "center" as const, render: (v: number) => <span className="mono">{v}</span> },
    {
      title: "Hook",
      dataIndex: "hooks",
      width: 70,
      align: "center" as const,
      render: (h: Hook[]) => (h.length ? <Tag color="purple" variant="filled">{h.length}</Tag> : <Text type="secondary">—</Text>),
    },
    {
      title: "操作",
      width: 240,
      render: (_: unknown, r: Profile) => (
        <Space size={4}>
          <Tooltip title="克隆为新的自定义 Profile">
            <Button size="small" icon={<CopyOutlined />} onClick={() => openClone(r)}>克隆</Button>
          </Tooltip>
          <Button size="small" icon={<EditOutlined />} onClick={() => openEdit(r)}>编辑</Button>
          {r.builtin ? (
            <Tooltip title="恢复为出厂默认">
              <Button size="small" icon={<UndoOutlined />} onClick={() => confirmReset(r)}>恢复默认</Button>
            </Tooltip>
          ) : (
            <Button size="small" danger icon={<DeleteOutlined />} onClick={() => confirmDelete(r)}>删除</Button>
          )}
        </Space>
      ),
    },
  ];

  const setHook = (i: number, h: Hook) => setDraft((d) => ({ ...d, hooks: d.hooks.map((x, j) => (j === i ? h : x)) }));
  const addHook = () =>
    setDraft((d) => ({ ...d, hooks: [...d.hooks, { phase: "Pre", must_run_on_failure: false, applies_to_fru: null, action: { kind: "ipmi_raw", commands: [] } }] }));
  const removeHook = (i: number) => setDraft((d) => ({ ...d, hooks: d.hooks.filter((_, j) => j !== i) }));

  return (
    <Card className="paper-card" size="small" title={<Space><ProfileOutlined />BMC 适配</Space>} extra={<Button type="primary" icon={<PlusOutlined />} onClick={openNew}>新建 Profile</Button>}>
      <Alert
        style={{ marginBottom: 12 }}
        type="info"
        showIcon
        message="内置 Profile 可调整写保护 Hook、默认 cipher 与名称，但「字段写方式」锁定（防止误改高危写命令）；可随时「恢复默认」。内置不可删除，如需独立版本可「克隆」为自定义。"
      />
      <Table size="small" rowKey="id" columns={columns} dataSource={profiles} pagination={false} />

      <Drawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        width={600}
        title={isNew ? "新建 / 克隆 Profile" : `编辑 · ${draft.display_name}${draft.builtin ? "（内置）" : ""}`}
        extra={<Space><Button onClick={() => setDrawerOpen(false)}>取消</Button><Button type="primary" onClick={save}>保存</Button></Space>}
      >
        <Form layout="vertical">
          <Form.Item label="Profile ID" required extra={draft.builtin ? "内置标识不可更改" : "稳定标识，用于配置存储"}>
            <Input className="mono" value={draft.id} disabled={draft.builtin} placeholder="my-custom-bmc" onChange={(e) => setDraft({ ...draft, id: e.target.value })} />
          </Form.Item>
          <Form.Item label="显示名称" required>
            <Input value={draft.display_name} placeholder="我的定制 Profile" onChange={(e) => setDraft({ ...draft, display_name: e.target.value })} />
          </Form.Item>
          <Space size={16} style={{ display: "flex" }}>
            <Form.Item label="字段写方式" style={{ flex: 1 }} extra={draft.builtin ? "内置锁定，不可修改" : undefined}>
              <Select
                value={draft.field_write}
                disabled={draft.builtin}
                onChange={(v) => setDraft({ ...draft, field_write: v })}
                options={[
                  { value: "StandardFieldEdit", label: "标准 fru edit field" },
                  { value: "HuaweiOemRaw", label: "华为 OEM raw 0x30 0x90" },
                ]}
              />
            </Form.Item>
            <Form.Item label="默认 Cipher" style={{ width: 130 }}>
              <InputNumber className="mono" style={{ width: "100%" }} min={0} max={17} value={draft.default_cipher} onChange={(v) => setDraft({ ...draft, default_cipher: v ?? 3 })} />
            </Form.Item>
          </Space>
        </Form>

        <Divider titlePlacement="start" plain><Space size={6}><ApiOutlined />写保护 Hook（{draft.hooks.length}）</Space></Divider>
        <Paragraph type="secondary" style={{ fontSize: 12 }}>写入前后解除/恢复写保护，按列表顺序执行；Post 锁回建议开启「失败时仍执行」。</Paragraph>
        {draft.hooks.map((h, i) => (
          <HookEditor key={i} hook={h} onChange={(nh) => setHook(i, nh)} onRemove={() => removeHook(i)} />
        ))}
        <Button block type="dashed" icon={<PlusOutlined />} onClick={addHook}>添加 Hook</Button>
      </Drawer>
    </Card>
  );
}
