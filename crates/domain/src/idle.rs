//! 空闲自动隐藏的判定规则。读取实际空闲时长见平台层。

/// 空闲是否已到自动隐藏的点。`has_records` 传「控制器里还留着隐藏记录吗」，
/// 而不是「是否处于隐藏状态」。
pub fn should_auto_hide(idle_ms: u32, threshold_minutes: u32, has_records: bool) -> bool {
    !has_records
        && threshold_minutes > 0
        && u64::from(idle_ms) >= u64::from(threshold_minutes) * 60_000
}

/// 窗口组空闲隐藏这一轮的判定结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupIdleStep {
    /// 此刻该藏起这个窗口组。
    pub hide: bool,
    /// 这一段空闲里是否已经处理过它（藏过，或它本就藏着）。
    pub fired: bool,
}

/// 窗口组的空闲隐藏：空闲到阈值且它显示着时藏一次；同一段空闲里只处理一次，
/// 期间被叫出来的不再立刻藏回去。空闲回落到阈值以下（有了操作）才重新武装。
/// `fired` 传上一轮的结果，`hidden` 传它此刻是否隐藏着。
pub fn group_idle_step(
    fired: bool,
    idle_ms: u32,
    threshold_minutes: u32,
    hidden: bool,
) -> GroupIdleStep {
    let reached =
        threshold_minutes > 0 && u64::from(idle_ms) >= u64::from(threshold_minutes) * 60_000;
    if !reached {
        return GroupIdleStep {
            hide: false,
            fired: false,
        };
    }
    GroupIdleStep {
        hide: !fired && !hidden,
        fired: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_hides_once_per_idle_stretch() {
        let min = 60_000;
        let step = group_idle_step(false, 4 * min, 5, false);
        assert_eq!(
            step,
            GroupIdleStep {
                hide: false,
                fired: false
            }
        );
        let step = group_idle_step(step.fired, 5 * min, 5, false);
        assert!(step.hide && step.fired, "到点藏起");
        // 同一段空闲里它被叫出来了：不再藏回去。
        let step = group_idle_step(step.fired, 6 * min, 5, false);
        assert!(!step.hide && step.fired);
        // 有了操作，空闲回落：重新武装。
        let step = group_idle_step(step.fired, 1_000, 5, false);
        assert!(!step.hide && !step.fired);
        let step = group_idle_step(step.fired, 5 * min, 5, false);
        assert!(step.hide, "下一段空闲照常藏");
    }

    #[test]
    fn an_already_hidden_group_is_left_alone_for_the_whole_stretch() {
        let step = group_idle_step(false, 10 * 60_000, 5, true);
        assert!(!step.hide && step.fired);
        let step = group_idle_step(step.fired, 11 * 60_000, 5, false);
        assert!(!step.hide, "这一段空闲里已经算处理过了");
    }

    #[test]
    fn a_zero_threshold_never_hides_a_group() {
        assert!(!group_idle_step(false, u32::MAX, 0, false).hide);
    }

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
