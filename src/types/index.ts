/**
 * 与后端 IPC 契约对应的共享类型 + zod 运行时校验。
 * 与 Rust 侧 core/profile.rs、core/safe_write.rs、core/ipmitool.rs 的 Serialize 结构保持一致。
 */
import { z } from "zod";

/** ipmitool 探测信息。 */
export const IpmitoolInfoSchema = z.object({
  path: z.string(),
  source: z.enum(["Configured", "Sidecar", "Path"]),
  version: z.string(),
});
export type IpmitoolInfo = z.infer<typeof IpmitoolInfoSchema>;

/** 字段写入方式。 */
export const FieldWriteMethodSchema = z.enum(["StandardFieldEdit", "HuaweiOemRaw"]);
export type FieldWriteMethod = z.infer<typeof FieldWriteMethodSchema>;

/** Hook 阶段。 */
export const HookPhaseSchema = z.enum(["Pre", "Post"]);
export type HookPhase = z.infer<typeof HookPhaseSchema>;

/** Hook 接口实现（与 Rust 的 #[serde(tag="kind")] 对应）。 */
export const HookActionSchema = z.discriminatedUnion("kind", [
  z.object({
    kind: z.literal("ipmi_raw"),
    commands: z.array(z.array(z.string())),
  }),
  z.object({
    kind: z.literal("redfish"),
    method: z.string(),
    action_url: z.string(),
    etag_url: z.string().nullable().default(null),
    body: z.string().nullable(),
    insecure: z.boolean(),
  }),
]);
export type HookAction = z.infer<typeof HookActionSchema>;

/** 一个写保护 Hook。 */
export const HookSchema = z.object({
  phase: HookPhaseSchema,
  must_run_on_failure: z.boolean(),
  /** 适用槽位：null=所有槽位；数字=仅该 fru_id（如 HuaKun 主板0 走 Redfish、BMC板1 走 GPIO）。 */
  applies_to_fru: z.number().nullable().default(null),
  action: HookActionSchema,
});
export type Hook = z.infer<typeof HookSchema>;

/** 一个 BMC profile。 */
export const ProfileSchema = z.object({
  id: z.string(),
  display_name: z.string(),
  field_write: FieldWriteMethodSchema,
  supports_block_write: z.boolean(),
  default_cipher: z.number(),
  hooks: z.array(HookSchema),
  builtin: z.boolean(),
});
export type Profile = z.infer<typeof ProfileSchema>;

/** 预演计划步骤。 */
export const PlanStepSchema = z.object({
  kind: z.string(),
  desc: z.string(),
  commands: z.array(z.string()),
  must_run_on_failure: z.boolean(),
});
export type PlanStep = z.infer<typeof PlanStepSchema>;

/** 连接参数（IPC 入参，不持久化密码）。 */
export interface Connection {
  host: string;
  user: string;
  password: string;
  cipher: number;
}

/** 字段编辑 DTO（section 用 c/b/p）。 */
export interface FieldEditDto {
  section: "c" | "b" | "p";
  index: number;
  value: string;
}

/** FRU 字段编辑后续：前端区/字段模型见 features/fru/areaModel.ts（AreaModel/AreaFieldModel）。 */

/** 离线 bin：FRU 镜像 DTO（对应后端 FruImageDto）。 */
export const FieldDtoSchema = z.object({ value: z.string(), type_code: z.number() });
export const ChassisDtoSchema = z.object({ chassis_type: z.number(), fields: z.array(FieldDtoSchema) });
export const BoardDtoSchema = z.object({ lang: z.number(), mfg_minutes: z.number(), fields: z.array(FieldDtoSchema) });
export const ProductDtoSchema = z.object({ lang: z.number(), fields: z.array(FieldDtoSchema) });
export const FruImageDtoSchema = z.object({
  internal_use: z.array(z.number()).nullable().default(null),
  chassis: ChassisDtoSchema.nullable().default(null),
  board: BoardDtoSchema.nullable().default(null),
  product: ProductDtoSchema.nullable().default(null),
  multirecord: z.array(z.number()).nullable().default(null),
});
export type FieldDto = z.infer<typeof FieldDtoSchema>;
export type FruImageDto = z.infer<typeof FruImageDtoSchema>;

/** 批量刷写：CSV 脱敏预览行（对应后端 BatchPreviewRow，不含密码）。 */
export const BatchPreviewRowSchema = z.object({
  host: z.string(),
  user: z.string(),
  profile_id: z.string(),
  fru_id: z.number(),
  edit_count: z.number(),
  has_password: z.boolean(),
});
export type BatchPreviewRow = z.infer<typeof BatchPreviewRowSchema>;

/** 批量逐机结局（对应后端 ItemOutcome，已脱敏）。 */
export const ItemOutcomeSchema = z.object({
  index: z.number(),
  host: z.string(),
  result: z.string(),
  detail: z.string().nullable(),
});
export type ItemOutcome = z.infer<typeof ItemOutcomeSchema>;

/** 一条写操作审计记录（对应后端 AuditRecord）。 */
export const AuditRecordSchema = z.object({
  id: z.number(),
  ts: z.string(),
  host: z.string(),
  profile: z.string(),
  fru_id: z.number(),
  changed: z.string(),
  backup_path: z.string(),
  result: z.string(),
  detail: z.string().nullable(),
});
export type AuditRecord = z.infer<typeof AuditRecordSchema>;

/** 一个历史备份文件（对应后端 BackupFile）。 */
export const BackupFileSchema = z.object({
  name: z.string(),
  path: z.string(),
  size: z.number(),
  modified: z.number(),
});
export type BackupFile = z.infer<typeof BackupFileSchema>;

/** 命令清单的一项 / 一节（对应后端 CommandRefItem / CommandRefSection）。 */
export const CommandRefItemSchema = z.object({ label: z.string(), command: z.string() });
export const CommandRefSectionSchema = z.object({
  title: z.string(),
  desc: z.string(),
  items: z.array(CommandRefItemSchema),
});
export type CommandRefSection = z.infer<typeof CommandRefSectionSchema>;

/** SafeWrite 执行结果（对应后端 SafeWriteResult）。 */
export const WriteOutcomeSchema = z.union([
  z.literal("Success"),
  z.object({ VerifyMismatch: z.object({ detail: z.string() }) }),
  z.object({ WriteFailed: z.object({ detail: z.string() }) }),
]);
export const LockBackFailureSchema = z.object({
  manual_relock: z.array(z.string()),
  detail: z.string(),
});
export const SafeWriteResultSchema = z.object({
  outcome: WriteOutcomeSchema,
  backup_path: z.string(),
  lock_back_failure: LockBackFailureSchema.nullable(),
});
export type SafeWriteResult = z.infer<typeof SafeWriteResultSchema>;

/** 把后端 outcome 归一为前端三态标签（含锁回失败覆盖）。 */
export function resultKind(r: SafeWriteResult): "success" | "mismatch" | "lockfail" {
  if (r.lock_back_failure) return "lockfail";
  if (r.outcome === "Success") return "success";
  if (typeof r.outcome === "object" && "VerifyMismatch" in r.outcome) return "mismatch";
  return "mismatch"; // WriteFailed 也按"失败/需人工核查"呈现为 mismatch 类红条
}
