import {beforeEach, describe, expect, it, vi} from "vitest";

/** 记下发给后端的每条命令，断言写没写盘、什么时候取的核心状态。 */
const mockCalls = [];
/** 核心回报的状态，用例里按需改。 */
let mockStatus = {running: true, config_rev: 3, active_deck: "a", auto_hide_enabled: false};
/** 「磁盘上」的配置。 */
let mockDisk = null;
/** regex_breadth 的应答：命中数超过 100 即判为过宽。 */
let mockBreadth = 0;
const DONE = {outcome: "done", message: null};
/** save_config 的应答：返回结果，或抛出错误代号。 */
let mockSave = () => DONE;

vi.mock("../ipc/index.js", () => ({
  IN_TAURI: false,
  invoke: (cmd, args) => {
    mockCalls.push(cmd);
    switch (cmd) {
      case "core_status":
        return Promise.resolve(structuredClone(mockStatus));
      case "load_config":
        return Promise.resolve({config: structuredClone(mockDisk)});
      case "save_config":
        try {
          const outcome = mockSave(args.config);
          mockDisk = structuredClone(args.config);
          return Promise.resolve(outcome);
        } catch (e) {
          return Promise.reject(e);
        }
      case "regex_breadth":
        return Promise.resolve((args?.patterns ?? []).map(() => mockBreadth));
      default:
        return Promise.resolve(null);
    }
  },
}));

const {app} = await import("./app.svelte.js");
const {t} = await import("./i18n.svelte.js");
const {hideToast, toastState} = await import("./toast.svelte.js");
const {sanitizeConfig} = await import("../ui/sanitize.js");
const {
  acknowledgeBroadRegex,
  flushSave,
  resetTrackingBaseline,
  scheduleSave,
  switchHeld,
  syncConfigFromCore,
} = await import("./save.svelte.js");

const config = () => ({
  active_deck: "a",
  hotkey: {hide_hotkey: "Ctrl+Q"},
  setting: {hide_current: true, auto_hide_enabled: false, auto_hide_time: 5, log_retention_days: 7},
  global_scope: {hide_current: true, auto_hide_enabled: false, auto_hide_time: 5},
  decks: [{id: "a", name: "", hotkey: "", order: 0, window_rules: [], process_rules: [], overrides: {}}],
  window_rules: [],
  process_rules: [],
  whitelist: [],
  verhub: {analytics: false},
});

const status = (rev) => ({running: true, config_rev: rev, active_deck: "a", auto_hide_enabled: false});
const saves = () => mockCalls.filter((c) => c === "save_config").length;

/** 存一次盘：安排一次自动保存并立即落盘，返回是否成功。 */
function save() {
  scheduleSave();
  return flushSave();
}

beforeEach(async () => {
  hideToast();
  app.broadRegex = null;
  app.errorReport = null;
  app.broadPatterns = new Set();
  mockBreadth = 0;
  mockSave = () => DONE;
  mockStatus = status(3);
  mockDisk = config();
  app.config = config();
  // 核心离线一次，清掉上一个用例留下的对齐点。
  await syncConfigFromCore({running: false, config_rev: 0});
  resetTrackingBaseline(sanitizeConfig(config()));
  mockCalls.length = 0;
});

describe("syncConfigFromCore", () => {
  it("内容相同时不替换界面副本，键序不同也一样", async () => {
    const before = app.config;
    mockDisk = {verhub: {analytics: false}, ...config()};
    await syncConfigFromCore(status(4));
    expect(app.config).toBe(before);
  });

  it("核心改过配置时整份重读", async () => {
    mockDisk.setting.hide_current = false;
    await syncConfigFromCore(status(4));
    expect(app.config.setting.hide_current).toBe(false);
  });
});

describe("自动保存", () => {
  it("界面没有改动时不写盘，也不报「请重做刚才的修改」", async () => {
    await syncConfigFromCore(status(3));
    // 核心又写了一次配置，界面这边什么都没改。
    mockStatus = status(5);
    expect(await save()).toBe(true);
    expect(saves()).toBe(0);
    expect(mockCalls).not.toContain("core_status");
    expect(toastState.visible).toBe(false);
  });

  it("有改动就写盘", async () => {
    await syncConfigFromCore(status(3));
    app.config.setting.hide_current = false;
    expect(await save()).toBe(true);
    expect(saves()).toBe(1);
    expect(mockDisk.setting.hide_current).toBe(false);
  });

  it("有改动且核心写过配置：拦下保存、重读并提示", async () => {
    await syncConfigFromCore(status(3));
    app.config.setting.hide_current = false;
    mockStatus = status(4);
    mockDisk.setting.auto_hide_enabled = true;
    expect(await save()).toBe(false);
    expect(saves()).toBe(0);
    expect(toastState).toMatchObject({message: t("state.coreChangedConfig"), error: true});
    // 重读回核心写下的内容，下一次保存不再被拦。
    expect(app.config.setting.auto_hide_enabled).toBe(true);
    app.config.setting.hide_current = false;
    expect(await save()).toBe(true);
    expect(saves()).toBe(1);
  });

  it("核心离线时不拦", async () => {
    await syncConfigFromCore(status(3));
    mockStatus = {running: false, config_rev: 0, active_deck: "", auto_hide_enabled: false};
    app.config.setting.hide_current = false;
    expect(await save()).toBe(true);
    expect(saves()).toBe(1);
  });

  it("核心重启后版本归零：按新实例重新对齐，不丢改动", async () => {
    await syncConfigFromCore(status(3));
    app.config.setting.hide_current = false;
    mockStatus = status(0);
    expect(await save()).toBe(true);
    expect(saves()).toBe(1);
    // 已对齐到新实例：下一次改动照常写盘。
    app.config.setting.auto_hide_enabled = true;
    expect(await save()).toBe(true);
    expect(saves()).toBe(2);
  });

  it("核心重启后新实例已写过盘：拦下保存、重读并提示", async () => {
    await syncConfigFromCore(status(7));
    app.config.setting.hide_current = false;
    // 新实例的版本从头数起，且它已经自行写过一次配置。
    mockStatus = status(2);
    mockDisk.setting.auto_hide_enabled = true;
    expect(await save()).toBe(false);
    expect(saves()).toBe(0);
    expect(toastState).toMatchObject({message: t("state.coreChangedConfig"), error: true});
    expect(app.config.setting.auto_hide_enabled).toBe(true);
    // 已对齐到新实例：重做的改动照常写盘。
    app.config.setting.hide_current = false;
    expect(await save()).toBe(true);
    expect(saves()).toBe(1);
  });

  it("核心重启后重读磁盘失败：拦下保存并报错，不静默丢改动", async () => {
    await syncConfigFromCore(status(7));
    app.config.setting.hide_current = false;
    mockStatus = status(2);
    mockDisk = null;
    expect(await save()).toBe(false);
    expect(saves()).toBe(0);
    expect(app.errorReport).toMatchObject({message: t("state.saveFailed")});
  });

  it("动了没输对密码的访问密码被后端拒绝：界面恢复成磁盘上的样子，不再重试", async () => {
    const guard = {method: "text", salt: "0", hash: "0", rounds: 1, length: 0};
    mockDisk.decks[0].guard = guard;
    await syncConfigFromCore(status(4));
    mockStatus = status(4);
    delete app.config.decks[0].guard;
    mockSave = () => {
      throw "guard_locked";
    };
    expect(await save()).toBe(false);
    expect(toastState).toMatchObject({message: t("guard.saveRejected"), error: true});
    expect(app.errorReport).toBeNull();
    expect(app.config.decks[0].guard).toEqual(guard);
    // 换回磁盘内容引出的那次自动保存没有要写的改动，到此为止。
    expect(await save()).toBe(true);
    expect(saves()).toBe(1);
  });

  it("核心把启用工作区改回去等密码：界面跟上，之后的保存不再把它推过去", async () => {
    mockDisk.decks.push({id: "b", name: "", hotkey: "", order: 1, window_rules: [], process_rules: [], overrides: {}});
    await syncConfigFromCore(status(4));
    mockStatus = status(4);
    app.config.active_deck = "b";
    mockSave = () => ({outcome: "auth_required", message: null});
    expect(await save()).toBe(true);
    expect(toastState.message).toBe(t("guard.pending"));
    // 核心：改回原工作区并落盘，版本加一。
    mockDisk.active_deck = "a";
    mockStatus = status(5);
    expect(await syncConfigFromCore(mockStatus)).toBe(false);
    expect(app.config.active_deck).toBe("a");
    mockSave = () => DONE;
    expect(await save()).toBe(true);
    expect(saves()).toBe(1);
    app.config.setting.hide_current = false;
    expect(await save()).toBe(true);
    expect(mockDisk.active_deck).toBe("a");
  });

  it("核心要不了密码：算已落盘并说明原因，不重试；界面安静地跟着改回去", async () => {
    mockDisk.decks.push({id: "b", name: "", hotkey: "", order: 1, window_rules: [], process_rules: [], overrides: {}});
    await syncConfigFromCore(status(4));
    mockStatus = status(4);
    app.config.active_deck = "b";
    mockSave = () => ({outcome: "done", message: "当前版本不支持这种验证方式"});
    expect(await save()).toBe(true);
    expect(toastState).toMatchObject({message: "当前版本不支持这种验证方式", error: true});
    expect(app.errorReport).toBeNull();
    expect(switchHeld()).toBe(true);
    expect(await save()).toBe(true);
    expect(saves()).toBe(1);
    mockDisk.active_deck = "a";
    expect(await syncConfigFromCore(status(5))).toBe(false);
    expect(app.config.active_deck).toBe("a");
    expect(switchHeld()).toBe(false);
    // 此后核心真的切换了，照常告知。
    mockDisk.active_deck = "b";
    expect(await syncConfigFromCore({...status(6), active_deck: "b"})).toBe(true);
  });

  it("没换工作区的保存带回说明：只提示，之后核心切换照常告知", async () => {
    mockDisk.decks.push({id: "b", name: "", hotkey: "", order: 1, window_rules: [], process_rules: [], overrides: {}});
    await syncConfigFromCore(status(4));
    mockStatus = status(4);
    app.config.setting.hide_current = false;
    mockSave = () => ({outcome: "done", message: "重新加载配置失败"});
    expect(await save()).toBe(true);
    expect(toastState.message).toBe("重新加载配置失败");
    expect(switchHeld()).toBe(false);
    mockDisk.active_deck = "b";
    expect(await syncConfigFromCore({...status(5), active_deck: "b"})).toBe(true);
  });

  it("核心状态在「正则过宽」弹窗之后才取", async () => {
    await syncConfigFromCore(status(3));
    mockBreadth = 200;
    app.config.decks[0].window_rules = [{title: "", regex: ".*", include_untitled: false, include_background: false}];
    const done = save();
    await vi.waitFor(() => expect(app.broadRegex).not.toBeNull());
    expect(mockCalls).not.toContain("core_status");
    // 弹窗期间核心写了一次配置。
    mockStatus = status(4);
    acknowledgeBroadRegex();
    expect(await done).toBe(false);
    expect(saves()).toBe(0);
    expect(toastState.message).toBe(t("state.coreChangedConfig"));
  });
});
