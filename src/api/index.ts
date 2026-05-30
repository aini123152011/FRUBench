/**
 * Tauri IPC 调用封装。组件不直接 invoke，统一经此层；后端返回经 zod 校验。
 */
import { invoke } from "@tauri-apps/api/core";
import {
  IpmitoolInfoSchema,
  ProfileSchema,
  PlanStepSchema,
  AuditRecordSchema,
  SafeWriteResultSchema,
  FruImageDtoSchema,
  BatchPreviewRowSchema,
  ItemOutcomeSchema,
  BackupFileSchema,
  CommandRefSectionSchema,
  type AuditRecord,
  type BackupFile,
  type BatchPreviewRow,
  type CommandRefSection,
  type Connection,
  type FieldEditDto,
  type FruImageDto,
  type IpmitoolInfo,
  type ItemOutcome,
  type PlanStep,
  type Profile,
  type SafeWriteResult,
} from "../types";
import { z } from "zod";

/** 探测 ipmitool（路径/来源/版本）。失败时 reject，错误为中文字符串。 */
export async function detectIpmitool(): Promise<IpmitoolInfo> {
  return IpmitoolInfoSchema.parse(await invoke("detect_ipmitool"));
}

/** 列出全部 profile（内置 + 自定义）。 */
export async function listProfiles(): Promise<Profile[]> {
  return z.array(ProfileSchema).parse(await invoke("list_profiles"));
}

/** 新增自定义 profile。 */
export async function addProfile(profile: Profile): Promise<void> {
  await invoke("add_profile", { profile });
}

/** 更新 profile（内置可改 Hook/cipher/名称，字段写方式锁定；自定义全字段可改）。 */
export async function updateProfile(profile: Profile): Promise<void> {
  await invoke("update_profile", { profile });
}

/** 把内置 profile 恢复到出厂默认。 */
export async function resetProfile(id: string): Promise<void> {
  await invoke("reset_profile", { id });
}

/** 删除自定义 profile。 */
export async function deleteProfile(id: string): Promise<void> {
  await invoke("delete_profile", { id });
}

/** 克隆 profile 为新的自定义 profile。 */
export async function cloneProfile(srcId: string, newId: string, newName: string): Promise<void> {
  await invoke("clone_profile", { srcId, newId, newName });
}

/** 生成写前预演计划（脱敏）。 */
export async function buildWritePlan(
  conn: Connection,
  profileId: string,
  fruId: number,
  edits: FieldEditDto[],
  backupPath: string,
): Promise<PlanStep[]> {
  const raw = await invoke("build_write_plan", {
    conn,
    profileId,
    fruId,
    edits,
    backupPath,
  });
  return z.array(PlanStepSchema).parse(raw);
}

// ===== 凭据（OS 密钥链） =====

/** 保存 BMC 密码到密钥链。 */
export async function saveCredential(host: string, user: string, password: string): Promise<void> {
  await invoke("save_credential", { host, user, password });
}

/** 删除密钥链中的 BMC 密码。 */
export async function deleteCredential(host: string, user: string): Promise<void> {
  await invoke("delete_credential", { host, user });
}

/** 查询密钥链是否已存某主机/用户的密码。 */
export async function hasCredential(host: string, user: string): Promise<boolean> {
  return z.boolean().parse(await invoke("has_credential", { host, user }));
}

// ===== SafeWrite 执行 + 审计 =====

/** 执行 FRU 写入闭环（真实 ipmitool），返回结果。 */
export async function executeSafeWrite(
  conn: Connection,
  profileId: string,
  fruId: number,
  edits: FieldEditDto[],
  backupPath: string,
): Promise<SafeWriteResult> {
  const raw = await invoke("execute_safe_write", { conn, profileId, fruId, edits, backupPath });
  return SafeWriteResultSchema.parse(raw);
}

/** 最近 N 条写操作审计。 */
export async function listAudit(limit: number): Promise<AuditRecord[]> {
  return z.array(AuditRecordSchema).parse(await invoke("list_audit", { limit }));
}

// ===== 离线 bin 编解码 =====

/** 解析离线 FRU bin 字节为结构化字段。 */
export async function decodeFruBin(bytes: number[] | Uint8Array): Promise<FruImageDto> {
  const arr = bytes instanceof Uint8Array ? Array.from(bytes) : bytes;
  return FruImageDtoSchema.parse(await invoke("decode_fru_bin", { bytes: arr }));
}

/** 把结构化字段重建为 FRU bin 字节（修正长度/pad/checksum）。 */
export async function encodeFruBin(image: FruImageDto): Promise<Uint8Array> {
  const out = z.array(z.number()).parse(await invoke("encode_fru_bin", { image }));
  return new Uint8Array(out);
}

// ===== 批量刷写 =====

/** 解析批量 CSV，返回脱敏预览（不含密码）。 */
export async function parseBatchCsv(text: string): Promise<BatchPreviewRow[]> {
  return z.array(BatchPreviewRowSchema).parse(await invoke("parse_batch_csv", { text }));
}

/** 执行批量刷写（有限并发），返回逐机结局；进度经 batch://progress 事件推送。 */
export async function executeBatch(csvText: string, concurrency: number): Promise<ItemOutcome[]> {
  return z.array(ItemOutcomeSchema).parse(await invoke("execute_batch", { csvText, concurrency }));
}

/** 监听批量进度事件（每台完成回调脱敏 ItemOutcome）。返回取消订阅函数。 */
export async function onBatchProgress(cb: (o: ItemOutcome) => void): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event");
  const un = await listen<ItemOutcome>("batch://progress", (e) => cb(ItemOutcomeSchema.parse(e.payload)));
  return un;
}

// ===== 备份 / 恢复 =====

/** 列举统一备份目录下的历史备份 bin（按修改时间倒序）。 */
export async function listBackups(): Promise<BackupFile[]> {
  return z.array(BackupFileSchema).parse(await invoke("list_backups"));
}

/** 读取一个备份文件的字节（备份目录在 fs 插件范围外，走后端读）。 */
export async function readBackup(nameOrPath: string): Promise<Uint8Array> {
  const out = z.array(z.number()).parse(await invoke("read_backup", { nameOrPath }));
  return new Uint8Array(out);
}

/** 生成整块写回恢复的脱敏预演计划（fru write <fru_id> <backup>）。 */
export async function buildRestorePlan(
  conn: Connection,
  fruId: number,
  backupName: string,
): Promise<PlanStep[]> {
  const raw = await invoke("build_restore_plan", { conn, fruId, backupName });
  return z.array(PlanStepSchema).parse(raw);
}

// ===== 杂项 =====

/** 取批量刷写示例 CSV 模板文本（供「下载模板」）。 */
export async function batchCsvTemplate(): Promise<string> {
  return z.string().parse(await invoke("batch_csv_template"));
}

/** 取完整命令清单（结构化、脱敏；供应用内展示）。 */
export async function commandReference(): Promise<CommandRefSection[]> {
  return z.array(CommandRefSectionSchema).parse(await invoke("command_reference"));
}
