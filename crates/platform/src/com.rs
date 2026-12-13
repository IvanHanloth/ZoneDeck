//! COM 单元的初始化与配对释放。
//!
//! 进程里最后一个 COM 使用者反初始化时，系统会立刻卸载所有经 COM 加载的 DLL，
//! 不管有没有线程还在执行它们的代码。这个「最后一个」未必是我们写的：销毁窗口时
//! 输入法框架也会在内部反初始化一次。所以凡是会间接走到 COM 组件的调用
//! （包括 `SHGetFileInfoW` 这类看似普通的 shell API），都要经本模块执行，
//! 不能指望别的线程恰好撑着。
//!
//! 首次使用时还会给进程留一份常驻引用，让「最后一个」不再出现。只按线程配对的话，
//! 每次用完都会把 DLL 卸掉再重载；图标缓存每次重载都要抢全机共享的锁，
//! 实测多个进程同时这样做会互相死锁。

use std::marker::PhantomData;
use std::sync::Once;

use windows::Win32::System::Com::{
    COINIT, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoIncrementMTAUsage, CoInitializeEx,
    CoUninitialize,
};

/// 在单线程单元里跑一段，供 shell API 使用：图标、外壳扩展大多只支持这种单元。
pub fn with_sta<T>(f: impl FnOnce() -> T) -> T {
    let _com = ComGuard::new(COINIT_APARTMENTTHREADED);
    f()
}

/// 在多线程单元里跑一段。
pub fn with_mta<T>(f: impl FnOnce() -> T) -> T {
    let _com = ComGuard::new(COINIT_MULTITHREADED);
    f()
}

/// 给进程留一份 COM 引用，随进程结束，有意不归还。
fn keep_com_loaded() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // 失败时退回按线程配对，仍然不会在调用途中被卸载。
        let _ = unsafe { CoIncrementMTAUsage() };
    });
}

/// 析构时归还本线程的这一份初始化。
struct ComGuard {
    /// 线程已按另一种单元初始化过时本次初始化失败，此时 COM 照样可用，但不能多归还一次。
    owned: bool,
    /// 初始化按线程计数，不得挪到别的线程析构。
    _thread_bound: PhantomData<*const ()>,
}

impl ComGuard {
    fn new(model: COINIT) -> Self {
        keep_com_loaded();
        Self {
            owned: unsafe { CoInitializeEx(None, model) }.is_ok(),
            _thread_bound: PhantomData,
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.owned {
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{
        APTTYPE, APTTYPE_MAINSTA, APTTYPE_MTA, APTTYPE_STA, APTTYPEQUALIFIER,
        APTTYPEQUALIFIER_IMPLICIT_MTA, CoGetApartmentType,
    };

    /// 当前线程是否处于单线程单元。没初始化过的线程不算。
    fn in_sta() -> bool {
        let mut kind = APTTYPE::default();
        let mut qualifier = APTTYPEQUALIFIER::default();
        unsafe { CoGetApartmentType(&mut kind, &mut qualifier) }.is_ok()
            && (kind == APTTYPE_STA || kind == APTTYPE_MAINSTA)
    }

    #[test]
    fn sta_is_held_only_while_the_closure_runs() {
        assert!(!in_sta());
        assert!(with_sta(in_sta), "执行期间本线程应持有单元");
        assert!(!in_sta(), "结束后应归还");
    }

    /// 用完之后 COM 仍须留在进程里：没初始化过的线程此时应落在隐式的多线程单元，
    /// 而不是「未初始化」——后者意味着 DLL 已经可以被卸载。
    #[test]
    fn com_stays_loaded_after_the_last_user_leaves() {
        with_sta(|| ());
        std::thread::spawn(|| {
            let mut kind = APTTYPE::default();
            let mut qualifier = APTTYPEQUALIFIER::default();
            unsafe { CoGetApartmentType(&mut kind, &mut qualifier) }
                .expect("进程应仍持有一份 COM 引用");
            assert_eq!(kind, APTTYPE_MTA);
            assert_eq!(qualifier, APTTYPEQUALIFIER_IMPLICIT_MTA);
        })
        .join()
        .unwrap();
    }

    /// 线程已是另一种单元时不得多归还一次，否则会把外层的初始化提前释放掉。
    #[test]
    fn mismatched_nesting_leaves_the_outer_apartment_intact() {
        with_sta(|| {
            with_mta(|| ());
            assert!(in_sta(), "内层不该拆掉外层的单元");
            with_sta(|| ());
            assert!(in_sta(), "同种单元嵌套也应各还各的");
        });
        assert!(!in_sta());
    }
}
