// 浏览器预览用的假后端：没有 Tauri 时让界面照样跑起来，便于纯前端调试。
//
// 只在开发构建里被引入（见 index.js 的动态导入），不进生产包。

import {resolveScope} from "../domain/scope.js";
import {AUTH_REQUIRED, ERR_AUTH_CANCELLED, ERR_GUARD_LOCKED} from "../domain/guard.js";

/** 窗口组的手势绑定：一律显式写全，默认全关，与后端归一的结果一致。 */
function gesturesOff() {
  const off = (clicks = 1) => ({ enabled: false, clicks, modifiers: "" });
  return {
    mouse_enabled: false,
    mouse: { left: off(), middle: off(), right: off(), side1: off(), side2: off() },
    corners_enabled: false,
    top_left_hide: false,
    top_right_hide: false,
    bottom_left_hide: false,
    bottom_right_hide: false,
    auto_hide_enabled: false,
    auto_hide_time: 5,
  };
}

const mockConfig = {
  version: "v3.0.0.0",
  history: [],
  frozen_pids: [],
  hotkey: {
    hide_hotkey: "Ctrl+Q",
    close_hotkey: "Win+Esc",
    hide_only_hotkey: "",
    show_only_hotkey: "",
    hide_foreground_hotkey: "",
    hide_hook: false,
    close_hook: false,
    hide_only_hook: false,
    show_only_hook: false,
    hide_foreground_hook: false,
    hide_intercept: false,
    close_intercept: false,
    hide_only_intercept: false,
    show_only_intercept: false,
    hide_foreground_intercept: false,
    deck_cycle_hotkey: "",
    deck_cycle_hook: false,
    deck_cycle_intercept: false,
    capture_windows_hotkey: "",
    capture_windows_hook: false,
    capture_windows_intercept: false,
    capture_deck_hotkey: "",
    capture_deck_hook: false,
    capture_deck_intercept: false,
  },
  setting: {
    mute_after_hide: true,
    send_before_hide: false,
    resume_media_after_show: false,
    minimize_before_hide: false,
    hide_current: false,
    hide_icon_after_hide: true,
    hide_config_after_hide: true,
    hide_app_tray_icons: true,
    tray_enabled: true,
    tray_clicks: { left: "toggle", double: "settings", right: "menu" },
    tray_badges: { red: "hidden", green: "auto_hide", yellow: "hide_current", blue: "freeze" },
    tray_show_tooltip: true,
    freeze_after_hide: false,
    enhanced_freeze: false,
    power_scope: "self",
    efficiency_after_hide: false,
    efficiency_scope: "self",
    trim_memory_after_freeze: false,
    show_float_window: false,
    mouse: {
      left: { enabled: false, clicks: 1, modifiers: "" },
      middle: { enabled: true, clicks: 2, modifiers: "" },
      right: { enabled: false, clicks: 1, modifiers: "" },
      side1: { enabled: false, clicks: 1, modifiers: "" },
      side2: { enabled: false, clicks: 1, modifiers: "" },
    },
    // 手势机制：全局一份，工作区与窗口组共用。
    multi_click_ms: 350,
    allow_click_restore: true,
    mouse_enabled: true,
    corners_enabled: true,
    auto_hide_enabled: false,
    auto_hide_time: 5,
    top_left_hide: false,
    top_right_hide: false,
    bottom_left_hide: false,
    bottom_right_hide: false,
    allow_move_restore: false,
    corner_fast_only: true,
    distinguish_modifier_sides: false,
    log_retention_days: 7,
    log_level: "warn",
    autostart_admin: false,
    always_admin: false,
    language: "auto",
  },
  notifications: {
    on_start: true,
    on_quit: true,
    on_autostart: true,
    on_hide: false,
    on_show: false,
    on_recovery_mismatch: true,
    on_deck_switch: false,
    deck_switch_osd: false,
  },
  verhub: {
    include_preview: false,
    seen_announcement_id: "",
    analytics: null,
    analytics_consent_sent: false,
    privacy_version: 2,
  },
  window_rules: [
    {
      title: "微信",
      hwnd: 101,
      process: "WeChat.exe",
      PID: 2001,
      path: "C:\\WeChat.exe",
      include_untitled: false,
      include_background: false,
    },
  ],
  process_rules: [
    {
      process: "TiMi.exe",
      path: "D:\\Games\\TiMi.exe",
      by_name: false,
      include_untitled: true,
      include_background: false,
    },
  ],
  whitelist: [
    {
      process: "explorer.exe",
      path: "",
      by_name: true,
      ignore_hide: true,
      ignore_freeze: true,
      ignore_mute: false,
    },
  ],
  // 顶层规则与工作区级设置是启用工作区的生效副本；各工作区只存覆盖项。
  decks: [
    {
      id: "default",
      name: "",
      hotkey: "",
      window_rules: [
        {
          title: "微信",
          hwnd: 101,
          process: "WeChat.exe",
          PID: 2001,
          path: "C:\\WeChat.exe",
          include_untitled: false,
          include_background: false,
        },
      ],
      process_rules: [
        {
          process: "TiMi.exe",
          path: "D:\\Games\\TiMi.exe",
          by_name: false,
          include_untitled: true,
          include_background: false,
        },
      ],
      order: 0,
      // 一项都不覆盖：这个工作区完全用全局配置。
      overrides: {},
      adopt_new_windows: true,
      follow_main_hide: false,
    },
    {
      id: "deck-work",
      name: "摸鱼专用",
      hotkey: "Ctrl+2",
      window_rules: [
        {
          title: "哔哩哔哩",
          hwnd: 501,
          process: "msedge.exe",
          PID: 6005,
          path: "C:\\msedge.exe",
          include_untitled: false,
          include_background: false,
        },
        {
          title: "网易云音乐",
          hwnd: 502,
          process: "cloudmusic.exe",
          PID: 6006,
          path: "C:\\cloudmusic.exe",
          include_untitled: false,
          include_background: false,
        },
        {
          title: "Steam",
          hwnd: 503,
          process: "steam.exe",
          PID: 6007,
          path: "C:\\steam.exe",
          include_untitled: false,
          include_background: false,
        },
      ],
      process_rules: [],
      order: 1,
      // 只改了这几项，其余仍跟着全局走。
      overrides: {
        minimize_before_hide: true,
        freeze_after_hide: true,
        auto_hide_enabled: true,
        auto_hide_time: 15,
        // 这个工作区换成侧键 2 双击隐藏。
        mouse: {
          left: { enabled: false, clicks: 1, modifiers: "" },
          middle: { enabled: false, clicks: 2, modifiers: "" },
          right: { enabled: false, clicks: 1, modifiers: "" },
          side1: { enabled: false, clicks: 1, modifiers: "" },
          side2: { enabled: true, clicks: 2, modifiers: "" },
        },
      },
      adopt_new_windows: true,
      follow_main_hide: false,
    },
    {
      id: "deck-empty",
      name: "会议模式",
      hotkey: "",
      window_rules: [],
      process_rules: [],
      order: 2,
      overrides: {
        mute_after_hide: false,
        mouse_enabled: false,
        // 开会时连托盘图标一起藏。
        hide_icon_after_hide: true,
      },
      // 会议时新开的窗口不收进来。
      adopt_new_windows: false,
      follow_main_hide: false,
    },
  ],
  // 窗口组：各自显示或隐藏，不随工作区切换。
  sets: [
    {
      id: "set-chat",
      name: "聊天",
      hotkey: "Alt+C",
      window_rules: [
        {
          title: "微信",
          hwnd: 101,
          process: "WeChat.exe",
          PID: 2001,
          path: "C:\\WeChat.exe",
          include_untitled: false,
          include_background: false,
        },
      ],
      process_rules: [
        {
          process: "Telegram.exe",
          path: "C:\\Telegram.exe",
          by_name: true,
          include_untitled: false,
          include_background: false,
        },
      ],
      order: 0,
      overrides: { ...gesturesOff() },
      adopt_new_windows: false,
      // 跟着隐藏热键一起藏，如同从 v3.2.0 升级上来的那组绑定。
      follow_main_hide: true,
    },
    {
      id: "set-music",
      name: "音乐",
      hotkey: "Alt+M",
      window_rules: [
        {
          title: "网易云音乐",
          hwnd: 502,
          process: "cloudmusic.exe",
          PID: 6006,
          path: "C:\\cloudmusic.exe",
          include_untitled: false,
          include_background: false,
        },
      ],
      process_rules: [],
      order: 1,
      // 侧键 1 单击只切换这个窗口组；空闲 10 分钟也收起它。
      overrides: {
        mute_after_hide: false,
        ...gesturesOff(),
        mouse_enabled: true,
        mouse: { ...gesturesOff().mouse, side1: { enabled: true, clicks: 1, modifiers: "" } },
        auto_hide_enabled: true,
        auto_hide_time: 10,
      },
      adopt_new_windows: false,
      follow_main_hide: false,
    },
    {
      id: "set-market",
      name: "",
      hotkey: "",
      window_rules: [],
      process_rules: [],
      order: 2,
      // 窗口组的手势绑定各存一份、默认全关；这组只开了右上角。
      overrides: { ...gesturesOff(), corners_enabled: true, top_right_hide: true },
      adopt_new_windows: false,
      follow_main_hide: false,
    },
  ],
  active_deck: "default",
  // 常驻窗口：在所有工作区都显示，不随工作区切换收起。
  pinned_windows: [
    {
      title: "此电脑",
      hwnd: 401,
      process: "explorer.exe",
      PID: 0,
      path: "C:\\Windows\\explorer.exe",
      include_untitled: false,
      include_background: false,
    },
  ],
  // 全局配置：所有工作区的基准。真实环境由后端写全。
  global_scope: {
    mute_after_hide: true,
    send_before_hide: false,
    resume_media_after_show: false,
    minimize_before_hide: false,
    hide_current: false,
    hide_icon_after_hide: true,
    hide_config_after_hide: true,
    hide_app_tray_icons: true,
    freeze_after_hide: false,
    enhanced_freeze: false,
    power_scope: "self",
    efficiency_after_hide: false,
    efficiency_scope: "self",
    trim_memory_after_freeze: false,
    mouse_enabled: true,
    corners_enabled: true,
    auto_hide_enabled: false,
    auto_hide_time: 5,
    mouse: {
      left: { enabled: false, clicks: 1, modifiers: "" },
      middle: { enabled: true, clicks: 2, modifiers: "" },
      right: { enabled: false, clicks: 1, modifiers: "" },
      side1: { enabled: false, clicks: 1, modifiers: "" },
      side2: { enabled: false, clicks: 1, modifiers: "" },
    },
    top_left_hide: false,
    top_right_hide: false,
    bottom_left_hide: false,
    bottom_right_hide: false,
  },
  // 新手引导：预览默认已走完；地址栏加 ?onboarding=fresh|upgrade 可看两条流程。
  onboarding: { pending: "", version: 1 },
};

/** 按地址栏的 ?onboarding= 改写引导待办；upgrade 顺带补一个从 v3.2.0 迁移来的窗口组。 */
function applyOnboardingQuery(config) {
  const pending = new URLSearchParams(globalThis.location?.search ?? "").get("onboarding");
  if (pending !== "fresh" && pending !== "upgrade") return;
  config.onboarding = { pending, version: 0 };
  if (pending !== "upgrade" || config.sets.some((s) => s.id === "set-legacy")) return;
  config.sets.unshift({
    id: "set-legacy",
    name: "",
    hotkey: "",
    window_rules: [
      { title: "微信", hwnd: 101, process: "WeChat.exe", PID: 2001, path: "C:\\WeChat.exe", include_untitled: false, include_background: false },
      { title: "记事本", hwnd: 301, process: "notepad.exe", PID: 4003, path: "C:\\Windows\\notepad.exe", include_untitled: false, include_background: false },
    ],
    process_rules: [
      { process: "TiMi.exe", path: "D:\\Games\\TiMi.exe", by_name: true, regex: null, include_untitled: false, include_background: false },
    ],
    // 跟着主隐藏走，自己的手势全关。
    overrides: gesturesOff(),
    order: -1,
    adopt_new_windows: false,
    follow_main_hide: true,
  });
  config.sets.forEach((s, i) => (s.order = i));
}
applyOnboardingQuery(mockConfig);

const mockWindows = [
  { title: "微信", hwnd: 101, process: "WeChat.exe", PID: 2001, path: "C:\\WeChat.exe" },
  { title: "文件传输助手", hwnd: 102, process: "WeChat.exe", PID: 2001, path: "C:\\WeChat.exe" },
  { title: "王者荣耀", hwnd: 201, process: "TiMi.exe", PID: 3002, path: "D:\\Games\\TiMi.exe" },
  { title: "记事本", hwnd: 301, process: "notepad.exe", PID: 4003, path: "C:\\Windows\\notepad.exe" },
  { title: "此电脑", hwnd: 401, process: "explorer.exe", PID: 5004, path: "C:\\Windows\\explorer.exe" },
];

/** mock 下各工作区的临时窗口：启用期间新开、没被规则认领的窗口。 */
const mockTemporary = [
  {
    deck_id: "default",
    windows: [
      { hwnd: 301, title: "记事本", process: "notepad.exe", path: "C:\\Windows\\notepad.exe", visible: true },
      { hwnd: 302, title: "无标题 - 画图", process: "mspaint.exe", path: "C:\\Windows\\System32\\mspaint.exe", visible: true },
    ],
  },
  {
    deck_id: "deck-work",
    windows: [
      { hwnd: 601, title: "计算器", process: "CalculatorApp.exe", path: "", visible: false },
    ],
  },
];

/** 已被规则认领或已常驻的窗口不再算临时窗口，与核心一致。 */
function mockTemporaryGroups(config) {
  const groups = [...(config.decks ?? []), ...(config.sets ?? [])];
  const claimed = new Set(
    [
      ...(config.pinned_windows ?? []),
      ...groups.flatMap((d) => d.window_rules ?? []),
    ].map((r) => r.hwnd),
  );
  // 进程规则按名字或路径认领同一程序的所有窗口；正则不模拟
  const procs = groups.flatMap((d) => d.process_rules ?? []).filter((r) => r.regex == null);
  const byProcess = (w) =>
    procs.some((r) =>
      r.by_name || !r.path
        ? (r.process ?? "").toLowerCase() === (w.process ?? "").toLowerCase()
        : !!w.path && r.path.toLowerCase() === w.path.toLowerCase(),
    );
  return mockTemporary
    .map((g) => ({ ...g, windows: g.windows.filter((w) => !claimed.has(w.hwnd) && !byProcess(w)) }))
    .filter((g) => g.windows.length > 0);
}

/**
 * 地址栏加 ?guard=unsupported：给「会议模式」一份更高版本写下的访问密码，看界面如何如实显示。
 */
if (new URLSearchParams(globalThis.location?.search ?? "").get("guard") === "unsupported") {
  mockConfig.decks[2].guard = { method: "hello", salt: "", hash: "", rounds: 0, length: 0 };
}

/** mock 下的核心监控状态。 */
let mockMonitoring = true;
/** mock 下处于隐藏状态的窗口组。 */
let mockHiddenSets = ["set-music"];
/** mock 下「磁盘上」的配置：save_config 存下，load_config 读回，状态查询据此回报。 */
let savedConfig = mockConfig;
/** mock 下核心自行写配置的次数。 */
let mockRev = 0;

// ---- 访问密码 ----
// 预览里没有核心，也就没有密码窗口：等密码的状态维持几秒后自动通过；
// 地址栏加 ?auth=cancel 则按用户取消处理。

const AUTH_MS = 4000;
let mockAuthPending = false;
/** 本次预览里输对过的密码的哈希。 */
const mockUnlocked = new Set();

const groupsIn = (config) => [...(config.decks ?? []), ...(config.sets ?? [])];
const guardIn = (config, id) => groupsIn(config).find((g) => g.id === id)?.guard;

/** 进入等密码状态；返回的 promise 在有结果后给出是否通过。 */
function mockAuth() {
  mockAuthPending = true;
  const cancel = new URLSearchParams(location.search).get("auth") === "cancel";
  return new Promise((resolve) => {
    setTimeout(() => {
      mockAuthPending = false;
      resolve(!cancel);
    }, AUTH_MS);
  });
}

/** 同核心：把 `id` 设为启用工作区并写回配置。 */
function mockSwitch(id) {
  savedConfig = { ...savedConfig, active_deck: id };
  mockRev++;
}

async function mockHash(salt, steps) {
  const data = new TextEncoder().encode([salt, ...steps].join("\n"));
  const digest = await crypto.subtle.digest("SHA-256", data);
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** 同后端 `breaks_guard`：动了没解锁的密码就不让存。 */
function mockBreaksGuard(next) {
  return groupsIn(savedConfig).some(
    (g) =>
      g.guard && guardIn(next, g.id)?.hash !== g.guard.hash && !mockUnlocked.has(g.guard.hash),
  );
}

/** 退出或重启：有受保护的窗口藏着时先等密码，同后端等到有结果才返回。 */
async function mockLeave() {
  const locked = (savedConfig.sets ?? []).some((s) => s.guard && mockHiddenSets.includes(s.id));
  if (locked && !(await mockAuth())) throw ERR_AUTH_CANCELLED;
  return true;
}

/** 启用工作区的自动隐藏生效值：全局配置叠上它的覆盖项。 */
function activeAutoHide(config) {
  const deck = config.decks?.find((d) => d.id === config.active_deck);
  return !!resolveScope(deck?.overrides, config.global_scope).auto_hide_enabled;
}

/** mock 下的开机自启状态（有状态，供预览联动 UI）。 */
let mockAutostart = false;
let mockAutostartAdmin = false;
let mockAlwaysAdmin = false;
/** mock 下的能效统计；重置按钮在预览里也能看出效果。 */
let mockPowerStats = {
  schema: 1,
  since: Math.floor(Date.now() / 1000) - 86400 * 30,
  updated_at: Math.floor(Date.now() / 1000),
  freeze_count: 1284,
  efficiency_count: 932,
  // 与次数对得上：每次平均隐藏 45 分钟。
  freeze_seconds: 1284 * 2700,
  efficiency_seconds: 932 * 2700,
  memory_freed_bytes: 1024 ** 3 * 46.2,
};

export function mockInvoke(cmd, args) {
  switch (cmd) {
    case "load_config":
    return { config: structuredClone(savedConfig), fallback: null, schema_note: null };
    case "list_windows":
    return structuredClone(mockWindows);
    case "window_icons":
    return {};
    case "autostart_status":
    return { enabled: mockAutostart, method: mockAutostart ? "task" : null, admin: mockAutostart ? mockAutostartAdmin : null };
    case "always_admin_status":
    return mockAlwaysAdmin ? "ready" : "missing";
    case "set_always_admin":
    mockAlwaysAdmin = !!args?.enabled;
    return true;
    case "core_status":
    return {
      running: true,
      hidden: false,
      elevated: false,
      monitoring: mockMonitoring,
      auto_hide_enabled: activeAutoHide(savedConfig),
      active_deck: savedConfig.active_deck,
      hidden_sets: [...mockHiddenSets],
      config_rev: mockRev,
      auth_pending: mockAuthPending,
    };
    case "toggle_set": {
      const hidden = mockHiddenSets.includes(args?.id);
      const show = () => (mockHiddenSets = mockHiddenSets.filter((x) => x !== args.id));
      if (hidden && guardIn(savedConfig, args.id)) {
        mockAuth().then((ok) => ok && show());
        return { outcome: AUTH_REQUIRED, hidden_sets: null };
      }
      if (hidden) show();
      else mockHiddenSets = [...mockHiddenSets, args.id];
      return { outcome: "done", hidden_sets: [...mockHiddenSets] };
    }
    case "switch_deck":
    if (guardIn(savedConfig, args?.id)) {
      mockAuth().then((ok) => ok && mockSwitch(args.id));
      return AUTH_REQUIRED;
    }
    mockSwitch(args?.id);
    return "done";
    case "guard_create": {
      const salt = crypto.randomUUID().replaceAll("-", "");
      const length = args.method === "keys" ? args.steps.length : 0;
      return mockHash(salt, args.steps).then((hash) => ({
        method: args.method,
        salt,
        hash,
        rounds: 1,
        length,
      }));
    }
    case "guard_verify": {
      const guard = guardIn(savedConfig, args?.groupId);
      if (!guard) return true;
      return mockHash(guard.salt, args.steps).then((hash) => {
        if (hash === guard.hash) mockUnlocked.add(hash);
        return hash === guard.hash;
      });
    }
    case "temporary_windows":
    return structuredClone(mockTemporaryGroups(savedConfig));
    case "save_config":
    if (args?.config) {
      if (mockBreaksGuard(args.config)) throw ERR_GUARD_LOCKED;
      const before = savedConfig.active_deck;
      savedConfig = structuredClone(args.config);
      const target = savedConfig.active_deck;
      // 同核心：换到受保护的工作区要先过密码，启用工作区先改回去。
      if (target !== before && guardIn(savedConfig, target)) {
        mockSwitch(before);
        mockAuth().then((ok) => ok && mockSwitch(target));
        return { outcome: AUTH_REQUIRED, message: null };
      }
    }
    return { outcome: "done", message: null };
    case "set_hotkeys_enabled":
    mockMonitoring = !!args?.enabled;
    return true;
    case "start_core":
    return true;
    case "restart_core":
    case "quit_core":
    return mockLeave();
    case "pssuspend_available":
    return false;
    case "power_stats":
    return structuredClone(mockPowerStats);
    case "reset_power_stats":
    mockPowerStats = {
      schema: 1,
      since: Math.floor(Date.now() / 1000),
      updated_at: Math.floor(Date.now() / 1000),
      freeze_count: 0,
      efficiency_count: 0,
      freeze_seconds: 0,
      efficiency_seconds: 0,
      memory_freed_bytes: 0,
    };
    return null;
    // 预览环境拿不到键盘布局，界面回落显示位置名。
    case "key_labels":
    return {};
    // 预览环境注册不了全局热键，一律报空闲。
    case "hotkey_taken":
    return false;
    case "whitelist_builtins":
    return [{ key: "core", names: ["ZoneDeck.exe", "core.exe"] }];
    // 预览环境没有 regex crate，用 JS 近似；真实判定在后端。
    case "regex_breadth":
    return (args?.patterns ?? []).map((p) => {
        try {
          const re = new RegExp(p);
          return ["", "文档 A", "C:\\Program Files\\a.exe", "窗口", "abc123"].filter((s) =>
            re.test(s),
          ).length * 40;
        } catch {
          return null;
        }
    });
    // 浏览器预览没法真的去屏幕上指窗口，回一个固定的假窗口演示流程。
    case "pick_window":
    return structuredClone(mockWindows[3]);
    // 检查器是纯 Win32 交互，预览环境里空转。
    case "inspect_window":
    return null;
    case "startup_action":
    return null;
    // 浏览器预览没有 DWM，一律走不透明底色。
    case "backdrop_kind":
    return "solid";
    case "set_autostart":
    mockAutostart = !!args?.enabled;
    mockAutostartAdmin = !!args?.admin;
    return true;
    case "show_windows":
    case "hide_windows":
    case "show_all_windows":
    return "done";
    case "open_log_dir":
    case "open_program_dir":
    return null;
    case "app_info":
    return {
      name: "ZoneDeck",
      version: "3.0.0",
      website: "https://github.com/IvanHanloth/ZoneDeck",
      author: "Ivan Hanloth",
      email: "ivan@hanloth.com",
      blog: "https://blog.ivan-hanloth.cn/",
      license: "GPL-3.0-only",
    };
    case "verhub_project_links":
    return {
      name: "ZoneDeck",
      website_url: "https://zonedeck.ivan-hanloth.cn/",
      repo_url: "https://github.com/IvanHanloth/ZoneDeck",
      docs_url: "https://zonedeck.ivan-hanloth.cn/guide/",
      author: "Ivan Hanloth",
      author_homepage_url: "https://www.ivan-hanloth.cn/",
      locale: args?.locale ?? null,
      fetched_at: Math.floor(Date.now() / 1000),
    };
    case "verhub_check_update":
    return {
      should_update: false,
      required: false,
      reason_codes: [],
      current_version: "3.0.0",
      latest_version: null,
      target_version: null,
    };
    case "verhub_versions": {
      const ver = (version, title, content, extra = {}) => ({
        id: `mock-${version}`,
        version,
        comparable_version: version,
        title,
        content,
        download_url: null,
        download_links: [],
        forced: false,
        is_latest: false,
        is_preview: false,
        is_milestone: false,
        is_deprecated: false,
        published_at: Math.floor(Date.now() / 1000),
        ...extra,
      });
      return [
        ver("3.1.0", "预览", "- 仅预览环境可见的更新版本", { is_preview: true }),
        ver("3.0.0", "全新界面与核心", "### 新增\n- **鼠标按键触发**\n- 崩溃恢复\n- 进程冻结\n\n### 修复\n- 若干问题", { is_latest: true, is_milestone: true }),
        ver("2.1.0", null, "- 支持多显示器\n- 修复热键偶发失效"),
        ver("2.0.4", null, "- 修复托盘图标丢失"),
      ];
    }
    case "verhub_announcements": {
      // 按 locale 取译文、缺译文回落默认内容，与服务端一致。
      const texts = {
        "zh-CN": {
          title: "ZoneDeck 3.0 发布",
          content: "全新界面与核心，**鼠标按键触发**、崩溃恢复、进程冻结。详见 [更新日志](https://zonedeck.ivan-hanloth.cn/changelog/)。",
        },
        en: {
          title: "ZoneDeck 3.0 is out",
          content: "A new UI and core: **mouse button triggers**, crash recovery, process freezing. See the [changelog](https://zonedeck.ivan-hanloth.cn/changelog/).",
        },
        "zh-TW": {
          title: "ZoneDeck 3.0 發布",
          content: "全新介面與核心，**滑鼠按鍵觸發**、當機還原、處理程序凍結。詳見 [更新日誌](https://zonedeck.ivan-hanloth.cn/changelog/)。",
        },
      };
      return [
        {
          id: "mock-1",
          ...(texts[args?.locale] ?? texts["zh-CN"]),
          is_pinned: true,
          is_hidden: false,
          author: "Ivan Hanloth",
          published_at: Date.now(),
        },
      ];
    }
    case "verhub_feedback_options":
    return { github_forward_available: true, contact_required_for_forward: true };
    // 预览环境不联网，埋点一律空转。
    case "analytics_track":
    case "analytics_set_consent":
    case "analytics_flush":
    case "verhub_submit_feedback":
    case "verhub_upload_log":
    case "verhub_listen_surveys":
    case "verhub_submit_survey":
    case "verhub_dismiss_survey":
    case "open_external":
    return null;
    case "log_dates":
    return [0, 1, 2].map(mockLogDate);
    case "read_log": {
      const days = args?.date ? [args.date] : [2, 1, 0].map(mockLogDate);
      return { entries: days.flatMap(mockLogDay), truncated: !args?.date };
    }
    case "current_session_log":
    return [
      "[mock] 2026-07-14 12:00:00 [START] 核心启动 3.1.0（配置 schema v3.0.0.0，日志等级 warn）",
      "[mock] 2026-07-14 12:00:05 [WARN] 这是预览环境的假日志",
    ].join("\n");
    default:
    return null;
  }
}

/** n 天前的本地日期，`YYYY-MM-DD`。 */
function mockLogDate(n) {
  const d = new Date();
  d.setDate(d.getDate() - n);
  return d.toLocaleDateString("sv-SE");
}

/** 一天的假日志；今天的条数多于一屏渲染上限，用来看「显示更早的」。 */
function mockLogDay(date) {
  const at = (n) => new Date(n * 1000).toISOString().slice(11, 19);
  const entry = (n, tag, message) => ({ date, time: at(n), tag, message });
  const details = Array.from({ length: date === mockLogDate(0) ? 1200 : 20 }, (_, i) =>
    entry(32410 + i * 7, i % 9 ? "DEBUG" : "INFO", `隐藏窗口 notepad.exe（句柄 0x${(4096 + i).toString(16)}，PID ${1000 + i}），触发来源：热键`),
  );
  return [
    entry(32400, "START", "核心启动 4.0.0（配置 schema v3.3.2.0，日志等级 debug）｜数据目录: %USERPROFILE%\\AppData\\Roaming\\ZoneDeck（安装版）"),
    ...details,
    entry(50000, "WARN", "热键 Ctrl+Q 注册失败：已被其他程序占用 (crates\\agent\\src\\hotkeys.rs:88)"),
    entry(50005, "ERROR", "程序发生崩溃 (panic): 预览用的多行记录\n第二行内容 @ src\\main.rs:1:1"),
    entry(50010, "EXIT", "核心正常退出（托盘菜单）"),
  ];
}
