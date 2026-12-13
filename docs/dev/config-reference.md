---
title: 配置文件字段
---

# 配置文件字段参考

ZoneDeck 的配置保存在 `config.json` 中，便携版存在程序目录，安装版存在 `%APPDATA%\ZoneDeck`，详见[数据目录](/dev/architecture#数据目录)。位置变动时旧配置会自动迁移过去。旧版配置可直接读入，迁移规则见[兼容与迁移](#兼容与迁移)。首次运行若不存在则使用默认值。字段定义见 `crates/common/src/config/` 与 `crates/common/src/model.rs`。

::: tip 一般无需手改
配置由配置界面自动读写并保存，通常无需手动编辑。本页面向需要理解字段含义的开发者。
:::

## 顶层结构

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `version` | string | 配置 schema 版本，结构变动时才动；当前为 `v3.3.2.0` |
| `app_version` | string | 上次运行过的**程序**版本；与当前程序版本不符即「更新后首次启动」，核心据此自动弹出配置界面。缺省置空 |
| `hotkey` | object | 键盘热键，全部为全局配置，见下 |
| `setting` | object | 主要设置，见下；其中 22 个字段是启用工作区的生效值 |
| `notifications` | object | 通知开关，见下 |
| `verhub` | object | 更新 / 公告相关，见下 |
| `decks` | object[] | 工作区列表，至少有一个，见[工作区](#工作区) |
| `sets` | object[] | 窗口组列表，结构同 `decks[]`，各自独立显示 / 隐藏；手势见[窗口组的手势](#窗口组的手势) |
| `active_deck` | string | 当前启用的工作区 id |
| `global_scope` | object | 全局配置：可单独设置的 22 个字段的默认值 |
| `window_rules` | object[] | 窗口规则（细粒度）；启用工作区规则的镜像，手改无效 |
| `process_rules` | object[] | 进程规则（粗粒度）；同上 |
| `whitelist` | object[] | 白名单：逐进程声明忽略隐藏 / 冻结 / 静音 |
| `onboarding` | object | 新手引导待办，见下 |
| `history` | number[] | 已废弃：读入后清空，不再写出 |
| `frozen_pids` | number[] | 已废弃：同上 |
| `hide_binding` | object[] | *V2 版*扁平绑定，仅用于迁移，迁移后清空、不再写回 |

## 工作区

配置分三层存放，分别对应界面上的「全局配置」、各工作区的「单独设置」和实际生效的值：

| 层 | 字段 | 说明 |
| --- | --- | --- |
| 全局配置 | `global_scope` | 可单独设置的 22 个字段的默认值 |
| 单独设置 | `decks[].overrides` | 某个工作区对全局配置的覆盖，只写出单独设置的项 |
| 生效值 | 顶层 `setting` 中的这 22 个字段；顶层 `window_rules` / `process_rules` | 全局配置叠上启用工作区的单独设置，规则取自启用工作区；核心运行时只读这一层 |

::: warning 顶层的生效值手改无效
每次读入配置都会按 `global_scope` 与启用工作区的 `overrides` 重算顶层的这 22 个字段，并用启用工作区的规则覆盖顶层规则。要手改，请改 `global_scope`、`decks[].overrides` 或 `decks[].window_rules` / `process_rules`。
:::

热键（`hotkey`）与 `setting` 的其余字段是全局的，直接读写顶层，对所有工作区生效。用户视角的说明见[工作区](/guide/workspaces)，核心如何切换见[系统架构](/dev/architecture#工作区与配置分层)。

### `decks[]`

| 字段 | 类型 | 默认 | 说明 |
| --- | --- | --- | --- |
| `id` | string | | 稳定标识，供 `active_deck` 引用；为空或重复时，读入会补发 `deck-{n}` 形式的 id |
| `name` | string | `""` | 显示名；为空时界面与核心按当前语言生成默认名称 |
| `hotkey` | string | `""` | 直达热键，按下即切换到该工作区；所有工作区的直达热键同时注册。空串为未设置 |
| `window_rules` | object[] | `[]` | 该工作区的窗口规则，字段见[窗口规则](#window-rules-窗口规则) |
| `process_rules` | object[] | `[]` | 该工作区的进程规则，字段见[进程规则](#process-rules-进程规则) |
| `overrides` | object | `{}` | 单独设置的项，见下 |
| `order` | number | `0` | 列表顺序，小的在前；读入时按它排序并重排为 0、1、2… |

`active_deck` 指向不存在的工作区时，读入会改为第一个工作区；没有 `decks` 的旧配置见[兼容与迁移](#兼容与迁移)。

### `decks[].overrides`

稀疏存放：只写出单独设置的项，键缺失或为 `null` 即跟随全局配置，全局配置改了它也跟着变。可用的键就是下面 22 个字段，取值与 `setting` 中的同名字段相同。新值恰好等于全局配置时仍记为单独设置；要让某项重新跟随全局，删掉这个键即可。

### 可单独设置的字段

共 22 个，全部取自 `setting`，与 `crates/common/src/config/deck.rs` 的 `deck_scope!` 及 `apps/config/ui/src/lib/domain/deckScopeFields.json` 一致：

| 界面页面 | 字段 |
| --- | --- |
| 隐藏设置 | `mute_after_hide`、`send_before_hide`、`resume_media_after_show`、`minimize_before_hide`、`hide_current`、`hide_icon_after_hide`、`hide_config_after_hide`、`hide_app_tray_icons` |
| 能效控制 | `freeze_after_hide`、`enhanced_freeze`、`power_scope`、`efficiency_after_hide`、`efficiency_scope`、`trim_memory_after_freeze` |
| 鼠标与空闲 | `mouse_enabled`、`mouse`、`corners_enabled`、`top_left_hide`、`top_right_hide`、`bottom_left_hide`、`bottom_right_hide`、`auto_hide_enabled`、`auto_hide_time` |

鼠标按键（`mouse`）与四角（四个 `*_hide`）的绑定随工作区变化；`mouse_enabled`、`corners_enabled` 是整个通道的开关，关掉时绑定当作没配。连击判定窗口（`multi_click_ms`）、按键恢复（`allow_click_restore`）、仅快速移动（`corner_fast_only`）与角落恢复（`allow_move_restore`）是全局的，所有工作区与窗口组共用。

### 窗口组的手势

窗口组（`sets[]`）与工作区结构相同，也有 `overrides`，但 `hide_current`、`hide_icon_after_hide`、`hide_config_after_hide` 对它没有意义，读入时丢弃；手势**不跟随全局配置**：读入时每个窗口组的 `mouse_enabled`、`mouse`、`corners_enabled`、四个 `*_hide`、`auto_hide_enabled`、`auto_hide_time` 一律写成显式值，缺的按「关」补上（`auto_hide_time` 取 `global_scope` 的值）。新建的窗口组因此没有任何手势。

- 窗口组的鼠标按键与四角只切换它自己，效果同它的直达热键：显示着就藏起来；隐藏着时，按键恢复 / 角落恢复开着才放出来。
- 窗口组的空闲自动隐藏只藏它自己，按它自己的空闲时长；同一段空闲里只藏一次，期间被叫出来的不会立刻又被藏回去。
- 同一个手势绑给了多个目标（启用工作区与窗口组，或几个窗口组）时全部触发，各自切换自己。
- 同一颗键在不同目标上绑了不同的连击次数、且修饰键也对得上时（如一处双击、一处三击），较短的那个要等连击判定窗口过去、确认没有下一下才触发；下一下来了它就作废。

## `hotkey`

键盘热键全部为全局配置，不随工作区切换；各工作区的直达热键在 [`decks[].hotkey`](#decks)。每个热键由三个字段组成：组合本身、是否改用低级键盘钩子、是否不传递。

| 组合 | 低级键盘钩子 | 不传递 | 默认组合 | 功能（「热键」页的分组） |
| --- | --- | --- | --- | --- |
| `hide_hotkey` | `hide_hook` | `hide_intercept` | `"Ctrl+Q"` | 隐藏 / 显示当前工作区（隐藏与显示） |
| `hide_only_hotkey` | `hide_only_hook` | `hide_only_intercept` | `""` | [仅隐藏当前工作区](/guide/hotkeys#单向热键与隐藏前台窗口)（隐藏与显示） |
| `show_only_hotkey` | `show_only_hook` | `show_only_intercept` | `""` | [仅显示当前工作区](/guide/hotkeys#单向热键与隐藏前台窗口)（隐藏与显示） |
| `hide_foreground_hotkey` | `hide_foreground_hook` | `hide_foreground_intercept` | `""` | [隐藏前台窗口](/guide/hotkeys#单向热键与隐藏前台窗口)（隐藏与显示） |
| `deck_cycle_hotkey` | `deck_cycle_hook` | `deck_cycle_intercept` | `""` | 循环切换工作区（工作区） |
| `capture_windows_hotkey` | `capture_windows_hook` | `capture_windows_intercept` | `""` | 收录当前窗口（工作区） |
| `capture_deck_hotkey` | `capture_deck_hook` | `capture_deck_intercept` | `""` | 从当前窗口新建工作区（工作区） |
| `close_hotkey` | `close_hook` | `close_intercept` | `"Win+Esc"` | 关闭核心（程序） |

- 组合为空串表示未设置，核心不注册它。
- `*_hook`、`*_intercept` 默认均为 `false`。[不传递](/guide/hotkeys#低级键盘钩子与不传递)只有键盘钩子做得到，因此 `*_intercept` 为真时，读入会把同一行的 `*_hook` 也置真。
- 录制时，配置界面会检查组合是否与其他 ZoneDeck 热键（含各工作区的直达热键）重复，重复时不能保存。手改配置造成重复时，核心只注册其中一条，并记警告日志、弹通知说明与哪一条重复。

热键字符串支持 [更丰富的组合](/guide/hotkeys#更丰富的组合)：多个主键用 `+` 相连（最多四个，如 `"Q+W"`），只有修饰键则是纯修饰键热键（如 `"Ctrl+Shift"`）。这两类只有键盘钩子承载得了，配置里对应的 `*_hook` 未开时核心也会自动走钩子。符号键存按键位置名（`OEM_1`、`OEM_PLUS` 等），不随键盘类型变化。

## `setting`

标 ✓ 的 22 个字段可按工作区单独设置：顶层的这些值是启用工作区的生效值，手改无效，见[工作区](#工作区)。其余字段是全局配置，直接读写顶层。

| 字段 | 类型 | 默认 | 随工作区 | 对应功能 |
| --- | --- | --- | :---: | --- |
| `mute_after_hide` | bool | `true` | ✓ | [隐藏后静音](/guide/hiding#隐藏窗口后静音) |
| `send_before_hide` | bool | `false` | ✓ | [同时暂停播放](/guide/hiding#同时暂停播放)：隐藏同时尝试暂停正在播放的媒体 |
| `resume_media_after_show` | bool | `false` | ✓ | [恢复时继续播放](/guide/hiding#恢复时继续播放)：依附于 `send_before_hide`，是否续播在隐藏那一刻定下 |
| `minimize_before_hide` | bool | `false` | ✓ | [隐藏前先最小化窗口](/guide/hiding#隐藏前先最小化窗口) |
| `hide_current` | bool | `true` | ✓ | [同时隐藏当前活动窗口](/guide/hiding#同时隐藏当前活动窗口)；切换工作区时不生效 |
| `hide_icon_after_hide` | bool | `false` | ✓ | [同时隐藏托盘图标](/guide/options#同时隐藏托盘图标)：取启用工作区的生效值；窗口组没有这一项 |
| `hide_config_after_hide` | bool | `false`（文件里没有这个键时为 `true`） | ✓ | [同时隐藏配置窗口](/guide/options#同时隐藏配置窗口)：只对触发那一刻可见的配置窗口生效；切换工作区时不生效；窗口组没有这一项 |
| `hide_app_tray_icons` | bool | `false` | ✓ | [同时隐藏程序的托盘图标](/guide/hiding#同时隐藏程序的托盘图标)：程序的窗口全部隐藏时藏起它的图标；窗口组同样适用 |
| `tray_enabled` | bool | `true` | | [显示托盘图标](/guide/notifications#显示托盘图标)；为假时图标一直不显示，气泡与角标一并失效 |
| `tray_clicks` | object | 见下 | | [托盘图标点击行为](/guide/notifications#托盘图标点击行为) |
| `tray_badges` | object | 见下 | | [图标状态提示](/guide/notifications#图标状态提示) |
| `tray_show_tooltip` | bool | `true` | | [显示图标悬浮名称](/guide/notifications#显示图标悬浮名称) |
| `freeze_after_hide` | bool | `false` | ✓ | [进程冻结总开关](/guide/freeze#隐藏窗口时冻结进程) |
| `enhanced_freeze` | bool | `false` | ✓ | [增强冻结](/guide/freeze#使用增强冻结) |
| `power_scope` | string | `"self"` | ✓ | [冻结及内存控制范围](/guide/freeze#作用范围)：`self`（仅目标进程）｜`tree`（及所有子进程）｜`image`（同映像名的所有实例）；决定冻结与降低内存占用的覆盖面，未知取值归一为 `self` |
| `efficiency_after_hide` | bool | `false` | ✓ | [效率模式](/guide/freeze#效率模式)：隐藏后把进程降为 EcoQoS + 低优先级，与冻结相互独立 |
| `efficiency_scope` | string | `"self"` | ✓ | [效率模式范围](/guide/freeze#作用范围)，取值同 `power_scope`，与冻结的范围互不影响 |
| `trim_memory_after_freeze` | bool | `false` | ✓ | [降低内存占用](/guide/freeze#降低内存占用)（仅对被冻结的进程生效） |
| `show_float_window` | bool | `false` | | 悬浮窗（开发中） |
| `mouse` | object | 见下 | ✓ | [鼠标按键隐藏](/guide/hotkeys#鼠标按键隐藏)的绑定：哪几颗键、连击几次、修饰键 |
| `mouse_enabled` | bool | `true` | ✓ | 本工作区是否启用鼠标按键触发 |
| `multi_click_ms` | number | `350` | | 连击判定窗口（毫秒，150–1000），所有按键共用 |
| `allow_click_restore` | bool | `true` | | 按键恢复：隐藏着时再按一次同样的键放出来 |
| `auto_hide_enabled` | bool | `false` | ✓ | [空闲自动隐藏](/guide/hotkeys#空闲自动隐藏) |
| `auto_hide_time` | number | `5` | ✓ | 空闲时长（分钟，1–120） |
| `corners_enabled` | bool | `true` | ✓ | 本工作区是否启用屏幕四角触发 |
| `top_left_hide` / `top_right_hide` / `bottom_left_hide` / `bottom_right_hide` | bool | `false` | ✓ | [四角隐藏](/guide/hotkeys#移动到屏幕四角隐藏)开哪几个角 |
| `corner_fast_only` | bool | `true` | | 仅快速移动触发 |
| `allow_move_restore` | bool | `false` | | 角落恢复 |
| `distinguish_modifier_sides` | bool | `false` | | [区分左右修饰键](/guide/hotkeys#区分左右修饰键)。开启时组合里的 `LCtrl`、`RCtrl`、`LAlt`、`RAlt`、`LShift`、`RShift`、`LWin`、`RWin` 只认那一侧；关闭时按不分左右处理 |
| `log_retention_days` | number | `7` | | [日志保留天数](/guide/options#日志保留天数)（0 = 关闭） |
| `log_level` | string | `"warn"` | | [日志输出等级](/guide/options#日志输出等级)：`debug`｜`info`｜`warn`｜`error` |
| `autostart_admin` | bool | `false` | | [以管理员身份自启](/guide/autostart)（仅计划任务方式生效） |
| `always_admin` | bool | `false` | | [始终以管理员身份运行](/guide/options#始终以管理员身份运行)（需先授权注册提权任务） |
| `language` | string | `"auto"` | | [界面语言](/guide/options#界面语言)：`auto`｜`zh-CN`｜`en`｜`zh-TW` |

::: details 旧版扁平鼠标开关（已废弃）
`middle_button_hide` / `side_button1_hide` / `side_button2_hide` 仅用于反序列化迁移，迁移后清零、不再写回文件。请使用 `mouse` 结构。
:::

::: details 旧版「冻结完整进程」开关（已废弃）
`freeze_whole_tree` 仅用于反序列化迁移：读取时若配置里没有 `power_scope`，`true` 迁移为 `power_scope: "tree"`、`false` 迁移为 `"self"`，随后清零、不再写回文件。已显式配过 `power_scope` 的文件不受它影响。
:::

::: details 旧版「单击托盘切换隐藏」开关（已废弃）
`click_to_hide` 仅用于反序列化迁移：读取时若配置里没有 `tray_clicks`，`true` 迁移为 `tray_clicks.left: "toggle"`、`false` 迁移为 `"none"`，随后清零、不再写回文件。老配置压根没有这个键时按 `true` 处理（旧版默认开启）。已显式配过 `tray_clicks` 的文件不受它影响。
:::

### `setting.tray_clicks`

[托盘图标点击行为](/guide/notifications#托盘图标点击行为)：三种点击各绑一个动作，取值为 `none`（无操作）｜`toggle`（隐藏 / 显示当前工作区）｜`menu`（显示托盘菜单）｜`settings`（打开配置界面），未知取值归一为 `none`。

| 字段 | 默认 | 说明 |
| --- | --- | --- |
| `left` | `"toggle"` | 左键单击 |
| `double` | `"settings"` | 左键双击。非 `none` 时单击须等过系统双击判定时间才执行 |
| `right` | `"menu"` | 右键单击 |

### `setting.mouse`

每颗按键为一个 `MouseButton`：`{ enabled: bool, clicks: 1..=3, modifiers: string }`。

| 字段 | 默认 | 说明 |
| --- | --- | --- |
| `left` / `middle` / `right` / `side1` / `side2` | 见下 | 五颗按键各自的触发条件 |

连击判定窗口与按键恢复在 `setting` 顶层（`multi_click_ms`、`allow_click_restore`），不在 `mouse` 里；早先写在 `mouse` 里的值读入时提到顶层。

::: info 全新安装默认
全新安装默认开启**中键双击**（`middle.enabled = true`，`clicks = 2`），其余四颗关闭。配置文件缺 `mouse` 一节的老配置读进来则**全关**。
:::

### `setting.tray_badges`

[图标状态提示](/guide/notifications#图标状态提示)：四种颜色的圆点角标各自绑定一个状态源，多个状态同时活跃时按**红 > 绿 > 黄 > 蓝**的优先级只显示一个圆点。

| 字段 | 默认 | 默认含义 |
| --- | --- | --- |
| `red` | `"hidden"` | 存在隐藏中的窗口 |
| `green` | `"auto_hide"` | 启用了自动隐藏 |
| `yellow` | `"hide_current"` | 启用了同时隐藏当前窗口 |
| `blue` | `"freeze"` | 启用了进程冻结 |

每项取值：`hidden`（存在隐藏中的窗口）｜`auto_hide`（启用了自动隐藏）｜`hide_current`（启用了同时隐藏当前窗口）｜`freeze`（启用了进程冻结）｜`elevated`（以管理员身份运行）｜`monitor_paused`（热键监控已暂停）｜`""`（置空 = 不显示该颜色）；未知取值读取时归一为置空。

## `notifications`

| 字段 | 默认 | 说明 |
| --- | --- | --- |
| `on_start` | `true` | 核心启动通知 |
| `on_quit` | `true` | 核心退出通知 |
| `on_autostart` | `true` | 开机自启状态变更通知 |
| `on_hide` | `false` | 每次隐藏通知 |
| `on_show` | `false` | 每次显示通知 |
| `on_deck_switch` | `false` | 用热键或托盘菜单切换工作区时通知；旧配置缺这个键时取 `on_show` 的值 |
| `deck_switch_osd` | `false` | 切换工作区时在鼠标所在屏幕中央短暂显示工作区名称；不是系统通知，不抢焦点、不进通知中心。旧配置缺这个键时同样关闭 |
| `on_recovery_mismatch` | `true` | 上次异常退出后接管隐藏记录时，有记录与当初对不上就通知 |

## `verhub`

| 字段 | 默认 | 说明 |
| --- | --- | --- |
| `include_preview` | `false` | 更新检查是否纳入预览版 |
| `seen_announcement_id` | `""` | 已读的最新公告 id |
| `analytics` | `null` | 匿名使用统计的授权：`null` 表示还没问过用户，首次启动时弹窗征求同意；`true` 同意，`false` 拒绝 |
| `analytics_consent_sent` | `false` | 「同意参与」是否已上报过。同一台设备只报一次，反复开关不再重复 |
| `privacy_version` | `0` | 用户看过的隐私声明版本。比程序内置的旧时，打开配置程序会提示一次声明已更新 |

## `onboarding`

配置界面启动时据此决定要不要打开新手引导。走完或跳过引导后写成 `{"pending": "", "version": 1}`；在「关于与反馈」里可以重新打开。

| 字段 | 默认 | 说明 |
| --- | --- | --- |
| `pending` | `"fresh"` | 待走的引导：`"fresh"` 全新安装的完整流程，`"upgrade"` 从 v3.2.0 升级（迁移出了旧绑定的窗口组），`""` 无需引导。其余取值读入时归为 `""` |
| `version` | `0` | 最近一次走完或跳过的引导版本，`0` 表示从未走过 |

文件里**没有** `onboarding` 键时按已走完处理（`pending` 为 `""`），v3.2 之后的老配置不会被打扰；没有 `decks` 的文件（全新或 v3.2.0）则按上面的规则重新判定。

## `window_rules`（窗口规则）

细粒度规则，按句柄 + 标题锁定单个窗口；`regex` 为 `Some` 时按标题正则命中。每个工作区各有一份（`decks[].window_rules`），顶层这份是启用工作区的镜像。

| 字段 | 说明 |
| --- | --- |
| `title` | 窗口标题 |
| `hwnd` | 窗口句柄 |
| `process` | 进程名 |
| `PID` | 进程 ID（**大写** key，兼容旧配置） |
| `path` | 可执行文件路径 |
| `regex` | 标题正则（高级模式；省略表示精确规则） |
| `include_untitled` | 正则是否纳入无标题窗口 |
| `include_background` | 正则是否纳入后台窗口 |

## `process_rules`（进程规则）

粗粒度规则，按可执行文件隐藏该程序的所有窗口。与窗口规则一样，每个工作区各有一份，顶层这份是启用工作区的镜像。

| 字段 | 默认 | 说明 |
| --- | --- | --- |
| `process` | | 进程名 |
| `path` | | 可执行文件路径 |
| `regex` | | 正则（作用于路径或文件名） |
| `by_name` | `false` | 只按文件名匹配，忽略路径 |
| `include_untitled` | `true` | 是否纳入无标题窗口（进程规则默认纳入） |
| `include_background` | `false` | 是否纳入后台窗口 |

## `whitelist`（白名单）

按进程声明在哪些模式下跳过，见[白名单](/guide/whitelist)。白名单对所有工作区生效。匹配方式与 `process_rules` 同构，但**默认按文件名**匹配；文件名与路径的比较不区分大小写。

| 字段 | 默认 | 说明 |
| --- | --- | --- |
| `process` | | 进程名 |
| `path` | | 可执行文件路径 |
| `regex` | | 正则（作用于路径或文件名） |
| `by_name` | `true` | 只按文件名匹配，忽略路径 |
| `ignore_hide` | `false` | 隐藏时跳过该程序的窗口 |
| `ignore_freeze` | `false` | 隐藏后不冻结该程序的进程 |
| `ignore_mute` | `false` | 隐藏后不静音该程序的进程 |

::: tip 键缺失 vs 空数组
`whitelist` **键不存在**（老配置 / 全新配置）时会播种一条默认的 `explorer.exe`；写成 `[]` 表示用户清空了列表，不会再被播种。归一后该字段恒为数组，不会是 `null`。
:::

ZoneDeck 自身的核心与配置程序（`ZoneDeck.exe` / `core.exe` / `config.exe` / `zonedeck-config.exe`）**恒被排除在冻结之外**。该保护写死在 `crates/common/src/matching.rs` 的 `BUILTIN_FREEZE_GUARDS` 里，不出现在配置文件中，手改配置也绕不过去。

## 兼容与迁移

- **未知字段被忽略**：未来新增字段不会导致旧核心解析失败。
- **缺失字段用默认值**：任意字段缺失（或为 `null`）都回退到默认值。
- **解析失败先备份**：整份配置解析失败时回退默认值启动，原文件先改名为同目录 `config.json.bad` 备份，规则可从中手工找回；备份去向记录在日志里。
- **来自更高版本**：文件的 `version` 高于本程序支持的版本时照常读入，但先复制一份 `config.json.<版本>.bak` 留底；本程序不认识的字段会在下次保存时丢失。
- **写出当前版本**：保存时 `version` 一律写为当前 schema 版本。
- **旧绑定自动迁移**：`hide_binding` → `window_rules`；旧鼠标开关 → `mouse` 连击触发。迁移是**幂等**的。
- **旧配置迁移出默认工作区**：没有 `decks` 的配置读入时，顶层 `setting` 中可单独设置的 22 个字段成为 `global_scope`（旧的扁平鼠标开关先并进 `mouse`，鼠标按键与四角随之成为全局配置），并新建 id 为 `default` 的默认工作区（不带单独设置）设为启用。v3.2.0 的顶层规则收进 id 为 `set-legacy`、跟随主隐藏的窗口组，它自己的手势全关。
- **切换通知**：缺 `notifications.on_deck_switch` 时取 `on_show` 的值，升级前后切换工作区是否弹通知不变。
- **`PID` 大写**：序列化输出使用大写 `PID`，与旧 Python 版本兼容。

### v3.3.1.0：隐藏类热键改为全局

schema 早于 `v3.3.1.0` 的配置读入时，以下 10 个字段不再随工作区变化，改为全局：

- `hotkey`：`hide_hotkey`、`hide_hook`、`hide_intercept`、`hide_only_hotkey`、`hide_only_hook`、`hide_only_intercept`、`show_only_hotkey`、`show_only_hook`、`show_only_intercept`；
- `setting`：`show_float_window`。

「隐藏时」两项（`hide_icon_after_hide`、`hide_config_after_hide`）当时也一并改为全局，后来又可按工作区单独设置：这类旧配置里工作区的单独设置原样生效，不在迁移之列。

1. 全局值取迁移前启用工作区的生效值，也就是文件顶层的值。`global_scope` 与各工作区 `overrides` 里的这些键不再读取，下次保存时不再写出。
2. 其他工作区原先的生效值（自身的单独设置 → 全局配置 → 默认值）与新的全局值不同时，逐项写进警告日志。
3. 核心启动时弹一次「设置已迁移」通知（不受通知开关控制），并立即写回配置，`version` 随之变为 `v3.3.1.0`，下次启动不再提示；冒烟测试模式不写回。若配置程序先读到这份文件，只写日志。

### v3.3.2.0 开发版：工作区可单独设置手势

v3.3.2 的开发版曾把鼠标按键与四角的绑定放在全局的 `setting` 里，`global_scope` 与各工作区 `overrides` 里没有。现在它们重新可按工作区单独设置，这类配置读入时不报迁移，只做两处修补：

1. 已有工作区、而 `global_scope` 缺 `mouse` 或某个角时，用顶层 `setting` 里的同名值补上，原来的绑定照旧生效；
2. `setting` 顶层缺 `multi_click_ms` / `allow_click_restore` 时，从 `setting.mouse` 里提上来。

「隐藏时」两项同理：v3.3.1 起的开发版把它们放在 `setting` 里，`global_scope` 缺这两个键时用 `setting` 里的值补上（`setting` 里也没有时按缺键的读法，即托盘图标不藏、配置窗口跟着藏）。

更早的配置（v3.3.0、v3.3.1）里工作区单独设置的手势原样生效。

::: warning 手改过的配置
- 读入时数值会被夹到合法范围：`auto_hide_time` 为 1–120，`multi_click_ms` 为 150–1000，连击次数为 1–3（`global_scope`、各工作区与窗口组的 `overrides` 里同样如此）。手改的超范围值会被静默修正，不写日志。
- v3.3.1.0 之前，隐藏类热键也随工作区变化，手改顶层 `hotkey` / `setting` 里随工作区变化的字段不会生效，读入时会被启用工作区的生效值覆盖。升级到 v3.3.1.0 后，顶层的隐藏类热键（上面 9 个 `hotkey` 字段）直接成为全局值。可单独设置的 22 个字段手改顶层仍然无效。
:::
