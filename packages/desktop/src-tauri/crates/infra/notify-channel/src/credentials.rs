//! 构建期内置的 WPS 应用凭证：本文件是全仓读取两枚构建期环境变量的唯一读点。
//!
//! 凭证是应用唯一、全用户共用的常量——不落库、不进设置页、不进日志 / 错误串 /
//! `Debug` 输出。本地构建未注入即「未内置」：授权与测试发送显式报错引导，worker
//! 静默丢弃（本地与测试不经过 WPS）。

use std::fmt;

/// 构建期注入的应用 ID（未注入 / 空白 ⇒ 视同未内置）。
const CLIENT_ID: Option<&str> = option_env!("WPS365_CLIENT_ID");

/// 构建期注入的应用密钥（本 crate 唯一读取点；未注入 / 空白 ⇒ 视同未内置）。
const CLIENT_SECRET: Option<&str> = option_env!("WPS365_CLIENT_SECRET");

/// 凭证载体：字段只在 crate 内可读；不 derive `Debug`（手写遮蔽两字段）。
pub struct Credentials {
    pub(crate) client_id: String,
    pub(crate) client_secret: String,
}

impl Credentials {
    /// 假凭证 / 测试构造入口（外部取得凭证只经本函数或 [`builtin_credentials`]）。
    pub fn new(client_id: &str, client_secret: &str) -> Credentials {
        Credentials {
            client_id: client_id.to_owned(),
            client_secret: client_secret.to_owned(),
        }
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("client_id", &"<masked>")
            .field("client_secret", &"<masked>")
            .finish()
    }
}

/// 读构建期内置凭证：两枚构建期环境常量任一缺失或空白 ⇒ `None`（未内置）。
pub fn builtin_credentials() -> Option<Credentials> {
    let client_id = CLIENT_ID.unwrap_or("").trim();
    let client_secret = CLIENT_SECRET.unwrap_or("").trim();
    if client_id.is_empty() || client_secret.is_empty() {
        return None;
    }
    Some(Credentials::new(client_id, client_secret))
}
