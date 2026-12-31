use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, OpenMutexW,
    SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForSingleObject,
};
use windows::core::PCWSTR;

use crate::wide::to_wide_null;

pub struct SingleInstance {
    handle: Option<HANDLE>,
    already_running: bool,
}

impl SingleInstance {
    pub fn acquire(name: &str) -> Self {
        let wide = to_wide_null(name);
        unsafe {
            match CreateMutexW(None, false, PCWSTR(wide.as_ptr())) {
                Ok(handle) => {
                    let already_running = GetLastError() == ERROR_ALREADY_EXISTS;
                    SingleInstance {
                        handle: Some(handle),
                        already_running,
                    }
                }
                // 互斥体由管理员实例持有时，普通权限打不开它：那正说明已经有一个在跑。
                Err(e) => SingleInstance {
                    handle: None,
                    already_running: e.code() == ERROR_ACCESS_DENIED.to_hresult(),
                },
            }
        }
    }

    /// 是否有实例正握着这个互斥体。只看不占，不会挡住此刻正要启动的实例。
    pub fn is_held(name: &str) -> bool {
        let wide = to_wide_null(name);
        unsafe {
            match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(wide.as_ptr())) {
                Ok(handle) => {
                    let _ = CloseHandle(handle);
                    true
                }
                Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
            }
        }
    }

    /// 在超时时间内反复尝试获取单实例，等待上一个实例退出后接管。
    pub fn acquire_waiting(name: &str, timeout: std::time::Duration) -> Self {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let instance = Self::acquire(name);
            if !instance.already_running() || std::time::Instant::now() >= deadline {
                return instance;
            }
            drop(instance);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    pub fn already_running(&self) -> bool {
        self.already_running
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            unsafe {
                let _ = CloseHandle(handle);
            }
        }
    }
}

/// 「我已经起来了」的信号：发起方先建好再去拉起另一个进程，等对方报到。
/// 触发计划任务只返回「已受理」，进程究竟有没有起来得靠它确认。
pub struct ArrivalSignal(HANDLE);

impl ArrivalSignal {
    pub fn create(name: &str) -> Option<Self> {
        let wide = to_wide_null(name);
        unsafe { CreateEventW(None, true, false, PCWSTR(wide.as_ptr())) }
            .ok()
            .map(Self)
    }

    /// 等对方报到；超时返回 `false`。
    pub fn wait(&self, timeout: std::time::Duration) -> bool {
        unsafe { WaitForSingleObject(self.0, timeout.as_millis() as u32) == WAIT_OBJECT_0 }
    }

    /// 向正等着的发起方报到，返回是否有人在等。
    pub fn announce(name: &str) -> bool {
        let wide = to_wide_null(name);
        unsafe {
            let Ok(handle) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(wide.as_ptr())) else {
                return false;
            };
            let heard = SetEvent(handle).is_ok();
            let _ = CloseHandle(handle);
            heard
        }
    }
}

impl Drop for ArrivalSignal {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn is_held_follows_the_holder_without_taking_the_mutex() {
        let name = "ZoneDeck_UnitTest_IsHeld_51c2";
        assert!(!SingleInstance::is_held(name));
        // 看过一眼不得留下互斥体，否则随后启动的实例会误以为已有人在跑。
        let holder = SingleInstance::acquire(name);
        assert!(!holder.already_running());
        assert!(SingleInstance::is_held(name));
        drop(holder);
        assert!(!SingleInstance::is_held(name));
    }

    /// 管理员实例握着的互斥体，普通权限打不开。用空 DACL 的互斥体模拟。
    #[test]
    fn a_mutex_we_may_not_open_still_means_running() {
        use windows::Win32::Security::{
            ACL, ACL_REVISION, InitializeAcl, InitializeSecurityDescriptor, PSECURITY_DESCRIPTOR,
            SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR, SetSecurityDescriptorDacl,
        };
        let name = "ZoneDeck_UnitTest_Denied_7be1";
        let wide = to_wide_null(name);
        let mut acl = ACL::default();
        let mut descriptor = SECURITY_DESCRIPTOR::default();
        let sd = PSECURITY_DESCRIPTOR((&raw mut descriptor).cast());
        let holder = unsafe {
            InitializeAcl(&mut acl, size_of::<ACL>() as u32, ACL_REVISION).unwrap();
            InitializeSecurityDescriptor(sd, 1).unwrap();
            SetSecurityDescriptorDacl(sd, true, Some(&acl), false).unwrap();
            let attributes = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd.0,
                bInheritHandle: false.into(),
            };
            CreateMutexW(Some(&attributes), false, PCWSTR(wide.as_ptr())).unwrap()
        };
        assert!(SingleInstance::acquire(name).already_running());
        assert!(SingleInstance::is_held(name));
        assert!(
            SingleInstance::acquire_waiting(name, Duration::from_millis(150)).already_running()
        );
        unsafe {
            let _ = CloseHandle(holder);
        }
        assert!(!SingleInstance::acquire(name).already_running());
    }

    #[test]
    fn the_arrival_signal_tells_a_started_process_from_a_silent_one() {
        let name = "ZoneDeck_UnitTest_Arrival_02fd";
        // 没人在等时报到不留痕迹。
        assert!(!ArrivalSignal::announce(name));
        let signal = ArrivalSignal::create(name).unwrap();
        assert!(!signal.wait(Duration::from_millis(30)), "没人报到");
        assert!(ArrivalSignal::announce(name));
        assert!(signal.wait(Duration::from_secs(1)));
    }

    #[test]
    fn second_acquire_detects_running_instance() {
        let name = "ZoneDeck_UnitTest_SingleInstance_9f3a";
        let first = SingleInstance::acquire(name);
        assert!(!first.already_running(), "首个实例不应报告已在运行");

        let second = SingleInstance::acquire(name);
        assert!(second.already_running(), "第二个实例应检测到已在运行");

        drop(first);
        drop(second);

        let third = SingleInstance::acquire(name);
        assert!(
            !third.already_running(),
            "前两个实例释放后，新实例不应报告已在运行"
        );
    }
}
