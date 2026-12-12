//! 托盘的存在感与用户提示：图标的挂载与撤下、角标随状态更新、系统通知。

use windows::Win32::Foundation::HWND;
use zonedeck_platform::i18n::{self, Msg};
use zonedeck_platform::logging;
use zonedeck_platform::ui::tray::TrayIcon;
use zonedeck_platform::ui::tray_badge::TrayIconSet;

use super::AgentState;

use zonedeck_common::APP_NAME;

use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use super::{TRAY_RETRY_INTERVAL_MS, TRAY_RETRY_TIMER_ID, WM_APP_TRAY, click};

impl AgentState {
    /// 让托盘图标的有无对齐配置。冒烟测试的硬关闭优先于配置里的开关。
    pub(super) fn sync_tray_presence(&mut self, hwnd: HWND) {
        let want = self.tray_allowed && self.config.setting.tray_enabled;
        if want == self.tray.is_some() {
            return;
        }
        if !want {
            // Drop 里会摘掉图标；顺手停掉重试与未决的点击。
            self.tray = None;
            click::reset(self, hwnd);
            unsafe {
                let _ = KillTimer(Some(hwnd), TRAY_RETRY_TIMER_ID);
            }
            logging::debug("按配置撤下托盘图标");
            return;
        }
        let tray = TrayIcon::new(hwnd, WM_APP_TRAY, APP_NAME);
        if !tray.is_visible() {
            // 首挂失败时定时重试，TaskbarCreated 广播为主要恢复路径。
            unsafe {
                SetTimer(
                    Some(hwnd),
                    TRAY_RETRY_TIMER_ID,
                    TRAY_RETRY_INTERVAL_MS,
                    None,
                );
            }
        }
        self.tray = Some(tray);
        self.tray_icons.get_or_insert_with(TrayIconSet::new);
    }

    /// 开了 `hide_icon_after_hide` 且处于隐藏状态时撤下托盘图标，否则挂上；随后刷新角标。
    /// 开关取启用工作区的生效值（顶层 `setting`），跟随主隐藏的窗口组藏着也算隐藏状态。
    /// 其他程序的托盘图标也在此一并对齐。
    pub(super) fn sync_tray(&mut self) {
        let hide_icon = self.config.setting.hide_icon_after_hide && self.main_hidden();
        if let Some(tray) = &mut self.tray {
            if hide_icon {
                tray.hide();
            } else {
                tray.show();
            }
        }
        self.update_tray_icon();
        self.sync_app_icons();
    }

    /// 让托盘图标的状态角标与悬浮提示对齐当前配置与运行状态。
    pub(super) fn update_tray_icon(&mut self) {
        let hidden = self.main_hidden();
        let (Some(tray), Some(icons)) = (&mut self.tray, &mut self.tray_icons) else {
            return;
        };
        let status = zonedeck_platform::ui::tray_badge::TrayStatus {
            hidden,
            auto_hide: self.config.setting.auto_hide_enabled,
            hide_current: self.config.setting.hide_current,
            freeze: self.config.setting.freeze_after_hide,
            elevated: zonedeck_platform::process::elevation::is_elevated(),
            monitor_paused: !self.monitoring,
        };
        let badge = zonedeck_platform::ui::tray_badge::active_badge(
            &self.config.setting.tray_badges,
            &status,
        );
        tray.set_icon(icons.icon(badge));
        tray.set_tip(if self.config.setting.tray_show_tooltip {
            APP_NAME
        } else {
            ""
        });
    }

    /// 弹一条通知（走 Toast，不需要托盘图标）；标题与正文须成对传入。
    pub(super) fn notify(&self, title: Msg, body: Msg) {
        self.toast.show(i18n::t(title), i18n::t(body));
    }

    /// 同 notify，但正文里的 `{名字}` 占位符按 `params` 替换。
    pub(super) fn notify_with(&self, title: Msg, body: Msg, params: &[(&str, &str)]) {
        self.toast.show(i18n::t(title), &i18n::tf(body, params));
    }
}
