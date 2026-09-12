import {describe, expect, it} from "vitest";
import {coreRestarted, needsReload, saveWouldOverwrite} from "./coreSync.js";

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
    const status = {running: true, active_deck: "work", auto_hide_enabled: true, config_rev: 3};
    const synced = 3;

    it("有未保存的改动时不重读", () => {
        const changed = {...status, active_deck: "game", auto_hide_enabled: false, config_rev: 4};
        expect(needsReload(changed, config, true, synced)).toBe(false);
    });

    it("核心回报的启用工作区不同时重读", () => {
        expect(needsReload({...status, active_deck: "game"}, config, false, synced)).toBe(true);
    });

    it("自动隐藏与启用工作区的生效值不同时重读", () => {
        expect(needsReload({...status, auto_hide_enabled: false}, config, false, synced)).toBe(true);
        const followsGlobal = {...config, active_deck: "game"};
        expect(needsReload({...status, active_deck: "game"}, followsGlobal, false, synced)).toBe(true);
    });

    it("都相同时不重读，顶层副本过期也不算", () => {
        expect(needsReload(status, config, false, synced)).toBe(false);
    });

    it("核心未运行时不重读", () => {
        const offline = {running: false, active_deck: "", auto_hide_enabled: false, config_rev: 0};
        expect(needsReload(offline, config, false, synced)).toBe(false);
        expect(needsReload(offline, config, false, null)).toBe(false);
    });

    it("核心自行写过配置时重读，其余都相同也一样", () => {
        expect(needsReload({...status, config_rev: 4}, config, false, synced)).toBe(true);
    });

    it("核心重启后配置版本归零也重读", () => {
        expect(needsReload({...status, config_rev: 0}, config, false, synced)).toBe(true);
    });

    it("还没与核心对齐过时先重读一次", () => {
        expect(needsReload(status, config, false, null)).toBe(true);
    });
});

describe("saveWouldOverwrite", () => {
    const status = {running: true, config_rev: 3};

    it("副本载入后核心写过配置时拦下保存", () => {
        expect(saveWouldOverwrite({...status, config_rev: 4}, 3)).toBe(true);
    });

    it("配置版本没变时照常保存", () => {
        expect(saveWouldOverwrite(status, 3)).toBe(false);
    });

    it("尚未对齐过或核心未运行时不拦", () => {
        expect(saveWouldOverwrite(status, null)).toBe(false);
        expect(saveWouldOverwrite({running: false, config_rev: 0}, 3)).toBe(false);
        expect(saveWouldOverwrite(null, 3)).toBe(false);
    });

    it("核心重启后版本归零，不归它管", () => {
        expect(saveWouldOverwrite({...status, config_rev: 0}, 3)).toBe(false);
        expect(saveWouldOverwrite({...status, config_rev: 2}, 3)).toBe(false);
    });
});

describe("coreRestarted", () => {
    const status = {running: true, config_rev: 3};

    it("版本比记下的还小即新实例", () => {
        expect(coreRestarted({...status, config_rev: 0}, 3)).toBe(true);
        expect(coreRestarted({...status, config_rev: 2}, 3)).toBe(true);
    });

    it("版本没变或更大都不是", () => {
        expect(coreRestarted(status, 3)).toBe(false);
        expect(coreRestarted({...status, config_rev: 4}, 3)).toBe(false);
    });

    it("尚未对齐过或核心未运行时不判", () => {
        expect(coreRestarted(status, null)).toBe(false);
        expect(coreRestarted({running: false, config_rev: 0}, 3)).toBe(false);
        expect(coreRestarted(null, 3)).toBe(false);
    });
});
