//! 端到端测试共用：不碰跑测试的人的桌面与声音。

use zonedeck_common::{Config, DeckScope, MouseSetting};

/// 不注册热键、不装鼠标钩子；隐藏时不捎带前台窗口与配置窗口，不静音、不冻结、不降效率模式。
/// 工作区级字段须写进全局配置，归一之后才留得住。
pub fn quiet_config() -> Config {
    let mut config = Config::default();
    config.hotkey.hide_hotkey.clear();
    config.hotkey.close_hotkey.clear();
    config.setting.hide_current = false;
    config.setting.hide_config_after_hide = false;
    config.setting.mute_after_hide = false;
    config.setting.freeze_after_hide = false;
    config.setting.efficiency_after_hide = false;
    config.setting.mouse = MouseSetting::all_off();
    config.global_scope = DeckScope::capture(&config.setting);
    config
}
