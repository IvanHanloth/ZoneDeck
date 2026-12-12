//! 系统媒体传输控件（SMTC）会话：按应用精确暂停，不发全局媒体键。
//!
use std::collections::BTreeMap;
use std::sync::mpsc::channel;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
use windows::Win32::Storage::EnhancedStorage::PKEY_Link_TargetParsingPath;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{
    COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::{
    FOLDERID_AppsFolder, IShellItem2, KNOWN_FOLDER_FLAG, SHCreateItemInKnownFolder,
};
use windows::core::{HSTRING, PWSTR, Result};

use zonedeck_common::{log_warn, logging};
use zonedeck_domain::ports::PauseTarget;

/// 等待 SMTC 的上限。它走跨进程 RPC，而 WinRT 的等待本身是无限阻塞的；
/// 卡在这里会连累副作用线程后面排队的解冻，必须有上限。
const SMTC_TIMEOUT: Duration = Duration::from_millis(1500);

/// 本次运行由本程序暂停的会话：AUMID → 当时命中的目标（见 [`App::key`]）。
/// 只有记在这里的才会被重新播放，用户自己暂停的不受影响。
/// 记账随进程走，崩溃恢复后为空——那时不再续播。
///
/// 一条记录只对「紧接着的那次恢复」有效：同一个目标再次被隐藏、或恢复时轮到它，
/// 记录都会先被取走。留着陈年记录的话，下一轮用户自己暂停的内容会被误播。
static PAUSED: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// AUMID → 开始菜单里登记的启动目标路径；查不到的记空串，同一次运行不再重查。
static AUMID_PATHS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// 记账失败不该拖垮暂停，锁中毒后照常沿用里面的数据。
fn paused_map() -> MutexGuard<'static, BTreeMap<String, String>> {
    PAUSED.lock().unwrap_or_else(|e| e.into_inner())
}

/// 在临时线程里跑一次 SMTC 操作并限时等待。WinRT 的等待是无限阻塞的，
/// 卡住会连累副作用线程后面排队的解冻，只能靠丢开线程来兜超时。
fn run_limited<T: Default + Send + 'static>(
    what: &'static str,
    job: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (tx, rx) = channel();
    let spawned = std::thread::Builder::new()
        .name("zonedeck-smtc".into())
        .spawn(move || {
            let _ = tx.send(job());
        });
    if let Err(e) = spawned {
        log_warn!("无法启动媒体会话线程，本次跳过{what}: {e}");
        return T::default();
    }
    match rx.recv_timeout(SMTC_TIMEOUT) {
        Ok(out) => out,
        Err(_) => {
            log_warn!("媒体会话在 {SMTC_TIMEOUT:?} 内没有响应，本次跳过{what}");
            T::default()
        }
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

/// 一个目标程序在 SMTC 里可能用到的几种身份。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct App {
    /// 映像全路径，可能为空。
    path: String,
    /// 打包应用（UWP / MSIX）的 AUMID；普通桌面程序为空。
    package: String,
}

impl App {
    fn of(target: &PauseTarget) -> Self {
        Self {
            path: target.path.clone(),
            package: package_aumid(target.pid),
        }
    }

    /// 记账用的身份：优先映像路径，没有才用包 AUMID。
    fn key(&self) -> &str {
        if self.path.is_empty() {
            &self.package
        } else {
            &self.path
        }
    }

    fn exe(&self) -> Option<&str> {
        std::path::Path::new(&self.path)
            .file_name()
            .and_then(|s| s.to_str())
    }

    /// 不查系统就能认出来的几种写法：exe 全路径、exe 名、去掉扩展名的 exe 名
    /// （Chrome 报 `Chrome`、Edge 报 `MSEdge`），以及打包应用自己的 AUMID。
    fn matches_plainly(&self, aumid: &str) -> bool {
        if aumid.is_empty() {
            return false;
        }
        if !self.package.is_empty() && aumid.eq_ignore_ascii_case(&self.package) {
            return true;
        }
        if self.path.is_empty() {
            return false;
        }
        if aumid.eq_ignore_ascii_case(&self.path) {
            return true;
        }
        let Some(exe) = self.exe() else {
            return false;
        };
        if aumid.eq_ignore_ascii_case(exe) {
            return true;
        }
        std::path::Path::new(exe)
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|stem| aumid.eq_ignore_ascii_case(stem))
    }

    /// AUMID 在开始菜单里登记的启动目标是不是这个程序。
    /// 路径对不上时退而比对文件名：登记的路径可能带环境变量或走了符号链接。
    fn matches_launch_target(&self, launch_target: &str) -> bool {
        if launch_target.is_empty() || self.path.is_empty() {
            return false;
        }
        if launch_target.eq_ignore_ascii_case(&self.path) {
            return true;
        }
        let file = std::path::Path::new(launch_target)
            .file_name()
            .and_then(|s| s.to_str());
        matches!((file, self.exe()), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b))
    }
}

/// 进程所属打包应用的 AUMID；普通桌面程序或查不到时为空。
fn package_aumid(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = vec![0u16; 512];
        let mut len = buf.len() as u32;
        let rc = GetApplicationUserModelId(handle, &mut len, Some(PWSTR(buf.as_mut_ptr())));
        let _ = CloseHandle(handle);
        if rc != ERROR_SUCCESS {
            return String::new();
        }
        let end = buf.iter().position(|c| *c == 0).unwrap_or(0);
        String::from_utf16_lossy(&buf[..end])
    }
}

/// AUMID 在开始菜单（AppsFolder）里登记的启动目标路径，查不到为空。
///
/// 不少程序报给 SMTC 的 AUMID 与映像路径毫无字面关系（Firefox 是安装路径的哈希，
/// Electron 应用是自定的包名），只能回头问系统这个 AUMID 指向哪个可执行文件。
fn launch_target(aumid: &str) -> String {
    let mut cache = AUMID_PATHS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hit) = cache.get(aumid) {
        return hit.clone();
    }
    let found = unsafe { query_launch_target(aumid) }.unwrap_or_default();
    cache.insert(aumid.to_string(), found.clone());
    found
}

unsafe fn query_launch_target(aumid: &str) -> Result<String> {
    unsafe {
        let item: IShellItem2 = SHCreateItemInKnownFolder(
            &FOLDERID_AppsFolder,
            KNOWN_FOLDER_FLAG(0),
            &HSTRING::from(aumid),
        )?;
        let raw = item.GetString(&PKEY_Link_TargetParsingPath)?;
        let text = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const _));
        Ok(text)
    }
}

/// 会话属于哪个目标；都对不上返回 None。先比字面，再查开始菜单登记。
fn owner_of(aumid: &str, apps: &[App]) -> Option<usize> {
    if let Some(i) = apps.iter().position(|a| a.matches_plainly(aumid)) {
        return Some(i);
    }
    let target = launch_target(aumid);
    apps.iter().position(|a| a.matches_launch_target(&target))
}

/// AUMID 能不能确定是「别的程序」：字面就是个 exe，或在开始菜单里查得到启动目标。
/// 只在 [`owner_of`] 已经判定它不属于任何目标之后才有意义。
fn is_known_other(aumid: &str) -> bool {
    aumid.to_ascii_lowercase().ends_with(".exe") || !launch_target(aumid).is_empty()
}

fn manager() -> Result<GlobalSystemMediaTransportControlsSessionManager> {
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()
}

fn sessions_of(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) -> Result<Vec<GlobalSystemMediaTransportControlsSession>> {
    let view = manager.GetSessions()?;
    let count = view.Size()?;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        out.push(view.GetAt(i)?);
    }
    Ok(out)
}

fn status_of(session: &GlobalSystemMediaTransportControlsSession) -> Result<PlaybackStatus> {
    session.GetPlaybackInfo()?.PlaybackStatus()
}

/// 一次暂停的结果。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PauseOutcome {
    /// 在 SMTC 里找到了会话的目标（`targets` 的下标）。找到即算处理完：
    /// 在播的已经停下，没在播的本来就不该动，两种都不能再补发媒体键。
    pub handled: Vec<usize>,
    /// 此刻按全局媒体键是不是「暂停」。那是个播放/暂停切换键，落在系统当前会话上：
    /// 当前会话没在播时按下去是开播，当前会话明确属于别的程序时停的是别人。
    /// SMTC 查询失败或超时按 false 处理，宁可不发也不误发。
    pub key_is_pause: bool,
}

/// 暂停 `targets` 名下正在播放的媒体会话。
///
/// 整个调用扔进临时线程并限时等待，SMTC 无响应时按「一个都没处理、也别发键」处理。
pub fn pause_sessions(targets: &[PauseTarget]) -> PauseOutcome {
    if targets.is_empty() {
        return PauseOutcome::default();
    }
    let owned: Vec<PauseTarget> = targets.to_vec();
    run_limited("暂停媒体", move || {
        with_com(|| {
            let apps: Vec<App> = owned.iter().map(App::of).collect();
            // 这些目标的旧记账到此作废：这一轮停没停、要不要续播，全看下面的结果。
            paused_map().retain(|_, key| !apps.iter().any(|a| a.key().eq_ignore_ascii_case(key)));
            match pause_matching(&apps) {
                Ok(outcome) => outcome,
                Err(e) => {
                    // 系统没有 SMTC 可用，媒体键只会落到自己监听按键的老式播放器上。
                    logging::debug(&format!(
                        "枚举媒体会话失败，本次改用全局媒体键: {}",
                        crate::wide::win_err(&e)
                    ));
                    PauseOutcome {
                        handled: Vec::new(),
                        key_is_pause: true,
                    }
                }
            }
        })
    })
}

fn pause_matching(apps: &[App]) -> Result<PauseOutcome> {
    let manager = manager()?;
    let mut handled: Vec<usize> = Vec::new();
    for session in sessions_of(&manager)? {
        // 单个会话出错（多半是刚好退出）不该连累其余会话。
        let Ok(aumid) = session.SourceAppUserModelId().map(|s| s.to_string()) else {
            continue;
        };
        let Some(i) = owner_of(&aumid, apps) else {
            continue;
        };
        if !handled.contains(&i) {
            handled.push(i);
        }
        // 只动正在播放的：已暂停的不该由本程序改变状态，也不记账——
        // 记了的话恢复时会把用户自己暂停的内容播出来。
        if !matches!(status_of(&session), Ok(PlaybackStatus::Playing)) {
            continue;
        }
        match session.TryPauseAsync().and_then(|op| op.join()) {
            Ok(true) => {
                logging::debug(&format!("已暂停媒体会话 (aumid={aumid})"));
                paused_map().insert(aumid, apps[i].key().to_string());
            }
            Ok(false) => logging::debug(&format!("媒体会话拒绝了暂停 (aumid={aumid})")),
            Err(e) => logging::debug(&format!(
                "暂停媒体会话失败 (aumid={aumid}): {}",
                crate::wide::win_err(&e)
            )),
        }
    }

    // 没有当前会话时取到的是空对象，按「没有」处理。
    let key_is_pause = match manager.GetCurrentSession() {
        Err(_) => true,
        Ok(current) => {
            let aumid = current
                .SourceAppUserModelId()
                .map(|s| s.to_string())
                .unwrap_or_default();
            matches!(status_of(&current), Ok(PlaybackStatus::Playing))
                && owner_of(&aumid, apps).is_none()
                && !is_known_other(&aumid)
        }
    };
    Ok(PauseOutcome {
        handled,
        key_is_pause,
    })
}

/// 重新播放此前由本程序暂停的会话，只动 `targets` 名下的那些。返回续播成功的会话数。
///
/// 三道闸：会话得在记账里（本程序暂停过它）、记账时命中的是这批目标、且当下仍是暂停态。
/// 用户在隐藏期间自己点了播放或切了别的内容，就不该再被本程序摆布。
/// 无论续播成没成，这批目标的记账都到此为止。
pub fn resume_sessions(targets: &[PauseTarget]) -> usize {
    if targets.is_empty() || paused_map().is_empty() {
        return 0;
    }
    let owned: Vec<PauseTarget> = targets.to_vec();
    run_limited("续播媒体", move || {
        with_com(|| {
            let apps: Vec<App> = owned.iter().map(App::of).collect();
            let ours: Vec<String> = {
                let mut map = paused_map();
                let hit: Vec<String> = map
                    .iter()
                    .filter(|(_, key)| apps.iter().any(|a| a.key().eq_ignore_ascii_case(key)))
                    .map(|(aumid, _)| aumid.clone())
                    .collect();
                for aumid in &hit {
                    map.remove(aumid);
                }
                hit
            };
            if ours.is_empty() {
                return 0;
            }
            match resume_matching(&ours) {
                Ok(resumed) => resumed,
                Err(e) => {
                    logging::debug(&format!(
                        "枚举媒体会话失败，本次不续播: {}",
                        crate::wide::win_err(&e)
                    ));
                    0
                }
            }
        })
    })
}

fn resume_matching(ours: &[String]) -> Result<usize> {
    let mut resumed = 0;
    for session in sessions_of(&manager()?)? {
        let Ok(aumid) = session.SourceAppUserModelId().map(|s| s.to_string()) else {
            continue;
        };
        if !ours.contains(&aumid) {
            continue;
        }
        if !matches!(status_of(&session), Ok(PlaybackStatus::Paused)) {
            continue;
        }
        if matches!(session.TryPlayAsync().and_then(|op| op.join()), Ok(true)) {
            logging::debug(&format!("已续播媒体会话 (aumid={aumid})"));
            resumed += 1;
        }
    }
    Ok(resumed)
}

/// 丢掉暂停记账。不打算续播时得清掉，免得下一轮隐藏把陈年记录也播出来。
pub fn forget_paused() {
    paused_map().clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(path: &str) -> App {
        App {
            path: path.into(),
            package: String::new(),
        }
    }

    #[test]
    fn aumid_matches_full_path_and_bare_exe_name() {
        let spotify = app("C:\\Spotify\\Spotify.exe");
        assert!(spotify.matches_plainly("C:\\Spotify\\Spotify.exe"));
        assert!(spotify.matches_plainly("Spotify.exe"));
        // 大小写不该影响判定：AUMID 与路径的大小写由各程序自己写，不保证一致。
        assert!(spotify.matches_plainly("spotify.exe"));
    }

    /// 浏览器报的是不带扩展名的短名，这是最常见的「暂停不了」的来源。
    #[test]
    fn aumid_matches_exe_stem_used_by_browsers() {
        assert!(
            app("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe")
                .matches_plainly("Chrome")
        );
        assert!(app("C:\\Edge\\msedge.exe").matches_plainly("MSEdge"));
    }

    #[test]
    fn aumid_does_not_match_a_different_program() {
        let foobar = app("C:\\Music\\foobar2000.exe");
        assert!(!foobar.matches_plainly("Spotify.exe"));
        assert!(!foobar.matches_plainly("Chrome"));
        assert!(!foobar.matches_plainly("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"));
    }

    #[test]
    fn packaged_app_matches_by_its_own_aumid() {
        let zune = App {
            path: "C:\\Program Files\\WindowsApps\\Zune\\Music.UI.exe".into(),
            package: "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic".into(),
        };
        assert!(zune.matches_plainly("microsoft.zunemusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"));
    }

    #[test]
    fn empty_sides_never_match() {
        assert!(!app("C:\\Spotify\\Spotify.exe").matches_plainly(""));
        assert!(!app("").matches_plainly("Spotify.exe"));
        assert!(!app("").matches_launch_target("C:\\Spotify\\Spotify.exe"));
        assert!(!app("C:\\Spotify\\Spotify.exe").matches_launch_target(""));
    }

    #[test]
    fn launch_target_matches_by_path_or_file_name() {
        let firefox = app("C:\\Program Files\\Mozilla Firefox\\firefox.exe");
        assert!(firefox.matches_launch_target("c:\\program files\\mozilla firefox\\FIREFOX.EXE"));
        assert!(firefox.matches_launch_target("D:\\link\\firefox.exe"));
        assert!(!firefox.matches_launch_target("C:\\Program Files\\Mozilla Firefox\\updater.exe"));
    }

    #[test]
    fn record_key_prefers_path_over_package() {
        assert_eq!(app("C:\\a.exe").key(), "C:\\a.exe");
        let packaged_only = App {
            path: String::new(),
            package: "Pkg!App".into(),
        };
        assert_eq!(packaged_only.key(), "Pkg!App");
    }

    #[test]
    fn pause_with_no_targets_does_not_touch_the_system() {
        assert_eq!(pause_sessions(&[]), PauseOutcome::default());
    }

    #[test]
    fn package_lookup_on_a_plain_desktop_process_is_empty() {
        assert!(package_aumid(std::process::id()).is_empty());
        assert!(package_aumid(0).is_empty());
    }
}
