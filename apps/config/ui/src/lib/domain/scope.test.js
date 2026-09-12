import {describe, expect, it} from "vitest";
import DECK_SCOPE_FIELDS from "./deckScopeFields.json";
import {
    changedKeys,
    countOverriddenRows,
    isOverridden,
    isRowOverridden,
    mergeChanges,
    resolveScope,
    revertFields,
    sameValue,
    settleChanges,
    syncScope,
} from "./scope.js";

const CORNERS = ["top_left_hide", "top_right_hide", "bottom_left_hide", "bottom_right_hide"];

describe("resolveScope", () => {
    const global = {hide_hotkey: "Ctrl+Q", freeze_after_hide: false, auto_hide_time: 5};

    it("没覆盖的项一律用全局", () => {
        expect(resolveScope({}, global)).toEqual(global);
        expect(resolveScope(null, global)).toEqual(global);
    });

    it("覆盖过的项用自己的，其余仍跟着全局", () => {
        const got = resolveScope({freeze_after_hide: true}, global);
        expect(got.freeze_after_hide).toBe(true);
        expect(got.hide_hotkey).toBe("Ctrl+Q");
    });

    it("null 表示用全局，不该盖掉全局值", () => {
        // 手改配置或后端省略字段时会出现 null。
        expect(resolveScope({hide_hotkey: null}, global).hide_hotkey).toBe("Ctrl+Q");
    });

    it("不改动传入的两个对象", () => {
        const overrides = {freeze_after_hide: true};
        resolveScope(overrides, global);
        expect(overrides).toEqual({freeze_after_hide: true});
        expect(global.freeze_after_hide).toBe(false);
    });
});

describe("isOverridden", () => {
    it("设过就是单独设置，哪怕值与全局相同", () => {
        expect(isOverridden({freeze_after_hide: false}, "freeze_after_hide")).toBe(true);
    });

    it("没设过、或显式为 null，都是用全局", () => {
        expect(isOverridden({}, "freeze_after_hide")).toBe(false);
        expect(isOverridden({freeze_after_hide: null}, "freeze_after_hide")).toBe(false);
        expect(isOverridden(null, "freeze_after_hide")).toBe(false);
    });

    it("值为 false / 0 / 空串同样算设过", () => {
        expect(isOverridden({a: false}, "a")).toBe(true);
        expect(isOverridden({a: 0}, "a")).toBe(true);
        expect(isOverridden({a: ""}, "a")).toBe(true);
    });
});

describe("mergeChanges", () => {
    const global = {hide_hotkey: "Ctrl+Q", freeze_after_hide: false, auto_hide_time: 5};

    it("只记真正变了的项", () => {
        const overrides = {};
        const effective = resolveScope(overrides, global);
        const changed = mergeChanges(overrides, {...effective, freeze_after_hide: true}, effective);
        expect(changed).toBe(true);
        expect(overrides).toEqual({freeze_after_hide: true});
    });

    it("一项都没变时不产生覆盖", () => {
        const overrides = {};
        const effective = resolveScope(overrides, global);
        expect(mergeChanges(overrides, effective, effective)).toBe(false);
        expect(overrides).toEqual({});
    });

    it("没动过的项不因一次回写被钉成覆盖，此后仍跟着全局", () => {
        const overrides = {};
        const effective = resolveScope(overrides, global);
        mergeChanges(overrides, {...effective, freeze_after_hide: true}, effective);
        const moved = {...global, hide_hotkey: "Ctrl+G"};
        expect(resolveScope(overrides, moved).hide_hotkey).toBe("Ctrl+G");
    });

    it("已覆盖的项改成与全局相同的值，仍是单独设置", () => {
        const overrides = {freeze_after_hide: true};
        const effective = resolveScope(overrides, global);
        mergeChanges(overrides, {...effective, freeze_after_hide: false}, effective);
        expect(isOverridden(overrides, "freeze_after_hide")).toBe(true);
        // 全局改了也不该跟着漂。
        expect(resolveScope(overrides, {...global, freeze_after_hide: true}).freeze_after_hide).toBe(
            false,
        );
    });

    it("嵌套对象按内容比较，没改就不记", () => {
        const g = {mouse: {middle: {enabled: true, clicks: 2}}};
        const overrides = {};
        const effective = resolveScope(overrides, g);
        expect(mergeChanges(overrides, structuredClone(effective), effective)).toBe(false);
        expect(overrides).toEqual({});
    });

    it("嵌套对象内容变了要记下来", () => {
        const g = {mouse: {middle: {enabled: true, clicks: 2}}};
        const overrides = {};
        const effective = resolveScope(overrides, g);
        const next = structuredClone(effective);
        next.mouse.middle.clicks = 3;
        expect(mergeChanges(overrides, next, effective)).toBe(true);
        expect(overrides.mouse.middle.clicks).toBe(3);
    });
});

describe("settleChanges", () => {
    const global = {mute_after_hide: true, freeze_after_hide: false};

    it("进入时跟随全局，改了又改回：撤掉这条覆盖", () => {
        const entryEffective = resolveScope({}, global);
        const overrides = {freeze_after_hide: false};
        expect(settleChanges(overrides, {}, {...entryEffective}, entryEffective)).toEqual([
            "freeze_after_hide",
        ]);
        expect(overrides).toEqual({});
    });

    it("进入时跟随全局，改成了别的值：保留覆盖", () => {
        const entryEffective = resolveScope({}, global);
        const overrides = {freeze_after_hide: true};
        settleChanges(overrides, {}, {...entryEffective, freeze_after_hide: true}, entryEffective);
        expect(overrides).toEqual({freeze_after_hide: true});
    });

    it("进入时已单独设置，改回进入时的值：保留覆盖", () => {
        const entryOverrides = {freeze_after_hide: true};
        const entryEffective = resolveScope(entryOverrides, global);
        const overrides = {freeze_after_hide: true};
        settleChanges(overrides, entryOverrides, {...entryEffective}, entryEffective);
        expect(overrides).toEqual({freeze_after_hide: true});
    });

    it("进入时已单独设置，改成与全局相同的值：仍是单独设置", () => {
        const entryOverrides = {freeze_after_hide: true};
        const entryEffective = resolveScope(entryOverrides, global);
        const overrides = {freeze_after_hide: false};
        settleChanges(overrides, entryOverrides, {...entryEffective, freeze_after_hide: false}, entryEffective);
        expect(overrides).toEqual({freeze_after_hide: false});
    });

    it("同一次进入里打开再关回：覆盖项回到进入时的样子", () => {
        const entryOverrides = {mute_after_hide: false};
        const entryEffective = resolveScope(entryOverrides, global);
        const overrides = structuredClone(entryOverrides);
        let baseline = {...entryEffective};

        const on = {...baseline, freeze_after_hide: true};
        mergeChanges(overrides, on, baseline);
        settleChanges(overrides, entryOverrides, on, entryEffective);
        baseline = on;
        expect(overrides).toEqual({mute_after_hide: false, freeze_after_hide: true});

        const off = {...baseline, freeze_after_hide: false};
        mergeChanges(overrides, off, baseline);
        settleChanges(overrides, entryOverrides, off, entryEffective);
        expect(overrides).toEqual(entryOverrides);
    });

    it("一行里只撤掉回到原值的字段", () => {
        const g = {top_left_hide: false, top_right_hide: false, bottom_left_hide: false, bottom_right_hide: false};
        const entryEffective = resolveScope({}, g);
        const overrides = {top_left_hide: true, bottom_right_hide: false};
        const snapshot = {...entryEffective, top_left_hide: true};
        settleChanges(overrides, {}, snapshot, entryEffective);
        expect(overrides).toEqual({top_left_hide: true});
        expect(isRowOverridden(overrides, CORNERS)).toBe(true);
    });
});

describe("isRowOverridden", () => {
    it("行里任一字段被覆盖即为真", () => {
        expect(isRowOverridden({bottom_left_hide: false}, CORNERS)).toBe(true);
    });

    it("行外的覆盖、null 与空覆盖项都不算", () => {
        expect(isRowOverridden({freeze_after_hide: true}, CORNERS)).toBe(false);
        expect(isRowOverridden({top_left_hide: null}, CORNERS)).toBe(false);
        expect(isRowOverridden(null, CORNERS)).toBe(false);
    });
});

describe("countOverriddenRows", () => {
    const overrides = {top_left_hide: true, bottom_right_hide: false, auto_hide_time: 15};
    const byOverrides = (fields) => isRowOverridden(overrides, fields);

    it("数的是行不是字段：四个角算一行", () => {
        expect(countOverriddenRows([CORNERS, ["auto_hide_time"]], byOverrides)).toBe(2);
    });

    it("跟随全局的行与空行不计", () => {
        expect(countOverriddenRows([["auto_hide_enabled"], []], byOverrides)).toBe(0);
    });

    it("判定交给调用方：全局配置页按「有工作区单独设置」来数", () => {
        const decks = [{overrides: {}}, {overrides: {mute_after_hide: false}}];
        const anyDeck = (fields) => decks.some((d) => isRowOverridden(d.overrides, fields));
        expect(countOverriddenRows(new Set([["mute_after_hide"], ["hide_current"]]), anyDeck)).toBe(1);
    });
});

describe("revertFields", () => {
    it("整行删除，并返回被删的旧值", () => {
        const overrides = {top_left_hide: true, bottom_right_hide: false, freeze_after_hide: true};
        const removed = revertFields(overrides, CORNERS);
        expect(removed).toEqual({top_left_hide: true, bottom_right_hide: false});
        expect(overrides).toEqual({freeze_after_hide: true});
    });

    it("改回后这一行跟着全局走", () => {
        const overrides = {mouse: {middle: {enabled: false, clicks: 2}}};
        revertFields(overrides, ["mouse"]);
        const global = {mouse: {middle: {enabled: true, clicks: 2}}};
        expect(resolveScope(overrides, global).mouse).toEqual(global.mouse);
    });

    it("本来就跟随全局时什么都不删", () => {
        const overrides = {freeze_after_hide: true};
        expect(revertFields(overrides, ["enhanced_freeze"])).toEqual({});
        expect(overrides).toEqual({freeze_after_hide: true});
    });
});

describe("changedKeys", () => {
    it("内容相同时为空，嵌套对象按内容比较", () => {
        const a = {mute_after_hide: false, mouse: {middle: {enabled: true}}};
        expect(changedKeys(a, structuredClone(a))).toEqual([]);
    });

    it("改回全局删掉的键、撤销写回的键都算", () => {
        expect(changedKeys({mute_after_hide: false, hide_current: true}, {hide_current: true})).toEqual([
            "mute_after_hide",
        ]);
        expect(changedKeys({}, {mute_after_hide: false})).toEqual(["mute_after_hide"]);
    });

    it("嵌套对象内容变了要列出", () => {
        const before = {mouse: {middle: {enabled: true, clicks: 2}}};
        const after = {mouse: {middle: {enabled: true, clicks: 3}}};
        expect(changedKeys(before, after)).toEqual(["mouse"]);
    });
});

describe("syncScope", () => {
    const base = {
        freeze_after_hide: false,
        mute_after_hide: true,
        power_scope: "self",
        auto_hide_time: 5,
    };

    it("夹具只用真实存在的工作区级字段", () => {
        expect(Object.keys(base).filter((f) => !DECK_SCOPE_FIELDS.includes(f))).toEqual([]);
    });

    /** 按 DeckScope 的 effect 驱动 syncScope，一直同步到没有新动作为止。 */
    function open(deck) {
        let state = null;
        let editing = null;
        let kinds = [];
        let global = structuredClone(base);

        function settle() {
            kinds = [];
            for (let i = 0; i < 10; i++) {
                const next = syncScope(state, {
                    deckId: deck.id,
                    overrides: structuredClone(deck.overrides ?? {}),
                    editing: editing && structuredClone(editing),
                    global,
                });
                state = next.state;
                kinds.push(next.kind);
                if (next.kind === "noop") return;
                if (next.kind === "seed") editing = next.editing;
                else if (next.kind === "moved") Object.assign(editing, next.changes);
                else deck.overrides = next.overrides;
            }
            throw new Error("同步没有收敛");
        }

        settle();
        return {
            get editing() {
                return editing;
            },
            get overrides() {
                return deck.overrides;
            },
            get effective() {
                return resolveScope(deck.overrides, global);
            },
            get kinds() {
                return kinds;
            },
            /** 控件改了一项。 */
            set(key, value) {
                editing[key] = value;
                settle();
            },
            /** 别处改了覆盖项（改回全局、撤销、核心重读）。 */
            outside(overrides) {
                deck.overrides = structuredClone(overrides);
                settle();
            },
            /** 别处改了全局配置。 */
            setGlobal(changes) {
                global = {...global, ...structuredClone(changes)};
                settle();
            },
            /** 整份重读配置：同一个工作区换成了新对象。 */
            reload(next = structuredClone(deck)) {
                deck = next;
                settle();
            },
            /** 面包屑换成编辑另一个工作区。 */
            switchTo(next) {
                deck = next;
                settle();
            },
        };
    }

    it("摊开时控件取生效值", () => {
        const page = open({id: "a", overrides: {freeze_after_hide: true}});
        expect(page.editing).toEqual({...base, freeze_after_hide: true});
    });

    it("别处改回全局或撤销：控件跟过去，不反过来记成覆盖", () => {
        const page = open({id: "a", overrides: {freeze_after_hide: true}});
        page.outside({});
        expect(page.editing.freeze_after_hide).toBe(false);
        expect(page.overrides).toEqual({});
        page.outside({freeze_after_hide: true});
        expect(page.editing.freeze_after_hide).toBe(true);
        expect(page.overrides).toEqual({freeze_after_hide: true});
    });

    it("外部撤销后点错又点回：控件值与实际生效值始终一致", () => {
        // 进入时这一项跟随全局，随后在提示条上撤销，覆盖项写回为开。
        const page = open({id: "a", overrides: {}});
        page.outside({freeze_after_hide: true});
        expect(page.editing.freeze_after_hide).toBe(true);

        // 关掉：回到进入时的值，覆盖项一并撤掉。
        page.set("freeze_after_hide", false);
        expect(page.overrides).toEqual({});
        expect(page.editing.freeze_after_hide).toBe(page.effective.freeze_after_hide);

        // 再打开：重新记为覆盖，控件与实际值仍然一致。
        page.set("freeze_after_hide", true);
        expect(page.overrides).toEqual({freeze_after_hide: true});
        expect(page.editing.freeze_after_hide).toBe(page.effective.freeze_after_hide);
    });

    it("同一次进入里点错又点回不留覆盖，改成别的值才留", () => {
        const page = open({id: "a", overrides: {}});
        page.set("mute_after_hide", false);
        expect(page.overrides).toEqual({mute_after_hide: false});
        page.set("mute_after_hide", true);
        expect(page.overrides).toEqual({});
        page.set("freeze_after_hide", true);
        expect(page.overrides).toEqual({freeze_after_hide: true});
    });

    it("进入时已单独设置的项，改回进入时的值仍是单独设置", () => {
        const page = open({id: "a", overrides: {freeze_after_hide: true}});
        page.set("freeze_after_hide", false);
        page.set("freeze_after_hide", true);
        expect(page.overrides).toEqual({freeze_after_hide: true});
    });

    it("整份重读配置后不重新摊开，进入基线也不被重置", () => {
        const deck = {id: "a", overrides: {}};
        const page = open(deck);
        page.set("freeze_after_hide", true);
        page.reload();
        expect(page.kinds).toEqual(["noop"]);
        // 进入时没有这条覆盖，改回原值仍应撤掉它。
        page.set("freeze_after_hide", false);
        expect(page.overrides).toEqual({});
    });

    it("重读时核心改过覆盖项：控件跟过去", () => {
        const page = open({id: "a", overrides: {}});
        page.reload({id: "a", overrides: {freeze_after_hide: true}});
        expect(page.editing.freeze_after_hide).toBe(true);
    });

    it("换了工作区重新摊开", () => {
        const page = open({id: "a", overrides: {}});
        page.switchTo({id: "b", overrides: {mute_after_hide: false}});
        expect(page.kinds[0]).toBe("seed");
        expect(page.editing.mute_after_hide).toBe(false);
    });

    it("字符串与数值字段改回原值同样认得出来", () => {
        const page = open({id: "a", overrides: {}});
        page.set("power_scope", "tree");
        expect(page.overrides).toEqual({power_scope: "tree"});
        page.set("power_scope", base.power_scope);
        expect(page.overrides).toEqual({});
        page.set("auto_hide_time", 30);
        expect(page.overrides).toEqual({auto_hide_time: 30});
    });

    it("重读时核心改过全局值：没覆盖这一项的控件跟过去", () => {
        const page = open({id: "a", overrides: {freeze_after_hide: true}});
        page.setGlobal({mute_after_hide: false});
        expect(page.editing.mute_after_hide).toBe(false);
        expect(page.editing.mute_after_hide).toBe(page.effective.mute_after_hide);
        expect(page.overrides).toEqual({freeze_after_hide: true});
    });

    it("全局改了已单独设置的项：控件与覆盖项都不动", () => {
        const page = open({id: "a", overrides: {power_scope: "tree"}});
        page.setGlobal({power_scope: "image"});
        // 这一项不跟随全局，连一轮回写都不该发生。
        expect(page.kinds).toEqual(["noop"]);
        expect(page.editing.power_scope).toBe("tree");
        expect(page.overrides).toEqual({power_scope: "tree"});
    });

    it("页内才点出的覆盖：全局随后改了同一项，接着改别的行也不会把它删掉", () => {
        const page = open({id: "a", overrides: {}});
        page.set("power_scope", "tree");
        expect(page.overrides).toEqual({power_scope: "tree"});

        page.setGlobal({power_scope: "image"});
        expect(page.editing.power_scope).toBe("tree");

        // 改别的行会走一次 settleChanges，刚点出的单独设置要留住。
        page.set("mute_after_hide", false);
        expect(page.overrides).toEqual({power_scope: "tree", mute_after_hide: false});
        expect(page.editing.power_scope).toBe(page.effective.power_scope);
    });

    it("全局改过之后点错又点回：以新的全局值为准，不留覆盖", () => {
        const page = open({id: "a", overrides: {}});
        page.setGlobal({mute_after_hide: false});
        page.set("mute_after_hide", true);
        expect(page.overrides).toEqual({mute_after_hide: true});
        page.set("mute_after_hide", false);
        expect(page.overrides).toEqual({});
        expect(page.editing.mute_after_hide).toBe(page.effective.mute_after_hide);
    });
});

describe("sameValue", () => {
    it("内容相同即相同，与键序无关", () => {
        expect(sameValue({a: 1, b: {c: 2, d: 3}}, {b: {d: 3, c: 2}, a: 1})).toBe(true);
    });

    it("值、键数或数组顺序不同就是不同", () => {
        expect(sameValue({a: 1}, {a: 2})).toBe(false);
        expect(sameValue({a: 1}, {a: 1, b: 2})).toBe(false);
        expect(sameValue({a: [1, 2]}, {a: [2, 1]})).toBe(false);
        expect(sameValue({a: undefined}, {b: undefined})).toBe(false);
    });

    it("原始值与 null 照常比较", () => {
        expect(sameValue(null, null)).toBe(true);
        expect(sameValue(null, {})).toBe(false);
        expect(sameValue(false, false)).toBe(true);
        expect(sameValue(0, "0")).toBe(false);
    });

    it("数组与对象不混为一谈", () => {
        expect(sameValue([], {})).toBe(false);
        expect(sameValue([1, 2], [1, 2])).toBe(true);
    });
});
