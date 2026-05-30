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
    ///
    /// ETag 语义：带 Oem 的 action 端点（action_url）通常不能直接 GET 取 ETag——ETag 属于资源
    /// 对象。故 etag_url 单独指向一个【资源】（如 redfish/v1/Chassis/1），先 GET 它取 ETag，
    /// 再把 If-Match 带到对 action_url 的写请求。etag_url 为空则不取 ETag、不带 If-Match。
    Redfish {
        /// 写操作的 HTTP 方法（通常 POST/PATCH）。
        method: String,
        /// 写操作端点 URL（action，如 .../Oem/.../writeRegister）。
        action_url: String,
        /// 取 ETag 的资源 URL（GET 用）。为空则不取 ETag、不带 If-Match。
        etag_url: Option<String>,
        /// 请求体（JSON 文本，可空）。
        body: Option<String>,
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
    /// 适用的 FRU 槽位：None=所有槽位；Some(n)=仅 fru_id n（如 HuaKun 主板 0 走 Redfish、
    /// BMC 板 1 走 GPIO）。执行/预演时按当前操作的 fru_id 过滤。
    #[serde(default)]
    pub applies_to_fru: Option<u8>,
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
    /// 返回某阶段、适用于指定 fru_id 的 Hook（保持声明顺序）。
    /// applies_to_fru 为 None 的对所有槽位生效；Some(n) 仅对 fru_id==n 生效。
    pub fn hooks_for(&self, phase: HookPhase, fru_id: u8) -> Vec<&Hook> {
        self.hooks
            .iter()
            .filter(|h| h.phase == phase)
            .filter(|h| h.applies_to_fru.is_none() || h.applies_to_fru == Some(fru_id))
            .collect()
    }
}

/// 便捷构造 IPMI raw Hook（applies_to_fru 适用槽位，None=全部）。
fn ipmi_hook(phase: HookPhase, must: bool, applies_to_fru: Option<u8>, cmds: &[&[&str]]) -> Hook {
    Hook {
        phase,
        must_run_on_failure: must,
        applies_to_fru,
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
/// Hook 字节序列来自 REQUIREMENTS.md §1.5（A+X）与 §1.6（HuaKun）。HuaKun 主板(fru 0)走 Redfish、
/// BMC 板(fru 1)走 GPIO，Redfish URL 因设备而异，此处给占位 URL，实现期对照真实设备补全。
pub fn builtin_profiles() -> Vec<Profile> {
    vec![
        Profile {
            id: "ibmc".into(),
            display_name: "iBMC".into(),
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
            // §1.5：Pre 解锁 + Post 锁回（Post 必须 must_run_on_failure）。适用所有槽位。
            hooks: vec![
                ipmi_hook(
                    HookPhase::Pre,
                    false,
                    None,
                    &[
                        &["0x3a", "0x16", "0x00"],
                        &["0x3a", "0x11", "0x03", "148"],
                        &["0x3a", "0x11", "0x04", "148"],
                    ],
                ),
                ipmi_hook(
                    HookPhase::Post,
                    true,
                    None,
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
            // §1.6：主板(fru 0) Pre 走 Redfish；BMC 板(fru 1) Pre/Post 走 GPIO raw 0x3a 0x12。
            hooks: vec![
                // 主板 fru_id 0：Redfish 解锁。etag_url 指向资源（Chassis/1）取 ETag →
                // POST action_url（writeRegister）带 If-Match。URL 因机型而异，此处占位。
                Hook {
                    phase: HookPhase::Pre,
                    must_run_on_failure: false,
                    applies_to_fru: Some(0),
                    action: HookAction::Redfish {
                        method: "POST".into(),
                        action_url: "https://<bmc>/redfish/v1/Chassis/1/Oem/.../writeRegister"
                            .into(),
                        etag_url: Some("https://<bmc>/redfish/v1/Chassis/1".into()),
                        body: None,
                        insecure: true,
                    },
                },
                // BMC 板 fru_id 1：GPIO 解锁/锁回（<gpio> 占位为 0x00，实现期按机型填实际 GPIO）
                ipmi_hook(
                    HookPhase::Pre,
                    false,
                    Some(1),
                    &[&["0x3a", "0x12", "0x00", "0x00"]],
                ),
                ipmi_hook(
                    HookPhase::Post,
                    true,
                    Some(1),
                    &[&["0x3a", "0x12", "0x00", "0x01"]],
                ),
            ],
            builtin: true,
        },
    ]
}

/// Profile 存储：内置种子（部分可编辑）+ 用户自定义。
///
/// 合并视图 = 内置在前、自定义在后。内置可改 Hook/cipher/名称但字段写方式锁定、不可删；
/// 自定义可全字段增删改。
#[derive(Debug, Clone)]
pub struct ProfileStore {
    builtin: Vec<Profile>,
    custom: Vec<Profile>,
}

/// 持久化形态：被改过的内置（override）+ 全部自定义。内置种子本身不持久化（来自代码）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersistedProfiles {
    #[serde(default)]
    pub builtin_overrides: Vec<Profile>,
    #[serde(default)]
    pub custom: Vec<Profile>,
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

    /// 从持久化数据构造：内置种子叠加用户对内置的修改（builtin_overrides），再加自定义。
    pub fn from_persisted(data: PersistedProfiles) -> Self {
        let mut store = Self::with_custom(data.custom);
        // 把内置 override 叠加到种子上（field_write 锁定：若 override 改了写方式则忽略该字段）
        for ov in data.builtin_overrides {
            if let Some(slot) = store.builtin.iter_mut().find(|b| b.id == ov.id) {
                let locked_write = slot.field_write;
                let mut applied = ov;
                applied.builtin = true;
                applied.field_write = locked_write; // 强制保持锁定的写方式
                *slot = applied;
            }
        }
        store
    }

    /// 导出持久化数据：被改过的内置（与种子不同）+ 全部自定义。
    pub fn to_persisted(&self) -> PersistedProfiles {
        let seeds = builtin_profiles();
        let builtin_overrides = self
            .builtin
            .iter()
            .filter(|b| {
                seeds
                    .iter()
                    .find(|s| s.id == b.id)
                    .map(|s| s != *b)
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        PersistedProfiles {
            builtin_overrides,
            custom: self.custom.clone(),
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

    /// 更新 profile（按 id）。
    ///
    /// - 内置：允许改显示名/默认 cipher/Hook，但**字段写方式锁定**（提交值与种子不符则拒绝）；
    ///   保持 builtin=true。
    /// - 自定义：全字段可改。
    /// - 不存在则报错。
    pub fn update(&mut self, mut p: Profile) -> Result<()> {
        // 内置：校验 field_write 未被改
        if let Some(seed) = builtin_profiles().into_iter().find(|b| b.id == p.id) {
            if p.field_write != seed.field_write {
                return Err(FruError::InvalidArgument(format!(
                    "内置 Profile 的字段写方式锁定，不可修改：{}",
                    p.id
                )));
            }
            let slot = self
                .builtin
                .iter_mut()
                .find(|b| b.id == p.id)
                .ok_or_else(|| FruError::UnknownProfile(p.id.clone()))?;
            p.builtin = true;
            *slot = p;
            return Ok(());
        }
        // 自定义
        let slot = self
            .custom
            .iter_mut()
            .find(|c| c.id == p.id)
            .ok_or_else(|| FruError::UnknownProfile(p.id.clone()))?;
        p.builtin = false;
        *slot = p;
        Ok(())
    }

    /// 把内置 profile 恢复到出厂默认（按 id）。仅对内置有效。
    pub fn reset_to_default(&mut self, id: &str) -> Result<()> {
        let seed = builtin_profiles()
            .into_iter()
            .find(|b| b.id == id)
            .ok_or_else(|| {
                FruError::InvalidArgument(format!("非内置 Profile，无默认可恢复：{id}"))
            })?;
        let slot = self
            .builtin
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or_else(|| FruError::UnknownProfile(id.to_string()))?;
        *slot = seed;
        Ok(())
    }

    /// 删除自定义 profile（按 id）。内置不可删；不存在则报错。
    pub fn remove(&mut self, id: &str) -> Result<()> {
        if self.builtin.iter().any(|b| b.id == id) {
            return Err(FruError::InvalidArgument(format!(
                "内置 Profile 不可删除（可「恢复默认」还原）：{id}"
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
    fn five_builtin_profiles_present() {
        // 删掉 generic 后内置 5 个
        assert_eq!(builtin_profiles().len(), 5);
        assert!(
            builtin_profiles().iter().all(|p| p.id != "generic"),
            "generic 已移除"
        );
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
        let huawei = s.find("ibmc").unwrap();
        assert_eq!(huawei.field_write, FieldWriteMethod::HuaweiOemRaw);
        assert_eq!(huawei.default_cipher, 17);

        let ax = s.find("openbmc-ax").unwrap();
        assert_eq!(ax.field_write, FieldWriteMethod::StandardFieldEdit);
        assert_eq!(ax.default_cipher, 3);
        assert_eq!(ax.hooks_for(HookPhase::Pre, 0).len(), 1);
        let post = ax.hooks_for(HookPhase::Post, 0);
        assert_eq!(post.len(), 1);
        assert!(
            post[0].must_run_on_failure,
            "A+X 锁回必须 must_run_on_failure"
        );

        let openbmc = s.find("openbmc").unwrap();
        assert!(openbmc.hooks.is_empty(), "标准 OpenBMC 无写保护 Hook");
        assert_eq!(openbmc.default_cipher, 3);
    }

    #[test]
    fn all_builtin_support_block_write() {
        assert!(builtin_profiles().iter().all(|p| p.supports_block_write));
    }

    #[test]
    fn huakun_hooks_split_by_fru_id() {
        // §1.6：主板(fru 0) Pre 走 Redfish；BMC 板(fru 1) Pre/Post 走 GPIO
        let s = ProfileStore::new();
        let hk = s.find("openbmc-huakun").unwrap();

        // fru_id 0：Pre 仅 Redfish，无 GPIO；Post 无（主板锁回不在 §1.6 列）
        let pre0 = hk.hooks_for(HookPhase::Pre, 0);
        assert_eq!(pre0.len(), 1, "主板 Pre 应只有 1 个 hook");
        assert!(
            matches!(pre0[0].action, HookAction::Redfish { .. }),
            "主板 Pre 应走 Redfish"
        );
        assert!(
            hk.hooks_for(HookPhase::Post, 0).is_empty(),
            "主板无 GPIO Post"
        );

        // fru_id 1：Pre/Post 走 GPIO，无 Redfish
        let pre1 = hk.hooks_for(HookPhase::Pre, 1);
        assert_eq!(pre1.len(), 1, "BMC 板 Pre 应只有 1 个 hook");
        assert!(
            matches!(pre1[0].action, HookAction::IpmiRaw { .. }),
            "BMC 板 Pre 应走 GPIO IPMI raw"
        );
        let post1 = hk.hooks_for(HookPhase::Post, 1);
        assert_eq!(post1.len(), 1);
        assert!(
            post1[0].must_run_on_failure,
            "BMC 板 GPIO 锁回必须 must_run"
        );
    }

    #[test]
    fn unknown_profile_errors() {
        assert!(ProfileStore::new().find("nonexistent").is_err());
    }

    #[test]
    fn builtin_editable_hooks_cipher_but_write_locked() {
        // 内置可改 Hook/cipher，但字段写方式锁定；不可删（可恢复默认）
        let mut s = ProfileStore::new();

        // 改 cipher + 加一个 Hook —— 允许
        let mut ax = s.find("openbmc-ax").unwrap().clone();
        ax.default_cipher = 9;
        ax.hooks
            .push(ipmi_hook(HookPhase::Pre, false, None, &[&["0x3a", "0x99"]]));
        assert!(s.update(ax).is_ok(), "内置应允许改 cipher/Hook");
        assert_eq!(s.find("openbmc-ax").unwrap().default_cipher, 9);
        assert_eq!(s.find("openbmc-ax").unwrap().hooks.len(), 3);

        // 改字段写方式 —— 拒绝
        let mut bad = s.find("openbmc-ax").unwrap().clone();
        bad.field_write = FieldWriteMethod::HuaweiOemRaw;
        assert!(s.update(bad).is_err(), "内置字段写方式锁定，不可改");

        // 内置不可删
        assert!(s.remove("openbmc-ax").is_err(), "内置不可删除");
    }

    #[test]
    fn builtin_reset_to_default() {
        // 内置改后可一键恢复默认
        let mut s = ProfileStore::new();
        let mut ax = s.find("openbmc-ax").unwrap().clone();
        ax.default_cipher = 9;
        ax.hooks.clear();
        s.update(ax).unwrap();
        assert_eq!(s.find("openbmc-ax").unwrap().default_cipher, 9);

        s.reset_to_default("openbmc-ax").unwrap();
        let back = s.find("openbmc-ax").unwrap();
        assert_eq!(back.default_cipher, 3);
        assert_eq!(back.hooks.len(), 2, "恢复默认应还原 Hook");
        assert!(back.builtin);
        // 非内置无默认可恢复
        assert!(s.reset_to_default("nope").is_err());
    }

    #[test]
    fn builtin_override_persists_roundtrip() {
        // 内置 override + 自定义 可经 PersistedProfiles 往返；写方式被锁定保护
        let mut s = ProfileStore::new();
        let mut ax = s.find("openbmc-ax").unwrap().clone();
        ax.default_cipher = 7;
        s.update(ax).unwrap();
        s.clone_as("openbmc", "c1", "自定义1").unwrap();

        let data = s.to_persisted();
        assert_eq!(data.builtin_overrides.len(), 1, "仅改过的内置进 override");
        assert_eq!(data.custom.len(), 1);

        let s2 = ProfileStore::from_persisted(data);
        assert_eq!(s2.find("openbmc-ax").unwrap().default_cipher, 7);
        assert!(s2.find("openbmc-ax").unwrap().builtin);
        assert!(s2.find("c1").is_ok());
        // 未改过的内置仍在
        assert!(s2.find("openbmc").is_ok());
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
            applies_to_fru: Some(0),
            action: HookAction::Redfish {
                method: "POST".into(),
                action_url: "https://bmc/redfish/v1/Chassis/1/Oem/x/writeRegister".into(),
                etag_url: Some("https://bmc/redfish/v1/Chassis/1".into()),
                body: Some("{\"Value\":0}".into()),
                insecure: true,
            },
        });
        let json = serde_json::to_string(&p).unwrap();
        let back: Profile = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }
}
