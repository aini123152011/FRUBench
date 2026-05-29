/**
 * Tauri IPC 调用封装。组件不直接 invoke，统一经此层。
 */
import { invoke } from "@tauri-apps/api/core";
import type { IpmitoolInfo, Profile } from "../types";

/** 探测 ipmitool（路径/来源/版本）。失败时 reject，错误为中文字符串。 */
export function detectIpmitool(): Promise<IpmitoolInfo> {
  return invoke<IpmitoolInfo>("detect_ipmitool");
}

/** 列出全部内置 BMC profile，供下拉手动选择。 */
export function listProfiles(): Promise<Profile[]> {
  return invoke<Profile[]>("list_profiles");
}
