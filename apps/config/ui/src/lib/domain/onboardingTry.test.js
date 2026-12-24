import {describe, expect, it} from "vitest";
import { selfHideNotice,
  HIDDEN,
  RESTORED,
  WAITING,
  boundChips,
  comboKeys,
  middleDoubleClick,
  nextPhase,
} from "./onboardingTry.js";

describe("nextPhase", () => {
  it("stays waiting until the core reports hidden", () => {
    expect(nextPhase(WAITING, false)).toBe(WAITING);
    expect(nextPhase(WAITING, true)).toBe(HIDDEN);
  });

  it("counts as restored only after having been hidden", () => {
    expect(nextPhase(HIDDEN, true)).toBe(HIDDEN);
    expect(nextPhase(HIDDEN, false)).toBe(RESTORED);
    expect(nextPhase(RESTORED, false)).toBe(RESTORED);
  });

  it("goes back to hidden when pressed again after success", () => {
    expect(nextPhase(RESTORED, true)).toBe(HIDDEN);
  });
});

describe("boundChips", () => {
  it("lists programs first, then windows and patterns", () => {
    const {shown, extra} = boundChips({
      processes: [{process: "steam.exe", path: "C:/steam.exe"}],
      windows: [
        {title: "Bilibili", process: "msedge.exe", path: "C:/edge.exe"},
        {regex: "^Chat"},
      ],
    });
    expect(extra).toBe(0);
    expect(shown.map((c) => c.kind)).toEqual(["program", "window", "pattern"]);
    expect(shown.map((c) => c.label)).toEqual(["steam.exe", "Bilibili", "^Chat"]);
    expect(shown[0].path).toBe("C:/steam.exe");
    expect(new Set(shown.map((c) => c.key)).size).toBe(3);
  });

  it("caps the list and counts the rest", () => {
    const windows = Array.from({length: 9}, (_, i) => ({title: `w${i}`}));
    const {shown, extra} = boundChips({windows, processes: []}, 6);
    expect(shown).toHaveLength(6);
    expect(extra).toBe(3);
  });

  it("tolerates missing rules", () => {
    expect(boundChips(null)).toEqual({shown: [], extra: 0});
  });
});

describe("comboKeys", () => {
  it("splits a combo into keycaps", () => {
    expect(comboKeys("Ctrl+Q")).toEqual(["Ctrl", "Q"]);
    expect(comboKeys("")).toEqual([]);
    expect(comboKeys(undefined)).toEqual([]);
  });
});

describe("middleDoubleClick", () => {
  const setting = (middle, mouse_enabled = true) => ({mouse_enabled, mouse: {middle}});

  it("is on for a plain middle double-click", () => {
    expect(middleDoubleClick(setting({enabled: true, clicks: 2, modifiers: ""}))).toBe(true);
  });

  it("is off when disabled, not a double-click or needs modifiers", () => {
    expect(middleDoubleClick(setting({enabled: false, clicks: 2, modifiers: ""}))).toBe(false);
    expect(middleDoubleClick(setting({enabled: true, clicks: 3, modifiers: ""}))).toBe(false);
    expect(middleDoubleClick(setting({enabled: true, clicks: 2, modifiers: "Ctrl"}))).toBe(false);
    expect(middleDoubleClick(setting({enabled: true, clicks: 2, modifiers: ""}, false))).toBe(false);
    expect(middleDoubleClick(null)).toBe(false);
  });
});

describe("selfHideNotice", () => {
  const on = { hide_config_after_hide: true, hide_icon_after_hide: true, tray_enabled: true };

  it("引导窗口不跟着藏时不提示", () => {
    expect(selfHideNotice({ ...on, hide_config_after_hide: false })).toBe(null);
    expect(selfHideNotice(undefined)).toBe(null);
  });

  it("托盘图标真会跟着消失时才提它", () => {
    expect(selfHideNotice(on)).toBe("onboarding.try.selfHideTray");
    expect(selfHideNotice({ ...on, hide_icon_after_hide: false })).toBe("onboarding.try.selfHide");
    expect(selfHideNotice({ ...on, tray_enabled: false })).toBe("onboarding.try.selfHide");
  });
});
