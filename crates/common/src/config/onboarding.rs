//! 新手引导的待办标记：配置界面据此决定启动时是否打开引导、走哪条流程。

use serde::{Deserialize, Serialize};

/// 引导的版本；以后引导内容大改、需要老用户再看一遍时递增。
pub const ONBOARDING_VERSION: u32 = 1;

/// 全新安装：从欢迎页开始的完整流程。
pub const ONBOARDING_FRESH: &str = "fresh";
/// 从 v3.2.0 升级：先介绍迁移出的程序集，再看新功能。
pub const ONBOARDING_UPGRADE: &str = "upgrade";

/// 新手引导状态。`pending` 为空表示无需引导；界面走完或跳过引导时写回
/// `{pending: "", version: ONBOARDING_VERSION}`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Onboarding {
    /// `""` | `"fresh"` | `"upgrade"`；其余取值由 [`Onboarding::normalize`] 归为 `""`。
    #[serde(default)]
    pub pending: String,
    /// 用户最近一次走完（或跳过）的引导版本，0 表示从未走过。
    #[serde(default)]
    pub version: u32,
}

impl Default for Onboarding {
    /// 全新配置：待走完整引导。
    fn default() -> Self {
        Self {
            pending: ONBOARDING_FRESH.to_string(),
            version: 0,
        }
    }
}

impl Onboarding {
    /// 文件里没有这个键时的取值：视为已走完，免得 v3.2 之后的老用户被打扰。
    pub fn done() -> Self {
        Self {
            pending: String::new(),
            version: 0,
        }
    }

    /// 未知的 `pending` 归为空。幂等。
    pub fn normalize(&mut self) {
        if self.pending != ONBOARDING_FRESH && self.pending != ONBOARDING_UPGRADE {
            self.pending.clear();
        }
    }
}
