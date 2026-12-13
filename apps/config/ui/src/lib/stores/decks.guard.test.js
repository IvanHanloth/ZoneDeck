import {beforeEach, describe, expect, it, vi} from "vitest";

/** 发给后端的命令，依次记下。 */
const calls = [];
/** 各命令的应答，用例里按需改；函数抛出即当作失败。 */
let replies = {};
let mockStatus;

vi.mock("../ipc/index.js", () => ({
  IN_TAURI: false,
  invoke: async (cmd, args) => {
    calls.push(args?.id ? `${cmd}:${args.id}` : cmd);
    if (cmd === "core_status") return structuredClone(mockStatus);
    return replies[cmd]?.(args) ?? null;
  },
}));

const {app} = await import("./app.svelte.js");
const {t} = await import("./i18n.svelte.js");
const {hideToast, toastState} = await import("./toast.svelte.js");
const {isSetHidden, removeDeck, switchDeck, toggleSet} = await import("./decks.svelte.js");
const {quitCore} = await import("./core.svelte.js");
const {flushSave, resetTrackingBaseline, syncConfigFromCore} = await import("./save.svelte.js");

const guard = {method: "text", salt: "0", hash: "0", rounds: 1, length: 0};
const group = (id, extra = {}) => ({id, name: id, hotkey: "", order: 0, window_rules: [], process_rules: [], overrides: {}, ...extra});

beforeEach(async () => {
  // 上一个用例没等完的保存与提示先收尾，再清掉它留下的对齐点与比较基线。
  await flushSave();
  await new Promise((resolve) => setTimeout(resolve));
  await syncConfigFromCore({running: false, config_rev: 0});
  resetTrackingBaseline(null);
  hideToast();
  app.errorReport = null;
  replies = {};
  mockStatus = {running: true, config_rev: 0, active_deck: "a", auto_hide_enabled: false, hidden_sets: ["s", "p"], auth_pending: false};
  app.status = structuredClone(mockStatus);
  app.config = {
    active_deck: "a",
    setting: {},
    global_scope: {auto_hide_enabled: false},
    decks: [group("a"), group("b", {guard}), group("c")],
    sets: [group("s", {guard}), group("p")],
    window_rules: [],
    process_rules: [],
  };
  calls.length = 0;
});

describe("switchDeck", () => {
  it("没设密码的照旧改配置", () => {
    expect(switchDeck("c")).toBe(true);
    expect(app.config.active_deck).toBe("c");
  });

  it("设了密码的交给核心切换，配置与界面都不先动", async () => {
    replies.switch_deck = () => "auth_required";
    expect(switchDeck("b")).toBe(false);
    await vi.waitFor(() => expect(toastState.message).toBe(t("guard.pending")));
    expect(calls).toContain("switch_deck:b");
    expect(app.config.active_deck).toBe("a");
  });

  it("核心没在运行时没有窗口可守，照旧改配置", () => {
    app.status.running = false;
    expect(switchDeck("b")).toBe(true);
    expect(app.config.active_deck).toBe("b");
  });

  it("以为核心没在运行、它却按住了切换：不说「已切换到」，只留核心给的原因，界面跟着改回", async () => {
    app.status.running = false;
    const disk = JSON.parse(JSON.stringify(app.config));
    const seen = [];
    replies.save_config = () => {
      seen.push(toastState.visible && toastState.message);
      mockStatus.config_rev = 1;
      return {outcome: "done", message: "没法验证密码"};
    };
    replies.load_config = () => ({config: structuredClone(disk)});
    expect(switchDeck("b")).toBe(true);
    await vi.waitFor(() => expect(app.config.active_deck).toBe("a"));
    expect(seen).not.toContain(t("home.switched", {name: "b"}));
    expect(toastState).toMatchObject({message: "没法验证密码", error: true});
  });

  it("核心确实没在运行：存好之后才说已切换", async () => {
    app.status.running = false;
    mockStatus.running = false;
    replies.save_config = () => ({outcome: "done", message: null});
    switchDeck("b");
    expect(toastState.visible).toBe(false);
    await vi.waitFor(() => expect(toastState.message).toBe(t("home.switched", {name: "b"})));
  });
});

describe("toggleSet", () => {
  it("核心在等密码：状态不变，只提示", async () => {
    replies.toggle_set = () => ({outcome: "auth_required", hidden_sets: null});
    await toggleSet("s");
    expect(isSetHidden("s")).toBe(true);
    expect(isSetHidden("p")).toBe(true);
    expect(toastState).toMatchObject({message: t("guard.pending"), error: false});
  });

  it("核心回绝时照它给的原因说明，状态不变", async () => {
    replies.toggle_set = () => {
      throw "当前版本不支持";
    };
    await toggleSet("s");
    expect(isSetHidden("s")).toBe(true);
    expect(toastState).toMatchObject({message: "当前版本不支持", error: true});
    await toggleSet("p");
    expect(toastState.message).toBe(t("sets.toggleFailed", {name: "p"}));
  });

  it("没设密码的照旧切换，以核心回报为准", async () => {
    replies.toggle_set = () => ({outcome: "done", hidden_sets: ["s"]});
    await toggleSet("p");
    expect(isSetHidden("p")).toBe(false);
  });
});

describe("removeDeck", () => {
  it("删启用中的：跳过设了密码的去启用下一个", () => {
    expect(removeDeck("a")).toBe(true);
    expect(app.config.active_deck).toBe("c");
  });

  it("其余都设了密码：不删并提示", () => {
    app.config.decks.splice(2, 1);
    expect(removeDeck("a")).toBe(false);
    expect(app.config.decks).toHaveLength(2);
    expect(toastState.message).toBe(t("guard.deleteActive"));
  });
});

describe("quitCore", () => {
  it("用户没通过验证：说明核心还在运行，不弹错误框", async () => {
    replies.quit_core = () => {
      throw "auth_cancelled";
    };
    await quitCore();
    expect(toastState).toMatchObject({message: t("guard.stillRunning"), error: true});
    expect(app.errorReport).toBeNull();
  });
});
