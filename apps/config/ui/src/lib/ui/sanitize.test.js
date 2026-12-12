import { describe, expect, it } from "vitest";

import {
  clampInt,
  DEFAULT_AUTO_HIDE_TIME,
  DEFAULT_MULTI_CLICK_MS,
  MAX_AUTO_HIDE_TIME,
  MIN_AUTO_HIDE_TIME,
  sanitizeConfig,
} from "./sanitize.js";

describe("clampInt", () => {
  it("清空输入产生的 null 回落默认值", () => {
    expect(clampInt(null, 1, 120, 5)).toBe(5);
  });

  it("NaN 与非数字回落默认值", () => {
    expect(clampInt(NaN, 1, 120, 5)).toBe(5);
    expect(clampInt("", 1, 120, 5)).toBe(5);
    expect(clampInt(undefined, 1, 120, 5)).toBe(5);
  });

  it("越界值钳到边界", () => {
    expect(clampInt(0, 1, 120, 5)).toBe(1);
    expect(clampInt(999, 1, 120, 5)).toBe(120);
  });

  it("小数取整，合法值原样保留", () => {
    expect(clampInt(2.6, 1, 120, 5)).toBe(3);
    expect(clampInt(15, 1, 120, 5)).toBe(15);
  });
});

describe("sanitizeConfig", () => {
  const config = (setting) => ({ setting });

  it("数字输入框清空后（null）保存不再失败：回落默认值", () => {
    const c = config({
      auto_hide_time: null,
      log_retention_days: null,
      mouse: {
        multi_click_ms: null,
        left: { enabled: true, clicks: null, modifiers: "" },
      },
    });
    sanitizeConfig(c);
    expect(c.setting.auto_hide_time).toBe(DEFAULT_AUTO_HIDE_TIME);
    expect(c.setting.log_retention_days).toBe(7);
    expect(c.setting.multi_click_ms).toBe(DEFAULT_MULTI_CLICK_MS);
    expect(c.setting.mouse.left.clicks).toBe(1);
    expect(c.setting.mouse.left.enabled).toBe(true);
  });

  it("越界数字被钳到合法范围", () => {
    const c = config({
      auto_hide_time: 99999,
      mouse: { multi_click_ms: 20, middle: { enabled: true, clicks: 9 } },
    });
    sanitizeConfig(c);
    expect(c.setting.auto_hide_time).toBe(MAX_AUTO_HIDE_TIME);
    expect(c.setting.multi_click_ms).toBe(150);
    expect(c.setting.mouse.middle.clicks).toBe(3);
  });

  it("合法配置原样保留", () => {
    const c = config({
      auto_hide_time: 15,
      log_retention_days: 0,
      mouse: { multi_click_ms: 500, right: { enabled: false, clicks: 2 } },
    });
    sanitizeConfig(c);
    expect(c.setting.auto_hide_time).toBe(15);
    expect(c.setting.log_retention_days).toBe(0);
    expect(c.setting.multi_click_ms).toBe(500);
    expect(c.setting.mouse.right.clicks).toBe(2);
  });

  it("config 或 setting 缺失时不抛错", () => {
    expect(() => sanitizeConfig(null)).not.toThrow();
    expect(() => sanitizeConfig({})).not.toThrow();
    expect(() => sanitizeConfig(config({ mouse: undefined }))).not.toThrow();
  });

  it("返回传入的同一对象，便于链式使用", () => {
    const c = config({ auto_hide_time: 5 });
    expect(sanitizeConfig(c)).toBe(c);
  });

  it("边界常量与输入框一致", () => {
    expect(MIN_AUTO_HIDE_TIME).toBe(1);
    expect(MAX_AUTO_HIDE_TIME).toBe(120);
  });
});

describe("sanitizeConfig：全局配置与覆盖项", () => {
  it("全局配置里的空闲时长同样钳制：0 → 1，500 → 120", () => {
    const low = { global_scope: { auto_hide_time: 0 } };
    const high = { global_scope: { auto_hide_time: 500 } };
    sanitizeConfig(low);
    sanitizeConfig(high);
    expect(low.global_scope.auto_hide_time).toBe(1);
    expect(high.global_scope.auto_hide_time).toBe(120);
  });

  it("覆盖项里为 null 的键被删掉，即跟随全局", () => {
    const c = { decks: [{ id: "a", overrides: { auto_hide_time: null, mute_after_hide: null, hide_current: false } }] };
    sanitizeConfig(c);
    expect(c.decks[0].overrides).toEqual({ hide_current: false });
  });

  it("覆盖项里设了的空闲时长被修正，没设的不补", () => {
    const c = {
      decks: [
        { id: "a", overrides: { auto_hide_time: 0, mouse_enabled: false } },
        { id: "b", overrides: { mute_after_hide: false } },
        { id: "c" },
      ],
    };
    sanitizeConfig(c);
    expect(c.decks[0].overrides).toEqual({ auto_hide_time: 1, mouse_enabled: false });
    expect(c.decks[1].overrides).toEqual({ mute_after_hide: false });
    expect(c.decks[2]).toEqual({ id: "c" });
  });
});

describe("sanitizeConfig：手势字段", () => {
  it("连击判定窗口在顶层 setting 上钳制", () => {
    const c = { setting: { multi_click_ms: 5000, allow_click_restore: false, mouse: {} } };
    sanitizeConfig(c);
    expect(c.setting.multi_click_ms).toBe(1000);
    expect(c.setting.allow_click_restore).toBe(false);
  });

  it("全局配置与窗口组覆盖项里的按键连击次数同样钳制", () => {
    const c = {
      global_scope: { auto_hide_time: 5, mouse: { left: { enabled: true, clicks: 7, modifiers: "" } } },
      sets: [{ id: "s", overrides: { mouse: { side1: { enabled: true, clicks: 0, modifiers: "" } } } }],
    };
    sanitizeConfig(c);
    expect(c.global_scope.mouse.left.clicks).toBe(3);
    expect(c.sets[0].overrides.mouse.side1.clicks).toBe(1);
  });

  it("窗口组缺的手势绑定补成关，已有的不动", () => {
    const c = {
      global_scope: { auto_hide_time: 9 },
      sets: [{ id: "s", overrides: { corners_enabled: true, top_left_hide: true } }],
    };
    sanitizeConfig(c);
    const o = c.sets[0].overrides;
    expect(o.corners_enabled).toBe(true);
    expect(o.top_left_hide).toBe(true);
    expect(o.top_right_hide).toBe(false);
    expect(o.mouse_enabled).toBe(false);
    expect(o.mouse.middle.enabled).toBe(false);
    expect(o.auto_hide_enabled).toBe(false);
    expect(o.auto_hide_time).toBe(9);
  });

  it("窗口组空闲时长被清空成 null 时，保存前补回数字，不把 null 写盘", () => {
    const c = {
      global_scope: { auto_hide_time: 9 },
      sets: [{ id: "s", overrides: { auto_hide_enabled: true, auto_hide_time: null } }],
    };
    sanitizeConfig(c);
    const o = c.sets[0].overrides;
    expect(o.auto_hide_enabled).toBe(true);
    expect(o.auto_hide_time).toBe(9);
  });
});
