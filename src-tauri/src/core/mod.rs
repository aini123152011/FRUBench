//! 纯领域逻辑层（不依赖 Tauri，可独立单测）。
//!
//! - [`ipmitool`]：进程执行器、脱敏、探测/路径解析。
//! - [`profile`]：BMC profile 数据模型与声明。
//! - [`command_builder`]：按 profile 构造 ipmitool 命令 argv。

pub mod command_builder;
pub mod ipmitool;
pub mod profile;
