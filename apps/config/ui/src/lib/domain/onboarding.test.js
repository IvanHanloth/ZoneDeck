import { describe, expect, it } from "vitest";
import {
  ONBOARDING_VERSION,
  STEPS,
  firstStep,
  hasStep,
  nextStep,
  pendingVariant,
  prevStep,
  progress,
} from "./onboarding.js";

describe("pendingVariant", () => {
  it("只认 fresh 与 upgrade", () => {
    expect(pendingVariant({ onboarding: { pending: "fresh", version: 0 } })).toBe("fresh");
    expect(pendingVariant({ onboarding: { pending: "upgrade", version: 0 } })).toBe("upgrade");
    expect(pendingVariant({ onboarding: { pending: "", version: 1 } })).toBeNull();
    expect(pendingVariant({ onboarding: { pending: "later" } })).toBeNull();
  });

  it("没有配置或没有这个键时不弹引导", () => {
    expect(pendingVariant(null)).toBeNull();
    expect(pendingVariant({})).toBeNull();
  });
});

describe("路线", () => {
  it("全新安装从欢迎页走到完成页，升级从升级欢迎页开始", () => {
    expect(firstStep("fresh")).toBe("welcome");
    expect(firstStep("upgrade")).toBe("upgrade");
    expect(STEPS.fresh.at(-1)).toBe("done");
    expect(STEPS.upgrade.at(-1)).toBe("done");
    expect(hasStep("upgrade", "bind")).toBe(false);
    expect(hasStep("fresh", "try")).toBe(true);
  });

  it("下一步与上一步沿路线走，两端为 null", () => {
    expect(nextStep("fresh", "welcome")).toBe("bind");
    expect(nextStep("fresh", "try")).toBe("workspaces");
    expect(nextStep("fresh", "done")).toBeNull();
    expect(prevStep("fresh", "welcome")).toBeNull();
    expect(prevStep("upgrade", "workspaces")).toBe("upgrade");
    expect(nextStep("upgrade", "upgrade")).toBe("workspaces");
    expect(nextStep("upgrade", "nope")).toBeNull();
    expect(prevStep("upgrade", "nope")).toBeNull();
  });

  it("未知路线按全新安装处理", () => {
    expect(firstStep("weird")).toBe("welcome");
    expect(nextStep("weird", "welcome")).toBe("bind");
  });

  it("版本号与 Rust 端一致", () => {
    expect(ONBOARDING_VERSION).toBe(1);
  });
});

describe("progress", () => {
  it("全新安装 5 段，开场页为 0，完成页超出一格", () => {
    expect(progress("fresh", "welcome")).toEqual({ index: 0, total: 5 });
    expect(progress("fresh", "bind")).toEqual({ index: 1, total: 5 });
    expect(progress("fresh", "scope")).toEqual({ index: 5, total: 5 });
    expect(progress("fresh", "done")).toEqual({ index: 6, total: 5 });
  });

  it("升级 3 段", () => {
    expect(progress("upgrade", "upgrade")).toEqual({ index: 0, total: 3 });
    expect(progress("upgrade", "workspaces")).toEqual({ index: 1, total: 3 });
    expect(progress("upgrade", "scope")).toEqual({ index: 3, total: 3 });
    expect(progress("upgrade", "done")).toEqual({ index: 4, total: 3 });
  });

  it("不在路线里的步骤按开场页处理", () => {
    expect(progress("upgrade", "bind")).toEqual({ index: 0, total: 3 });
  });
});
