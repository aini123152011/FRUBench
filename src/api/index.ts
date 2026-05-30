/**
 * Tauri IPC 调用封装。组件不直接 invoke，统一经此层；后端返回经 zod 校验。
 */
import { invoke } from "@tauri-apps/api/core";
import {
  IpmitoolInfoSchema,
  ProfileSchema,
  PlanStepSchema,
  type Connection,
  type FieldEditDto,
  type IpmitoolInfo,
  type PlanStep,
  type Profile,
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
