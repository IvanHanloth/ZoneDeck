<script>
    // 常驻窗口：在所有工作区都显示、不随工作区切换收起的窗口。勾选后可删除。
    // 添加入口在工作区概览的「临时窗口」里，这里只列出与移除。
    import {untrack} from "svelte";
    import IconAppWindow from "~icons/lucide/app-window";
    import IconPin from "~icons/lucide/pin";
    import ContentDialog from "../fluent/ContentDialog.svelte";
    import CheckBox from "../fluent/CheckBox.svelte";
    import SelectionTools from "../widgets/SelectionTools.svelte";
    import {app} from "../../lib/stores/app.svelte.js";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {toast} from "../../lib/stores/toast.svelte.js";
    import {pinnedWindows, removePinned} from "../../lib/stores/temporary.svelte.js";
    import {loadIcons} from "../../lib/stores/windows.svelte.js";
    import {NO_TITLE} from "../../lib/domain/grouping.js";

    let {open = $bindable(false)} = $props();

    const list = $derived(pinnedWindows());
    /** 选中的下标。 */
    let selected = $state([]);
    let closeBtn = $state(null);

    // 每次打开从空选择起步，并补上图标；只跟着开关走，图标陆续到达不清掉选择。
    $effect(() => {
        if (!open) return;
        untrack(() => {
            selected = [];
            loadIcons(pinnedWindows()).catch(() => {});
        });
    });

    function nameOf(rule) {
        if (!rule.title || rule.title === NO_TITLE) return rule.process || t("common.noTitleWindow");
        return rule.title;
    }

    function toggle(i) {
        selected = selected.includes(i) ? selected.filter((x) => x !== i) : [...selected, i];
    }

    /** 行里的勾选框自己处理点击；点行空白处只是鼠标的便利。 */
    function onRowClick(e, i) {
        if (e.target.closest("input, label, button")) return;
        toggle(i);
    }

    /** 删完焦点交给「关闭」：选中工具条随之消失。 */
    function remove() {
        const n = selected.length;
        if (!n) return;
        removePinned(selected);
        selected = [];
        toast(t("pinned.removed", {n}));
        closeBtn?.focus();
    }
</script>

<ContentDialog bind:open title={t("pinned.title")}>
    <p class="hint lead">{t("pinned.hint")}</p>

    <div class="list-box">
        <div class="list-title">
            <span class="title-text"><IconPin width="15" height="15"/> {t("pinned.title")}</span>
            <span class="count">{list.length}</span>
            {#if selected.length}
                <SelectionTools count={selected.length} onremove={remove} onclear={() => (selected = [])}/>
            {/if}
        </div>
        <div class="lv-body" role="group" aria-label={t("pinned.title")}>
            {#if list.length === 0}
                <p class="hint lv-empty">{t("pinned.empty")}</p>
            {:else}
                {#each list as rule, i (i + ":" + rule.hwnd + ":" + rule.title)}
                    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
                    <div class="lv-row" class:sel={selected.includes(i)} onclick={(e) => onRowClick(e, i)}>
                        <CheckBox
                                small
                                checked={selected.includes(i)}
                                onchange={() => toggle(i)}
                                ariaLabel={t("pinned.select", {name: nameOf(rule)})}
                        />
                        {#if app.icons[rule.path]}
                            <img class="ic" src={app.icons[rule.path]} alt=""/>
                        {:else}
                            <span class="ic fallback" aria-hidden="true"><IconAppWindow width="14" height="14"/></span>
                        {/if}
                        <span class="title" title={nameOf(rule)}>{nameOf(rule)}</span>
                        <span class="proc" title={rule.path || rule.process}>{rule.process || t("common.unknownProcess")}</span>
                    </div>
                {/each}
            {/if}
        </div>
    </div>

    {#snippet footer()}
        <button bind:this={closeBtn} class="btn primary" onclick={() => (open = false)}>{t("common.close")}</button>
    {/snippet}
</ContentDialog>

<style>
    .lead {
        margin-bottom: 8px;
    }

    .list-box {
        flex: none;
        max-height: 320px;
    }

    .lv-row {
        cursor: default;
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

    .title {
        flex: 1 1 0;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .proc {
        flex: 0 1 auto;
        max-width: 40%;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font-size: 12px;
        color: var(--text-2);
    }
</style>
