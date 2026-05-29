# 日志规范（后端 / Rust）

> 日志的第一要务：**绝不泄露密码**。FRUBench 用 `-P` 传密码（用户选择），命令里就含明文，因此
> 所有日志/预览/错误必须按 argv 位置脱敏。

> 说明：全新工程，以下为团队约定。PR1 后用 `trellis-update-spec` 回填真实示例。

---

## 日志库

用 `tracing` + `tracing-subscriber`，在 `src/logging.rs` 初始化。结构化字段优先（`key=value`），
便于过滤与排查。

---

## 日志级别

- `error`：危险操作失败、需人工干预（**锁回失败用 error**）、不可恢复错误。
- `warn`：读回不一致、可重试的瞬时失败、ipmitool 缺失但已降级。
- `info`：关键里程碑——连接成功、备份完成（含备份路径）、写入提交、校验通过、批量任务起止。
- `debug`：命令序列（脱敏后）、解析中间结果。
- `trace`：逐字节/逐字段细节，默认关闭。

---

## 结构化日志

为可追溯，写操作日志带统一字段：`host`、`profile`、`fru_id`、`op`（read/write/verify/hook）、
`result`。例：

```rust
tracing::info!(host = %host, profile = %profile, fru_id, op = "backup",
               path = %backup_path.display(), "FRU 备份完成");
```

---

## 该记什么

- 连接/读取/写入/校验/Hook 每一步的开始与结果。
- 备份文件路径（恢复时要用）。
- 命令序列——但**必须脱敏**（见下）。
- 批量场景逐机结果。

---

## 绝不记什么（红线）

- ❌ **密码明文**：`-P <password>` 的密码值。日志、预览、错误信息一律按 **argv 位置**把 `-P` 后一个
  元素遮成 `********`（不要按字符串匹配密码值，可能漏匹配或过度匹配）。
- ❌ 完整未脱敏 argv（哪怕 debug 级）。
- ❌ Redfish 凭据、密钥链取出的明文。

脱敏集中在一个"渲染 argv 供人阅读"的函数里，日志和命令预演都走它，杜绝绕过：

```rust
/// 把命令 argv 渲染为可读字符串，按位置遮蔽 -P 后的密码。
fn render_argv_masked(argv: &[String]) -> String { /* ... */ }
```

---

## 常见错误（反模式）

- ❌ 直接 `tracing::debug!("{:?}", cmd)` 打印含密码的 Command。
- ❌ 把 ipmitool stderr 原样塞进 error 而不检查其中是否回显了密码。
- ❌ 用 `println!` 而非 `tracing`（无级别、无结构、无法集中脱敏）。
