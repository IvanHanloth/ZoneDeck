//! 逻辑层向外界要求的能力。实现由平台层提供，本层只依赖这些约定。

pub mod effects;

pub use effects::{Effects, PauseTarget};

use serde::{Deserialize, Serialize};
use zonedeck_common::WindowInfo;

/// 恢复一个隐藏记录时该怎么对待它的窗口：只逆转本程序造成的改变。
/// 取值在隐藏前算出，随 `recovery.json` 落盘。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Restore {
    /// 显示出来即可，不动大小；也是恢复文件缺该字段时的回落值。
    #[default]
    Show,
    /// 隐藏前是普通窗口，还原为普通大小。
    Normal,
    /// 隐藏前是最大化窗口，还原为最大化。
    Maximized,
    /// 隐藏前就已最小化：只让它重新可见，保持最小化。
    Minimized,
    /// 隐藏前它就不可见：恢复时不得把它弹出来，但副作用照常施加与撤销。
    Skip,
}

impl Restore {
    /// 该取值是否意味着窗口在隐藏前要先被最小化；[`Restore::Minimized`] 也算。
    pub fn wants_minimize(self) -> bool {
        matches!(self, Self::Normal | Self::Maximized | Self::Minimized)
    }
}

/// 窗口的「普通形态」位置与大小，取自 `WINDOWPLACEMENT::rcNormalPosition`。
///
/// 记的是普通形态而非当前外框：最大化 / 最小化的窗口外框说明不了它还原后该多大。
/// 坐标为工作区坐标，跨显示器与缩放变化下由系统自行夹回屏内。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Placement {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Placement {
    /// 空矩形说明没取到有效位置，恢复时不该照着摆。
    pub fn is_valid(&self) -> bool {
        self.right > self.left && self.bottom > self.top
    }
}

pub trait WindowManager {
    fn enumerate(&self) -> Vec<WindowInfo>;
    fn hide(&self, hwnd: i64);
    fn show(&self, hwnd: i64);
    /// 最小化窗口，但不激活它。
    fn minimize(&self, hwnd: i64);
    /// 窗口当前形态对应的恢复方式；只返回 `Normal` / `Maximized` / `Minimized`。
    fn restore_mode(&self, hwnd: i64) -> Restore;
    /// 按记录的方式恢复窗口；[`Restore::Skip`] 什么都不做。
    fn restore(&self, hwnd: i64, how: Restore);
    /// 归属于 `owners` 的可见顶层附属窗口（浮动工具栏、对话框等），多级归属逐层展开，
    /// 不含 `owners` 自身。`SW_HIDE` 宿主不会带走它们，得由调用方一并隐藏。
    fn owned_windows(&self, owners: &[i64]) -> Vec<i64>;
    fn is_visible(&self, hwnd: i64) -> bool;
    fn foreground(&self) -> i64;
    /// 让前台窗口 `hwnd` 收到所有仍按着的键的抬起；藏起它之后，真正的抬起就发给别的窗口了。
    fn release_held_keys(&self, _hwnd: i64) {}
    /// 句柄当前是否仍指向一个存在的窗口（句柄值会被系统回收复用）。
    fn is_window(&self, hwnd: i64) -> bool;
    /// 句柄当前所属进程的 PID；查不到返回 0。
    fn window_pid(&self, hwnd: i64) -> u32;
    /// 进程的可执行文件完整路径；查不到返回空串。
    /// 给「只拿到句柄」的目标补身份用（任务栏、桌面不在枚举结果里）。
    fn process_path(&self, pid: u32) -> String;
    /// 进程映像名；查不到返回空串。反作弊进程拒绝 `OpenProcess`，
    /// 完整路径无从查起，但映像名仍可由系统进程快照得到。
    fn process_name(&self, pid: u32) -> String {
        std::path::Path::new(&self.process_path(pid))
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string()
    }
    /// 窗口当前标题；无标题或查不到时返回 `NO_TITLE` 占位。
    fn window_title(&self, hwnd: i64) -> String;
    /// 进程创建时刻（Unix 毫秒），用于识别 PID 复用；查不到返回 0。
    fn process_start_time(&self, pid: u32) -> i64;
    /// 窗口普通形态下的位置与大小；取不到时返回 `None`。
    fn placement(&self, hwnd: i64) -> Option<Placement>;
    /// 把窗口摆回记录的位置，不改变它的显示形态、也不激活它。
    fn set_placement(&self, hwnd: i64, placement: Placement);
}
