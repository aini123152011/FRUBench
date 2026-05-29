/**
 * 与后端 IPC 契约对应的共享类型。
 * 与 Rust 侧 core/ipmitool.rs、core/profile.rs 的 Serialize 结构保持一致。
 */

/** ipmitool 二进制的解析来源。 */
export type IpmitoolSource = "Configured" | "Sidecar" | "Path";

/** 成功探测到的 ipmitool 信息。 */
export interface IpmitoolInfo {
  path: string;
  source: IpmitoolSource;
  version: string;
}

/** 字段写入方式。 */
export type FieldWriteMethod = "StandardFieldEdit" | "HuaweiOemRaw";

/** 写保护 Hook 类型。 */
export type WriteProtectHook =
  | "None"
  | "OemCommit"
  | "IpmiRawAx"
  | "RedfishAndGpio";

/** 一个 BMC profile 声明。 */
export interface Profile {
  id: string;
  display_name: string;
  field_write: FieldWriteMethod;
  supports_block_write: boolean;
  write_protect: WriteProtectHook;
  default_cipher: number;
}
