//! ipmitool 进程执行器与探测。
//!
//! 安全约定（见 .trellis/spec/backend/quality-guidelines.md 与 research/ipmitool-integration.md）：
//! - 一律用 argv 数组传参，【禁用 shell】（绝不 `sh -c` / 拼字符串），防止注入。
//! - 密码用 `-P <password>` 传入（团队选择，不用 `-E`）。
//! - 日志 / 命令预演必须经 [`render_argv_masked`] 按 argv【位置】脱敏 `-P` 后一个元素，
//!   绝不按字符串匹配密码值。

use std::path::PathBuf;
use std::process::Command;

use crate::error::{FruError, Result};

/// 密码在预览 / 日志中的占位符（固定宽度，不暴露真实长度）。
pub const MASK: &str = "********";

/// ipmitool 二进制的解析来源，用于在 UI 提示用户当前用的是哪一个。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum IpmitoolSource {
    /// 用户在设置里显式配置的路径。
    Configured,
    /// 应用内置打包的 sidecar。
    Sidecar,
    /// 系统 PATH 上找到的。
    Path,
}

/// 一次成功定位到的 ipmitool。
#[derive(Debug, Clone, serde::Serialize)]
pub struct IpmitoolInfo {
    /// 可执行文件路径。
    pub path: String,
    /// 来源。
    pub source: IpmitoolSource,
    /// `ipmitool -V` 输出的版本串（如 "ipmitool version 1.8.19"）。
    pub version: String,
}

/// ipmitool 路径解析策略：配置路径 → 内置 sidecar → PATH 回退。
///
/// 本结构只保存候选路径，真正的探测在 [`Self::detect`]。sidecar 实际二进制在 PR1 不打包，
/// 这里仅保留接口与占位路径。
#[derive(Debug, Clone, Default)]
pub struct IpmitoolResolver {
    /// 用户配置的显式路径（最高优先级）。
    pub configured_path: Option<PathBuf>,
    /// 内置 sidecar 路径（次优先；PR1 暂为 None / 占位）。
    pub sidecar_path: Option<PathBuf>,
}

impl IpmitoolResolver {
    /// 创建一个只回退到 PATH 的解析器（无配置、无 sidecar）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置用户配置路径。
    pub fn with_configured(mut self, path: Option<PathBuf>) -> Self {
        self.configured_path = path;
        self
    }

    /// 设置内置 sidecar 路径。
    pub fn with_sidecar(mut self, path: Option<PathBuf>) -> Self {
        self.sidecar_path = path;
        self
    }

    /// 按优先级返回候选 (可执行名/路径, 来源) 列表。
    fn candidates(&self) -> Vec<(String, IpmitoolSource)> {
        let mut out: Vec<(String, IpmitoolSource)> = Vec::new();
        if let Some(p) = &self.configured_path {
            out.push((p.to_string_lossy().into_owned(), IpmitoolSource::Configured));
        }
        if let Some(p) = &self.sidecar_path {
            out.push((p.to_string_lossy().into_owned(), IpmitoolSource::Sidecar));
        }
        // PATH 回退：直接用可执行名，交给操作系统在 PATH 中查找。
        out.push(("ipmitool".to_string(), IpmitoolSource::Path));
        out
    }

    /// 依次尝试候选，运行 `ipmitool -V` 探测可用性与版本。
    ///
    /// 全部候选都不可用时返回 [`FruError::IpmitoolNotFound`]，错误信息为中文、可操作。
    pub fn detect(&self) -> Result<IpmitoolInfo> {
        let mut tried: Vec<String> = Vec::new();
        for (path, source) in self.candidates() {
            match probe_version(&path) {
                Ok(version) => {
                    return Ok(IpmitoolInfo {
                        path,
                        source,
                        version,
                    })
                }
                Err(_) => tried.push(path),
            }
        }
        Err(FruError::IpmitoolNotFound(format!(
            "已尝试以下位置均不可用：{}。请在设置中指定 ipmitool 路径，或将其安装到系统 PATH。",
            tried.join("、")
        )))
    }
}

/// 运行 `<path> -V`，成功则返回去除首尾空白的版本串。
fn probe_version(path: &str) -> Result<String> {
    let output = Command::new(path)
        .arg("-V")
        .output()
        .map_err(|e| FruError::IpmitoolSpawn(e.to_string()))?;

    if !output.status.success() {
        return Err(FruError::IpmitoolFailed {
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if version.is_empty() {
        // 某些构建把版本打到 stderr
        let alt = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if !alt.is_empty() {
            return Ok(alt);
        }
    }
    Ok(version)
}

/// 把一条 ipmitool 命令的 argv 渲染为【供人阅读】的字符串，按位置脱敏密码。
///
/// 规则：找到 `-P` 标志，将其后【紧邻的一个元素】替换为 [`MASK`]。按位置而非按字符串值匹配，
/// 避免漏匹配（密码恰好与其他参数相同）或过度匹配。日志与命令预演都必须经此函数。
///
/// 注意：这是【展示用】渲染，不是实际执行的命令；含空格的参数会用引号包裹以便阅读。
pub fn render_argv_masked(argv: &[String]) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(argv.len());
    let mut mask_next = false;
    for arg in argv {
        if mask_next {
            parts.push(MASK.to_string());
            mask_next = false;
            continue;
        }
        if arg == "-P" {
            mask_next = true;
        }
        // 含空格的参数加引号，仅为可读性
        if arg.contains(' ') {
            parts.push(format!("\"{arg}\""));
        } else {
            parts.push(arg.clone());
        }
    }
    parts.join(" ")
}

/// 执行一条 ipmitool 命令（argv 数组，禁 shell），返回 stdout（trim 后）。
///
/// `program` 为已解析的 ipmitool 路径或可执行名；`argv` 为完整参数序列（不含 program 本身）。
/// 日志只记录脱敏后的命令。
pub fn run(program: &str, argv: &[String]) -> Result<String> {
    tracing::debug!(
        target: "ipmitool",
        cmd = %render_argv_masked(argv),
        "执行 ipmitool 命令"
    );

    let output = Command::new(program)
        .args(argv)
        .output()
        .map_err(|e| FruError::IpmitoolSpawn(e.to_string()))?;

    if !output.status.success() {
        return Err(FruError::IpmitoolFailed {
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_hides_password_after_p() {
        // 脱敏：遮蔽 -P 后的密码
        let argv: Vec<String> = [
            "-H",
            "10.0.0.7",
            "-U",
            "admin",
            "-P",
            "secret123",
            "mc",
            "info",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let rendered = render_argv_masked(&argv);
        assert!(rendered.contains("-P ********"));
        // 真实密码绝不出现
        assert!(!rendered.contains("secret123"));
        // 其他参数原样保留
        assert!(rendered.contains("-H 10.0.0.7"));
        assert!(rendered.contains("-U admin"));
        assert!(rendered.contains("mc info"));
    }

    #[test]
    fn mask_by_position_not_by_value() {
        // 脱敏：按位置而非按值匹配。密码值恰好与用户名相同，只遮 -P 后的那个
        let argv: Vec<String> = ["-U", "admin", "-P", "admin", "fru", "print"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let rendered = render_argv_masked(&argv);
        // -U 后的 admin 应保留，-P 后的 admin 应被遮
        assert_eq!(rendered, "-U admin -P ******** fru print");
    }

    #[test]
    fn mask_noop_without_password() {
        // 脱敏：无密码时不改动
        let argv: Vec<String> = ["fru", "print", "0"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(render_argv_masked(&argv), "fru print 0");
    }

    #[test]
    fn mask_quotes_args_with_spaces() {
        // 脱敏：含空格参数加引号
        let argv: Vec<String> = ["fru", "edit", "0", "field", "b", "2", "SN 12345"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let rendered = render_argv_masked(&argv);
        assert!(rendered.contains("\"SN 12345\""));
    }

    #[test]
    fn resolver_candidate_order_configured_sidecar_path() {
        // 解析器候选顺序：配置优先 → sidecar 次之 → PATH 兜底
        let resolver = IpmitoolResolver::new()
            .with_configured(Some(PathBuf::from("/opt/custom/ipmitool")))
            .with_sidecar(Some(PathBuf::from("/app/bin/ipmitool")));
        let cands = resolver.candidates();
        assert_eq!(cands.len(), 3);
        assert_eq!(cands[0].1, IpmitoolSource::Configured);
        assert_eq!(cands[1].1, IpmitoolSource::Sidecar);
        assert_eq!(cands[2].1, IpmitoolSource::Path);
        assert_eq!(cands[2].0, "ipmitool");
    }

    #[test]
    fn resolver_path_only_without_config() {
        // 解析器：无配置时仅 PATH
        let resolver = IpmitoolResolver::new();
        let cands = resolver.candidates();
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].1, IpmitoolSource::Path);
    }

    #[test]
    fn detect_missing_binary_returns_error_not_panic() {
        // 探测：不存在的二进制返回错误而非 panic
        let resolver = IpmitoolResolver::new()
            .with_configured(Some(PathBuf::from("/no/such/frubench-ipmitool-xyz")));
        let result = resolver.detect();
        assert!(result.is_err());
        // 错误信息应为可操作的中文提示
        if let Err(FruError::IpmitoolNotFound(msg)) = result {
            assert!(msg.contains("请在设置中指定 ipmitool 路径"));
        } else {
            panic!("应返回 IpmitoolNotFound");
        }
    }
}
