/** 设置页：横向 Tabs —— ipmitool 路径 / 凭据管理 / 升级检测 / 关于·帮助。 */
import { Card, Tabs, Form, Input, Button, Space, Alert, Descriptions, Typography, Divider, Table, Tag } from "antd";
import {
  FolderOpenOutlined, KeyOutlined, CloudDownloadOutlined, InfoCircleOutlined, ApiOutlined,
} from "@ant-design/icons";

const { Paragraph, Text, Link } = Typography;

/** ipmitool 路径设置（混合解析：配置路径 → sidecar → PATH）。 */
function IpmitoolTab() {
  return (
    <div style={{ maxWidth: 640 }}>
      <Alert
        style={{ marginBottom: 16 }}
        type="info"
        showIcon
        message="解析顺序：用户配置路径 → 内置 sidecar → 系统 PATH。留空则自动探测。"
      />
      <Form layout="vertical">
        <Form.Item label="ipmitool 路径（可选）" extra="指定后优先使用；用于系统未安装或需固定版本的场景。">
          <Space.Compact style={{ width: "100%" }}>
            <Input className="mono" placeholder="/usr/bin/ipmitool 或 C:\\tools\\ipmitool.exe" />
            <Button icon={<FolderOpenOutlined />}>浏览</Button>
          </Space.Compact>
        </Form.Item>
        <Space>
          <Button>测试该路径</Button>
          <Button type="primary">保存</Button>
        </Space>
      </Form>
      <Divider />
      <Descriptions size="small" column={1} title="当前探测">
        <Descriptions.Item label="可执行">
          <span className="mono">/usr/bin/ipmitool</span>
        </Descriptions.Item>
        <Descriptions.Item label="版本">1.8.19</Descriptions.Item>
        <Descriptions.Item label="来源">PATH</Descriptions.Item>
      </Descriptions>
    </div>
  );
}

/** 凭据管理（OS 密钥链）。 */
function CredentialTab() {
  return (
    <div style={{ maxWidth: 720 }}>
      <Alert
        style={{ marginBottom: 16 }}
        type="info"
        showIcon
        message="凭据加密存储于操作系统密钥链（Windows Credential Manager / macOS Keychain / Linux Secret Service）。密码绝不落明文日志，传给 ipmitool 时经 -P 但日志/预演脱敏。"
      />
      <Table
        size="small"
        rowKey="host"
        pagination={false}
        columns={[
          { title: "主机", dataIndex: "host", render: (v: string) => <span className="mono">{v}</span> },
          { title: "用户", dataIndex: "user" },
          { title: "Profile", dataIndex: "profile", render: (v: string) => <Tag variant="filled">{v}</Tag> },
          { title: "操作", width: 120, render: () => <Button size="small" danger>移除凭据</Button> },
        ]}
        dataSource={[
          { host: "10.20.30.40", user: "Administrator", profile: "OpenBMC A+X" },
          { host: "192.168.1.12", user: "root", profile: "iBMC" },
        ]}
      />
    </div>
  );
}

/** 升级检测。 */
function UpgradeTab() {
  return (
    <div style={{ maxWidth: 560 }}>
      <Descriptions size="small" column={1} style={{ marginBottom: 16 }}>
        <Descriptions.Item label="当前版本">v0.1.0</Descriptions.Item>
        <Descriptions.Item label="最新版本">检测后显示</Descriptions.Item>
      </Descriptions>
      <Space direction="vertical">
        <Button icon={<CloudDownloadOutlined />}>检查更新</Button>
        <Form layout="vertical" style={{ marginTop: 8 }}>
          <Form.Item label="启动时自动检查更新">
            <Input type="checkbox" style={{ width: 16, height: 16 }} />
          </Form.Item>
        </Form>
      </Space>
    </div>
  );
}

/** 关于 / 帮助。 */
function AboutTab() {
  const profiles = [
    ["ibmc / openubmc", "OEM raw 0x30 0x90（清事务 0x03 → 写 0x04 → 提交 0x06）", "17"],
    ["openbmc / generic", "fru edit field <section> <index>", "3"],
    ["openbmc-ax", "fru edit field + IPMI raw 0x3a 解锁/锁回", "3"],
    ["openbmc-huakun", "fru edit field + Redfish/GPIO 写保护", "3"],
  ];
  return (
    <div style={{ maxWidth: 760 }}>
      <Descriptions size="small" column={1} title="关于 FRUBench">
        <Descriptions.Item label="版本">v0.1.0</Descriptions.Item>
        <Descriptions.Item label="ipmitool">1.8.19 · PATH</Descriptions.Item>
        <Descriptions.Item label="说明">桌面端 FRU 操作工具 —— 把高危 FRU 写收敛为可确认/备份/校验/回退的本地流程。</Descriptions.Item>
      </Descriptions>
      <Divider titlePlacement="start" plain>
        <Space size={6}><ApiOutlined />Profile 命令速查</Space>
      </Divider>
      <Table
        size="small"
        rowKey={(r) => r[0] ?? ""}
        pagination={false}
        columns={[
          { title: "Profile", dataIndex: 0, render: (v: string) => <Text strong>{v}</Text> },
          { title: "字段写方式", dataIndex: 1, render: (v: string) => <span className="mono" style={{ fontSize: 12 }}>{v}</span> },
          { title: "默认 Cipher", dataIndex: 2, width: 90, align: "center" as const },
        ]}
        dataSource={profiles}
      />
      <Paragraph type="secondary" style={{ fontSize: 12, marginTop: 12 }}>
        完整命令清单见项目 <Link>docs/REQUIREMENTS.md</Link>。
      </Paragraph>
    </div>
  );
}

export function SettingsPage() {
  return (
    <Card className="paper-card" size="small">
      <Tabs
        items={[
          { key: "ipmitool", label: <Space size={6}><FolderOpenOutlined />ipmitool 路径</Space>, children: <IpmitoolTab /> },
          { key: "cred", label: <Space size={6}><KeyOutlined />凭据管理</Space>, children: <CredentialTab /> },
          { key: "upgrade", label: <Space size={6}><CloudDownloadOutlined />升级检测</Space>, children: <UpgradeTab /> },
          { key: "about", label: <Space size={6}><InfoCircleOutlined />关于 · 帮助</Space>, children: <AboutTab /> },
        ]}
      />
    </Card>
  );
}
