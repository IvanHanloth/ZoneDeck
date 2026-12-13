//! 平台适配层：[`zonedeck_domain::ports`] 的 Win32 实现，以及托盘、通知、
//! 钩子、开机自启这些只有操作系统能提供的设施。
//!
//! 上层（配置程序、托盘运行时）通过本层碰操作系统，本层不含业务决策。

pub mod autostart;
pub mod clock;
pub mod com;
pub mod effects;
pub mod effects_worker;
pub mod hotkey;
pub mod i18n;
pub mod idle;
pub mod input;
pub mod locale;
pub mod logging;
pub mod media;
pub mod process;
pub mod secret;
pub mod shell;
pub mod single_instance;
pub mod ui;
pub mod wide;
pub mod win_event;
pub mod window;

pub use effects::WinEffects;
pub use effects_worker::{AsyncEffects, EffectsWorker};
pub use window::{WindowsWindowManager, manager};
