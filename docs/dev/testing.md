---
title: 测试策略
description: ZoneDeck 的测试分层与运行方式：各 crate 的单元测试与集成测试、前端 vitest 用例，以及编写测试的约定。
---

# 测试策略

ZoneDeck 覆盖了从纯逻辑单元测试到系统级集成测试的多层测试。CI 在 PR 与推送时运行全部测试，只改动 `docs/` 的提交除外。

## 运行测试

```bash
# 全部 Rust 测试
cargo test --workspace

# 前端单元测试
pnpm --dir apps/config/ui test
```

::: warning 平台层并行测试可能因 COM 崩溃
`zonedeck-platform` 的部分测试涉及 COM（如静音链路）初始化，多线程并行运行可能崩溃。遇到此类问题时改用单线程：

```bash
cargo test -p zonedeck-platform -- --test-threads=1
```
:::

## Rust 测试覆盖

### `zonedeck-common`

模型 / 配置 / 匹配 / 协议的**纯逻辑单元测试**，以及配置文件读写的集成测试（`crates/common/tests/`）。例如：

- 配置解析与默认值、旧配置迁移（扁平绑定 → 窗口规则、旧鼠标开关 → 连击触发，v3.2.0 的绑定 → 窗口组）；
- 可单独设置的字段清单与前端的 `deckScopeFields.json` 对账；
- `PID` 大写字段兼容、正则规则往返序列化；
- 连击次数 / 连击窗口的范围钳制；
- 协议 `Command` / `Response` 的 round-trip 与 snake_case 标签；
- 语言标签解析与偏好归一化（`zh-Hant` → `zh-TW`、无翻译的语言回落 `auto` 等）；
- 数据目录定位与迁移（便携版就地 / 安装版走用户目录 / 不可写时回退并报明原因 / 标记文件与卸载程序的识别 / 旧配置搬过去、原文件删不掉、目标已有配置不覆盖）；
- 配置写入的原子性（写失败不截断原文件、不留临时文件，错误信息带路径）。

### `zonedeck-domain`

隐藏与恢复的编排、崩溃恢复快照、手势绑定表、热键解析、能效统计与用量计数。窗口与副作用都用 mock 注入（`WindowManager`、`Effects`），不需要真实窗口会话。

### `zonedeck-platform`

Win32 适配器的测试，多为创建真实资源往返验证：

| 领域 | 测试内容 |
| --- | --- |
| 窗口枚举 / 隐藏 / 显示 | 创建真实窗口往返 |
| 热键拦截 | 键盘钩子判定的纯逻辑：修饰键完全吻合、长按只触发一次、按下被吞则抬起也吞 |
| 单实例互斥 | 命名互斥体 |
| 进程冻结 / 效率模式 | 真实子进程挂起与恢复、效率模式往返 |
| 静音 | Core Audio COM 链路；会话匹配与记账判定 |
| 媒体暂停 | SMTC 的 AUMID 与映像路径匹配 |
| 开机自启 | 注册表键逻辑 + 真实 `schtasks` 接受任务 XML |
| 图标编码 | CRC32 / Adler-32 / base64 已知向量 + PNG 结构解析 + 真实 explorer.exe 提取 |
| 通知 | 托盘图标不显示时仍能弹出通知 |

::: info 受限环境说明
`schtasks` 相关的开机自启集成测试在受限 / 无权限的 CI 或沙盒环境中可能失败，这属于环境限制而非功能回归。本地具备权限时应能通过。
:::

### `zonedeck-picker`

窗口捕获与窗口检查器：目标窗口的筛选、信息面板的摆放位置，以及窗口太小时各行的取舍顺序。

### `zonedeck-agent`

集成测试在 `crates/agent/tests/`，用 `PipeClient` 驱动真实的核心，公共设施在 `tests/support/`：

| 文件 | 测试内容 |
| --- | --- |
| `agent_ipc` | 命令收发与状态查询 |
| `agent_recovery` | 崩溃恢复：接管、核对与丢弃隐藏记录 |
| `agent_deck_switch`、`agent_deck_drawers`、`agent_deck_dormant_show` | 工作区切换与隐藏记录的寄存 |
| `agent_sets`、`agent_set_events` | 窗口组的隐藏、显示与窗口归属 |
| `agent_temporary_windows` | 临时窗口的归入与切换 |
| `agent_guard` | 访问密码：各入口的验证、取消、取代与防绕过 |
| `agent_gestures`、`agent_mouse_hook_log` | 鼠标、四角与空闲触发 |
| `agent_hotkey_duplicates` | 重复热键的处理 |
| `agent_window_tracking` | 窗口销毁、外部恢复与标题变化 |
| `agent_tray_clicks`、`agent_tray_sync`、`agent_tray_toggle`、`agent_app_icons` | 托盘图标 |
| `agent_power_stats` | 能效统计的落盘与清零 |
| `agent_scope_migration` | 配置迁移后的写回 |
| `agent_tool_alignment` | 窗口恢复工具隐藏、释放窗口时，核心记录与恢复文件同步更新 |

## 前端测试（vitest）

前端把纯逻辑抽到 `apps/config/ui/src/lib/`，测试文件与被测模块同目录、同名，后缀为 `.test.js`：

| 目录 | 覆盖内容 |
| --- | --- |
| `lib/domain/` | 热键解析与录制、绑定与分组、工作区与窗口组、单独设置、临时窗口、访问密码、新手引导流程、自动保存、设置搜索、能效换算 |
| `lib/stores/` | 语言解析，以及三份 catalog 的键集与占位符对齐（`i18n.test.js`）等 |
| `lib/ui/` | 主题、窗口材质、Markdown 渲染与转义、弹窗与列表的键盘处理、输入修正 |
| `lib/services/` | 更新与公告等服务端数据的处理 |

UI 组件（`components/`）保持薄逻辑，主要复杂度都下沉到可测试的 `lib/`。

## 编写测试的约定

- **纯逻辑优先单测**：任何可抽成纯函数的逻辑都应放入 `common` 或前端 `lib/` 并单测。
- **系统行为集成测试**：涉及窗口 / COM / 管道等，创建真实资源往返验证，必要时用 mock（`Effects` / `WindowManager` trait）隔离副作用。
- 提交前请确保本地测试通过，具体见 [贡献指南](/dev/contributing#提交前检查清单)。
