# 目录结构（后端 / Rust 逻辑层）

> FRUBench 后端 = Tauri 应用的 Rust 侧（`src-tauri/`），承载 ipmitool 编排、SafeWrite 闭环、
> profile 适配、Redfish、凭据/密钥链、本地 SQLite。前端 React/TS 见 `../frontend/`。

> 说明：本项目为全新工程，以下为**团队约定与计划布局**（依据 PRD 决策与 research）。PR1 脚手架
> 落地后，用 `trellis-update-spec` 把"约定"校正为真实文件路径与示例。

---

## 计划目录布局

```
src-tauri/
├── Cargo.toml
├── tauri.conf.json
└── src/
    ├── main.rs              # Tauri 入口，注册 IPC command、初始化 DB/日志
    ├── lib.rs               # 模块声明
    ├── commands/            # Tauri IPC command（薄边界层，仅参数转换 + 调用 core）
    │   ├── mod.rs
    │   ├── connection.rs     # 连接/测连通/列 FRU
    │   ├── fru.rs            # 读取/字段编辑/SafeWrite
    │   ├── bin_file.rs       # 离线 bin 导入/解析/导出
    │   └── batch.rs          # 批量任务入队/查询
    ├── core/                # 纯领域逻辑（无 Tauri 依赖，可独立单测）
    │   ├── mod.rs
    │   ├── ipmitool.rs       # ipmitool 进程执行器（argv 数组、禁 shell）
    │   ├── profile.rs        # profile 数据驱动声明（命令集/Hook/cipher）
    │   ├── command_builder.rs# 按 profile 构造命令序列（单测重点）
    │   ├── safe_write.rs     # 备份→预演→pre-hook→写→读回→post-hook 锁回
    │   ├── fru_binary.rs     # FRU 二进制编解码（Common Header/区/checksum）
    │   ├── hooks.rs         # 写保护 Hook 模型（must_run_on_failure）
    │   └── verify.rs        # 读回校验（字段 + 字节）
    ├── infra/               # 外部交互实现
    │   ├── mod.rs
    │   ├── redfish.rs        # Redfish HTTP（reqwest，自签证书开关，ETag/If-Match）
    │   ├── credentials.rs    # OS 密钥链（keyring crate）
    │   └── db.rs            # SQLite（sqlx）连接 + 审计/批量任务持久化
    ├── error.rs             # 统一错误类型（见 error-handling.md）
    └── logging.rs           # tracing 初始化 + 脱敏（见 logging-guidelines.md）
```

---

## 模块组织约定

- **分层依赖单向**：`commands/` → `core/` + `infra/`；`core/` 不依赖 `commands/`，也尽量不依赖
  `infra/`（通过 trait 注入），保证领域逻辑可纯单测。
- **command 层只做边界**：解析前端传入的参数 → 转成 `core` 的强类型入参 → 调用 → 包装返回。
  不在 command 里写领域逻辑。
- **副作用集中**：进程 spawn 在 `core/ipmitool.rs`；文件读写在 `core/fru_binary.rs` /
  `safe_write.rs`；网络在 `infra/redfish.rs`；DB 在 `infra/db.rs`。不要把这些散落到各处。
- **profile 数据驱动**：新增 BMC 厂商 = 在 `core/profile.rs` 加一条声明（命令模板 + Hook 列表 +
  默认 cipher），不改控制流。

---

## 命名约定

- 文件/模块：`snake_case`（Rust 惯例）。
- 类型：`UpperCamelCase`；函数/变量：`snake_case`；常量：`SCREAMING_SNAKE_CASE`。
- IPC command 函数名用动词短语，前缀对应领域：`fru_read` / `fru_safe_write` /
  `connection_test` / `batch_enqueue`。
- 测试模块紧邻被测代码：`#[cfg(test)] mod tests`（命令构造/profile/校验等纯逻辑），集成测试放
  `src-tauri/tests/`。

---

## 注释与文档语言

**全部用中文**（团队要求）：模块/函数文档注释（`///`）、行内注释、提交说明均中文。

---

## 示例（待回填）

PR1 脚手架落地后，在此链接 `core/command_builder.rs` 与其单测作为"分层 + 数据驱动 profile"的
范例。
