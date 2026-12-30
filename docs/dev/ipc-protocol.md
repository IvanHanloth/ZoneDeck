---
title: IPC 协议
description: 配置界面与核心之间的命名管道协议：全部命令与响应、访问密码的处理方式、监控停用的心跳，以及典型交互时序。
---

# IPC 协议

配置界面（`config.exe`）与常驻核心（`ZoneDeck.exe`）通过**命名管道**通信。协议定义在 `crates/common/src/ipc.rs`，服务端在 `crates/agent/src/ipc.rs`，命令的执行在 `crates/agent/src/runtime/commands.rs`。

## 传输

- 管道名：`\\.\pipe\zonedeck`。
- 编码：**一行一条 JSON**，以 `\n` 分隔。客户端发送一条 `Command`，服务端回一条 `Response`。
- 客户端封装为 `PipeClient`：默认带重试（25 次、40 ms 间隔）；`.fast()` 为**快速失败**模式（只尝试一次），用于状态轮询等不希望阻塞的场景。
- 管道在两次连接之间会短暂不存在，核心刚启动时也还没建好，连不上不等于核心没在运行。配置界面查询状态时，连不上管道且单实例互斥体（`CORE_MUTEX_NAME`）也没人持有，才判定核心未运行。
- 管道只允许当前用户访问；核心以管理员身份运行时，普通权限的配置界面仍可连接。
- 命令由核心的消息循环执行，超过 3 秒没有结果时回 `Error`。

## Command（配置界面 → 核心）

序列化使用 `#[serde(tag = "cmd", rename_all = "snake_case")]`。

### 查询

| 命令 | JSON | 作用 |
| --- | --- | --- |
| `GetStatus` | `{"cmd":"get_status"}` | 一次往返取回全部状态，回 `Status` |
| `GetState` | `{"cmd":"get_state"}` | 只查隐藏状态，回 `State` |
| `GetElevation` | `{"cmd":"get_elevation"}` | 只查是否管理员，回 `Elevated` |
| `GetTemporaryWindows` | `{"cmd":"get_temporary_windows"}` | 取各工作区的[临时窗口](/guide/workspaces#临时窗口)，回 `TemporaryWindows` |

### 隐藏与切换

| 命令 | JSON | 作用 |
| --- | --- | --- |
| `Hide` | `{"cmd":"hide"}` | 隐藏当前工作区，以及跟随隐藏热键的窗口组 |
| `Show` | `{"cmd":"show"}` | 显示 |
| `Toggle` | `{"cmd":"toggle"}` | 切换隐藏 / 显示 |
| `SwitchDeck` | `{"cmd":"switch_deck","id":"deck-2"}` | 切换到指定工作区 |
| `CycleDeck` | `{"cmd":"cycle_deck"}` | 按列表顺序切换到下一个工作区 |
| `ToggleSet` | `{"cmd":"toggle_set","id":"set-1"}` | 切换一个窗口组的隐藏 / 显示，回 `HiddenSets` |
| `ReleaseWindows` | `{"cmd":"release_windows","hwnds":[..]}` | 窗口恢复工具：恢复显示指定句柄。在隐藏记录里的窗口（含寄存在其他工作区与窗口组名下的）按整进程释放，连同解冻与取消静音；记录外的句柄直接显示 |
| `AdoptWindows` | `{"cmd":"adopt_windows","hwnds":[..]}` | 窗口恢复工具：隐藏指定句柄并纳入隐藏记录，从而受崩溃恢复保护；不施加静音、冻结、暂停播放与最小化 |

### 设置与控制

| 命令 | JSON | 作用 |
| --- | --- | --- |
| `ReloadConfig` | `{"cmd":"reload_config"}` | 重新读取配置并热重载：重新注册热键、装卸钩子、重设定时器 |
| `SetAutostart` | `{"cmd":"set_autostart","enabled":true,"admin":false}` | 设置开机自启。`admin` 为 `true` 时注册最高权限的计划任务，仅在 `enabled` 为 `true` 时有意义 |
| `SetHotkeys` | `{"cmd":"set_hotkeys","enabled":false}` | 暂停 / 恢复热键与鼠标监控，见[监控停用与心跳](#监控停用与心跳) |
| `OpenSettings` | `{"cmd":"open_settings"}` | 打开配置界面。核心已在运行时再次启动 `ZoneDeck.exe`，新进程发出这条命令后退出 |
| `ResetPowerStats` | `{"cmd":"reset_power_stats"}` | 把能效统计清零。核心运行时必须走这里，否则它内存里的旧值会覆盖回文件 |
| `Quit` | `{"cmd":"quit"}` | 退出核心。退出前恢复全部隐藏的窗口 |
| `YieldToElevated` | `{"cmd":"yield_to_elevated"}` | 让位给来晚的管理员实例：没有藏着任何窗口且自己是普通权限时答应并退出，回 `Yielding` |

## Response（核心 → 配置界面）

序列化使用 `#[serde(tag = "type", rename_all = "snake_case")]`。

| 响应 | JSON | 说明 |
| --- | --- | --- |
| `Ok` | `{"type":"ok"}` | 命令成功、无额外数据 |
| `State` | `{"type":"state","hidden":true}` | 当前隐藏状态 |
| `Elevated` | `{"type":"elevated","elevated":true}` | 是否管理员 |
| `Status` | 见 [`Status` 的字段](#status-的字段) | 聚合状态 |
| `AuthRequired` | `{"type":"auth_required"}` | 动作尚未执行，核心正在等用户输入访问密码，见[访问密码](#访问密码) |
| `HiddenSets` | `{"type":"hidden_sets","ids":["set-1"]}` | 当前隐藏着的窗口组 |
| `Yielding` | `{"type":"yielding","accepted":true}` | 是否答应让位 |
| `TemporaryWindows` | 见 [`TemporaryWindows` 的字段](#temporarywindows-的字段) | 各工作区的临时窗口 |
| `Error` | `{"type":"error","message":".."}` | 出错信息 |

::: info 错误信息随界面语言变化
`Error.message` 的文案取自核心的文案 catalog，随 `setting.language` 变化。它是展示给用户的文本，**不要**当作稳定标识去做条件判断。
:::

### `Status` 的字段

```json
{
  "type": "status",
  "hidden": false,
  "elevated": false,
  "monitoring": true,
  "auto_hide_enabled": false,
  "active_deck": "default",
  "config_rev": 0,
  "hidden_sets": [],
  "auth_pending": false
}
```

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `hidden` | bool | 主隐藏状态：当前工作区或跟随隐藏热键的窗口组是否隐藏着 |
| `elevated` | bool | 核心是否以管理员身份运行 |
| `monitoring` | bool | 是否正在监听热键与鼠标；被 `SetHotkeys` 停用时为 `false` |
| `auto_hide_enabled` | bool | 当前工作区的空闲自动隐藏是否开启 |
| `active_deck` | string | 当前工作区的 id |
| `config_rev` | number | 核心自己写配置的次数，见下 |
| `hidden_sets` | string[] | 隐藏着的窗口组 id |
| `auth_pending` | bool | 是否正在等用户输入访问密码 |

后五个字段在缺失时取默认值，因此新版配置界面能读旧版核心的回报。

### `config_rev` 与配置同步

核心在以下情况会自己写 `config.json`，每写一次 `config_rev` 加 1：切换工作区、在托盘菜单切换自动隐藏、收录已打开的窗口、从已打开的窗口新建工作区、重载配置时把未经验证的工作区切换改回原样。核心每次启动从 0 开始。

配置界面记下手里那份配置对应的值，并据此判断：

1. 值变了，且没有未保存的改动：整份重读配置。
2. 值变大，且有未保存的改动：保存前先比对，放弃这次写盘，重读配置并提示用户重做。
3. 值变小：核心重启过，重读磁盘上的配置对齐。

### `TemporaryWindows` 的字段

```json
{
  "type": "temporary_windows",
  "groups": [
    {
      "deck_id": "default",
      "windows": [
        {"hwnd": 132456, "title": "..", "process": "notepad.exe", "path": "C:\\..", "visible": true}
      ]
    }
  ]
}
```

`groups` 只列出有临时窗口的工作区，按配置中的顺序排列。`visible` 为 `false` 表示该窗口正随工作区隐藏。

## 访问密码

工作区与窗口组可以设置[访问密码](/guide/access-password)。要把设有密码的窗口显示出来时，核心不立即执行，而是返回 `AuthRequired` 并向用户要密码；**验证通过后由核心自己执行该动作**，客户端不必重发命令。隐藏从不需要密码。

| 命令 | 何时返回 `AuthRequired` |
| --- | --- |
| `SwitchDeck`、`CycleDeck` | 目标工作区设有密码 |
| `Show`、`Toggle` | 将要显示的工作区或窗口组中有设密码的 |
| `ToggleSet` | 显示设有密码的窗口组 |
| `ReleaseWindows` | 指定的窗口属于设有密码且隐藏着的工作区或窗口组 |
| `Quit` | 有设密码的工作区或窗口组隐藏着 |
| `ReloadConfig` | 新配置把当前工作区换成了设有密码的一个。其余改动照常生效，切换暂缓，`active_deck` 写回原值 |

同一时间只有一个待验证的请求：

- 重复发送同一条命令，原来的输入框或监听保持不变，再次返回 `AuthRequired`。
- 隐藏、退出或另一个需要验证的动作会取代它。
- 用户取消、输错按键序列或超时后，`auth_pending` 变回 `false`，动作不执行。

协议不传输密码。密码由核心的输入框或键盘监听直接接收，配置界面只通过 `auth_pending` 得知是否仍在等待。核心侧的实现见[系统架构](/dev/architecture#访问密码)。

## 监控停用与心跳

`SetHotkeys { enabled: false }` 用于配置界面在**录制 / 调试热键**时临时停用核心监控，避免误触发。该停用**有状态**，需持续心跳续期：

| 常量 | 值 | 含义 |
| --- | --- | --- |
| `SUSPEND_TIMEOUT_MS` | `15000` | 看门狗时长：超过这么久没收到心跳，核心自动恢复监控 |
| `SUSPEND_HEARTBEAT_MS` | `4000` | 配置界面重发心跳的建议间隔（须显著小于超时） |

::: info 为什么要看门狗
若配置界面在停用监控期间崩溃 / 被强杀，来不及发送恢复命令，核心也会在超时后**自动恢复监控**，不会让用户的热键永久失灵。
:::

## 典型交互时序

```
配置界面保存配置 ──▶ reload_config ──▶ 核心热重载 ──▶ ok
状态轮询（每 2s） ──▶ get_status(fast) ──▶ status{hidden,elevated,monitoring,config_rev,..}
进入按键选择区 ──▶ set_hotkeys{false} + 定时心跳 ──▶ 核心暂停监控
离开 / 失焦 ──▶ set_hotkeys{true} ──▶ 核心恢复监控
```

切换到设有密码的工作区：

```
配置界面                                核心                              用户
   │ switch_deck{id}                     │                                 │
   ├────────────────────────────────────▶│ 目标设有密码，不执行              │
   │◀──────────────────── auth_required ─┤ 弹出输入框，或静默监听按键 ──────▶│
   │                                     │                                 │
   │ get_status（每 600ms）               │                                 │
   ├────────────────────────────────────▶│                                 │
   │◀───────── status{auth_pending:true} ┤                                 │
   │                                     │◀──────────────── 输入正确的密码 ─┤
   │                                     │ 收起原工作区，恢复目标工作区       │
   │ get_status                          │                                 │
   ├────────────────────────────────────▶│                                 │
   │◀ status{auth_pending:false,         │                                 │
   │         active_deck:id,config_rev+1}┤                                 │
```

退出核心时，配置界面每 250 ms 查询一次状态：管道连续 3 次连不上即视为已退出；`auth_pending` 连续 12 次为 `false` 而核心仍在运行，视为用户取消。
