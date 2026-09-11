//! 隐藏 / 恢复的副作用端口：静音、冻结、暂停媒体、效率模式。
//!
//! 逻辑层只按此约定下达指令，具体怎么做由平台层决定；
//! 测试用假实现即可断言「下达了什么」，无需真的动进程。

/// 一个要暂停媒体播放的目标。`path` 查不到时为空，那时只能按 PID 判断出声。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PauseTarget {
    pub pid: u32,
    pub path: String,
}

/// 隐藏 / 恢复的副作用（静音、冻结、暂停媒体）。
/// 实现可以是异步的，调用方只能依赖调用顺序与执行顺序一致（FIFO）。
pub trait Effects {
    /// 静音进程及同映像的会话；`path` 为目标的映像路径。
    fn mute(&self, pid: u32, path: &str);
    /// 取消静音。`path` 是静音时记下的映像路径，目标进程已退出时靠它找回残留会话。
    fn unmute(&self, pid: u32, path: &str);
    /// 冻结整批进程前静置一次，见 [`FREEZE_SETTLE_DELAY`]。
    fn settle_before_freeze(&self);
    fn suspend(&self, pid: u32, enhanced: bool);
    fn resume(&self, pid: u32, enhanced: bool);
    /// 清空进程工作集，压低其内存占用；只对已挂起的进程有意义，须排在
    /// [`Effects::suspend`] 之后。
    fn trim_working_set(&self, pid: u32);
    /// 把进程降到效率模式（EcoQoS + 低优先级），进程继续运行但只吃能效核心。
    fn set_efficiency(&self, pid: u32);
    /// 撤销效率模式。无状态，重复调用无副作用。
    fn clear_efficiency(&self, pid: u32);
    /// 暂停目标的媒体播放。优先逐个会话精确暂停，够不着的才回退全局媒体键，
    /// 且仅在目标确实在出声时才发。
    fn pause_media(&self, targets: &[PauseTarget]);
    /// 续播隐藏时暂停过的媒体。只在隐藏那一刻就定下要续播时才调用，
    /// 且只动本程序暂停过、如今仍是暂停态的会话。
    fn resume_media(&self, targets: &[PauseTarget]);
    /// 丢掉暂停记账。这一轮不打算续播时调用，免得记录留到下一轮。
    fn forget_paused_media(&self) {}
    /// 把攒下的能效统计落盘。由 [`crate::effects_worker::EffectsWorker`] 在队列排空后
    /// 调用：一次隐藏会连着上报十几个进程，合并成一次写盘。不记账的实现无事可做。
    fn flush_stats(&self) {}
}
