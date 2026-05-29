//! 日志初始化（基于 tracing）。
//!
//! 红线（见 .trellis/spec/backend/logging-guidelines.md）：绝不记录明文密码。FRUBench 用
//! `-P` 传密码，命令里含明文，因此所有命令的日志/预演必须经
//! [`crate::core::ipmitool::render_argv_masked`] 脱敏。

use tracing_subscriber::EnvFilter;

/// 初始化全局日志订阅器。
///
/// 级别可由环境变量 `FRUBENCH_LOG` 覆盖（默认 info）。重复调用是幂等的（已初始化则忽略）。
pub fn init() {
    let filter = EnvFilter::try_from_env("FRUBENCH_LOG").unwrap_or_else(|_| EnvFilter::new("info"));

    // try_init 在已初始化时返回 Err，这里安全忽略，避免测试或多次初始化时 panic。
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init();
}
