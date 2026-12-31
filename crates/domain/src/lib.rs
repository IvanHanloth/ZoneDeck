//! 纯逻辑层：隐藏编排、恢复快照、能效统计、热键解析、手势绑定与空闲判定。
//!
//! 本层不调用任何操作系统接口——需要外界配合的地方一律走 [`ports`] 里的 trait，
//! 由平台层实现。因此这里的逻辑能在没有窗口会话的环境下完整测试。

pub mod gesture;
pub mod hide;
pub mod hotkey;
pub mod idle;
pub mod ports;
pub mod recovery;
pub mod stats;
pub mod usage;

pub use hide::{HideController, HidePlan, Target};
pub use ports::{Effects, Frame, PauseTarget, Placement, Restore, WindowManager};
