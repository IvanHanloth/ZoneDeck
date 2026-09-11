<script>
    // 工作区二级页的首页：上面是它的布局预览与名称，下面是这个工作区的常用入口。
    // 与 Windows 设置首页同一个路数——概览在上，逐项设置各自有页，这里只作跳板。
    import IconAppWindow from "~icons/lucide/app-window";
    import IconCheck from "~icons/lucide/check";
    import IconCrosshair from "~icons/lucide/crosshair";
    import IconEyeOff from "~icons/lucide/eye-off";
    import IconKeyboard from "~icons/lucide/keyboard";
    import IconPencil from "~icons/lucide/pencil";
    import IconSlidersHorizontal from "~icons/lucide/sliders-horizontal";
    import IconTrash from "~icons/lucide/trash-2";
    import IconZap from "~icons/lucide/zap";
    import SettingsCard from "../fluent/SettingsCard.svelte";
    import SettingsGroup from "../fluent/SettingsGroup.svelte";
    import ContentDialog from "../fluent/ContentDialog.svelte";
    import DeckPreview from "../widgets/DeckPreview.svelte";
    import {app, exitDeck, goTab} from "../../lib/stores/app.svelte.js";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {toast} from "../../lib/stores/toast.svelte.js";
    import {
        activeDeckId,
        clearOverrides,
        deckName,
        deckRules,
        effectiveScope,
        removeDeck,
        setDeckWindows,
        switchDeck,
    } from "../../lib/stores/decks.svelte.js";
    import {refreshWindows} from "../../lib/stores/windows.svelte.js";
    import {capturable, deckNameKey} from "../../lib/domain/decks.js";
    import {overriddenCount} from "../../lib/domain/scopeView.js";

    /** 正在配置的工作区，由 App 传入。 */
    let {deck} = $props();

    const name = $derived(deckName(deck));
    const isActive = $derived(!!deck && deck.id === activeDeckId());
    const rules = $derived(deckRules(deck));
    const overrides = $derived(overriddenCount(effectiveScope(deck), deck?.overrides, t));

    /** 改名：点名字就地编辑，回车或失焦落定，Esc 放弃。 */
    let renaming = $state(false);
    let draft = $state("");

    /** 待确认的动作："capture" | "revert" | "delete"；null 表示没有。 */
    let pending = $state(null);

    function startRename() {
        draft = deck?.name ?? "";
        renaming = true;
    }

    function commitRename() {
        if (!renaming) return;
        renaming = false;
        if (deck) deck.name = draft.trim();
    }

    function onRenameKey(e) {
        if (e.key === "Enter") commitRename();
        else if (e.key === "Escape") renaming = false;
    }

    /** 挂上就聚焦并全选，点一下名字即可直接改。 */
    function focused(node) {
        node.focus();
        node.select();
    }

    /** 按当前桌面上的窗口重写这个工作区的绑定；已有绑定时先确认。 */
    async function capture() {
        await refreshWindows().catch(() => {});
        if (capturable(app.available).length === 0) return toast(t("home.captureNone"), true);
        if (rules.windows.length || rules.processes.length) {
            pending = "capture";
            return;
        }
        doCapture();
    }

    function doCapture() {
        pending = null;
        const n = setDeckWindows(deck, capturable(app.available));
        toast(t("home.capturedHere", {n, name}));
    }

    function doRevert() {
        pending = null;
        if (clearOverrides(deck)) toast(t("deckHome.reverted", {name}));
    }

    /** 删掉之后这一层就没有可配置的对象了，退回根层。 */
    function doDelete() {
        pending = null;
        if (removeDeck(deck.id)) exitDeck();
    }
</script>

{#if deck}
    <div class="hero surface">
        <div class="preview-slot">
            <DeckPreview {deck}>
                {#snippet empty()}
                    <button class="btn" onclick={() => goTab("binding")}>{t("home.goBind")}</button>
                {/snippet}
            </DeckPreview>
        </div>

        <div class="title">
            {#if renaming}
                <input
                        class="name-input type-subtitle"
                        aria-label={t("deckHome.renameAria")}
                        placeholder={t(deckNameKey(deck))}
                        bind:value={draft}
                        onblur={commitRename}
                        onkeydown={onRenameKey}
                        use:focused
                />
            {:else}
                <button class="name" onclick={startRename} title={t("deckHome.rename")}>
                    <span class="type-subtitle">{name}</span>
                    <IconPencil height="15" width="15"/>
                </button>
            {/if}

            {#if isActive}
                <span class="chip on"><IconCheck height="12" width="12"/>{t("home.active")}</span>
            {:else}
                <button class="chip act" onclick={() => switchDeck(deck.id)}>
                    {t("home.activate")}
                </button>
            {/if}
        </div>

        <p class="hint counts">
            {t("deckHome.counts", {w: rules.windows.length, p: rules.processes.length})}
            {#if !isActive}· {t("deck.notActive")}{/if}
        </p>
    </div>

    <SettingsGroup title={t("deckHome.quickCard")}>
        <SettingsCard
                description={t("deckHome.bindingDesc")}
                icon={IconAppWindow}
                label={t("deckHome.binding")}
        >
            {#snippet control()}
                <span class="muted">{t("home.windowCount", {n: rules.windows.length})}</span>
                <span class="muted">{t("home.processCount", {n: rules.processes.length})}</span>
                <button class="btn" onclick={() => goTab("binding")}>{t("common.open")}</button>
            {/snippet}
        </SettingsCard>

        <SettingsCard
                description={t("deckHome.captureDesc")}
                icon={IconCrosshair}
                label={t("deckHome.capture")}
        >
            {#snippet control()}
                <button class="btn" onclick={capture}>{t("common.save")}</button>
            {/snippet}
        </SettingsCard>

        <SettingsCard
                description={t("home.deckHotkeyDesc")}
                icon={IconKeyboard}
                label={t("home.deckHotkey")}
        >
            {#snippet control()}
                <span class="muted">{deck.hotkey || t("home.hotkeyUnset")}</span>
                <button class="btn" onclick={() => goTab("hotkeys")}>{t("deckHome.goSet")}</button>
            {/snippet}
        </SettingsCard>
    </SettingsGroup>

    <SettingsGroup title={t("deckHome.configCard")}>
        <SettingsCard
                description={t("deckHome.hotkeysPageDesc")}
                icon={IconKeyboard}
                label={t("tab.hotkeys")}
        >
            {#snippet control()}
                <button class="btn" onclick={() => goTab("hotkeys")}>{t("common.open")}</button>
            {/snippet}
        </SettingsCard>

        <SettingsCard
                description={t("deckHome.hidePageDesc")}
                icon={IconEyeOff}
                label={t("tab.hide")}
        >
            {#snippet control()}
                <button class="btn" onclick={() => goTab("hide")}>{t("common.open")}</button>
            {/snippet}
        </SettingsCard>

        <SettingsCard
                description={t("deckHome.powerPageDesc")}
                icon={IconZap}
                label={t("tab.power")}
        >
            {#snippet control()}
                <button class="btn" onclick={() => goTab("power")}>{t("common.open")}</button>
            {/snippet}
        </SettingsCard>

        <SettingsCard
                description={t("deckHome.overridesDesc")}
                icon={IconSlidersHorizontal}
                label={t("deckHome.overrides")}
        >
            {#snippet control()}
                <span class="muted">{t("home.overriddenCount", {n: overrides})}</span>
                <button class="btn" disabled={overrides === 0} onclick={() => (pending = "revert")}>
                    {t("deckHome.revertAll")}
                </button>
            {/snippet}
        </SettingsCard>
    </SettingsGroup>

    <SettingsGroup title={t("deckHome.manageCard")}>
        <SettingsCard
                description={t("deckHome.deleteDesc")}
                icon={IconTrash}
                label={t("deckHome.delete")}
        >
            {#snippet control()}
                <button class="btn danger" onclick={() => (pending = "delete")}>
                    {t("common.delete")}
                </button>
            {/snippet}
        </SettingsCard>
    </SettingsGroup>

    <ContentDialog closable={false} bind:open={() => pending === "capture", () => (pending = null)} title={t("deckHome.captureTitle")}>
        <p>{t("deckHome.captureBody", {name, n: capturable(app.available).length})}</p>
        {#snippet footer()}
            <button class="btn" data-autofocus onclick={() => (pending = null)}>{t("common.cancel")}</button>
            <button class="btn primary" onclick={doCapture}>{t("home.captureOverwrite")}</button>
        {/snippet}
    </ContentDialog>

    <ContentDialog closable={false} bind:open={() => pending === "revert", () => (pending = null)} title={t("deckHome.revertAll")}>
        <p>{t("deckHome.revertAllBody", {name, n: overrides})}</p>
        {#snippet footer()}
            <button class="btn" data-autofocus onclick={() => (pending = null)}>{t("common.cancel")}</button>
            <button class="btn primary" onclick={doRevert}>{t("deckHome.revertAll")}</button>
        {/snippet}
    </ContentDialog>

    <ContentDialog closable={false} bind:open={() => pending === "delete", () => (pending = null)} title={t("home.deleteTitle")}>
        <p>{t("home.deleteConfirm", {name})}</p>
        {#snippet footer()}
            <button class="btn" data-autofocus onclick={() => (pending = null)}>{t("common.cancel")}</button>
            <button class="btn danger" onclick={doDelete}>{t("home.delete")}</button>
        {/snippet}
    </ContentDialog>
{/if}

<style>
    /* 不挂 .pad：概览区的内边距比通用卡片大一档 */
    .hero {
        display: flex;
        flex-direction: column;
        gap: 14px;
        padding: 20px;
    }

    /* 预览高度写死：卡片本身跟着内容长，预览再按比例撑就没有基准了 */
    .preview-slot {
        display: flex;
        height: 220px;
    }

    .title {
        display: flex;
        align-items: center;
        gap: 12px;
        min-width: 0;
    }

    /* 名字即改名入口：平时只是标题，指上去才浮出可点的底 */
    .name {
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

    .name:hover {
        background: var(--subtle-hover);
    }

    .name:active {
        background: var(--subtle-pressed);
    }

    .name span {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: var(--text);
    }

    .name-input {
        min-width: 0;
        flex: 0 1 360px;
        padding: 2px 8px;
        margin-left: -8px;
        color: var(--text);
        background: var(--control);
        border: 1px solid var(--stroke-strong);
        border-bottom-color: var(--stroke-control-strong);
        border-radius: var(--r-control);
        outline: none;
        user-select: text;
    }

    .name-input:focus {
        background: var(--control-focus);
        border-bottom: 2px solid var(--accent);
    }

    .counts {
        margin-top: -6px;
    }

    .chip {
        flex: none;
        display: inline-flex;
        align-items: center;
        gap: 5px;
        padding: 3px 10px;
        border-radius: 999px;
        border: 1px solid var(--stroke);
        background: var(--card);
        color: var(--text-2);
        font-size: 12px;
        line-height: 18px;
        white-space: nowrap;
    }

    .chip.on {
        border-color: transparent;
        background: var(--accent);
        color: var(--on-accent);
    }

    .chip.act {
        border-color: var(--accent);
        color: var(--accent);
        transition: background var(--dur-fast) var(--ease-standard);
    }

    .chip.act:hover {
        background: var(--subtle-hover);
    }

    .danger {
        color: var(--danger);
    }
</style>
