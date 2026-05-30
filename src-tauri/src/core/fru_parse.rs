//! `ipmitool fru print` 文本解析。
//!
//! ipmitool 的 `fru print` 输出是面向人的半结构化文本（无 JSON）。解析要点（见
//! research/ipmitool-integration.md §7）：
//! - `key : value`，冒号两侧空白可变；按第一个 ` : ` 切分。
//! - 缺失/空字段常被整行省略 —— "字段缺失" ≠ "字段为空"，调用方据此判断写入方式。
//! - 厂商/版本间标签可能漂移，用规范字段 + 别名表映射，而非精确英文匹配。
//! - stderr 的告警行不喂给字段解析。

use std::collections::BTreeMap;

/// 解析出的一个 FRU 设备块。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FruDevice {
    /// FRU 设备 id（来自 "FRU Device Description ... (ID N)"）。
    pub id: u8,
    /// 原始标签 → 值（保留出现过的字段；未出现的标签不在表中）。
    pub fields: BTreeMap<String, String>,
}

impl FruDevice {
    /// 取某标签的值（精确标签）。
    pub fn get(&self, label: &str) -> Option<&str> {
        self.fields.get(label).map(|s| s.as_str())
    }
}

/// 从 `fru print`（可能含多个设备块）的 stdout 解析出设备列表。
///
/// 块以含 "FRU Device Description" 的行开始；空行分隔多个块。无法识别 id 的块默认为 0。
pub fn parse_fru_print(stdout: &str) -> Vec<FruDevice> {
    let mut devices: Vec<FruDevice> = Vec::new();
    let mut cur: Option<FruDevice> = None;

    for raw in stdout.lines() {
        let line = raw.trim_end();
        if line.trim().is_empty() {
            // 空行：结束当前块
            if let Some(d) = cur.take() {
                devices.push(d);
            }
            continue;
        }
        if line.contains("FRU Device Description") {
            // 新块开始：先收尾上一块
            if let Some(d) = cur.take() {
                devices.push(d);
            }
            cur = Some(FruDevice {
                id: extract_id(line).unwrap_or(0),
                fields: BTreeMap::new(),
            });
            continue;
        }
        // key : value 行
        if let Some((k, v)) = split_kv(line) {
            if let Some(d) = cur.as_mut() {
                d.fields.insert(k, v);
            }
        }
    }
    if let Some(d) = cur.take() {
        devices.push(d);
    }
    devices
}

/// 从 "...(ID 0)" 中提取 id。
fn extract_id(line: &str) -> Option<u8> {
    let start = line.find("(ID")?;
    let rest = &line[start + 3..];
    let digits: String = rest
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

/// 按第一个冒号切分为 (key, value)，两侧 trim。值可为空串。
fn split_kv(line: &str) -> Option<(String, String)> {
    let pos = line.find(':')?;
    let key = line[..pos].trim().to_string();
    let val = line[pos + 1..].trim().to_string();
    if key.is_empty() {
        return None;
    }
    Some((key, val))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "FRU Device Description : Builtin FRU Device (ID 0)
 Chassis Type          : Rack Mount Chassis
 Chassis Serial        : CN12345
 Board Mfg             : Acme
 Board Serial          : SN0001
 Product Manufacturer  : Acme
 Product Serial        : PSN999
 Product Asset Tag     : ASSET-1
";

    #[test]
    fn parses_single_device() {
        let devs = parse_fru_print(SAMPLE);
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].id, 0);
        assert_eq!(devs[0].get("Chassis Serial"), Some("CN12345"));
        assert_eq!(devs[0].get("Product Asset Tag"), Some("ASSET-1"));
    }

    #[test]
    fn absent_field_not_present() {
        // 缺失字段不在表中（区别于空值）
        let devs = parse_fru_print(SAMPLE);
        assert!(devs[0].get("Product Version").is_none());
    }

    #[test]
    fn variable_whitespace_around_colon() {
        let devs = parse_fru_print("FRU Device Description : x (ID 1)\nBoard Serial:SN9\n");
        assert_eq!(devs[0].id, 1);
        assert_eq!(devs[0].get("Board Serial"), Some("SN9"));
    }

    #[test]
    fn multiple_devices_split_by_blank_line() {
        let text = "FRU Device Description : Builtin (ID 0)\n Board Serial : A\n\nFRU Device Description : BMC (ID 1)\n Board Serial : B\n";
        let devs = parse_fru_print(text);
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[0].id, 0);
        assert_eq!(devs[0].get("Board Serial"), Some("A"));
        assert_eq!(devs[1].id, 1);
        assert_eq!(devs[1].get("Board Serial"), Some("B"));
    }

    #[test]
    fn empty_value_kept() {
        // 值为空串也保留（与"整行缺失"区分）
        let devs = parse_fru_print("FRU Device Description : x (ID 0)\n Product Version : \n");
        assert_eq!(devs[0].get("Product Version"), Some(""));
    }

    #[test]
    fn value_with_colon_keeps_remainder() {
        // 值里含冒号（如时间）应保留冒号后全部
        let devs =
            parse_fru_print("FRU Device Description : x (ID 0)\n Mfg Date : 2026-01-01 12:30:00\n");
        assert_eq!(devs[0].get("Mfg Date"), Some("2026-01-01 12:30:00"));
    }
}
