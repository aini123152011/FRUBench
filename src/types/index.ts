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

/** FRU 字段（前端模型：含原值与当前值，dirty 由派生比较得出）。 */
export interface FruField {
  key: string;
  section: "c" | "b" | "p";
  index: number;
  original: string;
  current: string;
  readonly?: boolean;
}
