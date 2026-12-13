//! 工作区与窗口组的访问密码：放出它的窗口之前须先通过验证。
//!
//! 这里只管存什么；哈希的生成与校验在 `zonedeck_platform::secret`，
//! 何时拦、怎么问用户由核心决定。

use serde::{Deserialize, Serialize};

/// 弹出窗口让用户输入密码。
pub const GUARD_METHOD_TEXT: &str = "text";
/// 不弹窗，静默监听键盘，依次按对一串按键即通过。
pub const GUARD_METHOD_KEYS: &str = "keys";
/// 本版本认得的全部验证方式。
pub const GUARD_METHODS: [&str; 2] = [GUARD_METHOD_TEXT, GUARD_METHOD_KEYS];

/// 按键序列的最少按键数。
pub const GUARD_MIN_KEYS: usize = 3;
/// 按键序列的最多按键数。
pub const GUARD_MAX_KEYS: usize = 32;

/// 一份访问密码。只存加盐哈希，不存明文。
///
/// `method` 用字符串而非枚举：读到更高版本写下的、本版本不认得的方式时，
/// 配置仍能整份读进来，且该组一直锁着（校验恒不通过），不会因此失去保护。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guard {
    pub method: String,
    /// 十六进制的随机盐。
    #[serde(default)]
    pub salt: String,
    /// 十六进制的 PBKDF2-HMAC-SHA256 结果。
    #[serde(default)]
    pub hash: String,
    /// PBKDF2 迭代次数。
    #[serde(default)]
    pub rounds: u32,
    /// 按键序列的按键数；密码方式恒为 0。
    #[serde(default)]
    pub length: usize,
    /// 按键序列前 1 个、前 2 个……键各自的哈希（不含整串，整串是 `hash`），
    /// 监听时据此认出第一个按错的键。代价是能读到这份配置的人可以逐键试出序列。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prefixes: Vec<String>,
}

impl Guard {
    /// 本版本是否会用这种方式验证。
    pub fn is_supported(&self) -> bool {
        GUARD_METHODS.contains(&self.method.as_str())
    }
}
