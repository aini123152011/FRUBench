//! 纯领域逻辑层（不依赖 Tauri，可独立单测）。
//!
//! - [`ipmitool`]：进程执行器、脱敏、探测/路径解析。
//! - [`profile`]：BMC profile 数据模型、内置种子与存储。
//! - [`command_builder`]：按 profile 构造 ipmitool 命令 argv。
//! - [`fru_parse`]：`fru print` 文本解析。
//! - [`safe_write`]：SafeWrite 安全写闭环（备份→预演→写→校验→保证锁回）。

pub mod batch;
pub mod command_builder;
pub mod fru_binary;
pub mod fru_parse;
pub mod ipmitool;
pub mod profile;
pub mod safe_write;
