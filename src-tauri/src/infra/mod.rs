//! 外部交互实现层（进程外的 IO：网络、文件持久化、密钥链等）。
//!
//! - [`persist`]：自定义 profile 的本地 JSON 持久化。
//! - [`redfish`]：Redfish HTTP（写保护解锁/锁回）。

pub mod persist;
pub mod redfish;
