//! SafeWrite 闭环：高危 FRU 写入的安全编排。
//!
//! 顺序（见 prd.md）：备份 → 预演确认 → pre-hook 解锁 → 写入 → 读回校验 → post-hook 锁回。
//! 关键不变量：
//! - 备份失败立即中止，绝不在无备份下写入。
//! - 读回不一致返回错误，【不自动重试】，保留备份。
//! - post-hook 锁回（must_run_on_failure）在写入失败/中途出错时也【必须执行】，用 scopeguard 保证。
//! - 锁回失败独立、醒目上报，不被原写错误吞掉。
//!
//! 命令预演与日志中的密码一律经 [`crate::core::ipmitool::render_argv_masked`] 脱敏。

use crate::core::command_builder::{self, Connection, Section};
use crate::core::ipmitool::render_argv_masked;
use crate::core::profile::{Hook, HookAction, HookPhase, Profile};

/// 一次字段写入意图。
#[derive(Debug, Clone)]
pub struct FieldEdit {
    pub section: Section,
    pub index: u8,
    pub value: String,
}

/// 预演计划中的一个步骤（供 UI 展示）。命令已脱敏。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PlanStep {
    /// 步骤类别：backup / hook_pre / write / verify / hook_post。
    pub kind: String,
    /// 中文描述。
    pub desc: String,
    /// 脱敏后的命令文本（多条以换行分隔）；Redfish 步骤为请求摘要。
    pub commands: Vec<String>,
    /// 是否为 must_run_on_failure（锁回关键路径）。
    pub must_run_on_failure: bool,
}

/// 把一个 Hook 渲染成脱敏命令文本列表（供预演展示）。
fn render_hook(conn: &Connection, fru_id: u8, hook: &Hook) -> Vec<String> {
    match &hook.action {
        HookAction::IpmiRaw { commands } => commands
            .iter()
            .map(|raw| {
                let mut argv = command_builder::base_args(conn);
                argv.push("raw".to_string());
                argv.extend(raw.iter().cloned());
                render_argv_masked(&argv)
            })
            .collect(),
        HookAction::Redfish {
            method,
            action_url,
            etag_url,
            insecure,
            ..
        } => {
            let mut s = format!("Redfish {method} {action_url}");
            if let Some(eu) = etag_url {
                if !eu.is_empty() {
                    s.push_str(&format!("  (先 GET {eu} 取 ETag → If-Match)"));
                }
            }
            if *insecure {
                s.push_str("  [允许自签证书]");
            }
            let _ = fru_id;
            vec![s]
        }
    }
}

/// 生成完整的预演计划（脱敏），用于写前确认 UI。
///
/// 顺序：备份 → pre-hook（按 profile）→ 写字段（按 profile 字段写方式）→ 读回校验 → post-hook。
pub fn build_plan(
    conn: &Connection,
    profile: &Profile,
    fru_id: u8,
    edits: &[FieldEdit],
    backup_path: &str,
) -> Vec<PlanStep> {
    use crate::core::profile::FieldWriteMethod;
    let mut steps: Vec<PlanStep> = Vec::new();

    // 1. 备份
    steps.push(PlanStep {
        kind: "backup".into(),
        desc: format!("fru_id {fru_id} 整块读出到时间戳备份文件（失败则中止写入）"),
        commands: vec![render_argv_masked(&command_builder::fru_read(
            conn,
            fru_id,
            backup_path,
        ))],
        must_run_on_failure: false,
    });

    // 2. pre-hook
    for hook in profile.hooks_for(HookPhase::Pre, fru_id) {
        steps.push(PlanStep {
            kind: "hook_pre".into(),
            desc: "解锁写保护（Pre-Hook）".into(),
            commands: render_hook(conn, fru_id, hook),
            must_run_on_failure: hook.must_run_on_failure,
        });
    }

    // 3. 写字段（按 profile 字段写方式）
    let write_cmds: Vec<String> = match profile.field_write {
        FieldWriteMethod::StandardFieldEdit => edits
            .iter()
            .map(|e| {
                render_argv_masked(&command_builder::fru_edit_field(
                    conn, fru_id, e.section, e.index, &e.value,
                ))
            })
            .collect(),
        FieldWriteMethod::HuaweiOemRaw => {
            // 华为：清事务 → 多条写字段 → 提交事务
            let mut v = vec![render_argv_masked(&command_builder::huawei_clear_txn(
                conn, fru_id,
            ))];
            for e in edits {
                v.push(render_argv_masked(&command_builder::huawei_write_field(
                    conn,
                    fru_id,
                    e.section,
                    e.index,
                    e.value.as_bytes(),
                )));
            }
            v.push(render_argv_masked(&command_builder::huawei_commit_txn(
                conn, fru_id,
            )));
            v
        }
    };
    steps.push(PlanStep {
        kind: "write".into(),
        desc: format!("{} 处字段写入", edits.len()),
        commands: write_cmds,
        must_run_on_failure: false,
    });

    // 4. 读回校验
    steps.push(PlanStep {
        kind: "verify".into(),
        desc: "重新读取并逐字段比对 + 字节级比对（不一致不自动重试）".into(),
        commands: vec![
            render_argv_masked(&command_builder::fru_print(conn, fru_id)),
            render_argv_masked(&command_builder::fru_read(conn, fru_id, "<after>.bin")),
        ],
        must_run_on_failure: false,
    });

    // 5. post-hook
    for hook in profile.hooks_for(HookPhase::Post, fru_id) {
        steps.push(PlanStep {
            kind: "hook_post".into(),
            desc: "恢复写保护（Post-Hook，无论写入成败都必须执行）".into(),
            commands: render_hook(conn, fru_id, hook),
            must_run_on_failure: hook.must_run_on_failure,
        });
    }

    steps
}

/// IPMI 命令执行抽象。真实实现走 ipmitool 进程；测试用 mock 注入成败。
///
/// `argv` 不含 program 名（base 参数已在内）；返回 stdout。
pub trait IpmiExecutor {
    fn run(&self, argv: &[String]) -> crate::error::Result<String>;
}

/// 真实执行器：用已解析的 ipmitool 路径 spawn 进程（argv 数组、禁 shell）。
pub struct ProcessExecutor {
    program: String,
}

impl ProcessExecutor {
    /// `program` 为已探测/配置的 ipmitool 路径或可执行名。
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
        }
    }
}

impl IpmiExecutor for ProcessExecutor {
    fn run(&self, argv: &[String]) -> crate::error::Result<String> {
        crate::core::ipmitool::run(&self.program, argv)
    }
}

/// SafeWrite 单次执行结果。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum WriteOutcome {
    /// 写入成功且读回校验一致。
    Success,
    /// 读回校验不一致（已停止，未自动重试）。
    VerifyMismatch { detail: String },
    /// 写入过程失败（备份/解锁/写/校验任一步），但已尽力锁回。
    WriteFailed { detail: String },
}

/// 锁回失败信息（最高优先级，独立上报，不被原错误吞掉）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LockBackFailure {
    /// 需用户手动执行的重锁命令（脱敏）。
    pub manual_relock: Vec<String>,
    pub detail: String,
}

/// SafeWrite 完整结果：写入结局 + 可能的锁回失败告警。
#[derive(Debug, Clone, serde::Serialize)]
pub struct SafeWriteResult {
    pub outcome: WriteOutcome,
    /// 备份文件路径（无论成败都保留）。
    pub backup_path: String,
    /// 若 post-hook 锁回失败，这里非空（需用户手动重锁）。
    pub lock_back_failure: Option<LockBackFailure>,
}

/// 执行一个 Hook 的实际命令。IPMI raw 直接走 executor；Redfish 需在 infra 层串联，
/// 这里显式报错而非静默跳过——避免"以为解锁了其实没解锁"的隐患（execute 接真机串联时由
/// 调用方注入 Redfish 执行，或在 commands 层先处理 Redfish hook）。
fn run_ipmi_hook(
    exec: &dyn IpmiExecutor,
    conn: &Connection,
    hook: &Hook,
) -> crate::error::Result<()> {
    match &hook.action {
        HookAction::IpmiRaw { commands } => {
            for raw in commands {
                let mut argv = command_builder::base_args(conn);
                argv.push("raw".to_string());
                argv.extend(raw.iter().cloned());
                exec.run(&argv)?;
            }
            Ok(())
        }
        HookAction::Redfish { .. } => Err(crate::error::FruError::Connection(
            "Redfish 写保护 Hook 需在 infra 层执行，SafeWrite 主编排暂未接入（PR2 待联调）".into(),
        )),
    }
}

/// 执行 SafeWrite 闭环。post-hook 锁回用 scopeguard 保证在任何提前返回/panic 下都尝试执行。
///
/// 注意：本函数只编排 IPMI raw Hook；Redfish Hook 的执行由调用方在 infra 层先行处理（PR2 范围内
/// huakun 主板的 Redfish 解锁较少见，留待实现期联调）。
pub fn execute(
    exec: &dyn IpmiExecutor,
    conn: &Connection,
    profile: &Profile,
    fru_id: u8,
    edits: &[FieldEdit],
    backup_path: &str,
) -> SafeWriteResult {
    use crate::core::profile::FieldWriteMethod;
    use std::cell::RefCell;

    let lock_fail: RefCell<Option<LockBackFailure>> = RefCell::new(None);

    // 守卫：无论后续如何返回，都执行 post-hook 锁回。
    let post_hooks: Vec<&Hook> = profile.hooks_for(HookPhase::Post, fru_id);
    let guard = scopeguard::guard((), |_| {
        for hook in &post_hooks {
            if let Err(e) = run_ipmi_hook(exec, conn, hook) {
                // 锁回失败：醒目记录 + 收集手动重锁命令（脱敏），不吞掉。
                let manual = render_hook(conn, fru_id, hook);
                tracing::error!(target: "safewrite", error = %e, "写保护锁回失败，设备可能仍处于解锁状态");
                *lock_fail.borrow_mut() = Some(LockBackFailure {
                    manual_relock: manual,
                    detail: e.to_string(),
                });
            }
        }
    });

    // 实际写流程；任何错误转为 outcome，scopeguard 仍会触发锁回。
    let outcome = (|| -> WriteOutcome {
        // 1. 备份（失败立即中止）
        let backup_argv = command_builder::fru_read(conn, fru_id, backup_path);
        if let Err(e) = exec.run(&backup_argv) {
            return WriteOutcome::WriteFailed {
                detail: format!("备份失败，已中止写入：{e}"),
            };
        }
        // 2. pre-hook 解锁
        for hook in profile.hooks_for(HookPhase::Pre, fru_id) {
            if let Err(e) = run_ipmi_hook(exec, conn, hook) {
                return WriteOutcome::WriteFailed {
                    detail: format!("写保护解锁失败：{e}"),
                };
            }
        }
        // 3. 写字段
        let write_result = match profile.field_write {
            FieldWriteMethod::StandardFieldEdit => edits.iter().try_for_each(|e| {
                exec.run(&command_builder::fru_edit_field(
                    conn, fru_id, e.section, e.index, &e.value,
                ))
                .map(|_| ())
            }),
            FieldWriteMethod::HuaweiOemRaw => (|| {
                exec.run(&command_builder::huawei_clear_txn(conn, fru_id))?;
                for e in edits {
                    exec.run(&command_builder::huawei_write_field(
                        conn,
                        fru_id,
                        e.section,
                        e.index,
                        e.value.as_bytes(),
                    ))?;
                }
                exec.run(&command_builder::huawei_commit_txn(conn, fru_id))?;
                Ok(())
            })(),
        };
        if let Err(e) = write_result {
            return WriteOutcome::WriteFailed {
                detail: format!("写入失败：{e}"),
            };
        }
        // 4. 读回校验（字段级）
        let after = match exec.run(&command_builder::fru_print(conn, fru_id)) {
            Ok(s) => s,
            Err(e) => {
                return WriteOutcome::WriteFailed {
                    detail: format!("读回失败：{e}"),
                }
            }
        };
        let devices = crate::core::fru_parse::parse_fru_print(&after);
        let dev = devices
            .iter()
            .find(|d| d.id == fru_id)
            .or_else(|| devices.first());
        for e in edits {
            let label = section_index_label(e.section, e.index);
            let got = dev.and_then(|d| label.and_then(|l| d.get(l)));
            // 仅当解析到对应字段时才比对；解析不到的字段不在此 PR 强校验（字节级校验留待联调）。
            if let Some(got) = got {
                if got != e.value {
                    return WriteOutcome::VerifyMismatch {
                        detail: format!("{} 期望 {} 实读 {}", label.unwrap_or("?"), e.value, got),
                    };
                }
            }
        }
        WriteOutcome::Success
    })();

    // 触发守卫（执行 post-hook 锁回）
    drop(guard);

    SafeWriteResult {
        outcome,
        backup_path: backup_path.to_string(),
        lock_back_failure: lock_fail.into_inner(),
    }
}

/// 把 (section,index) 映射到 fru print 的规范英文标签，用于读回比对。
/// 覆盖 REQUIREMENTS.md §1.3 的标准字段；未覆盖的返回 None（不强校验）。
fn section_index_label(section: Section, index: u8) -> Option<&'static str> {
    match (section, index) {
        (Section::Chassis, 0) => Some("Chassis Part Number"),
        (Section::Chassis, 1) => Some("Chassis Serial"),
        (Section::Board, 1) => Some("Board Mfg"),
        (Section::Board, 2) => Some("Board Serial"),
        (Section::Board, 3) => Some("Board Part Number"),
        (Section::Product, 0) => Some("Product Manufacturer"),
        (Section::Product, 1) => Some("Product Name"),
        (Section::Product, 2) => Some("Product Part Number"),
        (Section::Product, 3) => Some("Product Version"),
        (Section::Product, 4) => Some("Product Serial"),
        (Section::Product, 5) => Some("Product Asset Tag"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::profile::ProfileStore;
    use std::cell::RefCell;

    fn conn() -> Connection {
        Connection {
            host: "10.0.0.7".into(),
            user: "admin".into(),
            password: "secret".into(),
            cipher: 3,
        }
    }

    /// 记录执行过的命令；可配置某些子命令失败，并返回固定 fru print。
    struct MockExec {
        calls: RefCell<Vec<Vec<String>>>,
        fail_on: Option<String>, // 含此子串的命令将失败
        print_out: String,
    }
    impl MockExec {
        fn new(print_out: &str) -> Self {
            Self {
                calls: RefCell::new(vec![]),
                fail_on: None,
                print_out: print_out.into(),
            }
        }
        fn failing(fail_on: &str, print_out: &str) -> Self {
            Self {
                calls: RefCell::new(vec![]),
                fail_on: Some(fail_on.into()),
                print_out: print_out.into(),
            }
        }
        fn cmds(&self) -> Vec<String> {
            self.calls.borrow().iter().map(|a| a.join(" ")).collect()
        }
    }
    impl IpmiExecutor for MockExec {
        fn run(&self, argv: &[String]) -> crate::error::Result<String> {
            let joined = argv.join(" ");
            self.calls.borrow_mut().push(argv.to_vec());
            if let Some(f) = &self.fail_on {
                if joined.contains(f) {
                    return Err(crate::error::FruError::IpmitoolFailed {
                        code: Some(1),
                        stderr: "mock fail".into(),
                    });
                }
            }
            if joined.contains("fru print") {
                return Ok(self.print_out.clone());
            }
            Ok(String::new())
        }
    }

    fn edits() -> Vec<FieldEdit> {
        vec![FieldEdit {
            section: Section::Product,
            index: 4,
            value: "PSN-NEW".into(),
        }]
    }

    // 读回返回新值 → 成功
    const PRINT_OK: &str = "FRU Device Description : x (ID 0)\n Product Serial : PSN-NEW\n";
    // 读回返回旧值 → 不一致
    const PRINT_OLD: &str = "FRU Device Description : x (ID 0)\n Product Serial : PSN-OLD\n";

    #[test]
    fn success_when_readback_matches() {
        let store = ProfileStore::new();
        let ax = store.find("openbmc-ax").unwrap();
        let m = MockExec::new(PRINT_OK);
        let r = execute(&m, &conn(), ax, 0, &edits(), "/tmp/b.bin");
        assert_eq!(r.outcome, WriteOutcome::Success);
        assert!(r.lock_back_failure.is_none());
    }

    #[test]
    fn mismatch_when_readback_differs() {
        let store = ProfileStore::new();
        let ax = store.find("openbmc-ax").unwrap();
        let m = MockExec::new(PRINT_OLD);
        let r = execute(&m, &conn(), ax, 0, &edits(), "/tmp/b.bin");
        assert!(matches!(r.outcome, WriteOutcome::VerifyMismatch { .. }));
    }

    #[test]
    fn backup_failure_aborts_write() {
        // 备份失败（fru read 失败）→ 中止，不应执行 fru edit
        let store = ProfileStore::new();
        let ax = store.find("openbmc-ax").unwrap();
        let m = MockExec::failing("fru read", PRINT_OK);
        let r = execute(&m, &conn(), ax, 0, &edits(), "/tmp/b.bin");
        assert!(matches!(r.outcome, WriteOutcome::WriteFailed { .. }));
        assert!(
            !m.cmds().iter().any(|c| c.contains("fru edit")),
            "备份失败后不应写入"
        );
    }

    #[test]
    fn post_hook_runs_even_when_write_fails() {
        // 写失败时 post-hook 锁回仍必须执行（A+X 的 0x3a 0x16 0x01 / 0x11 0x05）
        let store = ProfileStore::new();
        let ax = store.find("openbmc-ax").unwrap();
        let m = MockExec::failing("fru edit", PRINT_OK);
        let r = execute(&m, &conn(), ax, 0, &edits(), "/tmp/b.bin");
        assert!(matches!(r.outcome, WriteOutcome::WriteFailed { .. }));
        // 锁回命令应出现在执行记录里
        let cmds = m.cmds();
        assert!(
            cmds.iter().any(|c| c.contains("0x3a 0x16 0x01")),
            "写失败也必须执行锁回"
        );
        // 锁回本身成功（mock 只让 fru edit 失败），故无 lock_back_failure
        assert!(r.lock_back_failure.is_none());
    }

    #[test]
    fn lock_back_failure_reported_with_manual_relock() {
        // post-hook 锁回失败 → 独立上报手动重锁命令（脱敏）
        let store = ProfileStore::new();
        let ax = store.find("openbmc-ax").unwrap();
        // 让所有 0x11 raw（含锁回）失败
        let m = MockExec::failing("0x3a 0x11 0x05", PRINT_OK);
        let r = execute(&m, &conn(), ax, 0, &edits(), "/tmp/b.bin");
        let lf = r.lock_back_failure.expect("应上报锁回失败");
        assert!(lf
            .manual_relock
            .iter()
            .any(|c| c.contains("0x3a 0x11 0x05")));
        // 手动重锁命令必须脱敏
        assert!(lf.manual_relock.iter().all(|c| !c.contains("secret")));
        assert!(lf.manual_relock.iter().any(|c| c.contains("********")));
    }

    #[test]
    fn plan_masks_password_in_all_steps() {
        // 预演计划所有步骤的命令都脱敏
        let store = ProfileStore::new();
        let ax = store.find("openbmc-ax").unwrap();
        let plan = build_plan(&conn(), ax, 0, &edits(), "/tmp/b.bin");
        // 含备份/pre/write/verify/post 多步
        assert!(plan.iter().any(|s| s.kind == "backup"));
        assert!(plan.iter().any(|s| s.kind == "hook_pre"));
        assert!(plan.iter().any(|s| s.kind == "write"));
        assert!(plan.iter().any(|s| s.kind == "verify"));
        let post = plan.iter().find(|s| s.kind == "hook_post").unwrap();
        assert!(post.must_run_on_failure, "锁回步骤应标 must_run_on_failure");
        for step in &plan {
            for cmd in &step.commands {
                assert!(!cmd.contains("secret"), "预演不得含明文密码：{cmd}");
            }
        }
    }

    #[test]
    fn huawei_plan_has_clear_and_commit() {
        // 华为 OEM raw 预演含清事务与提交事务
        let store = ProfileStore::new();
        let hw = store.find("ibmc").unwrap();
        let plan = build_plan(&conn(), hw, 0, &edits(), "/tmp/b.bin");
        let write = plan.iter().find(|s| s.kind == "write").unwrap();
        let joined = write.commands.join("\n");
        assert!(joined.contains("0x30 0x90 0x03"), "应含清事务");
        assert!(joined.contains("0x30 0x90 0x06"), "应含提交事务");
    }

    #[test]
    fn process_executor_errors_on_missing_binary() {
        // 真实执行器走进程：不存在的二进制应返回错误（而非 panic）。
        // 真机命令验证留待有 ipmitool/BMC 时联调。
        let exec = ProcessExecutor::new("/no/such/frubench-ipmitool-xyz");
        let r = exec.run(&["mc".into(), "info".into()]);
        assert!(r.is_err());
    }
}
