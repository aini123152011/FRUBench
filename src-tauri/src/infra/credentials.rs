//! BMC 连接凭据的 OS 密钥链存储（keyring）。
//!
//! 密码加密存于操作系统密钥链（Windows Credential Manager / macOS Keychain /
//! Linux Secret Service），**绝不落明文磁盘/日志**。条目以 host+user 为标识。
//!
//! 注意：本模块只管密码（敏感）。host/user/profile/cipher 等非敏感连接信息由前端/其它存储管理。

use crate::error::{FruError, Result};

/// 密钥链服务名（同一应用的所有凭据归在此 service 下）。
const SERVICE: &str = "frubench";

/// 凭据账户标识：host + user 唯一确定一条密码。
fn account(host: &str, user: &str) -> String {
    format!("{user}@{host}")
}

/// 构造 keyring entry。
fn entry(host: &str, user: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, &account(host, user))
        .map_err(|e| FruError::Connection(format!("打开密钥链失败：{e}")))
}

/// 保存密码到密钥链（覆盖已有）。
pub fn save_password(host: &str, user: &str, password: &str) -> Result<()> {
    entry(host, user)?
        .set_password(password)
        .map_err(|e| FruError::Connection(format!("写入密钥链失败：{e}")))
}

/// 从密钥链取密码。无对应条目返回 `Ok(None)`。
pub fn get_password(host: &str, user: &str) -> Result<Option<String>> {
    match entry(host, user)?.get_password() {
        Ok(p) => Ok(Some(p)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(FruError::Connection(format!("读取密钥链失败：{e}"))),
    }
}

/// 删除密钥链中的密码。无对应条目视为成功（幂等）。
pub fn delete_password(host: &str, user: &str) -> Result<()> {
    match entry(host, user)?.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(FruError::Connection(format!("删除密钥链条目失败：{e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_combines_user_and_host() {
        assert_eq!(account("10.0.0.1", "admin"), "admin@10.0.0.1");
    }

    // 注：真实密钥链读写依赖 OS 后端（CI/无头环境可能无 Secret Service），故不在单测里跑真实
    // set/get/delete，避免环境相关的偶发失败。account 标识构造可纯测。
}
