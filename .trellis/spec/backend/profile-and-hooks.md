# Profile / Hook / SafeWrite 契约（后端核心）

> 本文是 PR2 落地后的**可执行契约**（code-spec），描述 BMC profile 数据模型、写保护 Hook、
> SafeWrite 闭环的真实结构。源码：`src-tauri/src/core/profile.rs`、`core/safe_write.rs`、
> `infra/redfish.rs`、`infra/persist.rs`。

---

## Profile 数据模型

`Profile`（owned，可序列化持久化）字段：

```rust
pub struct Profile {
    pub id: String,                  // 稳定标识（如 "ibmc"、"openbmc-ax"）
    pub display_name: String,        // 中文显示名（如 "iBMC"）
    pub field_write: FieldWriteMethod, // StandardFieldEdit | HuaweiOemRaw
    pub supports_block_write: bool,
    pub default_cipher: u8,
    pub hooks: Vec<Hook>,
    pub builtin: bool,               // 内置只读种子标记
}
```

内置 5 个（`builtin_profiles()`，**已删除 generic**）：`ibmc` / `openubmc`（HuaweiOemRaw,
cipher 17）、`openbmc` / `openbmc-ax` / `openbmc-huakun`（StandardFieldEdit, cipher 3）。

> **Gotcha**：profile `id` 是稳定标识，持久化数据（自定义/内置 override）按 id 引用。改 id =
> 破坏已存数据。开发期可改，有真实用户数据后改 id 需迁移。`ibmc` 由 `huawei-ibmc` 改名而来。

---

## Hook 模型

```rust
pub struct Hook {
    pub phase: HookPhase,            // Pre 解锁 | Post 锁回
    pub must_run_on_failure: bool,   // 锁回类应为 true，防设备留在解锁态
    pub applies_to_fru: Option<u8>,  // None=所有槽位；Some(n)=仅 fru_id n
    pub action: HookAction,
}

#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HookAction {
    IpmiRaw { commands: Vec<Vec<String>> },     // 每条 raw 参数组（不含 base，执行时注入）
    Redfish { method, action_url, etag_url: Option<String>, body: Option<String>, insecure: bool },
}
```

### Convention：Hook 按 fru_id 过滤

`profile.hooks_for(phase, fru_id)` 返回该阶段、applies_to_fru 为 None 或 == fru_id 的 Hook。
SafeWrite 的 build_plan / execute 必须按**当前操作的 fru_id** 调用，不能取全部。

**为何**：HuaKun（§1.6）主板(fru 0)走 Redfish、BMC 板(fru 1)走 GPIO raw——对主板发 GPIO 命令
是错的。内置 huakun 据此声明：fru 0 一个 Redfish Pre hook，fru 1 一对 GPIO Pre/Post hook。

### Gotcha：Redfish ETag 必须拆 action_url / etag_url

> **Warning**：带 `Oem` 的写操作端点（action_url，如 `.../Oem/.../writeRegister`）通常**不能直接
> GET 取 ETag**（405 或无 ETag）。ETag 属于**资源对象**。
>
> 正确逻辑（`infra/redfish.rs`）：`etag_url` 非空 → GET 该资源取 ETag → POST `action_url` 带
> `If-Match`；`etag_url` 为空 → 直接 POST。**不要**对 action_url 自身 GET。

---

## ProfileStore（增删改 / 内置部分可编辑 / 持久化）

```rust
ProfileStore::new() / from_persisted(PersistedProfiles) / to_persisted() -> PersistedProfiles
  .all() -> Vec<&Profile>            // 内置在前、自定义在后
  .find(id) -> Result<&Profile>
  .add(p) / .update(p) / .remove(id) / .reset_to_default(id) / .clone_as(src,new_id,new_name)
```

### Convention：内置部分可编辑，字段写方式锁定

| 操作 | 内置 | 自定义 |
|---|---|---|
| 改 Hook / cipher / 显示名 | ✅ | ✅ |
| 改 `field_write` | ❌ 拒绝（高危，锁定） | ✅ |
| 删除 | ❌（用 reset_to_default 还原） | ✅ |
| 恢复默认 | ✅ reset_to_default | — |

`update` 对内置校验 `field_write` 与种子一致，否则返回 `InvalidArgument`。

### 持久化形态（`PersistedProfiles`，JSON，`<config>/frubench/profiles.json`）

```rust
struct PersistedProfiles { builtin_overrides: Vec<Profile>, custom: Vec<Profile> }
```

只存**被改过的内置**（与种子不同）+ 全部自定义。加载时种子叠加 override，且强制 `field_write`
保持种子值（防手改 JSON 绕过锁定）。

---

## SafeWrite 闭环（`core/safe_write.rs`）

顺序（不可变）：**备份 → 预演确认 → pre-hook 解锁 → 写 → 读回校验 → post-hook 锁回**。

- 备份失败 → 立即 `WriteFailed`，**不进入写入**。
- 读回不一致 → `VerifyMismatch`，**不自动重试**，保留备份。
- post-hook 锁回用 `scopeguard` 保证：写失败/panic 也执行；锁回失败 → `lock_back_failure`
  独立上报（含脱敏重锁命令），不被原错误吞掉。
- 命令预演与日志中密码经 `render_argv_masked` 按 argv 位置脱敏。
- `run_ipmi_hook` 遇 Redfish hook **显式报错**（不静默跳过）——execute 接真机时由 infra 层串联。

测试桩：`IpmiExecutor` trait（mock 注入成败），见 safe_write 单测
（备份失败中止 / 写失败锁回仍执行 / 锁回失败重锁 / 读回不一致 / 预演全脱敏 / HuaKun 按 fru 分流）。

---

## IPC command（`commands/mod.rs`，错误统一转中文 String）

| command | 入参 | 说明 |
|---|---|---|
| `detect_ipmitool` | — | 探测 `-V`，缺失返回中文可操作错误 |
| `list_profiles` | — | 全部 profile（内置+自定义） |
| `add_profile` / `update_profile` / `delete_profile` | profile / id | 增删改 |
| `reset_profile` | id | 内置恢复默认 |
| `clone_profile` | src_id, new_id, new_name | 克隆为自定义 |
| `build_write_plan` | conn, profile_id, fru_id, edits, backup_path | 生成脱敏预演计划 |
| `execute_safe_write` | conn, profile_id, fru_id, edits, backup_path | 执行写入闭环（真实 ipmitool），返回 SafeWriteResult，落审计 |
| `save_credential` / `delete_credential` / `has_credential` | host, user[, password] | OS 密钥链凭据增删查 |
| `list_audit` | limit | 最近 N 条写审计（AuditRecord） |

> profile 增删改后必须 `persist::save_store` 落盘。AppState 用 `Mutex<ProfileStore>` 托管，并持有
> `Option<AuditDb>`（打开失败则降级为不记录）。

---

## PR3 契约：凭据与审计

### 凭据（`infra/credentials.rs`，keyring 3.6.3）

- 标识：service=`frubench`，account=`<user>@<host>`。仅存**密码**（敏感）；host/user/profile/cipher
  等非敏感信息不在密钥链。
- `save_password` / `get_password`（无条目返回 `Ok(None)`）/ `delete_password`（幂等，无条目视为成功）。
- 三平台 feature：`apple-native`（macOS）/ `windows-native`（Windows）/ `sync-secret-service`（Linux）。
- 前端：连接成功 `save_credential`；密钥链不提供枚举，凭据列表由"最近连接"驱动 + `has_credential` 标注。

### 审计（`infra/db.rs`）

- `AuditEntry`（写入）/ `AuditRecord`（读取，含 id/ts，`Serialize` 给前端）。
- `execute_safe_write` 执行后落审计：`result` 据 `SafeWriteResult` 归类，**锁回失败优先级最高**；
  `changed` 为 `[{section,index,new}]` JSON（无密码）；审计写失败只 warn 降级，不阻断写结果返回。
- 详见 [数据库规范](./database-guidelines.md)。

### SafeWriteResult（IPC 返回，前端 zod 校验）

```
{ outcome: "Success" | {VerifyMismatch:{detail}} | {WriteFailed:{detail}},
  backup_path: string,
  lock_back_failure: null | { manual_relock: string[], detail } }
```

前端 `resultKind()` 归一：`lock_back_failure` 非空 → lockfail（最高优先）；否则 Success→success，
其余→mismatch（红条）。
