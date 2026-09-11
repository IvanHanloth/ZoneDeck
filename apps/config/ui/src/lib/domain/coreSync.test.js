import {describe, expect, it} from "vitest";
import {needsReload} from "./coreSync.js";

describe("needsReload", () => {
    const config = {
        active_deck: "work",
        setting: {auto_hide_enabled: false},
        global_scope: {auto_hide_enabled: false},
        decks: [
            {id: "work", overrides: {auto_hide_enabled: true}},
            {id: "game", overrides: {}},
        ],
    };
    const status = {running: true, active_deck: "work", auto_hide_enabled: true};

    it("有未保存的改动时不重读", () => {
        const changed = {...status, active_deck: "game", auto_hide_enabled: false};
        expect(needsReload(changed, config, true)).toBe(false);
    });

    it("核心回报的启用工作区不同时重读", () => {
        expect(needsReload({...status, active_deck: "game"}, config, false)).toBe(true);
    });

    it("自动隐藏与启用工作区的生效值不同时重读", () => {
        expect(needsReload({...status, auto_hide_enabled: false}, config, false)).toBe(true);
        const followsGlobal = {...config, active_deck: "game"};
        expect(needsReload({...status, active_deck: "game"}, followsGlobal, false)).toBe(true);
    });

    it("两者都相同时不重读，顶层副本过期也不算", () => {
        expect(needsReload(status, config, false)).toBe(false);
    });

    it("核心未运行时不重读", () => {
        const offline = {running: false, active_deck: "", auto_hide_enabled: false};
        expect(needsReload(offline, config, false)).toBe(false);
    });
});
