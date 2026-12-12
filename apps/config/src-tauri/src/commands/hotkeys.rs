//! 热键录制：独占键盘、把每一次按键回报给界面、结束时归还。

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use zonedeck_platform::i18n::{self, Msg};
use zonedeck_platform::input::capture::{KeyCapture, KeyEvent};

/// 录制期对键盘的独占；Tauri 托管，程序退出时随之析构，钩子自动卸掉。
#[derive(Default)]
pub(crate) struct CaptureState(Mutex<Option<KeyCapture>>);

/// 一次录制状态快照，推给界面渲染。
#[derive(Serialize, Clone, PartialEq)]
pub(crate) struct KeyCapturePayload {
    /// 当前按住的修饰键，形如 `"Ctrl+Shift"`；没有按住则为空串。
    modifiers: String,
    /// 当前按住的主键名，按按下先后排列；只按着修饰键时为空数组。
    keys: Vec<String>,
    down: bool,
    /// 按了热键表里没有的键。
    unsupported: bool,
}

/// `sided` 为真时修饰键写明左右（`"LCtrl"`），否则不分左右。
pub(crate) fn capture_payload(ev: &KeyEvent, sided: bool) -> KeyCapturePayload {
    let modifiers = if sided {
        ev.modifiers
    } else {
        ev.modifiers & zonedeck_domain::hotkey::MOD_KINDS
    };
    KeyCapturePayload {
        modifiers: zonedeck_domain::hotkey::format_modifiers(modifiers),
        keys: ev
            .keys
            .iter()
            .filter_map(|vk| zonedeck_domain::hotkey::vk_to_key(*vk))
            .collect(),
        unsupported: ev.down
            && zonedeck_domain::hotkey::vk_to_key(ev.vk).is_none()
            && !zonedeck_platform::input::capture::is_modifier(ev.vk),
        down: ev.down,
    }
}

/// 该组合是否已被别的程序注册为全局热键。录制期核心的热键已停用，
/// 探到的占用一定来自别的程序。走键盘钩子的组合不受占用影响，一律报空闲。
#[tauri::command]
pub fn hotkey_taken(combo: String) -> bool {
    zonedeck_domain::hotkey::parse_hotkey(&combo)
        .is_ok_and(|hk| zonedeck_platform::hotkey::is_taken(&hk))
}

/// 扩展主键在当前键盘布局下的实际字符，供界面显示；配置里存的仍是位置名。
#[tauri::command]
pub fn key_labels() -> std::collections::HashMap<String, String> {
    zonedeck_platform::input::capture::layout_key_labels()
}

/// 开始独占键盘录制。期间所有按键都被吞掉，不会漏给任何其他程序；
/// 每次按下 / 抬起以 `key-capture` 事件推给界面。`sided` 决定修饰键是否写明左右。幂等。
#[tauri::command]
pub fn start_key_capture(
    app: AppHandle,
    state: State<CaptureState>,
    sided: bool,
) -> Result<(), String> {
    let mut slot = state
        .0
        .lock()
        .map_err(|_| i18n::t(Msg::ErrKeyCaptureFailed).to_string())?;
    if slot.is_some() {
        return Ok(());
    }

    let (tx, rx) = std::sync::mpsc::channel::<KeyEvent>();
    // 钩子回调只往通道里塞一条就返回：低级钩子超时（默认 300ms）后事件会被系统丢弃，
    // 序列化与推送都放到排空线程上做。
    let capture = KeyCapture::start(move |ev| {
        let _ = tx.send(ev);
    })
    .ok_or_else(|| {
        zonedeck_platform::logging::error("安装键盘录制钩子失败，录制无法独占键盘");
        i18n::t(Msg::ErrKeyCaptureFailed).to_string()
    })?;

    std::thread::spawn(move || {
        // 通道随录制结束而关闭，循环随之退出。
        let mut last: Option<KeyCapturePayload> = None;
        for ev in rx {
            let payload = capture_payload(&ev, sided);
            // 长按的自动重复会刷出一串相同快照，吃掉。
            if last.as_ref() == Some(&payload) {
                continue;
            }
            let _ = app.emit("key-capture", &payload);
            last = Some(payload);
        }
    });

    *slot = Some(capture);
    Ok(())
}

/// 结束录制，把键盘还给系统。返回此前是否确实在录。幂等。
#[tauri::command]
pub fn stop_key_capture(state: State<CaptureState>) -> bool {
    let stopped = match state.0.lock() {
        Ok(mut slot) => slot.take().is_some(),
        Err(mut poisoned) => poisoned.get_mut().take().is_some(),
    };
    if stopped {
        report_capture_health();
    }
    stopped
}

/// 录制结束后回看钩子的工作情况，把「录制没反应」的原因写进日志。
/// 界面上表现一样，底下的原因却完全不同，不记下来只能靠猜。
pub(crate) fn report_capture_health() {
    let (seen, background) = zonedeck_platform::input::capture::capture_stats();
    if seen == 0 {
        zonedeck_platform::logging::warn(
            "本次录制期间键盘钩子一次都没被调用：钩子可能没真正装上、已被系统摘除，\
             或被其他程序（输入法 / 安全软件 / 按键映射工具）装在更前面的钩子截住了",
        );
    } else if background == seen {
        zonedeck_platform::logging::warn(&format!(
            "本次录制期间键盘钩子收到 {seen} 次按键，但每次都判定本程序不在前台，按键全部放行；\
             录制因此收不到任何按键（前台窗口 PID={}）",
            zonedeck_platform::input::capture::foreground_pid()
        ));
    } else {
        zonedeck_platform::logging::debug(&format!(
            "本次录制期间键盘钩子收到 {seen} 次按键，其中 {background} 次因本程序不在前台而放行"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zonedeck_domain::hotkey::{MOD_CONTROL, MOD_SHIFT, right};

    const VK_Q: u16 = 0x51;
    const VK_W: u16 = 0x57;
    const VK_LCONTROL: u16 = 0xA2;
    const VK_NUMPAD0: u16 = 0x60;
    const VK_SLEEP: u16 = 0x5F;

    fn ev(vk: u16, down: bool, modifiers: u32, keys: &[u16]) -> KeyEvent {
        KeyEvent {
            vk,
            down,
            modifiers,
            keys: keys.to_vec(),
        }
    }

    #[test]
    fn only_modifiers_held_reports_no_main_key() {
        let p = capture_payload(&ev(VK_LCONTROL, true, MOD_CONTROL, &[]), false);
        assert_eq!(p.modifiers, "Ctrl");
        assert!(p.keys.is_empty());
        assert!(!p.unsupported, "修饰键本身不算不支持的按键");
    }

    #[test]
    fn a_supported_main_key_reports_the_whole_combo() {
        let p = capture_payload(&ev(VK_Q, true, MOD_CONTROL | MOD_SHIFT, &[VK_Q]), false);
        assert_eq!(p.modifiers, "Ctrl+Shift");
        assert_eq!(p.keys, vec!["Q"]);
        assert!(!p.unsupported);
    }

    #[test]
    fn several_keys_held_at_once_all_show_up() {
        let p = capture_payload(&ev(VK_W, true, 0, &[VK_Q, VK_W]), false);
        assert_eq!(p.keys, vec!["Q", "W"], "按按下先后排列");
    }

    #[test]
    fn numpad_and_oem_keys_are_supported_now() {
        let p = capture_payload(&ev(VK_NUMPAD0, true, 0, &[VK_NUMPAD0]), false);
        assert_eq!(p.keys, vec!["Numpad0"]);
        assert!(!p.unsupported);
        let p = capture_payload(&ev(0xBA, true, MOD_CONTROL, &[0xBA]), false);
        assert_eq!(p.keys, vec!["OEM_1"], "配置里存位置名");
        assert!(!p.unsupported);
    }

    #[test]
    fn a_key_outside_the_hotkey_table_is_flagged_unsupported() {
        let p = capture_payload(&ev(VK_SLEEP, true, 0, &[VK_SLEEP]), false);
        assert!(p.keys.is_empty());
        assert!(p.unsupported, "界面据此提示换一个键");
    }

    #[test]
    fn releasing_a_key_clears_it_and_never_flags_unsupported() {
        let p = capture_payload(&ev(VK_Q, false, MOD_CONTROL, &[]), false);
        assert_eq!(p.modifiers, "Ctrl", "抬起主键后修饰键还按着");
        assert!(p.keys.is_empty(), "抬起后主键从按住集合里消失");
        assert!(!p.down);
        assert!(!p.unsupported);
        // 不支持的键抬起同样不该再刷提示。
        assert!(!capture_payload(&ev(VK_SLEEP, false, 0, &[]), false).unsupported);
    }

    #[test]
    fn sides_are_named_only_when_asked_for() {
        let e = ev(VK_Q, true, right(MOD_CONTROL), &[VK_Q]);
        assert_eq!(capture_payload(&e, true).modifiers, "RCtrl");
        assert_eq!(capture_payload(&e, false).modifiers, "Ctrl");
    }
}
