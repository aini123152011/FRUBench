/** 连接管理页：两列（连接表单 + 最近连接）。 */
import { useEffect, useState } from "react";
import {
  Row, Col, Card, Form, Input, InputNumber, Select, Button, Space, Alert,
  Descriptions, Tag, App as AntApp, Typography, theme as antdTheme, Empty,
} from "antd";
import {
  ApiOutlined, DesktopOutlined, UserOutlined, LockOutlined,
  ThunderboltOutlined, DownloadOutlined, HistoryOutlined, CloudServerOutlined,
  CheckCircleOutlined,
} from "@ant-design/icons";
import { detectIpmitool, listProfiles, saveCredential } from "../../api";
import { useAppStore, type RecentConn } from "../../stores/appStore";
import type { IpmitoolInfo, Profile } from "../../types";

const { Text } = Typography;

export function ConnectionPage() {
  const { message } = AntApp.useApp();
  const { token } = antdTheme.useToken();
  const [form] = Form.useForm();
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [ipmitool, setIpmitool] = useState<IpmitoolInfo | null>(null);
  const [ipmitoolErr, setIpmitoolErr] = useState<string | null>(null);
  const { recent, pushRecent, setCurrent, setConnected, connected } = useAppStore();

  useEffect(() => {
    listProfiles()
      .then((ps) => {
        setProfiles(ps);
        // profiles 异步到达后，若表单尚未选 profile，默认选第一个
        const first = ps[0];
        if (first && !form.getFieldValue("profileId")) {
          form.setFieldsValue({ profileId: first.id });
        }
      })
      .catch(() => setProfiles([]));
    detectIpmitool().then(setIpmitool).catch((e: unknown) => setIpmitoolErr(String(e)));
  }, [form]);

  const fillFrom = (r: RecentConn) => {
    form.setFieldsValue({ host: r.host, user: r.user, profileId: r.profileId, cipher: r.cipher });
    message.success(`已回填：${r.host}`);
  };

  const onConnect = async () => {
    const v = form.getFieldsValue();
    setCurrent({ host: v.host, user: v.user, profileId: v.profileId, cipher: v.cipher, fruId: v.fruId ?? 0 });
    setConnected(true);
    pushRecent({ host: v.host, user: v.user, profileId: v.profileId, cipher: v.cipher, at: "刚刚" });
    // 密码存入 OS 密钥链（加密持久化；前端 store 不长期持有明文）
    if (v.password) {
      try {
        await saveCredential(v.host, v.user, v.password);
      } catch (e) {
        message.warning(`凭据未能存入密钥链：${String(e)}`);
      }
    }
    message.success("已连接（演示）");
  };

  return (
    <Row gutter={16} wrap={false}>
      <Col flex="auto" style={{ minWidth: 0 }}>
        <Card className="paper-card" size="small" title={<Space><ApiOutlined />连接 BMC</Space>}>
          <Form
            form={form}
            layout="vertical"
            requiredMark="optional"
            initialValues={{ host: "10.20.30.40", user: "Administrator", cipher: 3, fruId: 0 }}
          >
            <Row gutter={12}>
              <Col span={12}>
                <Form.Item label="主机地址" name="host" rules={[{ required: true }]}>
                  <Input prefix={<DesktopOutlined />} className="mono" placeholder="10.0.0.1" />
                </Form.Item>
              </Col>
              <Col span={12}>
                <Form.Item label="用户名" name="user" rules={[{ required: true }]}>
                  <Input prefix={<UserOutlined />} placeholder="Administrator" />
                </Form.Item>
              </Col>
            </Row>
            <Form.Item
              label="密码"
              name="password"
              rules={[{ required: true }]}
              extra="密码经 -P 传给 ipmitool，但日志/命令预演中脱敏；持久化交由操作系统密钥链。"
            >
              <Input.Password prefix={<LockOutlined />} placeholder="••••••••" />
            </Form.Item>
            <Row gutter={12}>
              <Col span={7}>
                <Form.Item label="Cipher Suite" name="cipher">
                  <InputNumber className="mono" style={{ width: "100%" }} min={0} max={17} />
                </Form.Item>
              </Col>
              <Col span={7}>
                <Form.Item label="FRU ID" name="fruId">
                  <InputNumber className="mono" style={{ width: "100%" }} min={0} />
                </Form.Item>
              </Col>
              <Col span={10}>
                <Form.Item label="BMC Profile" name="profileId" tooltip="手动选择，工具不自动推断">
                  <Select options={profiles.map((p) => ({ value: p.id, label: p.display_name }))} />
                </Form.Item>
              </Col>
            </Row>
            <Space>
              <Button icon={<ThunderboltOutlined />} onClick={() => message.success("mc info 连通 · ACME FW 4.21")}>
                测试连接
              </Button>
              <Button type="primary" icon={<DownloadOutlined />} onClick={onConnect}>
                连接并读取 FRU
              </Button>
            </Space>
          </Form>

          {connected && (
            <Alert style={{ marginTop: 16 }} type="success" showIcon icon={<CheckCircleOutlined />} message="已连接 · Manufacturer: ACME · FW 4.21" />
          )}
          {ipmitoolErr && !ipmitool && (
            <Alert style={{ marginTop: 12 }} type="warning" showIcon message={ipmitoolErr} />
          )}
          <Descriptions size="small" column={1} style={{ marginTop: 14 }} title={<Text type="secondary" style={{ fontSize: 12 }}>本机环境</Text>}>
            <Descriptions.Item label="ipmitool">
              {ipmitool ? (
                <Space size={6}>
                  <Tag color="green" variant="filled">已找到</Tag>
                  <span className="mono" style={{ fontSize: 12 }}>{ipmitool.path}</span>
                  <Text type="secondary" style={{ fontSize: 12 }}>{ipmitool.version} · {ipmitool.source}</Text>
                </Space>
              ) : (
                <Text type="secondary">探测中…</Text>
              )}
            </Descriptions.Item>
          </Descriptions>
        </Card>
      </Col>

      <Col flex="330px">
        <Card className="paper-card" size="small" title={<Space><HistoryOutlined />最近连接</Space>} styles={{ body: { padding: 6 } }}>
          {recent.length === 0 ? (
            <Empty image={Empty.PRESENTED_IMAGE_SIMPLE} description="暂无记录" />
          ) : (
            recent.map((r, i) => (
              <div
                key={i}
                className="recent-item"
                onClick={() => fillFrom(r)}
                style={{ padding: "9px 11px", display: "flex", alignItems: "center", gap: 10 }}
                onMouseEnter={(e) => (e.currentTarget.style.background = token.colorFillTertiary)}
                onMouseLeave={(e) => (e.currentTarget.style.background = "transparent")}
              >
                <CloudServerOutlined style={{ fontSize: 18, color: token.colorPrimary }} />
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div className="mono" style={{ fontSize: 13, fontWeight: 500 }}>{r.host}</div>
                  <Space size={4} wrap>
                    <Tag variant="filled" style={{ fontSize: 11, marginInlineEnd: 0 }}>{r.profileId}</Tag>
                    <Text type="secondary" style={{ fontSize: 11 }}>{r.user} · C{r.cipher}</Text>
                  </Space>
                </div>
                <Text type="secondary" style={{ fontSize: 11, whiteSpace: "nowrap" }}>{r.at}</Text>
              </div>
            ))
          )}
        </Card>
      </Col>
    </Row>
  );
}
