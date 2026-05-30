//! 批量刷写：CSV 解析、任务模型、有限并发编排。
//!
//! CSV 列：host, user, password(明文，仅内存流转), profile, fru_id, 以及字段值列
//! （列名形如 `c1`/`b2`/`p4`，即 section+index，对应 REQUIREMENTS §1.3）。
//!
//! 安全（见 pr5-batch-decisions 记忆）：CSV 内联明文密码是用户知情确认的批量场景例外。
//! 密码只在内存逐机执行时取用，**绝不进日志/审计/持久化**；展示一律脱敏。

use crate::core::command_builder::Section;
use crate::core::safe_write::FieldEdit;
use crate::error::{FruError, Result};

/// 一台主机的批量刷写项（password 明文仅内存持有）。
#[derive(Debug, Clone)]
pub struct BatchItem {
    pub host: String,
    pub user: String,
    pub password: String,
    pub profile_id: String,
    pub fru_id: u8,
    pub edits: Vec<FieldEdit>,
}

impl BatchItem {
    /// 脱敏摘要（用于日志/UI/回传，绝不含密码）。
    pub fn masked_summary(&self) -> String {
        format!(
            "{}@{} profile={} fru={} edits={}",
            self.user,
            self.host,
            self.profile_id,
            self.fru_id,
            self.edits.len()
        )
    }
}

/// 把列名（如 "b2"/"p4"/"c1"）解析为 (section, index)。非字段列返回 None。
fn parse_field_column(name: &str) -> Option<(Section, u8)> {
    let mut chars = name.trim().chars();
    let sec = match chars.next()? {
        'c' | 'C' => Section::Chassis,
        'b' | 'B' => Section::Board,
        'p' | 'P' => Section::Product,
        _ => return None,
    };
    let idx: u8 = chars.as_str().parse().ok()?;
    Some((sec, idx))
}

/// 解析 CSV 文本为批量项列表。要求表头含 host/user/password/profile/fru_id，
/// 其余 `c0/b2/p4` 形式的列作为字段写入；空单元格表示该机不改该字段。
pub fn parse_csv(text: &str) -> Result<Vec<BatchItem>> {
    let mut rdr = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());

    let headers = rdr
        .headers()
        .map_err(|e| FruError::InvalidArgument(format!("CSV 表头解析失败：{e}")))?
        .clone();

    // 定位固定列与字段列
    let col = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
    let host_i = col("host").ok_or_else(|| FruError::InvalidArgument("CSV 缺少 host 列".into()))?;
    let user_i = col("user").ok_or_else(|| FruError::InvalidArgument("CSV 缺少 user 列".into()))?;
    let pwd_i =
        col("password").ok_or_else(|| FruError::InvalidArgument("CSV 缺少 password 列".into()))?;
    let profile_i =
        col("profile").ok_or_else(|| FruError::InvalidArgument("CSV 缺少 profile 列".into()))?;
    let fru_i =
        col("fru_id").ok_or_else(|| FruError::InvalidArgument("CSV 缺少 fru_id 列".into()))?;

    // 字段列：列名能解析为 (section,index) 的
    let field_cols: Vec<(usize, Section, u8)> = headers
        .iter()
        .enumerate()
        .filter_map(|(i, h)| parse_field_column(h).map(|(s, idx)| (i, s, idx)))
        .collect();

    let mut items = Vec::new();
    for (row_no, rec) in rdr.records().enumerate() {
        let rec = rec.map_err(|e| {
            FruError::InvalidArgument(format!("CSV 第 {} 行解析失败：{e}", row_no + 2))
        })?;
        let get = |i: usize| rec.get(i).unwrap_or("").trim().to_string();

        let host = get(host_i);
        if host.is_empty() {
            continue; // 跳过空行
        }
        let fru_id: u8 = get(fru_i)
            .parse()
            .map_err(|_| FruError::InvalidArgument(format!("第 {} 行 fru_id 非法", row_no + 2)))?;

        let mut edits = Vec::new();
        for &(i, sec, idx) in &field_cols {
            let v = get(i);
            if !v.is_empty() {
                edits.push(FieldEdit {
                    section: sec,
                    index: idx,
                    value: v,
                });
            }
        }

        items.push(BatchItem {
            host,
            user: get(user_i),
            password: get(pwd_i),
            profile_id: get(profile_i),
            fru_id,
            edits,
        });
    }
    Ok(items)
}

/// 生成示例 CSV 模板文本（与 [`parse_csv`] 同一真相源：固定列 + 常用字段列 + 2 行示例）。
///
/// 列：host/user/password/profile/fru_id 为必填；其余 `c1`/`p4`/`p5` 形如 section+index 的
/// 字段列对应 §1.3（c=机箱 b=主板 p=产品）；空单元格表示该机不改该字段。
/// password 为明文（仅内存执行时取用），导入后请尽快删除该 CSV。
pub fn csv_template() -> String {
    // 常用字段列：Chassis Serial(c1) / Product Serial(p4) / Product Asset Tag(p5)
    let header = "host,user,password,profile,fru_id,c1,p4,p5";
    let row1 = "10.0.0.1,Administrator,changeMe1,openbmc-ax,0,CN-CHS-0001,PSN-0001,ASSET-0001";
    let row2 = "10.0.0.2,Administrator,changeMe2,openbmc-ax,0,CN-CHS-0002,PSN-0002,ASSET-0002";
    format!("{header}\n{row1}\n{row2}\n")
}

// ===== 有限并发编排 =====

/// 单台执行结局（脱敏，可落库/回传）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ItemOutcome {
    /// 在批次中的行序（0 基）。
    pub index: usize,
    pub host: String,
    /// success / verify_mismatch / write_failed / lockback_failed / error。
    pub result: String,
    /// 脱敏详情（绝不含密码）。
    pub detail: Option<String>,
}

/// 以有限并发执行一批项。
///
/// - `concurrency`：同时执行的最大台数（>=1）。
/// - `run_one`：对单台执行写入并返回结局字符串与详情（同步；真实实现内部跑 SafeWrite，
///   测试用 mock）。`Fn + Sync` 以便多线程共享。
/// - `on_progress`：每台完成后回调（线程安全），用于 UI 进度/落库。
///
/// 返回按 index 升序的结局列表。
pub fn run_batch<F, P>(
    items: &[BatchItem],
    concurrency: usize,
    run_one: F,
    on_progress: P,
) -> Vec<ItemOutcome>
where
    F: Fn(&BatchItem) -> (String, Option<String>) + Sync,
    P: Fn(&ItemOutcome) + Sync,
{
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    let n = items.len();
    let workers = concurrency.max(1).min(n.max(1));
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<ItemOutcome>>> = Mutex::new(vec![None; n]);

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= n {
                    break;
                }
                let item = &items[i];
                let (result, detail) = run_one(item);
                let outcome = ItemOutcome {
                    index: i,
                    host: item.host.clone(),
                    result,
                    detail,
                };
                on_progress(&outcome);
                results.lock().unwrap()[i] = Some(outcome);
            });
        }
    });

    results
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|o| o.expect("每项都应有结局"))
        .collect()
}

/// 从一批结局中筛出需重试的项索引（非 success）。
pub fn failed_indices(outcomes: &[ItemOutcome]) -> Vec<usize> {
    outcomes
        .iter()
        .filter(|o| o.result != "success")
        .map(|o| o.index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &str = "host,user,password,profile,fru_id,c1,p4,p5
10.0.0.1,admin,secret1,openbmc-ax,0,CN-001,PSN-001,ASSET-001
10.0.0.2,admin,secret2,openbmc-ax,0,CN-002,,ASSET-002
";

    #[test]
    fn parses_rows_and_fields() {
        let items = parse_csv(CSV).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].host, "10.0.0.1");
        assert_eq!(items[0].profile_id, "openbmc-ax");
        assert_eq!(items[0].fru_id, 0);
        // 第 1 行 3 个字段（c1,p4,p5 都有值）
        assert_eq!(items[0].edits.len(), 3);
        // 第 2 行 p4 空 → 只 2 个字段
        assert_eq!(items[1].edits.len(), 2);
    }

    #[test]
    fn field_columns_map_to_section_index() {
        let items = parse_csv(CSV).unwrap();
        let e = &items[0].edits;
        assert!(e
            .iter()
            .any(|x| x.section == Section::Chassis && x.index == 1 && x.value == "CN-001"));
        assert!(e
            .iter()
            .any(|x| x.section == Section::Product && x.index == 4 && x.value == "PSN-001"));
        assert!(e
            .iter()
            .any(|x| x.section == Section::Product && x.index == 5 && x.value == "ASSET-001"));
    }

    #[test]
    fn masked_summary_has_no_password() {
        let items = parse_csv(CSV).unwrap();
        let s = items[0].masked_summary();
        assert!(!s.contains("secret1"), "摘要不得含密码");
        assert!(s.contains("10.0.0.1"));
    }

    #[test]
    fn missing_required_column_errors() {
        let bad = "host,user,profile,fru_id\n10.0.0.1,admin,openbmc,0\n"; // 缺 password
        assert!(parse_csv(bad).is_err());
    }

    #[test]
    fn bad_fru_id_errors() {
        let bad = "host,user,password,profile,fru_id\n10.0.0.1,admin,x,openbmc,abc\n";
        assert!(parse_csv(bad).is_err());
    }

    #[test]
    fn parse_field_column_variants() {
        assert_eq!(parse_field_column("c0"), Some((Section::Chassis, 0)));
        assert_eq!(parse_field_column("B2"), Some((Section::Board, 2)));
        assert_eq!(parse_field_column("p10"), Some((Section::Product, 10)));
        assert_eq!(parse_field_column("host"), None);
        assert_eq!(parse_field_column("x1"), None);
    }

    #[test]
    fn csv_template_parses_back() {
        // 模板必须能被 parse_csv 解析（同一真相源护栏）
        let items = parse_csv(&csv_template()).unwrap();
        assert_eq!(items.len(), 2, "模板含 2 行示例");
        assert_eq!(items[0].host, "10.0.0.1");
        assert_eq!(items[0].profile_id, "openbmc-ax");
        // c1/p4/p5 三个字段列都有值
        assert_eq!(items[0].edits.len(), 3);
        assert!(items[0]
            .edits
            .iter()
            .any(|e| e.section == Section::Chassis && e.index == 1));
        assert!(items[0]
            .edits
            .iter()
            .any(|e| e.section == Section::Product && e.index == 4));
        assert!(items[0]
            .edits
            .iter()
            .any(|e| e.section == Section::Product && e.index == 5));
        // 模板含明文密码（has_password 场景）
        assert!(!items[0].password.is_empty());
    }

    fn items(n: usize) -> Vec<BatchItem> {
        (0..n)
            .map(|i| BatchItem {
                host: format!("10.0.0.{i}"),
                user: "admin".into(),
                password: "secret".into(),
                profile_id: "openbmc-ax".into(),
                fru_id: 0,
                edits: vec![],
            })
            .collect()
    }

    #[test]
    fn run_batch_all_items_executed_in_order() {
        let its = items(5);
        let outs = run_batch(&its, 2, |_| ("success".into(), None), |_| {});
        assert_eq!(outs.len(), 5);
        // 结果按 index 升序，每项 host 对得上
        for (i, o) in outs.iter().enumerate() {
            assert_eq!(o.index, i);
            assert_eq!(o.host, format!("10.0.0.{i}"));
            assert_eq!(o.result, "success");
        }
    }

    #[test]
    fn run_batch_concurrency_caps_parallelism() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let its = items(8);
        let live = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let outs = run_batch(
            &its,
            3,
            |_| {
                let cur = live.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(cur, Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(10));
                live.fetch_sub(1, Ordering::SeqCst);
                ("success".into(), None)
            },
            |_| {},
        );
        assert_eq!(outs.len(), 8);
        assert!(
            peak.load(Ordering::SeqCst) <= 3,
            "并发不应超过 3，实际峰值 {}",
            peak.load(Ordering::SeqCst)
        );
    }

    #[test]
    fn run_batch_collects_failures_and_progress() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let its = items(4);
        let progress = AtomicUsize::new(0);
        // 偶数 success，奇数 verify_mismatch
        let outs = run_batch(
            &its,
            2,
            |it| {
                let last = it.host.chars().last().unwrap();
                if (last as u8 - b'0') % 2 == 0 {
                    ("success".into(), None)
                } else {
                    ("verify_mismatch".into(), Some("读回不符".into()))
                }
            },
            |_| {
                progress.fetch_add(1, Ordering::SeqCst);
            },
        );
        assert_eq!(progress.load(Ordering::SeqCst), 4, "每台都应回调进度");
        let failed = failed_indices(&outs);
        assert_eq!(failed, vec![1, 3]);
    }

    #[test]
    fn run_batch_empty_is_noop() {
        let outs = run_batch(&[], 4, |_| ("success".into(), None), |_| {});
        assert!(outs.is_empty());
    }
}
