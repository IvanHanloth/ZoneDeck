use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl, IAudioSessionControl2,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
    eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::core::{Interface, Result};

use crate::window::process_path;
use zonedeck_common::{log_warn, logging};

/// 本程序经手过的一个音频会话。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Touched {
    /// 会话所在播放设备的端点 ID。静音状态是按「设备 + 程序」存的，换个设备就是另一份。
    device: String,
    session_pid: u32,
    /// 会话宿主的映像路径，可能为空。
    path: String,
    /// 当时是否真的改动了它。原本就静音的记 false，[`unmute`] 据此不去解除
    /// 用户自己设的静音。
    changed: bool,
    /// 该解除时没够着：设备被拔掉、默认设备换了、或会话已经不在。
    /// 系统会替这个程序记住静音，下回它在这个设备上一出声就还是哑的，
    /// 所以留着记录，之后每次枚举会话时顺手补解。
    orphan: bool,
}

impl Touched {
    /// 是不是同一个设备上的同一个程序：PID 相同，或映像相同
    /// （进程重启后 PID 变了，系统记住的静音却还在）。
    fn same_session(&self, device: &str, session_pid: u32, session_path: &str) -> bool {
        self.device == device
            && (self.session_pid == session_pid
                || (!self.path.is_empty() && self.path.eq_ignore_ascii_case(session_path)))
    }
}

/// 欠着没解的记录最多留这么多条，再多就丢最早的，免得只增不减。
const MAX_ORPHANS: usize = 64;

static TOUCHED: Mutex<Vec<Touched>> = Mutex::new(Vec::new());

/// 记账失败不该拖垮静音，锁中毒后照常沿用里面的数据。
fn touched() -> MutexGuard<'static, Vec<Touched>> {
    TOUCHED.lock().unwrap_or_else(|e| e.into_inner())
}

/// 取走同一设备上同一程序的全部记录，返回其中是否有「本程序真的改动过」的。
/// 一条都没有返回 None。
fn take_records(device: &str, session_pid: u32, session_path: &str) -> Option<bool> {
    let mut list = touched();
    let mut found: Option<bool> = None;
    list.retain(|r| {
        if r.same_session(device, session_pid, session_path) {
            found = Some(found.unwrap_or(false) | r.changed);
            false
        } else {
            true
        }
    });
    found
}

fn record(entry: Touched) {
    let mut list = touched();
    list.push(entry);
    let orphans = list.iter().filter(|r| r.orphan).count();
    if orphans > MAX_ORPHANS
        && let Some(i) = list.iter().position(|r| r.orphan)
    {
        list.remove(i);
    }
}

/// 在初始化好的 COM 单元里跑一段；本线程原本就初始化过的不重复卸载。
fn with_com<T>(f: impl FnOnce() -> T) -> T {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let should_uninit = hr.is_ok();
        let out = f();
        if should_uninit {
            CoUninitialize();
        }
        out
    }
}

unsafe fn device_id(device: &IMMDevice) -> String {
    unsafe {
        let Ok(raw) = device.GetId() else {
            return String::new();
        };
        let text = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const _));
        text
    }
}

/// 一个查得到宿主进程的音频会话。
struct Session<'a> {
    device: &'a str,
    control: &'a IAudioSessionControl,
    pid: u32,
    path: String,
}

impl Session<'_> {
    fn set_mute(&self, mute: bool) -> Result<()> {
        unsafe {
            self.control
                .cast::<ISimpleAudioVolume>()?
                .SetMute(mute, std::ptr::null())
        }
    }

    fn is_muted(&self) -> bool {
        unsafe {
            self.control
                .cast::<ISimpleAudioVolume>()
                .and_then(|v| v.GetMute())
                .map(|m| m.as_bool())
                .unwrap_or(false)
        }
    }
}

/// 遍历**全部**在用播放设备上的会话，不只是默认设备。
///
/// 只看默认设备会漏掉两类情况：程序被指定从别的设备出声（外接声卡、按应用路由），
/// 以及静音之后默认设备换了——那时恢复就够不着当初静音的那个会话。
/// 单个设备出错不连累其余设备；只有连设备都列不出来才报错。
unsafe fn for_each_session(mut visit: impl FnMut(&Session)) -> Result<()> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for d in 0..devices.GetCount()? {
            let Ok(device) = devices.Item(d) else {
                continue;
            };
            let id = device_id(&device);
            if let Err(e) = visit_device(&device, &id, &mut visit) {
                logging::debug(&format!(
                    "枚举播放设备上的音频会话失败，跳过该设备 ({id}): {}",
                    crate::wide::win_err(&e)
                ));
            }
        }
        Ok(())
    }
}

unsafe fn visit_device(
    device: &IMMDevice,
    id: &str,
    visit: &mut impl FnMut(&Session),
) -> Result<()> {
    unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for i in 0..sessions.GetCount()? {
            let Ok(control) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let pid = control2.GetProcessId().unwrap_or(0);
            if pid == 0 {
                continue;
            }
            visit(&Session {
                device: id,
                control: &control,
                pid,
                path: process_path(pid),
            });
        }
        Ok(())
    }
}

/// 会话属于目标进程，或与目标出自同一个可执行文件。
/// 按映像匹配是必须的：Chrome 这类多进程程序的声音由子进程发出。
fn same_target(session_pid: u32, session_path: &str, pid: u32, path: &str) -> bool {
    session_pid == pid
        || (!path.is_empty() && !session_path.is_empty() && session_path.eq_ignore_ascii_case(path))
}

/// 补解此前欠着的静音：这个会话若有孤儿记录，现在够得着了就解掉。
fn settle_orphan(s: &Session) {
    let owed = {
        let mut list = touched();
        let before = list.len();
        list.retain(|r| !(r.orphan && r.same_session(s.device, s.pid, &s.path)));
        list.len() != before
    };
    if !owed {
        return;
    }
    match s.set_mute(false) {
        Ok(()) => logging::debug(&format!("已补解此前没够着的静音 (pid={})", s.pid)),
        Err(e) => log_warn!(
            "补解静音失败，该进程可能仍处于静音 (pid={}): {}",
            s.pid,
            crate::wide::win_err(&e)
        ),
    }
}

/// 静音目标进程及同映像的全部会话，覆盖所有播放设备。
///
/// 原本就静音的会话不动，但照样记一笔；[`unmute`] 据此只解除本程序真正改过的那些。
pub fn mute(pid: u32, path: &str) {
    if pid == 0 {
        return;
    }
    with_com(|| {
        // 路径可能为空（任务栏这类补不齐身份的目标），现查一次兜底。
        let target = if path.is_empty() {
            process_path(pid)
        } else {
            path.to_string()
        };
        let result = unsafe {
            for_each_session(|s| {
                if !same_target(s.pid, &s.path, pid, &target) {
                    settle_orphan(s);
                    return;
                }
                // 已有记录说明上一轮是本程序静的音、还没解掉（重叠的隐藏组，或欠着的孤儿）。
                // 这时会话「原本就静音」是我们自己造成的，不能当成用户设的。
                let prior = take_records(s.device, s.pid, &s.path);
                let changed = if s.is_muted() {
                    prior.unwrap_or(false)
                } else {
                    match s.set_mute(true) {
                        Ok(()) => true,
                        Err(e) => {
                            log_warn!(
                                "静音失败，该进程的声音未受影响 (pid={}): {}",
                                s.pid,
                                crate::wide::win_err(&e)
                            );
                            return;
                        }
                    }
                };
                record(Touched {
                    device: s.device.to_string(),
                    session_pid: s.pid,
                    path: s.path.clone(),
                    changed,
                    orphan: false,
                });
            })
        };
        if let Err(e) = result {
            log_warn!(
                "静音失败，该进程的声音未受影响 (pid={pid}): {}",
                crate::wide::win_err(&e)
            );
        }
    });
}

/// 取消静音：只解除本程序真正静音过的会话，覆盖所有播放设备。
///
/// `path` 是静音时记下的映像路径。目标进程可能已经退出，而静音波及的是同映像的
/// 全部会话，靠它才能把剩下那些解出来。
///
/// 这一趟够不着的（设备被拔掉、会话不在了）记为欠账，之后每次静音 / 取消静音
/// 枚举到它时补解。
pub fn unmute(pid: u32, path: &str) {
    with_com(|| {
        let result = unsafe {
            for_each_session(|s| {
                if !same_target(s.pid, &s.path, pid, path) {
                    settle_orphan(s);
                    return;
                }
                // 查不到记账只可能来自崩溃恢复（上一轮的记账随进程一起没了）。
                // 那时快照里留有这条目标，本身就是「本程序静音过它」的凭据，照解不误。
                let should = take_records(s.device, s.pid, &s.path).unwrap_or(true);
                if !should {
                    return;
                }
                if let Err(e) = s.set_mute(false) {
                    log_warn!(
                        "取消静音失败，该进程可能仍处于静音，稍后重试 (pid={}): {}",
                        s.pid,
                        crate::wide::win_err(&e)
                    );
                    record(Touched {
                        device: s.device.to_string(),
                        session_pid: s.pid,
                        path: s.path.clone(),
                        changed: true,
                        orphan: true,
                    });
                }
            })
        };
        if let Err(e) = result {
            log_warn!(
                "取消静音失败，该进程可能仍处于静音，稍后重试 (pid={pid}): {}",
                crate::wide::win_err(&e)
            );
        }
        strand_unreached(pid, path);
    });
}

/// 把目标名下这一趟没枚举到的记录转成欠账；本来就没改动过的直接丢掉。
fn strand_unreached(pid: u32, path: &str) {
    let mut stranded = 0;
    touched().retain_mut(|r| {
        if r.orphan || !same_target(r.session_pid, &r.path, pid, path) {
            return true;
        }
        if r.changed {
            r.orphan = true;
            stranded += 1;
        }
        r.changed
    });
    if stranded > 0 {
        log_warn!(
            "有 {stranded} 个音频会话这次没能取消静音（所在播放设备已断开或会话已结束），             设备恢复后会在下一次隐藏 / 恢复时补解 (pid={pid})"
        );
    }
}

/// 判定「在出声」的峰值下限；低于它的当作静默（数字底噪、淡出尾巴）。
const AUDIBLE_PEAK: f32 = 0.0005;
/// 峰值只反映最近约 10ms，说话的停顿、音乐的间隙都会读到 0，得多采几次。
const PEAK_SAMPLES: u32 = 4;
const PEAK_INTERVAL: Duration = Duration::from_millis(25);

/// `pids` 或 `paths` 命中的进程里，有没有会话此刻真的在出声。
///
/// 判定必须限定在目标身上：拿全局「有没有声音」来决定发不发媒体暂停键，
/// 会把与本次隐藏无关的后台播放器一并停掉。
///
/// 看的是音量峰值而不是会话状态：不少程序暂停后仍占着音频流不放，会话一直是
/// 「活动」的，据此发播放/暂停键会把它从暂停切成播放。
pub fn any_target_audible(pids: &[u32], paths: &[String]) -> bool {
    if pids.is_empty() && paths.is_empty() {
        return false;
    }
    with_com(|| {
        let mut meters: Vec<IAudioMeterInformation> = Vec::new();
        // 取不到音量表的活动会话没法细看，只能照旧按「在出声」算。
        let mut unmetered = false;
        let result = unsafe {
            for_each_session(|s| {
                let hit = pids.contains(&s.pid)
                    || (!s.path.is_empty()
                        && paths.iter().any(|p| p.eq_ignore_ascii_case(&s.path)));
                if !hit || !matches!(s.control.GetState(), Ok(st) if st == AudioSessionStateActive)
                {
                    return;
                }
                match s.control.cast::<IAudioMeterInformation>() {
                    Ok(meter) => meters.push(meter),
                    Err(_) => unmetered = true,
                }
            })
        };
        // 查不出播放状态时按「没在出声」处理，宁可不发也不误发。
        if let Err(e) = result {
            logging::debug(&format!(
                "枚举音频会话失败，本次按「目标没在出声」处理，不发送媒体暂停键: {}",
                crate::wide::win_err(&e)
            ));
            return false;
        }
        if unmetered {
            return true;
        }
        if meters.is_empty() {
            return false;
        }
        for round in 0..PEAK_SAMPLES {
            if round > 0 {
                std::thread::sleep(PEAK_INTERVAL);
            }
            let loud = meters
                .iter()
                .any(|m| unsafe { m.GetPeakValue() }.is_ok_and(|peak| peak > AUDIBLE_PEAK));
            if loud {
                return true;
            }
        }
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_on_process_without_audio_session_is_a_noop() {
        let pid = std::process::id();
        mute(pid, "");
        unmute(pid, "");
    }

    #[test]
    fn mute_on_zero_pid_returns_immediately() {
        mute(0, "");
    }

    #[test]
    fn session_matches_by_pid_or_by_image_path() {
        assert!(same_target(100, "C:\\a\\WeChat.exe", 100, ""));
        // 同一个 exe 的别的进程也算命中：多进程程序的声音由子进程发出。
        assert!(same_target(
            200,
            "C:\\a\\WeChat.exe",
            100,
            "C:\\a\\WeChat.exe"
        ));
        assert!(same_target(
            200,
            "C:\\a\\wechat.exe",
            100,
            "C:\\A\\WeChat.exe"
        ));
    }

    #[test]
    fn session_of_another_program_never_matches() {
        assert!(!same_target(200, "C:\\a\\QQ.exe", 100, "C:\\a\\WeChat.exe"));
        // 路径两边有一边查不到就只能靠 pid，不能凭空匹配。
        assert!(!same_target(200, "", 100, "C:\\a\\WeChat.exe"));
        assert!(!same_target(200, "C:\\a\\WeChat.exe", 100, ""));
    }

    #[test]
    fn playing_check_without_targets_does_not_touch_the_system() {
        assert!(!any_target_audible(&[], &[]));
    }

    #[test]
    fn playing_check_does_not_panic() {
        // 环境不确定，只验证能安全求值。
        let _ = any_target_audible(&[std::process::id()], &[]);
    }

    fn rec(device: &str, pid: u32, path: &str, changed: bool, orphan: bool) -> Touched {
        Touched {
            device: device.into(),
            session_pid: pid,
            path: path.into(),
            changed,
            orphan,
        }
    }

    /// 同一个程序在两个设备上是两份静音状态，记录不能串。
    #[test]
    fn records_are_kept_per_device() {
        let r = rec("dev-a", 4242, "C:\\a\\Player.exe", true, false);
        assert!(r.same_session("dev-a", 4242, ""));
        assert!(!r.same_session("dev-b", 4242, "C:\\a\\Player.exe"));
    }

    /// 进程重启后 PID 变了，系统记住的静音还在，得靠映像路径认回来。
    #[test]
    fn records_follow_the_image_across_a_restart() {
        let r = rec("dev-a", 4242, "C:\\a\\Player.exe", true, true);
        assert!(r.same_session("dev-a", 9999, "c:\\a\\player.exe"));
        assert!(!r.same_session("dev-a", 9999, "C:\\a\\Other.exe"));
        // 记录里没有路径时只能认 PID，不能凭空匹配。
        assert!(!rec("dev-a", 4242, "", true, true).same_session("dev-a", 9999, ""));
    }

    /// 设备拔掉后解不了的静音要留作欠账，没改动过的记录则不必留。
    #[test]
    fn unreached_records_become_debts_only_when_we_changed_them() {
        // 用不会与真实会话撞车的设备名与 PID，免得被并行的用例动到。
        let dev = "test-stranded-device";
        record(rec(dev, 0xFFFF_FF01, "Z:\\stranded\\A.exe", true, false));
        record(rec(dev, 0xFFFF_FF02, "Z:\\stranded\\A.exe", false, false));
        strand_unreached(0xFFFF_FF01, "Z:\\stranded\\A.exe");

        let left: Vec<Touched> = touched()
            .iter()
            .filter(|r| r.device == dev)
            .cloned()
            .collect();
        assert_eq!(
            left,
            vec![rec(dev, 0xFFFF_FF01, "Z:\\stranded\\A.exe", true, true)]
        );
        // 再次静音同一个程序时，欠账要被认作「本程序改的」。
        assert_eq!(
            take_records(dev, 0xFFFF_FF09, "Z:\\stranded\\A.exe"),
            Some(true)
        );
        assert_eq!(take_records(dev, 0xFFFF_FF09, "Z:\\stranded\\A.exe"), None);
    }
}
