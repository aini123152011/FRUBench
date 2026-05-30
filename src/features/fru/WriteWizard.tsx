/** FRU 写入向导：单 Modal 内三步连贯——预演 → 执行 → 结果。 */
import { useEffect, useState } from "react";
import { Modal, Steps, Tag, Space, Flex, Button, Typography, Spin, Alert } from "antd";
import {
  SaveOutlined, UnlockOutlined, EditOutlined, FileSearchOutlined, LockOutlined,
  ExperimentOutlined, WarningOutlined, AlertOutlined, CloseCircleOutlined, CopyOutlined,
  CheckCircleOutlined, LoadingOutlined,
} from "@ant-design/icons";
import { App as AntApp } from "antd";
import { buildWritePlan } from "../../api";
import type { Connection, FieldEditDto, PlanStep } from "../../types";

const { Text, Paragraph } = Typography;

/** 向导阶段。 */
type Phase = "preview" | "running" | "done";
/** 终态（done 阶段）。 */
type Outcome = "success" | "mismatch" | "lockfail";

const KIND_META: Record<string, { icon: React.ReactNode; tag: string; color: string }> = {
  backup: { icon: <SaveOutlined />, tag: "备份", color: "cyan" },
  hook_pre: { icon: <UnlockOutlined />, tag: "HOOK · PRE", color: "purple" },
  write: { icon: <EditOutlined />, tag: "写入", color: "gold" },
  verify: { icon: <FileSearchOutlined />, tag: "校验", color: "green" },
  hook_post: { icon: <LockOutlined />, tag: "HOOK · POST", color: "purple" },
};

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

export function WriteWizard({
  open,
  conn,
  profileId,
  fruId,
  edits,
  onClose,
}: {
  open: boolean;
  conn: Connection;
  profileId: string;
  fruId: number;
  edits: FieldEditDto[];
  onClose: () => void;
}) {
  const { message } = AntApp.useApp();
  const [steps, setSteps] = useState<PlanStep[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [phase, setPhase] = useState<Phase>("preview");
  /** 执行进度：当前正在执行/已完成到第几步（-1 未开始）。 */
  const [activeStep, setActiveStep] = useState(-1);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  /** 执行中失败落在哪一步（用于把该步标红）。 */
  const [failedStep, setFailedStep] = useState<number | null>(null);

  // 拉取脱敏预演计划（父组件用 key 控制重挂载以复位状态；状态仅在 async 回调里设置）
  useEffect(() => {
    let alive = true;
    const backup = `backup-${conn.host}-${fruId}-${new Date().toISOString().replace(/[:.]/g, "").slice(0, 15)}.bin`;
    buildWritePlan(conn, profileId, fruId, edits, backup)
      .then((s) => alive && (setSteps(s), setErr(null)))
      .catch((e: unknown) => alive && (setSteps(null), setErr(String(e))));
    return () => {
      alive = false;
    };
  }, [conn, profileId, fruId, edits]);

  const visibleSteps = open ? steps : null;

  /**
   * 执行：逐步推进 antd Steps 状态。
   * 本机无 ipmitool，这里用定时器模拟逐步推进，最终落到读回不一致（演示）。
   * 接真机时把每步替换为真实 IPC 调用，并按 SafeWrite 返回设置 outcome / failedStep。
   */
  const runWrite = () => {
    if (!visibleSteps) return;
    setPhase("running");
    const verifyIdx = visibleSteps.findIndex((s) => s.kind === "verify");
    let i = 0;
    let failed: number | null = null;
    const tick = () => {
      if (i >= visibleSteps.length) {
        // 执行结束：据是否有失败步给出终态（演示落到读回不一致）
        setOutcome(failed !== null ? "mismatch" : "success");
        setPhase("done");
        return;
      }
      setActiveStep(i);
      // 演示：在校验步落到"读回不一致"，后续锁回仍执行（must_run）
      if (i === verifyIdx) {
        failed = i;
        setFailedStep(i);
      }
      i += 1;
      setTimeout(tick, 480);
    };
    tick();
  };

  /** 单步在 antd Steps 中的 status。 */
  const stepStatus = (idx: number): "wait" | "process" | "finish" | "error" => {
    if (phase === "preview") return "wait";
    if (failedStep === idx) return "error";
    if (idx < activeStep) return "finish";
    if (idx === activeStep) return phase === "done" ? "finish" : "process";
    return "wait";
  };

  const relock = `ipmitool -H ${conn.host} -I lanplus -C ${conn.cipher} -U ${conn.user} -P ******** raw 0x3a 0x11 0x05 148`;

  const title =
    phase === "preview"
      ? "命令预演 · 写前确认"
      : phase === "running"
        ? "正在执行写入…"
        : "写入结果";

  return (
    <Modal
      open={open}
      width={760}
      onCancel={phase === "running" ? undefined : onClose}
      maskClosable={false}
      closable={phase !== "running"}
      title={
        <Space>
          <ExperimentOutlined />
          {title}
          <Text type="secondary" style={{ fontSize: 12, fontWeight: 400 }}>{conn.host} · {profileId} · fru_id {fruId}</Text>
        </Space>
      }
      footer={
        <Flex justify="space-between" align="center">
          <Text type="secondary" style={{ fontSize: 12 }}>
            {phase === "preview"
              ? "密码已脱敏 · 备份失败将中止 · 读回不一致不会自动重试"
              : phase === "running"
                ? "执行中，请勿关闭窗口…"
                : "备份已保留，可在历史审计查看本次操作"}
          </Text>
          <Space>
            {phase === "preview" && (
              <>
                <Button onClick={onClose}>取消</Button>
                <Button type="primary" danger icon={<WarningOutlined />} onClick={runWrite} disabled={!visibleSteps}>
                  确认执行写入
                </Button>
              </>
            )}
            {phase === "running" && <Button disabled icon={<LoadingOutlined />}>执行中</Button>}
            {phase === "done" && <Button type="primary" onClick={onClose}>关闭</Button>}
          </Space>
        </Flex>
      }
    >
      <div style={{ maxHeight: "60vh", overflow: "auto", paddingRight: 4 }}>
        {err && <Text type="danger">{err}</Text>}
        {!visibleSteps && !err && <Spin />}

        {/* 结果终态横幅（done 阶段顶部） */}
        {phase === "done" && outcome === "success" && (
          <Alert style={{ marginBottom: 14 }} type="success" showIcon icon={<CheckCircleOutlined />}
            message="写入成功 · 读回校验一致"
            description="字段已写入并通过字段级 + 字节级校验，写保护已锁回。" />
        )}
        {phase === "done" && outcome === "mismatch" && (
          <Alert style={{ marginBottom: 14 }} type="error" showIcon icon={<CloseCircleOutlined />}
            message="读回校验不一致 — 已停止，未自动重试"
            description={
              <div>
                <Paragraph style={{ marginBottom: 8 }}>写入命令返回成功，但读回字段与预期不符。设备状态存疑，请人工核查，备份已保留。</Paragraph>
                <div className="cmd-block">Product Asset Tag&nbsp;&nbsp;期望 <span style={{ color: "#52c41a" }}>ASSET-0099</span>&nbsp;&nbsp;实读 <span style={{ color: "#ff7875" }}>ASSET-0012</span></div>
              </div>
            } />
        )}
        {phase === "done" && outcome === "lockfail" && (
          <Alert style={{ marginBottom: 14 }} type="error" banner showIcon icon={<AlertOutlined />}
            message={<Text strong>写保护锁回失败 — 设备可能仍处于解锁状态</Text>}
            description={
              <div>
                <Paragraph style={{ marginBottom: 8 }}>Post-Hook 锁回执行失败，已尽力重试仍未成功。<Text strong>设备写保护可能未恢复</Text>，请立即手动执行下方命令重锁：</Paragraph>
                <Flex gap={8} align="center">
                  <div className="cmd-block mono" style={{ flex: 1 }}>{relock}</div>
                  <Button danger icon={<CopyOutlined />} onClick={() => { navigator.clipboard?.writeText(relock); message.success("已复制重锁命令"); }}>复制</Button>
                </Flex>
              </div>
            } />
        )}

        {visibleSteps && (
          <Steps
            direction="vertical"
            size="small"
            items={visibleSteps.map((s, idx) => {
              const meta = KIND_META[s.kind] ?? { icon: <EditOutlined />, tag: s.kind, color: "default" };
              return {
                status: stepStatus(idx),
                icon: stepStatus(idx) === "process" ? <LoadingOutlined /> : meta.icon,
                title: (
                  <Space size={6}>
                    {s.desc}
                    <Tag color={meta.color} variant="filled" style={{ fontSize: 10 }}>{meta.tag}</Tag>
                    {s.must_run_on_failure && (
                      <Tag color="volcano" variant="filled" icon={<AlertOutlined />} style={{ fontSize: 10 }}>失败时仍执行</Tag>
                    )}
                  </Space>
                ),
                description: (
                  <div style={{ paddingBottom: 6 }}>
                    {s.commands.map((c, i) => (
                      <div key={i} style={{ marginTop: i ? 4 : 6 }}>{renderCmd(c)}</div>
                    ))}
                  </div>
                ),
              };
            })}
          />
        )}
      </div>
    </Modal>
  );
}


