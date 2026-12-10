<script>
    // 工作区概览：预览与改名、直达热键、替换绑定、单独设置的项与删除。
    import {tick} from "svelte";
    import IconKeyboard from "~icons/lucide/keyboard";
    import IconPencil from "~icons/lucide/pencil";
    import IconReplace from "~icons/lucide/replace";
    import IconRotateCcw from "~icons/lucide/rotate-ccw";
    import IconSlidersHorizontal from "~icons/lucide/sliders-horizontal";
    import IconTrash from "~icons/lucide/trash-2";
    import SettingsCard from "../fluent/SettingsCard.svelte";
    import ContentDialog from "../fluent/ContentDialog.svelte";
    import DeckPreview from "../widgets/DeckPreview.svelte";
    import HotkeyRecorder from "../widgets/HotkeyRecorder.svelte";
    import {app, exitDeck, goTab} from "../../lib/stores/app.svelte.js";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {toast} from "../../lib/stores/toast.svelte.js";
    import {
        deckName,
        deckRules,
        decks,
        effectiveScope,
        globalScope,
        removeDeck,
        setDeckWindows,
        updateDeck,
    } from "../../lib/stores/decks.svelte.js";
    import {revertWithUndo} from "../../lib/stores/override.svelte.js";
    import {refreshWindows} from "../../lib/stores/windows.svelte.js";
    import {capturable, fallbackName, replaceSummary, settleDeckName} from "../../lib/domain/decks.js";
    import {formatField, scopeSections} from "../../lib/domain/scopeView.js";

    /** 正在配置的工作区，由 App 传入。 */
    let {deck} = $props();

    const name = $derived(deckName(deck));
    const rules = $derived(deckRules(deck));
    /** 只剩一个工作区时不可删，同管理对话框。 */
    const last = $derived(decks().length < 2);
    /** 单独设置的行，按页面顺序排成一列。 */
    const custom = $derived(
        scopeSections(effectiveScope(deck), deck?.overrides, t, true).flatMap((s) => s.rows),
    );

    /** 改名：点名字就地编辑，回车或失焦落定，Esc 放弃。 */
    let renaming = $state(false);
    let draft = $state("");
    let nameBtn = $state(null);

    /** 待确认的动作："replace" | "revertAll" | "delete"；null 表示没有。 */
    let pending = $state(null);
    /** 待替换的当前窗口与将移除的规则数。 */
    let replacement = $state({windows: [], removed: replaceSummary(null)});

    /** 「单独设置的项」整块；最后一行改回后焦点落在这里。 */
    let block = $state(null);

    function startRename() {
        draft = deck?.name ?? "";
        renaming = true;
    }

    /** 名称留空时落定为「工作区 {n}」，默认工作区除外。 */
    function commitRename() {
        if (!renaming) return;
        renaming = false;
        updateDeck(deck, {name: settleDeckName(deck, draft, decks(), t)});
    }

    /** 回车落定、Esc 放弃，焦点回到名字上。 */
    async function onRenameKey(e) {
        if (e.key === "Enter") commitRename();
        else if (e.key === "Escape") renaming = false;
        else return;
        // 拦下随后的 keypress，否则焦点回到名字按钮后会被当成一次点击。
        e.preventDefault();
        await tick();
        nameBtn?.focus();
    }

    /** 挂上就聚焦并全选，点一下名字即可直接改。 */
    function focused(node) {
        node.focus();
        node.select();
    }

    /** 用当前窗口替换绑定；会移除已有规则时先确认。 */
    async function replace() {
        await refreshWindows().catch(() => {});
        const windows = capturable(app.available);
        if (windows.length === 0) return toast(t("home.captureNone"), true);
        replacement = {windows, removed: replaceSummary(deck)};
        if (replacement.removed.windows || replacement.removed.processes) pending = "replace";
        else doReplace();
    }

    function doReplace() {
        pending = null;
        setDeckWindows(deck, replacement.windows);
        toast(t("home.capturedHere", {n: replacement.windows.length, name}));
    }

    /** 改回一行：焦点先交给相邻一行，没有就交给整块；键盘触发时再移到提示的「撤销」上。 */
    function revert(row, e) {
        const buttons = [...block.querySelectorAll(".revert")];
        const i = custom.indexOf(row);
        (buttons[i + 1] ?? buttons[i - 1] ?? block).focus();
        revertWithUndo(deck, row.fields, {focus: e.detail === 0, onUndo: () => focusRow(row.field)});
    }

    /** 撤销后这一行会回来，焦点交还给它的「改回全局」。 */
    async function focusRow(field) {
        await tick();
        block?.querySelector(`[data-row="${field}"] .revert`)?.focus();
    }

    function revertAll(e) {
        block.focus();
        pending = null;
        revertWithUndo(deck, Object.keys(deck.overrides ?? {}), {focus: e.detail === 0});
    }

    /** 删除后回到根层。 */
    function doDelete() {
        pending = null;
        const removed = name;
        if (!removeDeck(deck.id)) return;
        toast(t("home.deleted", {name: removed}));
        exitDeck();
    }
</script>

{#if deck}
    <div class="hero surface">
        <div class="preview-slot">
            <DeckPreview {deck} onbind={() => goTab("binding")}/>
        </div>

        <div class="info">
            {#if renaming}
                <input
                        class="input name-input"
                        aria-label={t("deckHome.renameAria")}
                        placeholder={fallbackName(deck, t)}
                        bind:value={draft}
                        onblur={commitRename}
                        onkeydown={onRenameKey}
                        use:focused
                />
            {:else}
                <button bind:this={nameBtn} class="rename" onclick={startRename} title={t("deckHome.rename")}>
                    <span class="type-subtitle">{name}</span>
                    <IconPencil height="15" width="15"/>
                </button>
            {/if}
            <p class="hint">{t("deckHome.counts", {w: rules.windows.length, p: rules.processes.length})}</p>
        </div>
    </div>

    <div class="stack">
        <HotkeyRecorder
                icon={IconKeyboard}
                label={t("home.deckHotkey")}
                description={t("home.deckHotkeyDesc")}
                bind:value={() => deck.hotkey, (hotkey) => updateDeck(deck, {hotkey})}
                switches={false}
                owner={"deck:" + deck.id}
        />

        <SettingsCard
                description={t("deckHome.captureDesc")}
                icon={IconReplace}
                label={t("deckHome.capture")}
        >
            {#snippet control()}
                <button class="btn" onclick={replace}>{t("deckHome.replace")}</button>
            {/snippet}
        </SettingsCard>

        <div bind:this={block} tabindex="-1">
            <SettingsCard
                    count={custom.length || null}
                    icon={IconSlidersHorizontal}
                    label={t("deckHome.overrides")}
            >
                {#snippet control()}
                    {#if custom.length}
                        <button class="btn" onclick={() => (pending = "revertAll")}>{t("deckHome.revertAll")}</button>
                    {:else}
                        <span class="hint">{t("deckHome.noOverrides")}</span>
                    {/if}
                {/snippet}
                {#if custom.length}
                    <ul class="rows" aria-label={t("deckHome.overrides")}>
                        {#each custom as row (row.field)}
                            <li class="override-row row" data-row={row.field}>
                                <span class="name">{row.label}</span>
                                <span class="value" title={row.value}>{row.value}</span>
                                <button
                                        class="revert icon"
                                        aria-label={t("override.revertRow", {name: row.label})}
                                        title={t("override.globalValue", {value: formatField(row.field, globalScope(), t)})}
                                        onclick={(e) => revert(row, e)}
                                >
                                    <IconRotateCcw height="14" width="14"/>
                                </button>
                            </li>
                        {/each}
                    </ul>
                {/if}
            </SettingsCard>
        </div>

        <!-- 删不了的原因写成说明文字：禁用的按钮不进 Tab 序列，title 谁也读不到 -->
        <SettingsCard
                icon={IconTrash}
                label={t("home.delete")}
                description={last ? t("home.deleteLast") : ""}
        >
            {#snippet control()}
                <button
                        class="btn danger"
                        disabled={last}
                        aria-describedby={last ? "deck-delete-why" : null}
                        onclick={() => (pending = "delete")}
                >{t("common.delete")}</button>
                {#if last}<span id="deck-delete-why" hidden>{t("home.deleteLast")}</span>{/if}
            {/snippet}
        </SettingsCard>
    </div>

    <ContentDialog closable={false} bind:open={() => pending === "replace", () => (pending = null)} title={t("deckHome.capture")}>
        <p class="dialog-body">
            {t("deckHome.captureBody", {
                name,
                n: replacement.windows.length,
                w: replacement.removed.windows,
                p: replacement.removed.processes,
            })}
        </p>
        {#snippet footer()}
            <button class="btn" data-autofocus onclick={() => (pending = null)}>{t("common.cancel")}</button>
            <button class="btn danger" onclick={doReplace}>{t("deckHome.replace")}</button>
        {/snippet}
    </ContentDialog>

    <ContentDialog closable={false} bind:open={() => pending === "revertAll", () => (pending = null)} title={t("deckHome.revertAll")}>
        <p class="dialog-body">{t("deckHome.revertAllBody", {name})}</p>
        {#snippet footer()}
            <button class="btn" data-autofocus onclick={() => (pending = null)}>{t("common.cancel")}</button>
            <button class="btn primary" onclick={revertAll}>{t("deckHome.revertAll")}</button>
        {/snippet}
    </ContentDialog>

    <ContentDialog closable={false} bind:open={() => pending === "delete", () => (pending = null)} title={t("home.deleteTitle")}>
        <p class="dialog-body">{t("home.deleteConfirm", {name})}</p>
        {#snippet footer()}
            <button class="btn" data-autofocus onclick={() => (pending = null)}>{t("common.cancel")}</button>
            <button class="btn danger" onclick={doDelete}>{t("home.delete")}</button>
        {/snippet}
    </ContentDialog>
{/if}

<style>
    /* 预览在左，名称与计数在右；放不下时上下排 */
    .hero {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 16px;
        padding: 10px;
    }

    /* 预览压低一档，给下方的单独设置列表留出余量 */
    .preview-slot {
        flex: 1 1 240px;
        display: flex;
        height: 80px;
    }

    .info {
        flex: 1 1 180px;
        min-width: 0;
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 4px;
    }

    /* 名字即改名入口：平时只是标题，指上去才浮出可点的底 */
    .rename {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        min-width: 0;
        max-width: 100%;
        padding: 2px 8px;
        margin-left: -8px;
        border-radius: var(--r-control);
        color: var(--text-3);
        transition: background var(--dur-fast) var(--ease-standard);
    }

    .rename:hover {
        background: var(--subtle-hover);
    }

    .rename:active {
        background: var(--subtle-pressed);
    }

    .rename span {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: var(--text);
    }

    /* 外观来自全局 .input；这里只对齐到名字按钮的位置。
       .input 的 font: inherit 排在字阶类之后、会把 .type-subtitle 冲掉，字阶得在这里写回 */
    .name-input {
        font: 600 20px/28px var(--font-display);
        width: 100%;
        margin-left: -8px;
        /* 1px 边框 + 7px 内边距 = 名字按钮的 8px，切换编辑时文字不挪位，高度也同为 32px */
        padding: 1px 7px;
    }

    /* 正文里带用户起的工作区名，名字很长且不含空格时也得能折行 */
    .dialog-body {
        overflow-wrap: anywhere;
    }

    .stack {
        display: flex;
        flex-direction: column;
        gap: 4px;
    }

    .rows {
        margin: 0;
        padding: 0;
        list-style: none;
    }

    /* 行首与头部标题对齐 */
    .row {
        padding: 0 10px 0 56px;
    }

    .row + .row {
        border-top: 1px solid var(--divider);
    }
</style>
