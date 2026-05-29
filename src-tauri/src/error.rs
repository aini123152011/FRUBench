//! FRUBench 统一错误类型。
//!
//! 设计要点（见 .trellis/spec/backend/error-handling.md）：高危写工具的错误处理核心
//! 不是"返回错误码"，而是保证危险操作失败后系统不被留在不安全状态。错误信息一律中文、
//! 可操作，且【绝不包含明文密码】。

use thiserror::Error;

/// FRUBench 领域错误。
#[derive(Debug, Error)]
pub enum FruError {
    /// 未在配置路径 / 内置 sidecar / PATH 中找到 ipmitool。
    #[error("未找到 ipmitool：{0}")]
    IpmitoolNotFound(String),

    /// ipmitool 进程执行失败（非零退出或被信号终止）。
    #[error("ipmitool 执行失败（退出码 {code:?}）：{stderr}")]
    IpmitoolFailed { code: Option<i32>, stderr: String },

    /// 无法启动 ipmitool 进程（如 IO 错误）。
    #[error("无法启动 ipmitool 进程：{0}")]
    IpmitoolSpawn(String),

    /// 连接 BMC 失败。
    #[error("连接 BMC 失败：{0}")]
    Connection(String),

    /// 备份失败 —— 必须中止写入，绝不在无备份的情况下写。
    #[error("备份失败，已中止写入：{0}")]
    BackupFailed(String),

    /// 写入后读回校验不一致。不自动重试写入。
    #[error("读回校验不一致：{0}")]
    VerifyMismatch(String),

    /// 写保护锁回失败 —— 设备可能仍处于解锁状态，最高优先级告警。
    #[error("写保护锁回失败，设备可能仍处于解锁状态：{0}")]
    LockBackFailed(String),

    /// FRU 二进制解析失败。
    #[error("FRU 二进制解析失败：{0}")]
    FruParse(String),

    /// 未知 / 不支持的 profile。
    #[error("未知的 profile：{0}")]
    UnknownProfile(String),

    /// 参数非法（如字段不属于该区、值超长等）。
    #[error("参数非法：{0}")]
    InvalidArgument(String),

    /// 文件 IO 错误。
    #[error("文件 IO 错误：{0}")]
    Io(String),
}

impl From<std::io::Error> for FruError {
    fn from(e: std::io::Error) -> Self {
        FruError::Io(e.to_string())
    }
}

/// FRUBench 统一 Result 别名。
pub type Result<T> = std::result::Result<T, FruError>;

impl FruError {
    /// 转成面向前端的中文错误字符串（已脱敏，可直接展示）。
    ///
    /// IPC command 边界用它把 `FruError` 转为 `Result<T, String>` 的错误分支。
    pub fn to_user_message(&self) -> String {
        self.to_string()
    }
}
