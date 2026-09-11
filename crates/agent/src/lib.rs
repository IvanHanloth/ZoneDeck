//! 托盘运行时：代理窗口的消息循环、热键派发、工作区切换与 IPC 服务端。
//!
//! 决策逻辑在 [`zonedeck_domain`]，系统调用在 [`zonedeck_platform`]；
//! 本 crate 只负责把两者编排起来，并持有运行期状态。

pub mod ipc;
pub mod runtime;

pub use runtime::{
    AgentOptions, MENU_AUTO_HIDE, StartupConfig, WM_APP_TRAY, forward_open_settings, run,
};
