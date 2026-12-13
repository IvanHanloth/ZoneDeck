//! 界面能调的全部命令，按主题分组。
//!
//! 每个模块只管一类事；跨类的共用零件在 [`crate::paths`] 与 [`crate::core_proc`]。

pub mod analytics;
pub mod config;
pub mod guard;
pub mod hotkeys;
pub mod power;
pub mod system;
pub mod verhub;
pub mod windows;
