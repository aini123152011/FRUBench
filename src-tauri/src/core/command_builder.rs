//! ipmitool 命令构造器。
//!
//! 把"连接参数 + profile + 操作意图"转成 ipmitool 的 argv 数组（不含 program 本身）。
//! 这是单测重点：每个 profile × 每种操作都应断言生成的 argv 与 docs/REQUIREMENTS.md 完全一致。
//!
//! 安全：只生成 argv 数组，从不拼 shell 字符串；密码作为 `-P` 后的一个独立元素。

use crate::core::profile::{FieldWriteMethod, Profile};
use crate::error::{FruError, Result};

/// BMC 连接参数。`password` 仅在内存中短暂持有，不落日志（日志经脱敏渲染）。
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Connection {
    pub host: String,
    pub user: String,
    pub password: String,
    pub cipher: u8,
}

/// FRU 区。对应 docs/REQUIREMENTS.md §1.3 的 section 标记。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// 机箱 Chassis（c）。
    Chassis,
    /// 主板 Board（b）。
    Board,
    /// 产品 Product（p）。
    Product,
}

impl Section {
    /// 标准 `fru edit field` 使用的单字母标记。
    pub fn tag(self) -> &'static str {
        match self {
            Section::Chassis => "c",
            Section::Board => "b",
            Section::Product => "p",
        }
    }

    /// 华为 OEM raw 使用的 area 编号（见 §1.4）。
    pub fn huawei_area(self) -> u8 {
        match self {
            Section::Chassis => 1,
            Section::Board => 2,
            Section::Product => 3,
        }
    }
}

/// 构造连接 base 参数（结构化，不拼 shell）。
///
/// 对应 `ipmitool -H <host> -I lanplus -C <cipher> -U <user> -P <password>`。
/// 密码作为 `-P` 后的独立元素，便于按位置脱敏。
pub fn base_args(conn: &Connection) -> Vec<String> {
    vec![
        "-H".into(),
        conn.host.clone(),
        "-I".into(),
        "lanplus".into(),
        "-C".into(),
        conn.cipher.to_string(),
        "-U".into(),
        conn.user.clone(),
        "-P".into(),
        conn.password.clone(),
    ]
}

/// 把 base 参数与子命令拼接为完整 argv。
fn with_base(conn: &Connection, sub: &[&str]) -> Vec<String> {
    let mut args = base_args(conn);
    args.extend(sub.iter().map(|s| s.to_string()));
    args
}

/// 构造一条 raw 命令的完整 argv：`<base> raw <args...>`（用于 Hook/命令清单展示）。
pub fn raw_cmd(conn: &Connection, raw_args: &[&str]) -> Vec<String> {
    let mut args = base_args(conn);
    args.push("raw".into());
    args.extend(raw_args.iter().map(|s| s.to_string()));
    args
}

// ===== 通用读取命令（全 profile，见 §1.2） =====

/// 测试连接：`<base> mc info`。
pub fn mc_info(conn: &Connection) -> Vec<String> {
    with_base(conn, &["mc", "info"])
}

/// 列举 FRU 槽：`<base> fru print`。
pub fn fru_print_all(conn: &Connection) -> Vec<String> {
    with_base(conn, &["fru", "print"])
}

/// 文本读取某个 FRU：`<base> fru print <fru_id>`。
pub fn fru_print(conn: &Connection, fru_id: u8) -> Vec<String> {
    with_base(conn, &["fru", "print", &fru_id.to_string()])
}

/// 读取 FRU 整块到文件：`<base> fru read <fru_id> <tmpfile>`。
pub fn fru_read(conn: &Connection, fru_id: u8, file: &str) -> Vec<String> {
    with_base(conn, &["fru", "read", &fru_id.to_string(), file])
}

/// 整块写入 FRU：`<base> fru write <fru_id> <bin-file>`。
pub fn fru_write(conn: &Connection, fru_id: u8, file: &str) -> Vec<String> {
    with_base(conn, &["fru", "write", &fru_id.to_string(), file])
}

// ===== 标准 OpenBMC/Generic 字段写（见 §1.3） =====

/// 标准字段写：`<base> fru edit <fru_id> field <section> <index> "<value>"`。
///
/// 适用 field_write == StandardFieldEdit 的 profile。value 作为独立 argv 元素，
/// 不做 shell 转义（argv 传参天然安全）。
pub fn fru_edit_field(
    conn: &Connection,
    fru_id: u8,
    section: Section,
    index: u8,
    value: &str,
) -> Vec<String> {
    with_base(
        conn,
        &[
            "fru",
            "edit",
            &fru_id.to_string(),
            "field",
            section.tag(),
            &index.to_string(),
            value,
        ],
    )
}

// ===== 华为 iBMC / OpenUBMC OEM raw 字段写（见 §1.4） =====

/// OEM raw 清事务：`<base> raw 0x30 0x90 0x03 <fru_id> 0xaa`。
pub fn huawei_clear_txn(conn: &Connection, fru_id: u8) -> Vec<String> {
    with_base(
        conn,
        &["raw", "0x30", "0x90", "0x03", &to_hex(fru_id), "0xaa"],
    )
}

/// OEM raw 写字段：`<base> raw 0x30 0x90 0x04 <fru_id> <area> <field> 0x00 <len> <data...>`。
///
/// `data` 为要写入的字节（通常是值的 ASCII 编码），`len` 为其长度。
pub fn huawei_write_field(
    conn: &Connection,
    fru_id: u8,
    section: Section,
    field: u8,
    data: &[u8],
) -> Vec<String> {
    let mut args = base_args(conn);
    args.extend(
        [
            "raw",
            "0x30",
            "0x90",
            "0x04",
            &to_hex(fru_id),
            &to_hex(section.huawei_area()),
            &to_hex(field),
            "0x00",
            &to_hex(data.len() as u8),
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    args.extend(data.iter().map(|b| to_hex(*b)));
    args
}

/// OEM raw 提交事务：`<base> raw 0x30 0x90 0x06 <fru_id> 0xaa`。
pub fn huawei_commit_txn(conn: &Connection, fru_id: u8) -> Vec<String> {
    with_base(
        conn,
        &["raw", "0x30", "0x90", "0x06", &to_hex(fru_id), "0xaa"],
    )
}

/// 把字节格式化为 ipmitool 风格的十六进制字面量（如 `0x1f`）。
fn to_hex(b: u8) -> String {
    format!("0x{b:02x}")
}

/// 按 profile 的字段写方式，校验某次字段写是否走对了机制。
///
/// PR1 只提供这个轻量校验作为分发入口：StandardFieldEdit 走 [`fru_edit_field`]，
/// HuaweiOemRaw 走 [`huawei_write_field`]。完整的多字段事务编排在 PR2 SafeWrite 落地。
pub fn ensure_field_method(profile: &Profile, expected: FieldWriteMethod) -> Result<()> {
    if profile.field_write == expected {
        Ok(())
    } else {
        Err(FruError::InvalidArgument(format!(
            "profile {} 的字段写方式与请求不符",
            profile.id
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::profile;

    fn conn() -> Connection {
        Connection {
            host: "10.0.0.7".into(),
            user: "admin".into(),
            password: "secret".into(),
            cipher: 3,
        }
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn base_args_structured_no_shell() {
        // base 参数：结构化、密码为 -P 后独立元素
        let a = base_args(&conn());
        assert_eq!(
            a,
            s(&["-H", "10.0.0.7", "-I", "lanplus", "-C", "3", "-U", "admin", "-P", "secret"])
        );
    }

    #[test]
    fn read_commands_match_requirements() {
        // 读取命令与 §1.2 一致
        assert_eq!(mc_info(&conn())[10..], s(&["mc", "info"])[..]);
        assert_eq!(fru_print_all(&conn())[10..], s(&["fru", "print"])[..]);
        assert_eq!(fru_print(&conn(), 0)[10..], s(&["fru", "print", "0"])[..]);
        assert_eq!(
            fru_read(&conn(), 1, "/tmp/b.bin")[10..],
            s(&["fru", "read", "1", "/tmp/b.bin"])[..]
        );
        assert_eq!(
            fru_write(&conn(), 1, "/tmp/b.bin")[10..],
            s(&["fru", "write", "1", "/tmp/b.bin"])[..]
        );
    }

    #[test]
    fn standard_field_edit_matches_requirements() {
        // 标准字段写：fru edit 0 field b 2 "SN123"（§1.3 Board Serial = b/2）
        let args = fru_edit_field(&conn(), 0, Section::Board, 2, "SN123");
        assert_eq!(
            args[10..],
            s(&["fru", "edit", "0", "field", "b", "2", "SN123"])[..]
        );
    }

    #[test]
    fn section_tags_correct() {
        // section 单字母标记
        assert_eq!(Section::Chassis.tag(), "c");
        assert_eq!(Section::Board.tag(), "b");
        assert_eq!(Section::Product.tag(), "p");
    }

    #[test]
    fn huawei_clear_and_commit_match_requirements() {
        // OEM raw 清事务 / 提交事务（§1.4）
        assert_eq!(
            huawei_clear_txn(&conn(), 0)[10..],
            s(&["raw", "0x30", "0x90", "0x03", "0x00", "0xaa"])[..]
        );
        assert_eq!(
            huawei_commit_txn(&conn(), 0)[10..],
            s(&["raw", "0x30", "0x90", "0x06", "0x00", "0xaa"])[..]
        );
    }

    #[test]
    fn huawei_write_field_matches_requirements() {
        // OEM raw 写字段：area/field/len/data 编排（§1.4）
        // Board(area 2) field 3 = serial，数据 "AB" = [0x41, 0x42]
        let args = huawei_write_field(&conn(), 0, Section::Board, 3, b"AB");
        assert_eq!(
            args[10..],
            s(&[
                "raw", "0x30", "0x90", "0x04", "0x00", "0x02", "0x03", "0x00", "0x02", "0x41",
                "0x42"
            ])[..]
        );
    }

    #[test]
    fn huawei_area_numbers_correct() {
        // 华为 area 编号
        assert_eq!(Section::Chassis.huawei_area(), 1);
        assert_eq!(Section::Board.huawei_area(), 2);
        assert_eq!(Section::Product.huawei_area(), 3);
    }

    #[test]
    fn ensure_field_method_dispatch() {
        // profile 字段写方式分发校验
        let store = profile::ProfileStore::new();
        let openbmc = store.find("openbmc").unwrap();
        assert!(ensure_field_method(openbmc, FieldWriteMethod::StandardFieldEdit).is_ok());
        assert!(ensure_field_method(openbmc, FieldWriteMethod::HuaweiOemRaw).is_err());

        let huawei = store.find("ibmc").unwrap();
        assert!(ensure_field_method(huawei, FieldWriteMethod::HuaweiOemRaw).is_ok());
    }
}
