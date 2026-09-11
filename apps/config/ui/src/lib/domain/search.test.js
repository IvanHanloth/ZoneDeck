import {describe, expect, it} from "vitest";
import {INDEX, search} from "./search.js";
import {NAV} from "../ui/nav.js";

/** 索引里某条目的页签。 */
function tabOfKey(key) {
    return INDEX.find((e) => e.labelKey === key)?.tab;
}

describe("INDEX", () => {
    it("条目指向的页签都真实存在", () => {
        const ids = new Set(NAV.map((n) => n.id));
        for (const entry of INDEX) {
            expect(ids.has(entry.tab), `${entry.labelKey} → ${entry.tab}`).toBe(true);
        }
    });

    it("每个页签自己都是一条可搜条目", () => {
        const pages = INDEX.filter((e) => e.kind === "page").map((e) => e.tab);
        for (const nav of NAV) expect(pages, nav.id).toContain(nav.id);
    });

    it("搬去根层的工作区热键指向全局热键页，不再指向工作区的热键页", () => {
        expect(tabOfKey("hotkeys.deckCycle")).toBe("globalHotkeys");
        expect(tabOfKey("hotkeys.captureWindows")).toBe("globalHotkeys");
        expect(tabOfKey("hotkeys.captureDeck")).toBe("globalHotkeys");
    });

    it("同前缀里没搬走的热键仍属工作区的热键页", () => {
        expect(tabOfKey("hotkeys.autoHide")).toBe("hotkeys");
        expect(tabOfKey("hotkeys.cornerRestore")).toBe("hotkeys");
    });

    it("能效统计指向根层的统计页，其余能效项仍在工作区的能效控制页", () => {
        expect(tabOfKey("power.statsCard")).toBe("stats");
        expect(tabOfKey("power.statsFreeze")).toBe("stats");
        expect(tabOfKey("power.freezeAfterHide")).toBe("power");
        expect(tabOfKey("power.scopeFreeze")).toBe("power");
    });
});

describe("search", () => {
    it("空查询不返回结果", () => {
        for (const q of ["", "   ", null, undefined]) expect(search(q)).toEqual([]);
    });

    it("命中标题的排在只命中说明的前面", () => {
        const hits = search("工作区");
        expect(hits.length).toBeGreaterThan(0);
        expect(hits[0].label).toContain("工作区");
    });

    it("结果不超过给定条数", () => {
        expect(search("窗口", 3).length).toBeLessThanOrEqual(3);
    });
});
