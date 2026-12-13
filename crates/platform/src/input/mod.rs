//! 输入：低级键鼠钩子、修饰键状态、按键录制、隐藏前的按键释放。
mod breaks;
pub mod capture;
pub mod hooks;
pub mod keyboard;
pub mod listen;
pub mod modifiers;
pub mod mouse;
pub mod release;

/// 本程序自己注入的按键带上这个附加信息：按键监听据此认出它们，不当成用户的输入。
pub(crate) const OWN_KEY_TAG: usize = 0x5A44_4B59;
