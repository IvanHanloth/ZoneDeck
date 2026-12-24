import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  CONFIG_EVENTS,
  WATCHED,
  featureProps,
  listSizes,
  trackConfigChanges,
} from "./analytics.js";

// 拦下 IPC，好看清到底发了哪些事件。
const { calls } = vi.hoisted(() => ({ calls: [] }));
vi.mock("../ipc/index.js", () => ({
  IN_TAURI: false,
  invoke: (cmd, args) => {
    calls.push({ cmd, args });
    if (cmd === "core_status") {
      return Promise.resolve({
        running: false,
        hidden: false,
        elevated: false,
        monitoring: true,
        auto_hide_enabled: false,
      });
    }
    return Promise.resolve(null);
  },
}));

const { app } = await import("../stores/app.svelte.js");
const { PRIVACY_VERSION, markPrivacySeen, privacyNoticeDue, reportOnboarding, setAnalyticsConsent } = await import(
  "../stores/telemetry.svelte.js"
);

const { finishOnboarding, markTried, openOnboarding } = await import("../stores/onboarding.svelte.js");

const tracked = (event) =>
  calls.filter((c) => c.cmd === "analytics_track" && c.args?.event === event);

/** 界面源码根目录，事件名从这里全量扫出。 */
const SRC = fileURLToPath(new URL("../..", import.meta.url));
const RUST = fileURLToPath(
  new URL("../../../../src-tauri/src/analytics.rs", import.meta.url),
);

/** Rust 侧登记的事件白名单。 */
function rustEvents() {
  const source = readFileSync(RUST, "utf8");
  const block = source.match(/pub const EVENTS: &\[&str\] = &\[([\s\S]*?)\];/);
  return [...block[1].matchAll(/"([a-z_]+)"/g)].map((m) => m[1]);
}

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return walk(path);
    return /\.(js|svelte)$/.test(path) && !path.endsWith(".test.js") ? [path] : [];
  });
}

/** 界面实际会上报的事件名：配置项表 + 各处的 track("…") 调用。 */
function usedEvents() {
  const names = new Set(CONFIG_EVENTS);
  for (const file of walk(SRC)) {
    const text = readFileSync(file, "utf8");
    for (const m of text.matchAll(/\btrack\(\s*"([a-z_]+)"/g)) names.add(m[1]);
  }
  return names;
}

describe("事件白名单", () => {
  it("界面上报的事件都在 Rust 侧登记过", () => {
    const registered = new Set(rustEvents());
    const missing = [...usedEvents()].filter((name) => !registered.has(name));
    expect(missing, "这些事件后端会丢弃，须先加进 analytics::EVENTS").toEqual([]);
  });

  it("Rust 侧登记的事件都还有人在用", () => {
    const used = usedEvents();
    const stale = rustEvents().filter((name) => !used.has(name));
    expect(stale, "界面已不再上报，从 analytics::EVENTS 里删掉").toEqual([]);
  });
});

describe("trackConfigChanges", () => {
  const base = () => ({
    setting: { language: "auto", freeze_after_hide: false },
    hotkey: { hide_hotkey: "" },
    whitelist: [{ process: "explorer.exe" }],
  });

  it("首次调用只登记基线，不把整份设置当成刚改过", () => {
    const config = base();
    expect(trackConfigChanges(null, config)).toBe(config);
  });

  it("没有配置时保留原基线", () => {
    const before = base();
    expect(trackConfigChanges(before, null)).toBe(before);
  });

  it("返回本次快照供下次比较", () => {
    const after = base();
    after.setting.language = "en";
    expect(trackConfigChanges(base(), after)).toBe(after);
  });
});

describe("trackConfigChanges：工作区级设置", () => {
  beforeEach(() => {
    calls.length = 0;
  });

  // 顶层 setting 是启用工作区的生效副本，只在界面切换工作区时整体改写。
  const config = () => ({
    active_deck: "a",
    hotkey: { hide_hotkey: "Ctrl+Q" },
    setting: { freeze_after_hide: false, mute_after_hide: true, hide_icon_after_hide: false, show_float_window: false },
    global_scope: { freeze_after_hide: false, mute_after_hide: true, hide_icon_after_hide: false },
    decks: [
      { id: "a", overrides: {} },
      { id: "b", overrides: { freeze_after_hide: true, mute_after_hide: false } },
    ],
  });
  const changed = () => tracked("setting_changed").map((c) => c.args.props);

  it("在界面切换工作区后保存，不产生 setting_changed", () => {
    const after = config();
    after.active_deck = "b";
    after.setting.freeze_after_hide = true;
    after.setting.mute_after_hide = false;
    trackConfigChanges(config(), after);
    expect(changed()).toEqual([]);
  });

  it("在工作区页修改冻结，产生一次", () => {
    const after = config();
    after.decks[0].overrides.freeze_after_hide = true;
    trackConfigChanges(config(), after);
    expect(changed()).toEqual([{ group: "power", item: "freeze", value: true }]);
  });

  it("改全局配置，按启用工作区的生效值上报；它单独设置了的项不报", () => {
    const after = config();
    after.active_deck = "b";
    const before = structuredClone(after);
    after.global_scope.mute_after_hide = false;
    after.global_scope.freeze_after_hide = true;
    trackConfigChanges(before, after);
    expect(changed()).toEqual([]);

    const onA = config();
    onA.global_scope.mute_after_hide = false;
    trackConfigChanges(config(), onA);
    expect(changed()).toEqual([{ group: "hide", item: "mute", value: false }]);
  });

  it("已移为全局的项仍按顶层比较", () => {
    const after = config();
    after.setting.show_float_window = true;
    after.hotkey.hide_hotkey = "F12";
    trackConfigChanges(config(), after);
    expect(changed()).toEqual([
      { group: "hide", item: "float_window", value: true },
      { group: "hotkey", item: "hide", value: "F12" },
    ]);
  });

  it("「同时隐藏托盘图标」随工作区，按启用工作区的覆盖上报", () => {
    const after = config();
    after.decks[0].overrides.hide_icon_after_hide = true;
    trackConfigChanges(config(), after);
    expect(changed()).toEqual([{ group: "hide", item: "hide_tray_icon", value: true }]);
  });
});

describe("featureProps", () => {
  const config = () => ({
    setting: {
      mute_after_hide: true,
      auto_hide_enabled: true,
      top_left_hide: true,
      bottom_right_hide: true,
      freeze_after_hide: true,
      power_scope: "tree",
      mouse: { left: { enabled: true }, right: { enabled: true }, middle: {} },
      tray_clicks: { left: "toggle", double: "menu", right: "settings" },
    },
    hotkey: { hide_hotkey: "Ctrl+Q", close_hotkey: "", hide_hook: true },
    window_rules: [{ title: "微信" }, { regex: "^记事本" }],
    process_rules: [{ process: "TiMi.exe" }],
    whitelist: [{ process: "explorer.exe" }, { regex: "steam.*" }],
  });

  it("规则与白名单只报条数，用正则的那些单独计数", () => {
    const p = featureProps(config());
    expect(p.window_rules).toBe(2);
    expect(p.window_regex).toBe(1);
    expect(p.process_rules).toBe(1);
    expect(p.process_regex).toBe(0);
    expect(p.whitelist).toBe(2);
    expect(p.whitelist_regex).toBe(1);
  });

  it("窗口标题、进程名与正则式一个都不出现在属性里", () => {
    const json = JSON.stringify(featureProps(config()));
    for (const leak of ["微信", "记事本", "TiMi.exe", "explorer.exe", "steam"]) {
      expect(json, leak).not.toContain(leak);
    }
  });

  it("热键报实际组合，没设的报 none", () => {
    const p = featureProps(config());
    expect(p.combo_hide).toBe("Ctrl+Q");
    expect(p.combo_close).toBe("none");
    expect(p.hooks).toBe(1);
    expect(p.intercepts).toBe(0);
  });

  it("触发方式只报启用的个数", () => {
    const p = featureProps(config());
    expect(p.corners).toBe(2);
    expect(p.mouse_triggers).toBe(2);
  });

  it("静音归在隐藏选项里", () => {
    expect(featureProps(config()).mute).toBe(true);
    const entry = WATCHED.find(([path]) => path === "setting.mute_after_hide");
    expect(entry?.[1]).toBe("hide");
  });

  it("缺字段时回落默认，不抛错", () => {
    const p = featureProps({});
    expect(p.window_rules).toBe(0);
    expect(p.combo_hide).toBe("none");
    expect(p.freeze_scope).toBe("self");
    expect(p.locale).toBe("unknown");
  });
});

describe("setAnalyticsConsent", () => {
  beforeEach(() => {
    calls.length = 0;
    app.config = {
      setting: {},
      hotkey: {},
      verhub: { analytics: null, analytics_consent_sent: false },
    };
  });

  it("同意的那一刻报一次", async () => {
    await setAnalyticsConsent(true, "first_run");
    expect(tracked("analytics_consent")).toHaveLength(1);
    expect(app.config.verhub.analytics_consent_sent).toBe(true);
  });

  it("同一台设备反复开关不再重复报", async () => {
    await setAnalyticsConsent(true, "first_run");
    await setAnalyticsConsent(false, "settings");
    await setAnalyticsConsent(true, "settings");
    await setAnalyticsConsent(false, "settings");
    await setAnalyticsConsent(true, "settings");
    expect(tracked("analytics_consent")).toHaveLength(1);
  });

  it("已报过的设备重新启动也不会再报", async () => {
    app.config.verhub = { analytics: true, analytics_consent_sent: true };
    await setAnalyticsConsent(true, "settings");
    expect(tracked("analytics_consent")).toHaveLength(0);
  });

  it("拒绝时一条都不发", async () => {
    await setAnalyticsConsent(false, "first_run");
    expect(calls.filter((c) => c.cmd === "analytics_track")).toHaveLength(0);
    expect(app.config.verhub.analytics_consent_sent).toBe(false);
  });
});

describe("隐私声明更新提示", () => {
  it("表过态、看过的版本又旧的用户提示一次", () => {
    for (const analytics of [true, false]) {
      app.config = { verhub: { analytics } };
      expect(privacyNoticeDue()).toBe(true);
      markPrivacySeen();
      expect(app.config.verhub.privacy_version).toBe(PRIVACY_VERSION);
      expect(app.config.verhub.analytics).toBe(analytics);
      expect(privacyNoticeDue()).toBe(false);
    }
  });

  it("新用户在征询弹窗里表态后不再另外提示", async () => {
    app.config = { verhub: { analytics: null } };
    expect(privacyNoticeDue()).toBe(false);
    await setAnalyticsConsent(true, "first_run");
    expect(privacyNoticeDue()).toBe(false);
  });
});

describe("清单变动与新功能的快照", () => {
  beforeEach(() => {
    calls.length = 0;
  });

  const group = (extra = {}) => ({
    id: "g",
    window_rules: [],
    process_rules: [],
    overrides: {},
    ...extra,
  });
  const config = () => ({
    active_deck: "a",
    setting: {},
    hotkey: {},
    decks: [group({ id: "a", window_rules: [{ title: "秘密" }] }), group({ id: "b" })],
    sets: [],
    whitelist: [],
    pinned_windows: [],
  });

  it("绑定按所有工作区与窗口组合计，切换工作区不算增删", () => {
    const after = config();
    after.active_deck = "b";
    trackConfigChanges(config(), after);
    expect(tracked("list_changed")).toEqual([]);
  });

  it("新建窗口组、加绑定、设访问密码各报一条，只带前后条数", () => {
    const after = config();
    after.sets.push(group({ id: "s", process_rules: [{ process: "a.exe" }], guard: { method: "keys" } }));
    trackConfigChanges(config(), after);
    const props = tracked("list_changed").map((c) => c.args.props);
    expect(props).toEqual([
      { list: "sets", from: 0, to: 1 },
      { list: "process_rules", from: 0, to: 1 },
      { list: "guards", from: 0, to: 1 },
    ]);
  });

  it("还没有工作区的旧配置按顶层的绑定数", () => {
    expect(listSizes({ window_rules: [{}, {}] }).window_rules).toBe(2);
  });

  it("快照报工作区、窗口组与访问密码的个数，不报名称与密码内容", () => {
    const cfg = config();
    cfg.decks[0].name = "机密项目";
    cfg.decks[0].hotkey = "Ctrl+1";
    cfg.decks[0].overrides = { freeze_after_hide: true, mute_after_hide: null };
    cfg.decks[1].guard = { method: "text", salt: "aa", hash: "bb" };
    cfg.sets.push(group({ id: "s", follow_main_hide: true, guard: { method: "keys" } }));
    cfg.hotkey.deck_cycle_hotkey = "Ctrl+Tab";
    const props = featureProps(cfg);
    expect(props).toMatchObject({
      decks: 2,
      sets: 1,
      deck_hotkeys: 1,
      decks_customized: 1,
      sets_follow_main: 1,
      guards_text: 1,
      guards_keys: 1,
      combo_deck_cycle: "Ctrl+Tab",
      combo_capture_deck: "none",
      onboarding: "done",
    });
    const text = JSON.stringify(props);
    for (const secret of ["机密项目", "aa", "bb"]) expect(text).not.toContain(`"${secret}"`);
  });

  it("快照报当前工作区的隐藏热键是否藏不到窗口", () => {
    const cfg = config();
    cfg.decks = [group({ id: "a" })];
    cfg.active_deck = "a";
    cfg.sets = [];
    cfg.global_scope = { hide_current: false };
    expect(featureProps(cfg).hide_unbound).toBe(true);
    cfg.decks[0].overrides = { hide_current: true };
    expect(featureProps(cfg).hide_unbound).toBe(false);
    cfg.decks[0].overrides = {};
    cfg.decks[0].window_rules = [{ title: "x" }];
    expect(featureProps(cfg).hide_unbound).toBe(false);
  });

  it("快照的属性个数在后端上限之内", () => {
    const max = Number(readFileSync(RUST, "utf8").match(/const PROPS_MAX: usize = (\d+);/)[1]);
    expect(Object.keys(featureProps(config())).length).toBeLessThanOrEqual(max);
  });
});

describe("引导结果里的绑定与试按", () => {
  const finish = (rules, phases) => {
    calls.length = 0;
    app.config = {
      verhub: { analytics: true },
      onboarding: { pending: "fresh" },
      setting: { hide_config_after_hide: true },
      active_deck: "a",
      decks: [{ id: "a", window_rules: [], process_rules: rules }],
      sets: [],
    };
    openOnboarding("fresh");
    phases.forEach(markTried);
    finishOnboarding();
    return tracked("onboarding_done")[0].args.props;
  };

  it("没绑也没试", () => {
    expect(finish([], ["waiting"])).toMatchObject({ bound: false, tried: "none", hide_config_window: true });
  });

  it("恢复成功之后再按不会抹掉，下一次引导从头记", () => {
    const rules = [{ process: "a.exe" }];
    expect(finish(rules, ["hidden", "restored", "hidden"])).toMatchObject({ bound: true, tried: "restored" });
    expect(finish(rules, ["hidden"])).toMatchObject({ tried: "hidden" });
  });
});

describe("reportOnboarding", () => {
  const summary = { variant: "fresh", outcome: "finished", last_step: "done" };

  beforeEach(() => {
    calls.length = 0;
  });

  it("用户还没表态时先留着，同意了才报", async () => {
    app.config = { verhub: {} };
    reportOnboarding(summary);
    expect(tracked("onboarding_done")).toEqual([]);
    await setAnalyticsConsent(true, "first_run");
    expect(tracked("onboarding_done").map((c) => c.args.props)).toEqual([summary]);
  });

  it("拒绝了就丢掉，之后再同意也不补报", async () => {
    app.config = { verhub: {} };
    reportOnboarding(summary);
    await setAnalyticsConsent(false, "first_run");
    await setAnalyticsConsent(true, "settings");
    expect(tracked("onboarding_done")).toEqual([]);
  });

  it("已经同意过的直接报", () => {
    app.config = { verhub: { analytics: true } };
    reportOnboarding(summary);
    expect(tracked("onboarding_done").length).toBe(1);
  });
});
