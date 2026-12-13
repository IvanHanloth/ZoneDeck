<script>
    // 窗口组列表：一块开关面板。
    // 工作区页用轮播一次只看一个，因为同一时刻只有一个当前工作区；
    // 窗口组各自独立、可以同时藏好几个，所以全部摊在一张面板上，每行一个开关。
    import IconChevronRight from "~icons/lucide/chevron-right";
    import IconKeyboard from "~icons/lucide/keyboard";
    import IconPlus from "~icons/lucide/plus";
    import IconSettings2 from "~icons/lucide/settings-2";
    import ContentDialog from "../fluent/ContentDialog.svelte";
    import TextBox from "../fluent/TextBox.svelte";
    import ToggleSwitch from "../fluent/ToggleSwitch.svelte";
    import DeckManagerDialog from "../modals/DeckManager.svelte";
    import GuardMark from "../widgets/GuardMark.svelte";
    import HotkeyRecorder from "../widgets/HotkeyRecorder.svelte";
    import SetGlyph from "../widgets/SetGlyph.svelte";
    import {app, enterDeck} from "../../lib/stores/app.svelte.js";
    import {comboText} from "../../lib/stores/keylabels.svelte.js";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {addSet, deckById, deckName, deckRules, isSetHidden, sets, toggleSet} from "../../lib/stores/decks.svelte.js";
    import {setEditingDeck} from "../../lib/stores/editing.svelte.js";
    import {nextDeckName, SET} from "../../lib/domain/decks.js";

    const list = $derived(sets());
    const coreDown = $derived(app.status.running === false);

    let createOpen = $state(false);
    let manageOpen = $state(false);
    let newName = $state("");
    let newHotkey = $state("");

    function openSet(set, tab = undefined) {
        setEditingDeck(set.id);
        enterDeck(tab);
    }

    function openCreate() {
        newName = "";
        newHotkey = "";
        createOpen = true;
    }

    /** 空的窗口组什么也做不了，建好直接去绑定窗口。 */
    function confirmCreate() {
        const id = addSet(newName.trim(), newHotkey);
        if (!id) return;
        createOpen = false;
        openSet(deckById(id), "binding");
    }

    /** 「热键 · 窗口 n · 进程 n」，没绑定时只说没绑定。 */
    function meta(set) {
        const r = deckRules(set);
        // 跟随主隐藏的窗口组没有自己的切换键也照样能藏：说它跟着谁走
        const follow = set.follow_main_hide ? t("sets.followsHideShort") : "";
        const parts = set.hotkey ? [comboText(set.hotkey)] : [follow || t("sets.hotkeyUnset")];
        if (set.hotkey && follow) parts.push(follow);
        if (r.windows.length) parts.push(t("sets.windows", {n: r.windows.length}));
        if (r.processes.length) parts.push(t("sets.processes", {n: r.processes.length}));
        return parts;
    }

    /** 整行按钮的读屏名盖住了里面的小锁，设了访问密码的在名字里说明。 */
    function configureLabel(set) {
        const label = t("sets.configureAria", {name: deckName(set)});
        return set.guard ? t("guard.withMark", {label}) : label;
    }

    const bound = (set) => {
        const r = deckRules(set);
        return r.windows.length + r.processes.length > 0;
    };
</script>

<div class="sets">
    <div class="toolbar">
        <div class="tools">
            <button class="mini" onclick={openCreate}>
                <IconPlus height="14" width="14"/>
                {t("sets.add")}
            </button>
            {#if list.length > 1}
                <button class="mini" onclick={() => (manageOpen = true)}>
                    <IconSettings2 height="14" width="14"/>
                    {t("home.manage")}
                </button>
            {/if}
        </div>
    </div>

    {#if list.length === 0}
        <div class="surface empty">
            <div class="empty-glyph"><SetGlyph set={null} hidden/></div>
            <h2 class="type-body-strong">{t("sets.emptyTitle")}</h2>
            <p class="hint">{t("sets.emptyBody")}</p>
            <button class="btn primary" onclick={openCreate}>{t("sets.add")}</button>
        </div>
    {:else}
        <ul class="board surface" aria-label={t("tab.sets")}>
            {#each list as set (set.id)}
                {@const hidden = isSetHidden(set.id)}
                {@const name = deckName(set)}
                <li class="row" class:hidden>
                    <SetGlyph {set} {hidden}/>

                    <!-- 整行都能点进配置；开关浮在它上面，各管各的 -->
                    <button class="open" onclick={() => openSet(set)} aria-label={configureLabel(set)}>
                        <span class="title">
                            <span class="name type-body-strong">{name}</span>
                            <GuardMark group={set} size={13}/>
                        </span>
                        <span class="meta type-caption">
                            {#each meta(set) as part, i}
                                {#if i === 0}<IconKeyboard height="12" width="12"/>{/if}
                                <span>{part}</span>
                            {/each}
                        </span>
                    </button>

                    <span class="control">
                        {#if bound(set)}
                            <ToggleSwitch
                                    checked={!hidden}
                                    disabled={coreDown}
                                    title={coreDown ? t("sets.coreDown") : ""}
                                    onLabel={t("sets.visible")}
                                    offLabel={t("sets.hidden")}
                                    ariaLabel={t("sets.toggleAria", {name})}
                                    onchange={() => toggleSet(set.id)}
                            />
                        {:else}
                            <button class="mini" onclick={() => openSet(set, "binding")}>{t("sets.bind")}</button>
                        {/if}
                        <span class="chevron" aria-hidden="true"><IconChevronRight height="16" width="16"/></span>
                    </span>
                </li>
            {/each}
        </ul>
    {/if}
</div>

<DeckManagerDialog bind:open={manageOpen} kind="set"/>

<ContentDialog bind:open={createOpen} title={t("sets.createTitle")}>
    <div class="create">
        <label class="name-row">
            <span>{t("home.name")}</span>
            <TextBox bind:value={newName} placeholder={nextDeckName(list, t, SET)} width="240px"/>
        </label>
        <HotkeyRecorder
                bind:value={newHotkey}
                description={t("sets.hotkeyDesc")}
                icon={IconKeyboard}
                label={t("sets.hotkey")}
                switches={false}
        />
    </div>
    {#snippet footer()}
        <button class="btn" onclick={() => (createOpen = false)}>{t("common.cancel")}</button>
        <button class="btn primary" onclick={confirmCreate}>{t("sets.createAndBind")}</button>
    {/snippet}
</ContentDialog>

<style>
    .sets {
        display: flex;
        flex-direction: column;
        gap: 12px;
    }

    .toolbar {
        display: flex;
        flex-wrap: wrap;
        align-items: flex-end;
        justify-content: flex-end;
        gap: 8px 24px;
    }

    .tools {
        flex: none;
        display: flex;
        gap: 8px;
    }

    /* 开关面板：一块底板，行与行之间只用分隔线，不拆成一张张卡片 */
    .board {
        list-style: none;
        margin: 0;
        padding: 0;
        overflow: hidden;
    }

    .row {
        position: relative;
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 6px 14px;
        min-height: 68px;
        padding: 8px 12px 8px 14px;
        transition: background var(--dur-fast) var(--ease-standard);
    }

    .row + .row {
        border-top: 1px solid var(--divider);
    }

    .row:hover {
        background: var(--subtle-hover);
    }

    .row:has(.open:active) {
        background: var(--subtle-pressed);
    }

    /* 点进配置的按钮铺满整行，开关与「绑定」按钮叠在它上面 */
    /* 窄了开关就换到下一行靠右，名字不被挤没 */
    .open {
        flex: 1 1 180px;
        min-width: 0;
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 2px;
        text-align: start;
        border-radius: var(--r-control);
    }

    .open::after {
        content: "";
        position: absolute;
        inset: 0;
    }

    .open:focus-visible {
        outline: none;
    }

    .open:focus-visible::after {
        outline: 2px solid var(--focus-outer);
        outline-offset: -3px;
        border-radius: var(--r-card);
    }

    .title {
        max-width: 100%;
        display: inline-flex;
        align-items: center;
        gap: 6px;
    }

    .name {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        transition: color var(--dur-slow) var(--ease-standard);
    }

    .row.hidden .name {
        color: var(--text-2);
    }

    .meta {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 2px 10px;
        color: var(--text-2);
    }

    .meta :global(svg) {
        margin-right: -6px;
    }

    .control {
        position: relative;
        z-index: var(--z-raised);
        flex: none;
        margin-left: auto;
        display: flex;
        align-items: center;
        gap: 10px;
    }

    .chevron {
        display: inline-flex;
        color: var(--text-2);
    }

    .empty {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        padding: 40px 24px;
        text-align: center;
    }

    .empty .hint {
        max-width: 46ch;
        margin-bottom: 8px;
    }

    .empty-glyph {
        margin-bottom: 4px;
        scale: 1.4;
    }

    .create {
        display: flex;
        flex-direction: column;
        gap: 12px;
    }

    .name-row {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
    }
</style>
