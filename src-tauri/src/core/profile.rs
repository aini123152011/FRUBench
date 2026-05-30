//! BMC profile 数据模型、内置种子与持久化存储。
//!
//! 设计（见 prd.md 与 docs/REQUIREMENTS.md）：profile 是【声明式数据】，由字段写方式、整块写
//! 支持、写保护 Hook、默认 cipher 组成。profile 由用户【手动选择】，工具不自动推断。
//!
//! PR2 起 profile 可持久化：内置 6 个为【只读种子】，用户可【克隆/新建】自定义 profile 并增删改。
//! 自定义 profile 存为 JSON（PR3 再并入 SQLite）。

use serde::{Deserialize, Serialize};

use crate::error::{FruError, Result};

/// 字段写入方式。不同 profile 用不同机制写字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldWriteMethod {
    /// 标准 OpenBMC/Generic：`fru edit <id> field <section> <index> "<value>"`。
    /// 限制：通常只能改已存在且非空字段。
    StandardFieldEdit,
    /// 华为 iBMC / OpenUBMC：OEM raw `0x30 0x90`（清事务 → 写字段 → 提交事务）。
    HuaweiOemRaw,
}

/// Hook 执行阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HookPhase {
    /// 写入前：解除写保护。
    Pre,
    /// 写入后：恢复写保护。
    Post,
}

/// 一个写保护 Hook 的接口实现。两种接口形态对应不同的执行方式与表单。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HookAction {
    /// IPMI raw 命令序列。每条是一组 raw 参数（不含 base 参数，执行时自动注入）。
    /// 例：`[["0x3a","0x16","0x00"], ["0x3a","0x11","0x03","148"]]`。
    IpmiRaw { commands: Vec<Vec<String>> },
    /// Redfish HTTP 调用。仅用于解锁/锁回写保护，不读写 FRU 数据。
    Redfish {
        method: String,
        url: String,
        /// 请求体（JSON 文本，可空）。
        body: Option<String>,
        /// 是否先 GET 取 ETag，再以 If-Match 头发起写请求。
        if_match: bool,
        /// 是否允许自签证书（跳过证书校验）。
        insecure: bool,
    },
}

/// 一个写保护 Hook。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hook {
    /// 执行阶段（pre 解锁 / post 锁回）。
    pub phase: HookPhase,
    /// 失败时是否仍必须执行。锁回类 Hook 应为 true，防止设备留在解锁态。
    pub must_run_on_failure: bool,
    /// 接口实现。
    pub action: HookAction,
}

/// 一个 BMC profile 的完整声明（owned，可序列化持久化）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// 稳定标识（用于配置存储 / IPC 传参）。
    pub id: String,
    /// 面向用户的中文显示名。
    pub display_name: String,
    /// 字段写入方式。
    pub field_write: FieldWriteMethod,
    /// 是否支持整块写（`fru write <id> <bin>`）。本项目所有 profile 均支持。
    pub supports_block_write: bool,
    /// 默认 cipher suite。
    pub default_cipher: u8,
    /// 写保护 Hook 列表，按顺序执行。
    pub hooks: Vec<Hook>,
    /// 是否为内置只读 profile（内置不可编辑/删除，只能克隆）。
    pub builtin: bool,
}

impl Profile {
    /// 返回某阶段的 Hook（保持声明顺序）。
    pub fn hooks_for(&self, phase: HookPhase) -> Vec<&Hook> {
        self.hooks.iter().filter(|h| h.phase == phase).collect()
    }
}

/// 便捷构造 IPMI raw Hook。
fn ipmi_hook(phase: HookPhase, must: bool, cmds: &[&[&str]]) -> Hook {
    Hook {
        phase,
        must_run_on_failure: must,
        action: HookAction::IpmiRaw {
            commands: cmds
                .iter()
                .map(|c| c.iter().map(|s| s.to_string()).collect())
                .collect(),
        },
    }
}

/// 构造全部内置 profile（只读种子）。顺序与 docs/REQUIREMENTS.md 总览表一致。
///
/// Hook 字节序列来自 REQUIREMENTS.md §1.5（A+X）；HuaKun 的 Redfish/GPIO 在 §1.6，此处先放
/// IPMI raw GPIO 占位，Redfish 主板解锁留待实现期对照真实设备补全 URL。
pub fn builtin_profiles() -> Vec<Profile> {
    vec![
        Profile {
            id: "huawei-ibmc".into(),
            display_name: "华为 iBMC".into(),
            field_write: FieldWriteMethod::HuaweiOemRaw,
            supports_block_write: true,
            default_cipher: 17,
            // OEM raw 的提交事务（0x06）由写流程内置，不作为独立 Hook。
            hooks: vec![],
            builtin: true,
        },
        Profile {
            id: "openubmc".into(),
            display_name: "OpenUBMC".into(),
            field_write: FieldWriteMethod::HuaweiOemRaw,
            supports_block_write: true,
            default_cipher: 17,
            hooks: vec![],
            builtin: true,
        },
        Profile {
            id: "openbmc".into(),
            display_name: "OpenBMC".into(),
            field_write: FieldWriteMethod::StandardFieldEdit,
            supports_block_write: true,
            default_cipher: 3,
            hooks: vec![],
            builtin: true,
        },
        Profile {
            id: "openbmc-ax".into(),
            display_name: "OpenBMC A+X".into(),
            field_write: FieldWriteMethod::StandardFieldEdit,
            supports_block_write: true,
            default_cipher: 3,
            // §1.5：Pre 解锁 + Post 锁回（Post 必须 must_run_on_failure）。
            hooks: vec![
                ipmi_hook(
                    HookPhase::Pre,
                    false,
                    &[
                        &["0x3a", "0x16", "0x00"],
                        &["0x3a", "0x11", "0x03", "148"],
                        &["0x3a", "0x11", "0x04", "148"],
                    ],
                ),
                ipmi_hook(
                    HookPhase::Post,
                    true,
                    &[
                        &["0x3a", "0x11", "0x05", "148"],
                        &["0x3a", "0x11", "0x02", "148"],
                        &["0x3a", "0x16", "0x01"],
                    ],
                ),
            ],
            builtin: true,
        },
        Profile {
            id: "openbmc-huakun".into(),
            display_name: "OpenBMC HuaKun".into(),
            field_write: FieldWriteMethod::StandardFieldEdit,
            supports_block_write: true,
            default_cipher: 3,
            // §1.6：BMC 板（fru_id 1）走 IPMI raw GPIO 解锁/锁回；主板（fru_id 0）走 Redfish，
            // Redfish URL 因设备而异，实现期对照真实设备补全，这里给 GPIO 占位。
            hooks: vec![
                ipmi_hook(HookPhase::Pre, false, &[&["0x3a", "0x12", "0x00", "0x00"]]),
                ipmi_hook(HookPhase::Post, true, &[&["0x3a", "0x12", "0x00", "0x01"]]),
            ],
            builtin: true,
        },
        Profile {
            id: "generic".into(),
            display_name: "通用 (generic)".into(),
            field_write: FieldWriteMethod::StandardFieldEdit,
            supports_block_write: true,
            default_cipher: 3,
            hooks: vec![],
            builtin: true,
        },
    ]
}

/// Profile 存储：内置只读种子 + 用户自定义。自定义部分可持久化为 JSON。
///
/// 合并视图 = 内置在前、自定义在后。`find`/`all` 返回合并视图；增删改只作用于自定义。
#[derive(Debug, Clone)]
pub struct ProfileStore {
    builtin: Vec<Profile>,
    custom: Vec<Profile>,
}

impl Default for ProfileStore {
    fn default() -> Self {
        Self {
            builtin: builtin_profiles(),
            custom: Vec::new(),
        }
    }
}

impl ProfileStore {
    /// 仅内置种子（无自定义）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 从自定义 profile 列表构造（内置始终来自种子，不从外部加载）。
    pub fn with_custom(custom: Vec<Profile>) -> Self {
        Self {
            builtin: builtin_profiles(),
            // 持久化数据可能被手改，强制 builtin=false，避免冒充内置。
            custom: custom
                .into_iter()
                .map(|mut p| {
                    p.builtin = false;
                    p
                })
                .collect(),
        }
    }

    /// 合并视图：内置在前，自定义在后。
    pub fn all(&self) -> Vec<&Profile> {
        self.builtin.iter().chain(self.custom.iter()).collect()
    }

    /// 按 id 查找（先内置后自定义）。
    pub fn find(&self, id: &str) -> Result<&Profile> {
        self.builtin
            .iter()
            .chain(self.custom.iter())
            .find(|p| p.id == id)
            .ok_or_else(|| FruError::UnknownProfile(id.to_string()))
    }

    /// 当前自定义 profile（用于持久化）。
    pub fn custom(&self) -> &[Profile] {
        &self.custom
    }

    /// 校验 id 是否可用作【新增】自定义 profile（非空、不与任何现有 id 冲突）。
    fn check_new_id(&self, id: &str) -> Result<()> {
        if id.trim().is_empty() {
            return Err(FruError::InvalidArgument("Profile ID 不能为空".into()));
        }
        if self
            .builtin
            .iter()
            .chain(self.custom.iter())
            .any(|p| p.id == id)
        {
            return Err(FruError::InvalidArgument(format!(
                "Profile ID 已存在：{id}"
            )));
        }
        Ok(())
    }

    /// 新增自定义 profile。id 冲突或为空则报错。
    pub fn add(&mut self, mut p: Profile) -> Result<()> {
        self.check_new_id(&p.id)?;
        p.builtin = false;
        self.custom.push(p);
        Ok(())
    }

    /// 更新自定义 profile（按 id）。内置不可改；不存在则报错。
    pub fn update(&mut self, mut p: Profile) -> Result<()> {
        if self.builtin.iter().any(|b| b.id == p.id) {
            return Err(FruError::InvalidArgument(format!(
                "内置 Profile 只读，不可编辑：{}",
                p.id
            )));
        }
        let slot = self
            .custom
            .iter_mut()
            .find(|c| c.id == p.id)
            .ok_or_else(|| FruError::UnknownProfile(p.id.clone()))?;
        p.builtin = false;
        *slot = p;
        Ok(())
    }

    /// 删除自定义 profile（按 id）。内置不可删；不存在则报错。
    pub fn remove(&mut self, id: &str) -> Result<()> {
        if self.builtin.iter().any(|b| b.id == id) {
            return Err(FruError::InvalidArgument(format!(
                "内置 Profile 只读，不可删除：{id}"
            )));
        }
        let before = self.custom.len();
        self.custom.retain(|c| c.id != id);
        if self.custom.len() == before {
            return Err(FruError::UnknownProfile(id.to_string()));
        }
        Ok(())
    }

    /// 克隆一个现有 profile 为新的自定义 profile（new_id 必须可用）。
    pub fn clone_as(&mut self, src_id: &str, new_id: &str, new_name: &str) -> Result<()> {
        let mut p = self.find(src_id)?.clone();
        self.check_new_id(new_id)?;
        p.id = new_id.to_string();
        p.display_name = new_name.to_string();
        p.builtin = false;
        self.custom.push(p);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_builtin_profiles_present() {
        assert_eq!(builtin_profiles().len(), 6);
    }

    #[test]
    fn builtin_ids_unique() {
        let mut ids: Vec<String> = builtin_profiles().into_iter().map(|p| p.id).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n, "存在重复的内置 profile id");
    }

    #[test]
    fn builtin_match_requirements_table() {
        // 各内置 profile 与 docs/REQUIREMENTS.md 总览表一致
        let s = ProfileStore::new();
        let huawei = s.find("huawei-ibmc").unwrap();
        assert_eq!(huawei.field_write, FieldWriteMethod::HuaweiOemRaw);
        assert_eq!(huawei.default_cipher, 17);

        let ax = s.find("openbmc-ax").unwrap();
        assert_eq!(ax.field_write, FieldWriteMethod::StandardFieldEdit);
        assert_eq!(ax.default_cipher, 3);
        assert_eq!(ax.hooks_for(HookPhase::Pre).len(), 1);
        let post = ax.hooks_for(HookPhase::Post);
        assert_eq!(post.len(), 1);
        assert!(
            post[0].must_run_on_failure,
            "A+X 锁回必须 must_run_on_failure"
        );

        let generic = s.find("generic").unwrap();
        assert!(generic.hooks.is_empty());
        assert_eq!(generic.default_cipher, 3);
    }

    #[test]
    fn all_builtin_support_block_write() {
        assert!(builtin_profiles().iter().all(|p| p.supports_block_write));
    }

    #[test]
    fn unknown_profile_errors() {
        assert!(ProfileStore::new().find("nonexistent").is_err());
    }

    #[test]
    fn builtin_readonly_cannot_edit_or_delete() {
        let mut s = ProfileStore::new();
        let mut openbmc = s.find("openbmc").unwrap().clone();
        openbmc.default_cipher = 99;
        assert!(s.update(openbmc).is_err(), "内置不可编辑");
        assert!(s.remove("openbmc").is_err(), "内置不可删除");
    }

    #[test]
    fn clone_builtin_to_custom() {
        let mut s = ProfileStore::new();
        s.clone_as("openbmc-ax", "my-ax", "我的 AX").unwrap();
        let cloned = s.find("my-ax").unwrap();
        assert!(!cloned.builtin);
        assert_eq!(cloned.display_name, "我的 AX");
        assert_eq!(cloned.hooks.len(), 2);
        let mut edited = s.find("my-ax").unwrap().clone();
        edited.default_cipher = 5;
        assert!(s.update(edited).is_ok());
        assert_eq!(s.find("my-ax").unwrap().default_cipher, 5);
        assert!(s.remove("my-ax").is_ok());
        assert!(s.find("my-ax").is_err());
    }

    fn mk(id: &str) -> Profile {
        Profile {
            id: id.into(),
            display_name: "x".into(),
            field_write: FieldWriteMethod::StandardFieldEdit,
            supports_block_write: true,
            default_cipher: 3,
            hooks: vec![],
            builtin: false,
        }
    }

    #[test]
    fn add_rejects_duplicate_and_empty_id() {
        let mut s = ProfileStore::new();
        assert!(s.add(mk("openbmc")).is_err(), "与内置 id 冲突应拒绝");
        assert!(s.add(mk("")).is_err(), "空 id 应拒绝");
        assert!(s.add(mk("custom-1")).is_ok());
        assert!(s.add(mk("custom-1")).is_err(), "与已有自定义 id 冲突应拒绝");
    }

    #[test]
    fn with_custom_forces_not_builtin() {
        let mut fake = mk("evil");
        fake.builtin = true;
        let s = ProfileStore::with_custom(vec![fake]);
        assert!(!s.find("evil").unwrap().builtin);
    }

    #[test]
    fn profile_roundtrips_json() {
        // profile（含 Hook，IPMI + Redfish）可 JSON 往返
        let mut p = ProfileStore::new().find("openbmc-ax").unwrap().clone();
        p.hooks.push(Hook {
            phase: HookPhase::Pre,
            must_run_on_failure: false,
            action: HookAction::Redfish {
                method: "POST".into(),
                url: "https://bmc/redfish/v1/Chassis/1/Oem/x".into(),
                body: Some("{\"Value\":0}".into()),
                if_match: true,
                insecure: true,
            },
        });
        let json = serde_json::to_string(&p).unwrap();
        let back: Profile = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }
}
