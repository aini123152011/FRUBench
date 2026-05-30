//! Redfish HTTP（写保护解锁/锁回）。
//!
//! 用途（见 docs/REQUIREMENTS.md §1.6）：openbmc-huakun 主板写保护通过 Redfish OEM 接口控制——
//! 先 GET 取 ETag → POST 带 `If-Match`；支持自签证书开关。**仅用于解锁/锁回写保护，不读写 FRU
//! 数据**。
//!
//! 用 reqwest 阻塞客户端，便于在 SafeWrite 的同步编排中调用。

use crate::core::profile::HookAction;
use crate::error::{FruError, Result};

/// 执行一个 Redfish Hook。`if_match` 时先 GET 同 URL 取 ETag，再带 `If-Match` 发起写请求。
///
/// 非 Redfish 的 HookAction 传入会返回错误（调用方应只对 Redfish Hook 调用本函数）。
pub fn run_redfish_hook(action: &HookAction) -> Result<()> {
    let HookAction::Redfish {
        method,
        url,
        body,
        if_match,
        insecure,
    } = action
    else {
        return Err(FruError::InvalidArgument("非 Redfish Hook".into()));
    };

    let client = reqwest::blocking::Client::builder()
        .danger_accept_invalid_certs(*insecure)
        .build()
        .map_err(|e| FruError::Connection(format!("构建 Redfish 客户端失败：{e}")))?;

    // 1. 可选：GET 取 ETag
    let etag = if *if_match {
        let resp = client
            .get(url)
            .send()
            .map_err(|e| FruError::Connection(format!("Redfish GET 失败：{e}")))?;
        resp.headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
    } else {
        None
    };

    // 2. 写请求（方法由 profile 指定）
    let m = reqwest::Method::from_bytes(method.as_bytes())
        .map_err(|_| FruError::InvalidArgument(format!("非法 HTTP 方法：{method}")))?;
    let mut req = client.request(m, url);
    if let Some(tag) = etag {
        req = req.header(reqwest::header::IF_MATCH, tag);
    }
    if let Some(b) = body {
        req = req
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(b.clone());
    }
    let resp = req
        .send()
        .map_err(|e| FruError::Connection(format!("Redfish 写请求失败：{e}")))?;
    if !resp.status().is_success() {
        return Err(FruError::Connection(format!(
            "Redfish 返回非成功状态：{}",
            resp.status()
        )));
    }
    Ok(())
}
