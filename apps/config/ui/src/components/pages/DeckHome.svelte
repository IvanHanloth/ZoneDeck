<script>
    // 工作区 / 窗口组概览。上方是预览与改名；下方两栏：左边是访问密码与这一组自己的设置
    // （热键、替换绑定、删除……），右边是临时窗口与单独设置的项（「工作区配置」）。
    // 两种组共用这一页，差别只在文案、热键的含义与「最后一个工作区不可删」。
    // 工作区多一个「新开的窗口归入此工作区」开关和它收下的临时窗口；窗口组换成「跟随隐藏热键」。
    import {onMount, tick} from "svelte";
    import IconAppWindow from "~icons/lucide/app-window";
    import IconEyeOff from "~icons/lucide/eye-off";
    import IconHourglass from "~icons/lucide/hourglass";
    import IconSquarePlus from "~icons/lucide/square-plus";
    import IconKeyboard from "~icons/lucide/keyboard";
    import IconPencil from "~icons/lucide/pencil";
    import IconReplace from "~icons/lucide/replace";
    import IconRotateCcw from "~icons/lucide/rotate-ccw";
    import IconSlidersHorizontal from "~icons/lucide/sliders-horizontal";
    import IconTrash from "~icons/lucide/trash-2";
    import SettingsCard from "../fluent/SettingsCard.svelte";
    import ToggleSwitch from "../fluent/ToggleSwitch.svelte";
    import ContentDialog from "../fluent/ContentDialog.svelte";
    import DeckPreview from "../widgets/DeckPreview.svelte";
    import GuardCard from "../widgets/GuardCard.svelte";
    import GuardVerifyDialog from "../modals/GuardVerify.svelte";
    import HotkeyRecorder from "../widgets/HotkeyRecorder.svelte";
    import {app, exitDeck, goTab} from "../../lib/stores/app.svelte.js";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {toast} from "../../lib/stores/toast.svelte.js";
    import {
        deckName,
        deckRules,
        decks,
        groupsOf,
        kindOf,
        effectiveScope,
        globalScope,
        removeDeck,
        setDeckWindows,
        updateDeck,
    } from "../../lib/stores/decks.svelte.js";
    import {revertWithUndo} from "../../lib/stores/override.svelte.js";
    import {refreshWindows} from "../../lib/stores/windows.svelte.js";
    import {bindTemporary, pinTemporary, refreshTemporary, temporaryOf} from "../../lib/stores/temporary.svelte.js";
    import {capturable, fallbackName, replaceSummary, settleDeckName} from "../../lib/domain/decks.js";
    import {formatField, scopeSections} from "../../lib/domain/scopeView.js";
    import {isGestureRow} from "../../lib/domain/gestures.js";
    import {listTabOf} from "../../lib/ui/nav.js";

    /** 正在配置的工作区，由 App 传入。 */
    let {deck} = $props();

    const kind = $derived(kindOf(deck));
    const isSet = $derived(kind === "set");
    const name = $derived(deckName(deck));
    const rules = $derived(deckRules(deck));
    /** 只剩一个工作区时不可删，同管理对话框；窗口组可以一个都没有。 */
    const last = $derived(!isSet && decks().length < 2);
    /** 这个工作区收下的临时窗口；窗口组没有。 */
    const temps = $derived(isSet ? [] : temporaryOf(deck?.id));

    onMount(() => {
        if (!isSet) refreshTemporary();
    });

    /** 临时窗口的显示名：没有标题时退回进程名。 */
    function tempName(w) {
        return w.title || w.process || t("common.noTitleWindow");
    }

    /** 处理完一行，焦点交给下一行的同一个按钮；整块都处理完了就交给「工作区配置」。 */
    async function settleTemp(action, w, e) {
        const act = e.currentTarget.dataset.act;
        const rows = [...(tempBlock?.querySelectorAll(".temps li") ?? [])];
        const i = rows.findIndex((r) => r.dataset.hwnd === String(w.hwnd));
        action();
        await tick();
        const next = tempBlock?.querySelectorAll(`.temps li [data-act="${act}"]`) ?? [];
        (next[Math.min(i, next.length - 1)] ?? (temps.length ? tempBlock : block))?.focus();
    }

    /** 临时窗口整块；最后一行处理完后焦点落在这里。 */
    let tempBlock = $state(null);

    /** 单独设置的行，按页面顺序排成一列；窗口组的手势绑定是它自己的，不在此列。 */
    const custom = $derived(
        scopeSections(effectiveScope(deck), deck?.overrides, t, true, isSet).flatMap((s) => s.rows),
    );

    /** 改名：点名字就地编辑，回车或失焦落定，Esc 放弃。 */
    let renaming = $state(false);
    let draft = $state("");
    let nameBtn = $state(null);

    /** 待确认的动作："replace" | "revertAll" | "unlockDelete" | "delete"；null 表示没有。 */
    let pending = $state(null);
    /** 待替换的当前窗口与将移除的规则数。 */
    let replacement = $state({windows: [], removed: replaceSummary(null)});

    /** 「工作区配置」整块；最后一行改回后焦点落在这里。 */
    let block = $state(null);

    function startRename() {
        draft = deck?.name ?? "";
        renaming = true;
    }

    /** 名称留空时落定为「工作区 {n}」，默认工作区除外。 */
    function commitRename() {
        if (!renaming) return;
        renaming = false;
        updateDeck(deck, {name: settleDeckName(deck, draft, groupsOf(kind), t, kind)});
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
        const windows = capturable(app.available, app.config.whitelist);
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
        // 窗口组的手势绑定不跟随全局，「全部改回」不动它们。
        const fields = Object.keys(deck.overrides ?? {}).filter((f) => !(isSet && isGestureRow([f])));
        revertWithUndo(deck, fields, {focus: e.detail === 0});
    }

    /** 设了访问密码的先输对密码，再走删除确认。 */
    function askDelete() {
        pending = deck.guard ? "unlockDelete" : "delete";
    }

    /** 先让密码框收起并归还焦点，再打开确认框。 */
    async function unlocked() {
        pending = null;
        await tick();
        pending = "delete";
    }

    /** 删除后回到根层。 */
    function doDelete() {
        pending = null;
        const removed = name;
        // 删掉之后 deck 会回落到别的组，回哪个列表要先记下。
        const list = listTabOf(kind);
        if (!removeDeck(deck.id)) return;
        toast(t("home.deleted", {name: removed}));
        exitDeck(list);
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
                        aria-label={t(isSet ? "sets.renameAria" : "deckHome.renameAria")}
                        placeholder={fallbackName(deck, t, kind)}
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

    <div class="columns">
        <div class="column">
            <section class="surface box">
                <GuardCard group={deck} variant="sub"/>
            </section>

            <section class="surface box grow">
                <HotkeyRecorder
                        variant="sub"
                        icon={IconKeyboard}
                        label={t(isSet ? "sets.hotkey" : "home.deckHotkey")}
                        description={t(isSet ? "sets.hotkeyDesc" : "home.deckHotkeyDesc")}
                        bind:value={() => deck.hotkey, (hotkey) => updateDeck(deck, {hotkey})}
                        switches={false}
                        owner={"deck:" + deck.id}
                />

                {#if isSet}
                    <SettingsCard
                            variant="sub"
                            icon={IconEyeOff}
                            label={t("sets.followHide")}
                            description={t("sets.followHideDesc")}
                    >
                        {#snippet control()}
                            <ToggleSwitch
                                    bind:checked={() => !!deck.follow_main_hide, (v) => updateDeck(deck, {follow_main_hide: v})}
                            />
                        {/snippet}
                    </SettingsCard>
                {:else}
                    <SettingsCard
                            variant="sub"
                            icon={IconSquarePlus}
                            label={t("deckHome.adoptNew")}
                            description={t("deckHome.adoptNewDesc")}
                    >
                        {#snippet control()}
                            <ToggleSwitch
                                    bind:checked={() => deck.adopt_new_windows ?? true, (v) => updateDeck(deck, {adopt_new_windows: v})}
                            />
                        {/snippet}
                    </SettingsCard>
                {/if}

                <SettingsCard
                        variant="sub"
                        description={t("deckHome.captureDesc")}
                        icon={IconReplace}
                        label={t("deckHome.capture")}
                >
                    {#snippet control()}
                        <button class="btn" onclick={replace}>{t("deckHome.replace")}</button>
                    {/snippet}
                </SettingsCard>

                <!-- 删不了的原因写成说明文字：禁用的按钮不进 Tab 序列，title 谁也读不到 -->
                <SettingsCard
                        variant="sub"
                        icon={IconTrash}
                        label={t(isSet ? "sets.delete" : "home.delete")}
                        description={last ? t("home.deleteLast") : ""}
                >
                    {#snippet control()}
                        <button
                                class="btn danger"
                                disabled={last}
                                aria-describedby={last ? "deck-delete-why" : null}
                                onclick={askDelete}
                        >{t("common.delete")}</button>
                        {#if last}<span id="deck-delete-why" hidden>{t("home.deleteLast")}</span>{/if}
                    {/snippet}
                </SettingsCard>
            </section>
        </div>

        <div class="column">
            {#if temps.length}
                <section bind:this={tempBlock} class="surface box" tabindex="-1">
                    <SettingsCard
                            variant="sub"
                            count={temps.length}
                            icon={IconHourglass}
                            label={t("temporary.title")}
                            description={t("temporary.desc")}
                    >
                        <ul class="rows temps" aria-label={t("temporary.title")}>
                            {#each temps as w (w.hwnd)}
                                <li class="temp-row row" class:off={!w.visible} data-hwnd={w.hwnd}>
                                    {#if app.icons[w.path]}
                                        <img class="ic" src={app.icons[w.path]} alt=""/>
                                    {:else}
                                        <span class="ic fallback" aria-hidden="true"><IconAppWindow width="14" height="14"/></span>
                                    {/if}
                                    <span class="temp-text">
                                        <span class="temp-title" title={tempName(w)}>{tempName(w)}</span>
                                        <span class="temp-proc" title={w.path || w.process}>{w.process || t("common.unknownProcess")}</span>
                                    </span>
                                    {#if !w.visible}
                                        <span class="badge">{t("temporary.hidden")}</span>
                                    {/if}
                                    <span class="temp-actions">
                                        <button
                                                class="mini"
                                                data-act="bind"
                                                aria-label={t("temporary.bindAria", {name: tempName(w)})}
                                                onclick={(e) => settleTemp(() => bindTemporary(deck, w), w, e)}
                                        >{t("temporary.bind")}</button>
                                        <button
                                                class="mini"
                                                data-act="pin"
                                                aria-label={t("temporary.pinAria", {name: tempName(w)})}
                                                onclick={(e) => settleTemp(() => pinTemporary(deck.id, w), w, e)}
                                        >{t("temporary.pin")}</button>
                                    </span>
                                </li>
                            {/each}
                        </ul>
                    </SettingsCard>
                </section>
            {/if}

            <section bind:this={block} class="surface box grow custom" tabindex="-1">
                <SettingsCard
                        variant="sub"
                        icon={IconSlidersHorizontal}
                        label={t(isSet ? "sets.overrides" : "deckHome.overrides")}
                >
                    {#snippet control()}
                        {#if custom.length}
                            <button class="btn" onclick={() => (pending = "revertAll")}>{t("deckHome.revertAll")}</button>
                        {/if}
                    {/snippet}
                </SettingsCard>
                {#if custom.length}
                    <ul class="rows" aria-label={t(isSet ? "sets.overrides" : "deckHome.overrides")}>
                        {#each custom as row (row.field)}
                            <li class="override-row row" data-row={row.field}>
                                <span class="name" title={row.label}>{row.label}</span>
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
                {:else}
                    <p class="hint none">{t("deckHome.noOverrides")}</p>
                {/if}
            </section>
        </div>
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

    {#if pending === "unlockDelete"}
        <GuardVerifyDialog
                group={deck}
                {name}
                onclose={() => (pending = null)}
                onpass={unlocked}
                title={t(isSet ? "sets.deleteTitle" : "home.deleteTitle")}
        />
    {/if}

    <ContentDialog closable={false} bind:open={() => pending === "delete", () => (pending = null)} title={t(isSet ? "sets.deleteTitle" : "home.deleteTitle")}>
        <p class="dialog-body">{t("home.deleteConfirm", {name})}</p>
        {#snippet footer()}
            <button class="btn" data-autofocus onclick={() => (pending = null)}>{t("common.cancel")}</button>
            <button class="btn danger" onclick={doDelete}>{t(isSet ? "sets.delete" : "home.delete")}</button>
        {/snippet}
    </ContentDialog>
{/if}

<style>
    /* 预览在左，名称与计数在右；放不下时上下排 */
    .hero {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 20px;
        padding: 12px;
    }

    .preview-slot {
        flex: 1 1 240px;
        display: flex;
        height: 152px;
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

    /* 左右等宽、底边对齐；一栏不足 300px 时上下排。
       不用容器查询：它会让里面 position: fixed 的对话框以此为包含块 */
    .columns {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(min(100%, max(300px, (100% - 12px) / 2)), 1fr));
        gap: 12px;
    }

    .column {
        min-width: 0;
        display: flex;
        flex-direction: column;
        gap: 12px;
    }

    /* 一个方框装多行：行与行之间只用分隔线 */
    .box {
        --sub-pad-start: 16px;
        --sub-pad-end: 16px;
        min-width: 0;
        overflow: clip;
    }

    /* 卡面由方框画，里面的行不再叠一层底色与边框 */
    .box :global(.card.sub) {
        background: none;
        border: 0;
        border-radius: 0;
        border-top: 1px solid var(--divider);
    }

    .box > :global(.card.sub:first-child) {
        border-top: 0;
    }

    /* 每栏下面那一框撑满剩余高度，两栏底边对齐 */
    .grow {
        flex: 1;
    }

    .custom {
        display: flex;
        flex-direction: column;
    }

    .custom .rows {
        padding: 4px 0;
        border-top: 1px solid var(--divider);
    }

    .none {
        flex: 1;
        display: flex;
        align-items: center;
        justify-content: center;
        min-height: 96px;
        padding: 16px;
        border-top: 1px solid var(--divider);
        text-align: center;
    }

    .rows {
        margin: 0;
        padding: 0;
        list-style: none;
    }

    /* 半栏宽，行首顶到图标的位置，把宽度留给名称与取值 */
    .row {
        padding: 0 10px 0 16px;
    }

    .custom .row {
        min-height: 36px;
    }

    .row + .row {
        border-top: 1px solid var(--divider);
    }

    /* 临时窗口：图标、标题与进程名、状态，两个动作靠右；窄了动作换到下一行 */
    .temp-row {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 6px 10px;
        min-height: 44px;
        padding-top: 6px;
        padding-bottom: 6px;
    }

    .ic {
        flex: none;
        width: 16px;
        height: 16px;
    }

    .ic.fallback {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        color: var(--text-2);
    }

    .temp-text {
        flex: 1 1 0;
        min-width: 96px;
        display: flex;
        flex-direction: column;
    }

    .temp-title,
    .temp-proc {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .temp-proc {
        font-size: 12px;
        line-height: 16px;
        color: var(--text-2);
    }

    /* 随工作区收起的窗口淡一档，状态另有文字说明 */
    .temp-row.off .ic,
    .temp-row.off .temp-title {
        opacity: 0.6;
    }

    .badge {
        flex: none;
        font-size: 12px;
        line-height: 16px;
        padding: 1px 8px;
        white-space: nowrap;
        border-radius: 99px;
        color: var(--text-2);
        background: var(--control-alt);
    }

    .temp-actions {
        flex: none;
        display: flex;
        gap: 6px;
        margin-inline-start: auto;
    }
</style>
