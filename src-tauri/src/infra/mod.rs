//! 外部交互实现层（进程外的 IO：网络、文件持久化、密钥链、数据库等）。
//!
//! - [`backup`]：备份文件统一目录管理与列举。
//! - [`persist`]：自定义 profile 的本地 JSON 持久化。
//! - [`redfish`]：Redfish HTTP（写保护解锁/锁回）。
//! - [`credentials`]：BMC 凭据的 OS 密钥链存储。
//! - [`db`]：本地 SQLite 审计日志。

pub mod backup;
pub mod credentials;
pub mod db;
pub mod persist;
pub mod redfish;
