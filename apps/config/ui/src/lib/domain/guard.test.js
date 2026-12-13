import {describe, expect, it} from "vitest";
import {
  GUARD_METHODS,
  MAX_KEYS,
  dependsOnNumLock,
  initSequence,
  methodOf,
  recordingCheck,
  sameSequence,
  stepSequence,
} from "./guard.js";
import {sanitizeConfig} from "../ui/sanitize.js";

const down = (...keys) => ({modifiers: "", keys, down: true, unsupported: false});
const up = (...keys) => ({modifiers: "", keys, down: false, unsupported: false});
const held = (modifiers, ...keys) => ({modifiers, keys, down: true, unsupported: false});
const released = (modifiers, ...keys) => ({modifiers, keys, down: false, unsupported: false});
const runWith = (check, ...snapshots) => snapshots.reduce((s, snap) => stepSequence(s, snap, check), initSequence());
const run = (...snapshots) => runWith(undefined, ...snapshots);

describe("按键序列录制", () => {
  it("依次按下的键按先后记下，同一个键可以重复", () => {
    expect(run(down("Up"), up(), down("Up"), up(), down("A"), up()).keys).toEqual(["Up", "Up", "A"]);
  });

  it("长按的重复不算新的一步", () => {
    expect(run(down("A"), down("A"), down("A"), up()).keys).toEqual(["A"]);
  });

  it("没松开上一个键就按下一个，两个都算", () => {
    expect(run(down("A"), down("A", "B"), up("B"), down("B", "C"), up()).keys).toEqual(["A", "B", "C"]);
  });

  it("修饰键忽略，带着修饰键按的主键照常记", () => {
    const shift = {modifiers: "Shift", keys: [], down: true, unsupported: false};
    const shiftA = {modifiers: "Shift", keys: ["A"], down: true, unsupported: false};
    expect(run(shift, shiftA, shift, up()).keys).toEqual(["A"]);
  });

  it("退格与回车是普通的一步", () => {
    expect(run(down("Enter"), up(), down("Backspace"), up()).keys).toEqual(["Enter", "Backspace"]);
  });

  it("Esc 结束录制、不计入，此后的按键不再记", () => {
    const s = run(down("A"), up(), down("Esc"), up(), down("B"));
    expect(s).toMatchObject({keys: ["A"], ended: true});
  });

  it("没有名字的键只提示，不计入；再按认得的键提示消失", () => {
    const bad = {modifiers: "", keys: [], down: true, unsupported: true};
    expect(run(down("A"), up(), bad)).toMatchObject({keys: ["A"], refused: {reason: "key"}});
    expect(run(bad, up(), down("B"))).toMatchObject({keys: ["B"], refused: null});
  });

  // 核心监听时，按着 Ctrl / Alt / Win 的主键一律放行、不计入。
  it.each(["Ctrl", "Alt", "Win", "LCtrl", "RAlt", "Ctrl+Shift", "RWin+LShift"])("按着 %s 按下的主键不计入并提示", (mods) => {
    const s = run(down("X"), up(), held(mods), held(mods, "A"));
    expect(s).toMatchObject({keys: ["X"], refused: {reason: "combo"}});
    // 先松开修饰键，主键还按着、还在重复：仍不计入；松开再按才算。
    const after = [released("", "A"), down("A"), up()];
    expect(run(down("X"), up(), held(mods), held(mods, "A"), ...after).keys).toEqual(["X"]);
    expect(run(held(mods, "A"), ...after, down("A"))).toMatchObject({keys: ["A"], refused: null});
  });

  it("按着 Ctrl / Alt / Win 的 Esc 不结束录制", () => {
    const s = run(down("X"), up(), held("Ctrl"), held("Ctrl", "Esc"), released("Ctrl"), up(), down("B"));
    expect(s).toMatchObject({keys: ["X", "B"], ended: false});
    expect(run(held("Shift", "Esc")).ended).toBe(true);
  });

  it("到上限后不再增加", () => {
    const many = Array.from({length: MAX_KEYS + 5}, () => [down("A"), up()]).flat();
    expect(run(...many).keys).toHaveLength(MAX_KEYS);
  });
});

describe("录制新序列时的限制", () => {
  const entries = [
    {owner: "hotkey:hide", combo: "F12", name: "隐藏"},
    {owner: "deck:a", combo: "Shift+F9", name: "游戏"},
    {owner: "deck:s", combo: "Q+W", name: "聊天"},
    {owner: "deck:b", combo: "Ctrl+E", name: "工作"},
    {owner: "deck:c", combo: "", name: "未设"},
  ];
  const check = recordingCheck(entries);

  it("不带 Ctrl / Alt / Win 的热键用不了，并说出是哪一个", () => {
    expect(runWith(check, down("A"), up(), down("F12"))).toMatchObject({
      keys: ["A"],
      refused: {reason: "hotkey", name: "隐藏"},
    });
    expect(runWith(check, held("Shift", "F9"))).toMatchObject({keys: [], refused: {reason: "hotkey", name: "游戏"}});
  });

  it("修饰键不同就不是那个热键；带 Ctrl 的热键不占用单独的主键", () => {
    expect(runWith(check, held("Shift", "F12"), up(), down("F9"), up(), down("E")).keys).toEqual(["F12", "F9", "E"]);
  });

  it("多个主键的热键不占用单个主键，与核心监听时一致", () => {
    expect(runWith(check, down("W"), down("W", "Q")).keys).toEqual(["W", "Q"]);
  });

  it("区分左右修饰键时按左右认", () => {
    const list = [{owner: "hotkey:hide", combo: "LShift+F9", name: "隐藏"}];
    expect(runWith(recordingCheck(list, true), held("RShift", "F9")).keys).toEqual(["F9"]);
    expect(runWith(recordingCheck(list, true), held("LShift", "F9")).keys).toEqual([]);
    expect(runWith(recordingCheck(list, false), held("Shift", "F9")).keys).toEqual([]);
  });

  it("NumLock 不能用", () => {
    expect(runWith(check, down("NumLock"))).toMatchObject({keys: [], refused: {reason: "key"}});
  });

  it("Esc 设成了热键也照样结束录制", () => {
    const esc = recordingCheck([{owner: "x", combo: "Esc", name: "隐藏"}]);
    expect(runWith(esc, down("A"), up(), down("Esc"))).toMatchObject({keys: ["A"], ended: true, refused: null});
  });

  it("不给限制（校验已有序列）时这些键都收", () => {
    expect(run(down("F12"), up(), down("NumLock"), up()).keys).toEqual(["F12", "NumLock"]);
  });
});

describe("dependsOnNumLock", () => {
  it("只有小键盘的数字与小数点受 Num Lock 影响", () => {
    for (const k of ["Numpad0", "Numpad9", "NumpadDecimal"]) expect(dependsOnNumLock(["A", k]), k).toBe(true);
    expect(dependsOnNumLock(["NumpadAdd", "NumpadDivide", "0", "Home"])).toBe(false);
  });
});

describe("sameSequence", () => {
  it("次序与个数都要一致", () => {
    expect(sameSequence(["A", "B"], ["A", "B"])).toBe(true);
    expect(sameSequence(["A", "B"], ["B", "A"])).toBe(false);
    expect(sameSequence(["A", "B"], ["A"])).toBe(false);
  });
});

describe("methodOf", () => {
  it("认得的方式取到说明，不认得的为 null", () => {
    for (const m of GUARD_METHODS) expect(methodOf({method: m.value})).toBe(m);
    expect(methodOf({method: "hello"})).toBe(null);
    expect(methodOf(undefined)).toBe(null);
  });
});

describe("保存前的清洗", () => {
  it("原样保留访问密码，不认得的方式也一样", () => {
    const guard = {method: "hello", salt: "01", hash: "02", rounds: 3, length: 0};
    const config = {
      decks: [{id: "a", overrides: {}, guard: {...guard}}],
      sets: [{id: "s", overrides: {}, guard: {...guard, method: "keys", length: 4}}],
    };
    sanitizeConfig(config);
    expect(config.decks[0].guard).toEqual(guard);
    expect(config.sets[0].guard).toEqual({...guard, method: "keys", length: 4});
  });
});
