import {afterEach, describe, expect, it} from "vitest";
import {INDEX, routeHit, routeLabel, search} from "./search.js";
import {GLOBAL_SECTIONS, NAV} from "../ui/nav.js";
import {setLangPref} from "../stores/i18n.svelte.js";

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

    it("键盘热键都指向「热键」页", () => {
        for (const key of [
            "hotkeys.hideShow",
            "hotkeys.hideOnly",
            "hotkeys.showOnly",
            "hotkeys.hideForeground",
            "hotkeys.deckCycle",
            "hotkeys.captureWindows",
            "hotkeys.captureDeck",
            "hotkeys.closeApp",
        ]) {
            expect(tabOfKey(key), key).toBe("globalHotkeys");
        }
    });

    it("其余 hotkeys.* 属于工作区层的「鼠标与空闲」页", () => {
        expect(tabOfKey("hotkeys.autoHide")).toBe("hotkeys");
        expect(tabOfKey("hotkeys.cornerRestore")).toBe("hotkeys");
    });

    it("两个通道开关没有说明也收录为设置项", () => {
        for (const key of ["hotkeys.mouseEnabled", "hotkeys.cornersEnabled"]) {
            expect(INDEX.find((e) => e.labelKey === key), key).toMatchObject({
                kind: "setting",
                tab: "hotkeys",
            });
        }
    });

    it("直达热键指向概览", () => {
        expect(tabOfKey("home.deckHotkey")).toBe("deckHome");
    });

    it("能效统计指向根层的统计页，其余能效项在工作区层的能效控制页", () => {
        expect(tabOfKey("power.statsCard")).toBe("stats");
        expect(tabOfKey("power.statsFreeze")).toBe("stats");
        expect(tabOfKey("power.freezeAfterHide")).toBe("power");
        expect(tabOfKey("power.scopeFreeze")).toBe("power");
    });
});

describe("隐藏类热键", () => {
    afterEach(() => setLangPref("zh-CN"));

    it("没有说明也收录为「热键」页的设置项", () => {
        for (const key of ["hotkeys.hideShow", "hotkeys.hideOnly", "hotkeys.showOnly"]) {
            const entry = INDEX.find((e) => e.labelKey === key);
            expect(entry, key).toMatchObject({kind: "setting", tab: "globalHotkeys"});
        }
    });

    it.each([
        ["zh-CN", "隐藏 / 显示"],
        ["en", "Hide / show"],
        ["zh-TW", "隱藏 / 顯示"],
    ])("%s 下搜「%s」命中「热键」页的对应行", (lang, query) => {
        setLangPref(lang);
        const hit = search(query).find((h) => h.labelKey === "hotkeys.hideShow");
        expect(hit?.tab).toBe("globalHotkeys");
    });
});

describe("routeHit", () => {
    it("根层把工作区级设置落到「全局配置」的同名分段", () => {
        for (const tab of GLOBAL_SECTIONS) {
            expect(routeHit({tab}, "root")).toEqual({tab: "globalScope", section: tab});
        }
    });

    it("工作区层落到正在编辑的工作区的对应页", () => {
        for (const tab of GLOBAL_SECTIONS) {
            expect(routeHit({tab}, "deck")).toEqual({tab});
        }
    });

    it("手势定义在两层都落到「全局配置 › 鼠标与空闲」", () => {
        for (const labelKey of [
            "hotkeys.clickRestore",
            "hotkeys.multiClickWindow",
            "hotkeys.fastOnly",
            "hotkeys.cornerRestore",
        ]) {
            for (const level of ["root", "deck"]) {
                expect(routeHit({labelKey, tab: "hotkeys"}, level), `${level} / ${labelKey}`)
                    .toEqual({tab: "globalScope", section: "hotkeys"});
            }
        }
    });

    it("通道开关在两层各自落位", () => {
        for (const labelKey of ["hotkeys.mouseEnabled", "hotkeys.cornersEnabled"]) {
            const hit = {labelKey, tab: "hotkeys"};
            expect(routeHit(hit, "root")).toEqual({tab: "globalScope", section: "hotkeys"});
            expect(routeHit(hit, "deck")).toEqual({tab: "hotkeys"});
        }
    });

    it("其余页面在两层都原样落位", () => {
        for (const level of ["root", "deck"]) {
            for (const tab of ["home", "globalHotkeys", "whitelist", "options", "deckHome", "binding"]) {
                expect(routeHit({tab}, level), `${level} / ${tab}`).toEqual({tab});
            }
        }
    });

    it("搜「静音」的首条在根层进全局配置的隐藏设置，在工作区层进隐藏设置页", () => {
        const [hit] = search("静音");
        expect(hit.labelKey).toBe("hide.muteAfterHide");
        expect(routeHit(hit, "root")).toEqual({tab: "globalScope", section: "hide"});
        expect(routeHit(hit, "deck")).toEqual({tab: "hide"});
    });

    it.each([
        ["隐藏托盘图标", "hide.hideIcon"],
        ["隐藏配置窗口", "hide.hideConfig"],
    ])("搜「%s」在根层进全局配置的隐藏设置，在工作区层进隐藏设置页", (query, labelKey) => {
        const [hit] = search(query);
        expect(hit.labelKey).toBe(labelKey);
        expect(routeHit(hit, "root")).toEqual({tab: "globalScope", section: "hide"});
        expect(routeHit(hit, "deck")).toEqual({tab: "hide"});
    });

    it("搜「直达热键」在两层都落到概览", () => {
        const hit = search("直达热键").find((h) => h.labelKey === "home.deckHotkey");
        expect(routeHit(hit, "root")).toEqual({tab: "deckHome"});
        expect(routeHit(hit, "deck")).toEqual({tab: "deckHome"});
    });

    it("根层搜「直达」不会落到全局配置", () => {
        for (const hit of search("直达")) {
            expect(routeHit(hit, "root").tab, hit.labelKey).not.toBe("globalScope");
        }
    });
});

describe("routeLabel", () => {
    it("全局配置的分段以「全局配置」为前缀", () => {
        expect(routeLabel({tab: "globalScope", section: "hide"}, "摸鱼专用"))
            .toEqual({prefix: "全局配置", page: "隐藏设置"});
        expect(routeLabel({tab: "globalScope", section: "hotkeys"}, "摸鱼专用"))
            .toEqual({prefix: "全局配置", page: "鼠标与空闲"});
    });

    it("工作区层的页以工作区名为前缀", () => {
        expect(routeLabel({tab: "hide"}, "摸鱼专用")).toEqual({prefix: "摸鱼专用", page: "隐藏设置"});
        expect(routeLabel({tab: "binding"}, "摸鱼专用")).toEqual({prefix: "摸鱼专用", page: "窗口绑定"});
    });

    it("根层的页没有前缀", () => {
        expect(routeLabel({tab: "whitelist"}, "摸鱼专用")).toEqual({prefix: "", page: "白名单"});
        expect(routeLabel({tab: "globalScope"}, "摸鱼专用")).toEqual({prefix: "", page: "全局配置"});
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
