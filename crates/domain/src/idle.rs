//! 空闲自动隐藏的判定规则。读取实际空闲时长见平台层。

/// 空闲是否已到自动隐藏的点。`has_records` 传「控制器里还留着隐藏记录吗」，
/// 而不是「是否处于隐藏状态」。
pub fn should_auto_hide(idle_ms: u32, threshold_minutes: u32, has_records: bool) -> bool {
    !has_records
        && threshold_minutes > 0
        && u64::from(idle_ms) >= u64::from(threshold_minutes) * 60_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_auto_hide_respects_threshold() {
        assert!(!should_auto_hide(4 * 60_000, 5, false), "未达阈值不应隐藏");
        assert!(should_auto_hide(5 * 60_000, 5, false), "达到阈值应隐藏");
        assert!(should_auto_hide(6 * 60_000, 5, false), "超过阈值应隐藏");
    }

    #[test]
    fn should_auto_hide_skips_when_records_already_exist() {
        assert!(
            !should_auto_hide(10 * 60_000, 5, true),
            "这一轮已经跑过，不应重复隐藏"
        );
    }

    #[test]
    fn should_auto_hide_zero_threshold_never_triggers() {
        assert!(!should_auto_hide(u32::MAX, 0, false));
    }
}
