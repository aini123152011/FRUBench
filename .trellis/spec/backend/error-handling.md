# 错误处理（后端 / Rust）

> FRUBench 是高危写工具，错误处理的核心不是"返回错误码"，而是**保证危险操作失败后系统不被留在
> 不安全状态**（尤其写保护锁回）。

> 说明：全新工程，以下为团队约定。PR1 后用 `trellis-update-spec` 回填真实示例。

---

## 错误类型

用 `thiserror` 定义统一的领域错误枚举，集中在 `src/error.rs`：

```rust
#[derive(Debug, thiserror::Error)]
pub enum FruError {
    #[error("未找到 ipmitool：{0}")]
    IpmitoolNotFound(String),
    #[error("ipmitool 执行失败（退出码 {code:?}）：{stderr}")]
    IpmitoolFailed { code: Option<i32>, stderr: String },
    #[error("连接 BMC 失败：{0}")]
    Connection(String),
    #[error("备份失败，已中止写入：{0}")]    // 备份失败必须中止
    BackupFailed(String),
    #[error("读回校验不一致：{0}")]
    VerifyMismatch(String),
    #[error("写保护锁回失败，设备可能仍处于解锁状态：{0}")] // 最高优先级告警
    LockBackFailed(String),
    #[error("FRU 二进制解析失败：{0}")]
    FruParse(String),
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, FruError>;
```

IPC command 返回 `Result<T, String>`：在 command 边界把 `FruError` 转成可读中文字符串（已脱敏）
给前端。

---

## 错误传播模式

- `core` / `infra` 内部用 `?` 传播 `FruError`，不在中间层 `unwrap`/`expect`（除非是不可能失败的
  常量初始化，且写明理由）。
- **禁止 `unwrap()`/`expect()` 在含 IO/网络/进程/解析的路径上**——这些都会因外部状态失败。
- command 层是唯一做 `FruError → String` 转换的地方。

---

## SafeWrite 的保证锁回（关键）

写保护 post-hook（锁回）**必须在写入失败/panic 时也执行**。用 RAII/守卫保证，不要把锁回写在
可能被 `?` 提前返回跳过的位置。

```rust
// 用守卫确保 post-hook 一定执行（scopeguard 或自定义 Drop）
let _lock_guard = scopeguard::guard(&hooks, |hooks| {
    if let Err(e) = run_post_hooks(hooks) {
        // 锁回失败：最高优先级告警，不被原错误吞掉
        tracing::error!(target: "safewrite", "锁回失败，设备可能仍解锁：{e}");
        // 记录到审计；尽力重试；向上抛 LockBackFailed
    }
});
run_pre_hooks(&hooks)?;   // pre-hook 失败 → 不进入写入
apply_write(&plan)?;       // 写失败 → 守卫仍会触发锁回
verify_readback(&plan)?;   // 不一致 → VerifyMismatch，不自动重试
```

规则：
- **备份失败 = 立即中止**，绝不进入写入（返回 `BackupFailed`）。
- **读回不一致 = 返回 `VerifyMismatch`，不自动重试写入**，保留备份。
- **锁回失败 = `LockBackFailed`，独立上报**，附具体重锁命令，尽力重试；该错误不可被原写错误覆盖。
- pre-hook 已执行的解锁，其配对 post-hook 即使写未发生也要尝试恢复。

---

## 面向前端的错误返回

- command 返回的错误字符串用**中文**、可操作（告诉用户下一步），且**已脱敏**（不含密码）。
- 锁回失败这类需要人工干预的错误，前端要醒目区分（红色告警 + 重锁命令文本），不能和普通失败混同。

---

## 常见错误（反模式）

- ❌ 把锁回写在 `apply_write()?` 之后的普通语句 —— 写失败时被 `?` 跳过，设备留在解锁态。
- ❌ `ipmitool` 退出码 0 就当成功 —— 必须读回校验，退出码不保证字节落盘。
- ❌ 错误信息里带上完整 argv（含 `-P 明文密码`）—— 必须脱敏。
- ❌ 用 `unwrap()` 处理 `fru print` 解析 —— 厂商输出格式多变，必返回 `FruParse`。

