<script>
    // 工作区 / 窗口组管理：拖动或输入序号排序，删除。`kind` 决定管哪一种。
    import {tick} from "svelte";
    import IconGripVertical from "~icons/lucide/grip-vertical";
    import IconTrash from "~icons/lucide/trash-2";
    import IconCheck from "~icons/lucide/check";
    import ContentDialog from "../fluent/ContentDialog.svelte";
    import TextBox from "../fluent/TextBox.svelte";
    import GuardMark from "../widgets/GuardMark.svelte";
    import GuardVerifyDialog from "./GuardVerify.svelte";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {toast} from "../../lib/stores/toast.svelte.js";
    import {activeDeckId, deckName, groupsOf, moveDeckTo, removeDeck} from "../../lib/stores/decks.svelte.js";

    let {open = $bindable(false), kind = "workspace"} = $props();

    const isSet = $derived(kind === "set");
    const list = $derived(groupsOf(kind));
    /** 工作区至少留一个；窗口组可以删光。 */
    const locked = $derived(!isSet && list.length < 2);
    const deleteLabel = $derived(t(isSet ? "sets.delete" : "home.delete"));
    /** 正在拖的那一条的 id；null 表示没在拖。 */
    let dragging = $state(null);
    /** 待确认删除的工作区；有值即弹出二次确认。 */
    let pending = $state(null);
    /** 设了访问密码、要先输对密码才能删的那一个。 */
    let unlocking = $state(null);
    let closeBtn = $state(null);

    /** 编号输入框里的临时值，失焦或回车才生效。 */
    let draftIndex = $state({});

    function onDragStart(e, id) {
        dragging = id;
        e.dataTransfer.effectAllowed = "move";
        // Firefox 不设 data 就不触发拖拽。
        e.dataTransfer.setData("text/plain", id);
    }

    function onDragOver(e, overId) {
        if (!dragging || dragging === overId) return;
        e.preventDefault();
        const from = list.findIndex((d) => d.id === dragging);
        const to = list.findIndex((d) => d.id === overId);
        if (from >= 0 && to >= 0) moveDeckTo(dragging, to);
    }

    /** 编号从 1 数起；越界的夹回范围内。 */
    function commitIndex(deck) {
        const raw = Number(draftIndex[deck.id]);
        delete draftIndex[deck.id];
        if (!Number.isFinite(raw)) return;
        const to = Math.min(list.length - 1, Math.max(0, Math.round(raw) - 1));
        moveDeckTo(deck.id, to);
    }

    function askDelete(deck) {
        if (deck.guard) unlocking = deck;
        else pending = deck;
    }

    /** 先让密码框收起并归还焦点，再打开确认框。 */
    async function unlocked() {
        const deck = unlocking;
        unlocking = null;
        await tick();
        pending = deck;
    }

    /** 删掉的那一行随之消失，焦点交给「关闭」。 */
    async function confirmDelete() {
        const deck = pending;
        pending = null;
        const name = deckName(deck);
        if (!deck || !removeDeck(deck.id)) return;
        toast(t("home.deleted", {name}));
        await tick();
        closeBtn?.focus();
    }
</script>

<ContentDialog bind:open title={t(isSet ? "sets.manageTitle" : "manage.title")}>
    <p class="hint lead">{t(isSet ? "sets.manageHint" : "manage.hint")}</p>

    <ul class="list">
        {#each list as deck, i (deck.id)}
            <li
                    class="row"
                    class:dragging={dragging === deck.id}
                    draggable="true"
                    ondragstart={(e) => onDragStart(e, deck.id)}
                    ondragend={() => (dragging = null)}
                    ondragover={(e) => onDragOver(e, deck.id)}
            >
                <span class="grip" aria-hidden="true"><IconGripVertical width="15" height="15"/></span>

                <TextBox
                        width="58px"
                        type="number"
                        min={1}
                        max={list.length}
                        ariaLabel={t("manage.indexAria", { name: deckName(deck) })}
                        value={draftIndex[deck.id] ?? i + 1}
                        oninput={(e) => (draftIndex[deck.id] = e.currentTarget.value)}
                        onblur={() => commitIndex(deck)}
                />

                <span class="name">{deckName(deck)}</span>
                <GuardMark group={deck}/>

                {#if !isSet && deck.id === activeDeckId()}
                    <span class="chip on"><IconCheck width="12" height="12"/>{t("home.active")}</span>
                {/if}

                <span class="count type-caption">
          {t("manage.counts", {
              w: deck.window_rules?.length ?? 0,
              p: deck.process_rules?.length ?? 0,
          })}
        </span>

                <button
                        class="mini icon danger"
                        title={locked ? t("home.deleteLast") : deleteLabel}
                        aria-label={deleteLabel}
                        aria-describedby={locked ? "deck-delete-hint" : null}
                        disabled={locked}
                        onclick={() => askDelete(deck)}
                >
                    <IconTrash width="14" height="14"/>
                </button>
            </li>
        {/each}
    </ul>

    <!-- 禁用按钮收不到焦点、title 也常看不到，禁用原因得明写出来 -->
    {#if locked}
        <p id="deck-delete-hint" class="hint delete-hint">{t("home.deleteLast")}</p>
    {/if}

    {#snippet footer()}
        <button bind:this={closeBtn} class="btn primary" onclick={() => (open = false)}>{t("common.close")}</button>
    {/snippet}
</ContentDialog>

{#if unlocking}
    <GuardVerifyDialog
            group={unlocking}
            name={deckName(unlocking)}
            onclose={() => (unlocking = null)}
            onpass={unlocked}
            title={t(isSet ? "sets.deleteTitle" : "home.deleteTitle")}
    />
{/if}

<ContentDialog closable={false} bind:open={() => !!pending, () => (pending = null)} title={t(isSet ? "sets.deleteTitle" : "home.deleteTitle")}>
    <p>{t("home.deleteConfirm", {name: deckName(pending)})}</p>
    {#snippet footer()}
        <button class="btn" data-autofocus onclick={() => (pending = null)}>{t("common.cancel")}</button>
        <button class="btn danger" onclick={confirmDelete}>{deleteLabel}</button>
    {/snippet}
</ContentDialog>

<style>
    .list {
        list-style: none;
        margin: 0;
        padding: 0;
        display: flex;
        flex-direction: column;
        gap: 6px;
    }

    .row {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 8px 10px;
        border: 1px solid var(--divider);
        border-radius: var(--r-control);
        background: var(--card);
        cursor: grab;
    }

    .row.dragging {
        opacity: 0.5;
        cursor: grabbing;
    }

    .grip {
        flex: none;
        display: inline-flex;
        color: var(--text-2);
    }

    .name {
        flex: 1;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .count {
        flex: none;
        color: var(--text-2);
        white-space: nowrap;
    }

    .chip {
        flex: none;
        display: inline-flex;
        align-items: center;
        gap: 4px;
        padding: 1px 8px;
        border-radius: 999px;
        font-size: 12px;
        line-height: 16px;
        white-space: nowrap;
    }

    .chip.on {
        background: var(--accent);
        color: var(--on-accent);
    }

    .lead {
        margin-bottom: 8px;
    }

    .delete-hint {
        margin-top: 8px;
    }
</style>
