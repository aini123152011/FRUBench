//! BMC profile 数据模型与声明。
//!
//! 设计（见 prd.md 与 docs/REQUIREMENTS.md）：profile 是【声明式数据】，由字段写方式、整块写
//! 支持、写保护 Hook、默认 cipher 组成。新增 BMC 厂商等于在此加一条声明，不改控制流。
//! profile 由用户【手动选择】，工具不自动推断。

use serde::Serialize;

use crate::error::{FruError, Result};

/// 字段写入方式。不同 profile 用不同机制写字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum FieldWriteMethod {
    /// 标准 OpenBMC/Generic：`fru edit <id> field <section> <index> "<value>"`。
    /// 限制：通常只能改已存在且非空字段。
    StandardFieldEdit,
    /// 华为 iBMC / OpenUBMC：OEM raw `0x30 0x90`（清事务 → 写字段 → 提交事务）。
    HuaweiOemRaw,
}

/// 写保护 Hook 的类型（PR1 仅声明，具体执行在 PR2 SafeWrite 落地）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum WriteProtectHook {
    /// 无写保护 Hook。
    None,
    /// OEM commit：OEM raw 流程末尾的 `0x06` 提交事务。
    OemCommit,
    /// OpenBMC A+X：IPMI raw `0x3a` 解锁/锁回（Post-write 必须 must_run_on_failure）。
    IpmiRawAx,
    /// OpenBMC HuaKun：Redfish OEM（主板）+ IPMI raw GPIO（BMC 板）。
    RedfishAndGpio,
}

/// 一个 BMC profile 的完整声明。
#[derive(Debug, Clone, Serialize)]
pub struct Profile {
    /// 稳定标识（用于配置存储 / IPC 传参）。
    pub id: &'static str,
    /// 面向用户的中文显示名。
    pub display_name: &'static str,
    /// 字段写入方式。
    pub field_write: FieldWriteMethod,
    /// 是否支持整块写（`fru write <id> <bin>`）。本项目所有 profile 均支持。
    pub supports_block_write: bool,
    /// 写保护 Hook 类型。
    pub write_protect: WriteProtectHook,
    /// 默认 cipher suite。
    pub default_cipher: u8,
}

/// 全部内置 profile 声明，顺序与 docs/REQUIREMENTS.md 的总览表一致。
pub const PROFILES: &[Profile] = &[
    Profile {
        id: "huawei-ibmc",
        display_name: "华为 iBMC",
        field_write: FieldWriteMethod::HuaweiOemRaw,
        supports_block_write: true,
        write_protect: WriteProtectHook::OemCommit,
        default_cipher: 17,
    },
    Profile {
        id: "openubmc",
        display_name: "OpenUBMC",
        field_write: FieldWriteMethod::HuaweiOemRaw,
        supports_block_write: true,
        write_protect: WriteProtectHook::OemCommit,
        default_cipher: 17,
    },
    Profile {
        id: "openbmc",
        display_name: "OpenBMC",
        field_write: FieldWriteMethod::StandardFieldEdit,
        supports_block_write: true,
        write_protect: WriteProtectHook::None,
        default_cipher: 3,
    },
    Profile {
        id: "openbmc-ax",
        display_name: "OpenBMC A+X",
        field_write: FieldWriteMethod::StandardFieldEdit,
        supports_block_write: true,
        write_protect: WriteProtectHook::IpmiRawAx,
        default_cipher: 3,
    },
    Profile {
        id: "openbmc-huakun",
        display_name: "OpenBMC HuaKun",
        field_write: FieldWriteMethod::StandardFieldEdit,
        supports_block_write: true,
        write_protect: WriteProtectHook::RedfishAndGpio,
        default_cipher: 3,
    },
    Profile {
        id: "generic",
        display_name: "通用 (generic)",
        field_write: FieldWriteMethod::StandardFieldEdit,
        supports_block_write: true,
        write_protect: WriteProtectHook::None,
        default_cipher: 3,
    },
];

/// 按 id 查找 profile，未知则返回 [`FruError::UnknownProfile`]。
pub fn find(id: &str) -> Result<&'static Profile> {
    PROFILES
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| FruError::UnknownProfile(id.to_string()))
}

/// 返回全部 profile（供前端下拉选择）。
pub fn all() -> &'static [Profile] {
    PROFILES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_profiles_present() {
        // 6 个 profile 齐全
        assert_eq!(PROFILES.len(), 6);
    }

    #[test]
    fn ids_are_unique() {
        // id 不重复
        let mut ids: Vec<&str> = PROFILES.iter().map(|p| p.id).collect();
        ids.sort_unstable();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n, "存在重复的 profile id");
    }

    #[test]
    fn declarations_match_requirements_table() {
        // 各 profile 的字段写方式 / Hook / 默认 cipher 与 docs/REQUIREMENTS.md 总览表一致
        let huawei = find("huawei-ibmc").unwrap();
        assert_eq!(huawei.field_write, FieldWriteMethod::HuaweiOemRaw);
        assert_eq!(huawei.write_protect, WriteProtectHook::OemCommit);
        assert_eq!(huawei.default_cipher, 17);

        let openubmc = find("openubmc").unwrap();
        assert_eq!(openubmc.field_write, FieldWriteMethod::HuaweiOemRaw);
        assert_eq!(openubmc.default_cipher, 17);

        let openbmc = find("openbmc").unwrap();
        assert_eq!(openbmc.field_write, FieldWriteMethod::StandardFieldEdit);
        assert_eq!(openbmc.write_protect, WriteProtectHook::None);
        assert_eq!(openbmc.default_cipher, 3);

        let ax = find("openbmc-ax").unwrap();
        assert_eq!(ax.write_protect, WriteProtectHook::IpmiRawAx);
        assert_eq!(ax.default_cipher, 3);

        let huakun = find("openbmc-huakun").unwrap();
        assert_eq!(huakun.write_protect, WriteProtectHook::RedfishAndGpio);
        assert_eq!(huakun.default_cipher, 3);

        let generic = find("generic").unwrap();
        assert_eq!(generic.field_write, FieldWriteMethod::StandardFieldEdit);
        assert_eq!(generic.write_protect, WriteProtectHook::None);
        assert_eq!(generic.default_cipher, 3);
    }

    #[test]
    fn all_support_block_write() {
        // 所有 profile 都支持整块写
        assert!(PROFILES.iter().all(|p| p.supports_block_write));
    }

    #[test]
    fn unknown_profile_errors() {
        // 未知 profile 返回错误
        assert!(find("nonexistent").is_err());
    }
}
