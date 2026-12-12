//! 托盘图标专职线程：跨进程问任务栏可能要等，不能占着窗口消息循环。

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use zonedeck_common::log_warn;

use super::reconcile::Reconciler;
use super::{IconShell, Taskbar};

/// 每次有变动后的对齐时刻。首轮立即做；后几轮收尾：有的程序最小化时才挂出图标，
/// 资源管理器重启后各程序也是陆续重挂的。做完最后一轮线程即不再醒来。
const PASSES: [Duration; 4] = [
    Duration::ZERO,
    Duration::from_secs(1),
    Duration::from_secs(4),
    Duration::from_secs(10),
];
/// 退出前放出图标的尝试次数与间隔。
const QUIT_ATTEMPTS: u32 = 3;
const QUIT_RETRY: Duration = Duration::from_millis(200);

enum Task {
    /// 换一份该藏图标的程序名单（小写映像名）。
    Want(BTreeSet<String>),
    /// 名单没变，但任务栏变了，重新对齐。
    Recheck,
    Quit,
}

/// 线程句柄；`shutdown` 放出全部图标后结束。
pub struct AppIconWorker {
    tx: Sender<Task>,
    handle: Option<JoinHandle<()>>,
}

impl AppIconWorker {
    /// 启动线程；`path` 为记录文件，其中上次异常退出留下的记录会被接管。
    /// 线程创建失败时记日志并返回 `None`，其余功能不受影响。
    pub fn spawn(path: PathBuf) -> Option<Self> {
        let (tx, rx) = channel();
        let handle = std::thread::Builder::new()
            .name("zonedeck-app-icons".into())
            .spawn(move || {
                run(
                    &rx,
                    Reconciler::new(Taskbar, path, crate::clock::boot_time_ms()),
                )
            });
        match handle {
            Ok(handle) => Some(Self {
                tx,
                handle: Some(handle),
            }),
            Err(e) => {
                log_warn!("创建托盘图标线程失败，本次未隐藏其他程序的托盘图标: {e}");
                None
            }
        }
    }

    /// 设定该藏图标的程序，连续多次以最后一次为准。
    pub fn want(&self, exes: BTreeSet<String>) {
        let _ = self.tx.send(Task::Want(exes));
    }

    /// 任务栏重建后重新对齐。
    pub fn recheck(&self) {
        let _ = self.tx.send(Task::Recheck);
    }

    /// 放出全部图标并结束线程；超时放弃等待，没放成的留在记录里，下次启动再放。
    pub fn shutdown(mut self, timeout: Duration) {
        let _ = self.tx.send(Task::Quit);
        let Some(handle) = self.handle.take() else {
            return;
        };
        let deadline = Instant::now() + timeout;
        while !handle.is_finished() {
            if Instant::now() >= deadline {
                log_warn!(
                    "托盘图标线程未在 {timeout:?} 内结束，放弃等待；未放出的图标下次启动时恢复"
                );
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = handle.join();
    }
}

fn run<S: IconShell>(rx: &Receiver<Task>, mut reconciler: Reconciler<S>) {
    let mut wanted = BTreeSet::new();
    let mut since = Instant::now();
    // 下一轮在 PASSES 里的序号；等于长度即无事可做，一直阻塞到有新任务。
    let mut next = PASSES.len();
    loop {
        let first = match PASSES.get(next) {
            Some(delay) => {
                let wait = (since + *delay).saturating_duration_since(Instant::now());
                match rx.recv_timeout(wait) {
                    Ok(task) => Some(task),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => Some(Task::Quit),
                }
            }
            None => Some(rx.recv().unwrap_or(Task::Quit)),
        };
        if let Some(first) = first {
            // 一次操作会连着来几份名单，只认最后一份。
            for task in std::iter::once(first).chain(rx.try_iter()) {
                match task {
                    Task::Want(exes) => wanted = exes,
                    Task::Recheck => {}
                    Task::Quit => return release_all(&mut reconciler),
                }
            }
            since = Instant::now();
            next = 0;
            continue;
        }
        let pending = reconciler.align(&wanted);
        next += 1;
        // 名单空了且都放出来了，后几轮没有意义。
        if wanted.is_empty() && !pending {
            next = PASSES.len();
        }
    }
}

fn release_all<S: IconShell>(reconciler: &mut Reconciler<S>) {
    for attempt in 1..=QUIT_ATTEMPTS {
        if !reconciler.align(&BTreeSet::new()) {
            return;
        }
        if attempt < QUIT_ATTEMPTS {
            std::thread::sleep(QUIT_RETRY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AppIcon, IconId};
    use super::*;
    use std::sync::{Arc, Mutex};

    /// 假任务栏：只有一个图标，记下它此刻是否隐藏与每次修改。
    #[derive(Clone, Default)]
    struct OneIcon(Arc<Mutex<(bool, Vec<bool>)>>);

    impl IconShell for OneIcon {
        fn visible_icons(&self, exes: &BTreeSet<String>) -> Vec<AppIcon> {
            if self.0.lock().unwrap().0 || !exes.contains("a.exe") {
                return Vec::new();
            }
            vec![AppIcon {
                id: IconId::Window { hwnd: 1, uid: 1 },
                exe: "a.exe".into(),
                pid: 1,
            }]
        }
        fn set_hidden(&self, _: &IconId, hidden: bool) -> bool {
            let mut state = self.0.lock().unwrap();
            state.0 = hidden;
            state.1.push(hidden);
            true
        }
        fn owner_alive(&self, _: &AppIcon) -> bool {
            true
        }
    }

    #[test]
    fn quitting_releases_what_is_still_hidden() {
        let dir = tempfile::tempdir().unwrap();
        let bar = OneIcon::default();
        let (tx, rx) = channel();
        let shell = bar.clone();
        let path = dir.path().join("icons.json");
        let thread = std::thread::spawn(move || run(&rx, Reconciler::new(shell, path, 0)));

        tx.send(Task::Want(BTreeSet::from(["a.exe".to_string()])))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !bar.0.lock().unwrap().0 {
            assert!(Instant::now() < deadline, "图标应已隐藏");
            std::thread::sleep(Duration::from_millis(10));
        }
        tx.send(Task::Quit).unwrap();
        thread.join().unwrap();
        assert_eq!(bar.0.lock().unwrap().1, [true, false]);
    }
}
