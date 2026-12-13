---
title: 前端与配置界面
description: 配置界面的前端工程结构：目录与组件清单、两层导航、窗口组复用工作区页、新手引导、访问密码、自动保存与多语言。
---

# 前端与配置界面

配置界面（`config.exe`）由 **Tauri 2（Rust 后端）+ Svelte 5（前端）** 构成。本章介绍其技术选型、结构与关键设计。

## 为什么选择 Svelte

配置界面是一个**表单密集型的小应用**，采用 **Svelte 5 + Vite**：

- **双向绑定是核心诉求**：Svelte 的 `bind:` 原生支持双向绑定（React 无双向绑定，需手写受控组件；Vue 的 `v-model` 可用但运行时更大）。
- **编译期反应式、无虚拟 DOM**：运行时小，适合内嵌进可执行文件。
- **Tauri 官方一等支持**。

## 前端工程结构

```
apps/config/ui/
├── src/
│   ├── App.svelte          顶层：导航与页头、页面切换、自动保存、启动编排
│   ├── main.js             入口（挂载前先应用一次主题，避免闪烁）
│   ├── components/
│   │   ├── pages/          页面，与导航项对应（见下表）
│   │   ├── sections/       跨页复用的设置区块：Hotkeys / Hide / Power，以及通用设置里的 Tray
│   │   ├── widgets/        列表、选择器、录制器、单独设置标记等
│   │   ├── modals/         各弹窗
│   │   ├── onboarding/     新手引导：Onboarding、StepFrame 与 steps/
│   │   ├── shell/          外壳：TitleBar、NavView、DeckBar（工作区层页头）、StatusBar、Toast、ResizeHandles
│   │   └── fluent/         设计系统控件
│   ├── lib/
│   │   ├── domain/         纯逻辑，配 vitest 用例
│   │   ├── stores/         应用状态（$state），按主题分文件
│   │   ├── ui/             导航清单、主题、窗口材质、Markdown 渲染、弹窗与列表的键盘处理、输入修正
│   │   ├── ipc/            Tauri 桥接；mock.js 只在浏览器预览时提供数据
│   │   └── services/       verhub（更新 / 公告 / 反馈）、analytics（匿名统计）、links（隐私声明等链接）
│   └── locales/            三语文案 catalog（zh-CN.js / en.js / zh-TW.js）
├── vite.config.js
└── svelte.config.js
```

### 组件

| 目录 | 组件 |
| --- | --- |
| `widgets/` 绑定 | `BoundList`（已绑定的内容）、`WindowList`（打开的窗口）、`ProgramOptions`（整个程序的匹配细节）、`AlsoBoundIn`（还绑定在哪些组）、`SelectionTools`、`DeckPreview`、`SetGlyph` |
| `widgets/` 输入 | `HotkeyRecorder`、`ModifierRecorder`、`KeySequence`（按键序列）、`MousePicker`、`CornerPicker`、`ScopeSelect`、`SearchBox` |
| `widgets/` 单独设置 | `OverrideBadge`、`OverrideRevert`、`OverriddenBy` |
| `widgets/` 其他 | `GuardCard`（访问密码）、`GuardMark`（锁标记）、`WhitelistList`、`PowerStatsCard`、`Markdown` |
| `modals/` 工作区 | `DeckManager`（管理）、`PinnedWindows`（常驻窗口）、`GuardSetup`、`GuardVerify`、`BroadRegex`、`RestoreWindows` |
| `modals/` 更新与反馈 | `Update`、`Changelog`、`Announcement`、`AnnouncementList`、`Feedback`、`ErrorReport` |
| `modals/` 声明 | `AnalyticsConsent`、`PrivacyNotice`、`DataNotice`（便携版数据位置）、`License` |
| `fluent/` | `SettingsGroup`、`SettingsCard`、`SettingsExpander`、`ToggleSwitch`、`CheckBox`、`ComboBox`、`TextBox`、`SegmentedControl`、`Flyout`、`ListboxFlyout`、`ContentDialog`、`InfoBar` |

### `lib/` 模块

| 目录 | 模块 |
| --- | --- |
| `domain/` 工作区 | `decks`、`bindings`、`grouping`、`temporary`、`guard`、`scope`、`scopeView`、`gestures` |
| `domain/` 输入 | `hotkey`、`capture`（独占键盘）、`recorder`（录制状态机）、`regexcheck` |
| `domain/` 其他 | `autosave`、`coreSync`、`search`、`powerstats`、`onboarding` 及各步骤的 `onboarding*` |
| `stores/` | `app`、`core`、`decks`、`editing`、`override`、`save`、`guard`、`temporary`、`windows`、`onboarding`、`i18n`、`keylabels`、`toast`、`updates`、`telemetry`、`session`、`backdrop` |

## 两层导航

界面分两层，页签清单在 `lib/ui/nav.js`，两层的页面 id 互不重叠：

| 层 | 页面 | 组件 | 内容 |
| --- | --- | --- | --- |
| 根层 | 工作区 | `pages/Home.svelte` | 工作区卡片轮播：切换、配置、新建、管理，以及常驻窗口 |
| 根层 | 窗口组 | `pages/Sets.svelte` | 窗口组列表，逐个显示 / 隐藏，新建与管理 |
| 根层 | 热键 | `pages/GlobalHotkeys.svelte` | 全部键盘热键，都是全局的 |
| 根层 | 全局配置 | `pages/GlobalScope.svelte` | 用分段控件切换「鼠标与空闲 / 隐藏设置 / 能效控制」，编辑 `global_scope` |
| 根层 | 白名单 | `pages/Whitelist.svelte` | 程序在隐藏时需要跳过的功能 |
| 根层 | 能效统计 | `pages/Stats.svelte` | 冻结与效率模式的累计成效 |
| 根层（页脚） | 关于与反馈 | `pages/About.svelte` | 版本、更新、公告、反馈（可转为 GitHub Issue） |
| 根层（页脚） | 通用设置 | `pages/Options.svelte` | 启动与权限、语言、按键、外观、托盘与通知、日志、隐私、新手引导、工具 |
| 工作区层 | 概览 | `pages/DeckHome.svelte` | 预览与就地改名、直达热键、临时窗口、访问密码、单独设置的项、删除 |
| 工作区层 | 窗口绑定 | `pages/Binding.svelte` | 打开的窗口与已绑定的内容，按程序组织 |
| 工作区层 | 鼠标与空闲 / 隐藏设置 / 能效控制 | `pages/DeckScope.svelte` | 与「全局配置」的三个分段一一对应 |

「全局配置」的三个分段与工作区层的三页共用 id（`hotkeys` / `hide` / `power`）和同一套区块组件（`sections/*`）：全局配置页传入 `global_scope`，工作区页传入由 `DeckScope.svelte` 摊开的生效值。页面 id 是搜索与跳转的依据，改名只改显示文案。

进入工作区层后，页头换成面包屑「工作区 › {名称} ▾ › {页名}」（`shell/DeckBar.svelte`）：点「工作区」回到根层；点名称可以换成配置另一个，停在同一页。面包屑后显示状态：当前工作区显示「当前工作区」，其他工作区显示「切换到此工作区」按钮，窗口组显示它的隐藏 / 显示开关。

## 工作区页与概览

- **「工作区」页**（`pages/Home.svelte`）：卡片轮播，每次聚焦一个工作区。「切换到此工作区」切换过去，「配置」进入工作区层。右上角是「新建工作区」（「空白工作区」/「从已打开的窗口新建」）与「管理」（`modals/DeckManager.svelte`：排序与删除）。
- **概览**（`pages/DeckHome.svelte`）：预览与就地改名、直达热键（内嵌 `HotkeyRecorder`，`owner` 为 `deck:<id>`，参与查重）、用已打开的窗口替换绑定、临时窗口、访问密码、单独设置的项（逐行或全部改回全局，可撤销）、删除。
- 两页共用 `widgets/DeckPreview.svelte` 画绑定预览。
- 纯逻辑在 `lib/domain/decks.js`：`nextDeckName`（名称留空时生成默认名称，跳过已占用的）、`replaceSummary`（替换前统计将移除的规则数）、`capturable`（可收录的窗口：可见、有标题、不含 ZoneDeck 自己）、`successorOf`（删除当前工作区后切到哪一个）。有状态的操作在 `lib/stores/decks.svelte.js`。
- 切换工作区时，把目标的规则与生效值写到顶层并立即保存，核心在处理 `reload_config` 时交接窗口；目标设有访问密码时改发 `switch_deck`，由核心验证后执行。
- **临时窗口**：列表由核心经 `get_temporary_windows` 提供，界面可把其中的窗口绑定到此工作区，或设为常驻窗口（在所有工作区显示）。

### 窗口组复用工作区页

窗口组没有单独的一套页面。`lib/stores/editing.svelte.js` 记录正在配置的是哪一个，`editingKind()` 返回它是工作区还是窗口组，工作区层的五页据此增减内容：

| 位置 | 窗口组的差别 |
| --- | --- |
| 概览 | 显示「跟随隐藏热键与自动隐藏」，没有临时窗口与「新开的窗口归入此工作区」 |
| 鼠标与空闲 | 不跟随全局配置，每项都是自己的值，不计入「单独设置」 |
| 隐藏设置 | 没有隐藏前台窗口、ZoneDeck 托盘图标与配置窗口三项 |
| 页头 | 面包屑从「窗口组」开始，右侧是隐藏 / 显示开关 |

「窗口组」页的开关发送 `toggle_set`，先更新界面再等核心回报；核心要求输入密码时还原开关并提示。

## 新手引导

`components/onboarding/Onboarding.svelte` 在启动时按 `config.onboarding.pending` 决定是否打开，打开期间取代主界面。步骤清单在 `lib/domain/onboarding.js`：

| `pending` | 步骤 |
| --- | --- |
| `fresh` 全新安装 | `Welcome` → `Bind` → `Try` → `Workspaces` → `Sets` → `Power` → `Done` |
| `upgrade` 从 v3.2.0 升级 | `Upgrade` → `Workspaces` → `Sets` → `Power` → `Done` |

- 每一步都直接修改真实配置，经自动保存写盘；中途退出不丢已做的设置。
- 走完或跳过后写入 `{"pending": "", "version": 1}`。在「通用设置」中可[重新打开](/guide/options#重新打开新手引导)。
- 匿名统计授权、隐私声明更新提示与新公告都等引导结束后再显示。

## 访问密码

| 位置 | 作用 |
| --- | --- |
| `widgets/GuardCard.svelte` | 概览上的「访问密码」卡片：设置、更改、关闭 |
| `modals/GuardSetup.svelte` | 选择密码或按键序列，输入两遍确认 |
| `modals/GuardVerify.svelte` | 更改、关闭密码或删除受保护的工作区与窗口组前，验证原密码 |
| `lib/stores/guard.svelte.js` | 验证流程，以及等待核心验证时的状态 |

哈希由 Tauri 后端的 `guard_create` 生成，`guard_verify` 验证；输入的内容不进入 store、日志与统计。保存时后端把新配置与磁盘上的比对，未经验证就改动了密码的，以 `guard_locked` 拒绝整次保存，界面随即从磁盘重读配置。

切换工作区、显示窗口组等动作的密码由核心询问，界面只提示并轮询 `auth_pending`，见 [IPC 协议](/dev/ipc-protocol#访问密码)。

## 单独设置的标记

工作区层三页的每一行对应一个或几个可单独设置的字段，对应关系在 `lib/domain/scopeView.js` 的 `rowFields`，它与 `lib/domain/deckScopeFields.json` 由测试对账（Rust 侧的 `deck_scope!` 同样对账）。

- **工作区层**：某行单独设置后显示「单独设置」标记（窗口组的鼠标与空闲除外）；鼠标悬停或焦点落在这一行时，右侧控件前出现「改回全局」图标按钮，title 为全局值。改回后弹出带「撤销」的提示，6 秒内可撤销。展开器收起时，头部汇总「含 N 项单独设置」。
- **全局配置**：行右侧的控件列里显示「N 个工作区单独设置」，点开列出各工作区的值，可逐个改回全局。
- **改过即记录**：改过的项一律记为单独设置，哪怕改回了与全局相同的值；只有「改回全局」才撤掉（`lib/domain/scope.js` 的 `syncScope`）。

标记由 `widgets/OverrideBadge.svelte`（工作区层）与 `widgets/OverriddenBy.svelte`（全局配置）绘制；状态由所在页面经 `lib/stores/override.svelte.js` 的 `provideOverrides` 注入，`SettingsCard` / `SettingsExpander` / `SettingsGroup` 用 `field` 或 `fields` 声明本行对应的字段。

## 设置搜索

标题栏的搜索按文案 catalog 推导可搜条目（`lib/domain/search.js`），不手写登记。可单独设置的设置项在根层落到「全局配置」的同名分段，在工作区层落到正在配置的工作区或窗口组的对应页；连击判定等手势机制只能在「全局配置」中设置，两层都落到那里。结果行写出落点的层级前缀（「全局配置」或名称），选中后换层、滚动到该项并高亮。

## 无边框自绘窗口

Tauri 配置 `decorations: false`，标题栏由前端自绘：

- `data-tauri-drag-region` 实现拖动、双击最大化；
- 自绘最小化 / 最大化 / 关闭按钮；
- 八向边缘 `startResizeDragging` 缩放热区（`shell/ResizeHandles.svelte`，最大化时自动禁用）；
- 窗口材质：Windows 11 上默认使用云母效果，可在「通用设置」中关闭；不支持或关闭时使用不透明底色（`lib/ui/backdrop.js`，偏好存 `localStorage`）；
- 亮 / 暗 / 跟随系统三态主题（`localStorage` 持久化 + `prefers-color-scheme` 监听）。

## 配置自动保存

`App.svelte` 中用 `$effect` 深度追踪配置对象（含 `window_rules` / `process_rules`）的任何变化，停顿后经 `scheduleSave`（`lib/stores/save.svelte.js`，内部 debounce）自动写盘。加载阶段不触发保存，`loadAll` 完成后才启用自动保存。调度逻辑在 `lib/domain/autosave.js`：连续改动合并为一次写盘，写盘互不并发，写盘途中的新改动在上一笔完成后补写。

关窗请求（标题栏按钮、Alt+F4）会先把未落盘的改动写完再关闭；写盘失败时窗口保持打开并弹出错误框，再次关闭不再阻拦。

写盘由后端的 `save_config` 命令完成：归一配置 → 检查访问密码 → 写盘 → 通知核心 `reload_config`。

## 界面语言

文案集中在 `src/locales/`，每个语言一个扁平键值表；`lib/stores/i18n.svelte.js` 负责查表与语言解析。

```js
import { t } from "../../lib/stores/i18n.svelte.js";

t("common.close");                    // → 关闭
t("restore.frozen", { n: 3 });        // → 已冻结 3 个进程
```

- `t()` 读取 `$state` 里的当前语言，因此模板中调用它即可在切换语言时自动重渲染，无需手动订阅。
- **`zh-CN.js` 是文案基准**：新增文案先写它，再同步 `en.js` 与 `zh-TW.js`。`lib/stores/i18n.test.js` 会校验三份 catalog 的键集与占位符完全一致，漏译即测试失败。
- 缺失的键回落到简体中文，仍缺失则返回键本身，便于开发期发现漏译。
- 当前语言取自 `setting.language`；`auto` 时按 `navigator.language` 推断。`App.svelte` 用 `$effect` 追踪该字段，改动即时换文案，并同步写 `<html lang>`（影响字体回退与断行）。
- `lib/` 里的纯逻辑模块（如 `domain/grouping.js`、`domain/search.js`、`ui/pointer.js`、`ui/theme.js`）也经由 `t()` 取文案；因默认语言为简体中文，它们的单测无需切换语言。

::: warning NO_TITLE 不是文案
`lib/domain/grouping.js` 的 `NO_TITLE`（`"无标题窗口"`）与核心 `zonedeck_common::NO_TITLE` 一致，是写进 `config.json` 的跨进程哨兵值，**不可翻译**；仅在展示时用 `t("common.noTitleWindow")` 换成当前语言。
:::

## 公告与更新日志的 Markdown 渲染

公告（列表与启动弹窗）与更新日志的正文按 Markdown 渲染，由 `lib/ui/markdown.js`（纯函数，配 `markdown.test.js`）与 `components/widgets/Markdown.svelte`（样式 + 链接拦截）承担，不引入第三方依赖。

支持 GitHub 风格的常用子集：标题、粗体 / 斜体 / 删除线、行内代码与围栏代码块、有序 / 无序 / 任务列表（含缩进嵌套）、引用、分割线、链接与裸链接。段落内的软换行渲染成 `<br>`，与 GitHub 评论一致。**不支持**表格、脚注、行内 HTML 与语法高亮。

::: warning 正文来自远端，渲染前必须转义
Verhub 返回的内容不可信。`renderMarkdown()` 先整体转义 `& < > "` 再拼标签，输出里出现的标签全部由渲染器自己生成，源文本中的 HTML 只会作为字面量显示；链接目标仅放行 `http(s)` 与 `mailto`，其余（`javascript:`、`data:` 等）按纯文本保留。改动该模块时勿绕过这两条。
:::

另有两处与运行环境相关的取舍：

- **图片退化成链接**：Tauri 的 CSP 中 `img-src` 只允许 `self` 与 `data:`，远端图片加载不出来，因此 `![]()` 一律渲染为链接。
- **链接不走 webview 导航**：`Markdown.svelte` 拦截点击并转交 `open_external`，由系统浏览器打开——webview 一旦导航离开就回不到配置界面。

## 状态轮询不卡界面

- 状态获取合并为**单条 `GetStatus`** 管道命令，并使用**连接快速失败**（不重试）。
- Tauri 命令用 `spawn_blocking` 异步化，避免阻塞。
- 前端每 2 秒轮询一次状态（页面不可见时暂停）。
- 核心回报的 `config_rev`、当前工作区或自动隐藏与界面手里的配置对不上，且没有未保存的改动时，整份重读配置（`lib/domain/coreSync.js` 的 `needsReload`）。有未保存的改动时，保存前先比对 `config_rev`，已变化就放弃这次写盘，重读配置并提示用户重做。

## 前端不依赖 dev server

最终产物中，前端在**编译期被内嵌**进 `zonedeck-config.exe`，静态运行，**不需要任何本地服务器**。

- 开发前端 UI：`pnpm run dev` 在浏览器里预览（`lib/ipc/mock.js` 提供 mock 数据，热重载）。
- 验证 Tauri 集成：`pnpm run build` 后 `cargo run -p zonedeck-config`。

## 与核心的联动示例

- 核心托盘的「窗口恢复工具」与「关于」会带参数启动配置界面：冷启动从启动参数读取，已运行时由单实例插件发来事件。
- 启动时若核心未运行，配置界面会自动启动核心。
