<script>
    // 热键页：全局生效的键盘热键，按 GLOBAL_HOTKEYS 渲染，查重也用同一份清单。
    import SettingsGroup from "../fluent/SettingsGroup.svelte";
    import HotkeyRecorder from "../widgets/HotkeyRecorder.svelte";
    import ContentDialog from "../fluent/ContentDialog.svelte";
    import IconTable from "~icons/lucide/table-2";
    import {keyLabel} from "../../lib/stores/keylabels.svelte.js";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {app} from "../../lib/stores/app.svelte.js";
    import {GLOBAL_HOTKEYS, hotkeyOwner, hotkeyTable} from "../../lib/domain/hotkey.js";

    /** 按分组摊开，组与组内顺序都同 GLOBAL_HOTKEYS。 */
    const GROUPS = [...new Set(GLOBAL_HOTKEYS.map((h) => h.groupKey))].map((key) => ({
        key,
        items: GLOBAL_HOTKEYS.filter((h) => h.groupKey === key),
    }));

    const hotkey = $derived(app.config.hotkey);

    // 热键表：所有已设置的热键（热键页、工作区直达、窗口组切换）及其功能。
    let tableOpen = $state(false);
    const tableRows = $derived(tableOpen ? hotkeyTable(app.config, t) : []);

    // 本页不再整页暂停监控：只有录制热键时由 HotkeyRecorder 自己暂停。
</script>

<div class="stack">
    <div class="bar">
        <button class="btn" type="button" onclick={() => (tableOpen = true)}>
            <IconTable width="16" height="16"/>
            <span>{t("globalHotkeys.table")}</span>
        </button>
    </div>

    {#each GROUPS as group (group.key)}
        <SettingsGroup title={t(group.key)}>
            {#each group.items as item (item.field)}
                <HotkeyRecorder
                        bind:hook={
                            () => hotkey[`${item.field}_hook`],
                            (v) => (hotkey[`${item.field}_hook`] = v)
                        }
                        bind:intercept={
                            () => hotkey[`${item.field}_intercept`],
                            (v) => (hotkey[`${item.field}_intercept`] = v)
                        }
                        bind:value={
                            () => hotkey[`${item.field}_hotkey`],
                            (v) => (hotkey[`${item.field}_hotkey`] = v)
                        }
                        description={item.descKey ? t(item.descKey) : ""}
                        icon={item.icon}
                        label={t(item.labelKey)}
                        owner={hotkeyOwner(item.field)}
                />
            {/each}
        </SettingsGroup>
    {/each}
</div>

<ContentDialog title={t("globalHotkeys.table")} bind:open={tableOpen}>
    {#if tableRows.length === 0}
        <p class="empty">{t("globalHotkeys.tableEmpty")}</p>
    {:else}
        <table class="table">
            <thead>
            <tr>
                <th scope="col">{t("globalHotkeys.tableKey")}</th>
                <th scope="col">{t("globalHotkeys.tableAction")}</th>
            </tr>
            </thead>
            <tbody>
            {#each tableRows as row, i (i)}
                <tr>
                    <td class="combo">
                        {#each row.combo.split("+").map((k) => k.trim()).filter(Boolean) as k, j (j)}
                            <kbd class="key" title={k}>{keyLabel(k)}</kbd>
                        {/each}
                    </td>
                    <td>{row.action}</td>
                </tr>
            {/each}
            </tbody>
        </table>
    {/if}
    {#snippet footer()}
        <button class="btn" type="button" data-autofocus onclick={() => (tableOpen = false)}>
            {t("globalHotkeys.tableClose")}
        </button>
    {/snippet}
</ContentDialog>

<style>
    /* 标题下方、靠右的一行工具按钮 */
    .bar {
        display: flex;
        justify-content: flex-end;
        margin-bottom: -12px;
    }
    .bar .btn {
        display: inline-flex;
        align-items: center;
        gap: 8px;
    }
    .table {
        width: 100%;
        border-collapse: collapse;
        font-size: 14px;
    }
    .table th {
        text-align: left;
        font-weight: 600;
        font-size: 12px;
        color: var(--text-2);
        padding: 0 12px 8px 0;
        border-bottom: 1px solid var(--divider);
    }
    .table td {
        padding: 8px 12px 8px 0;
        border-bottom: 1px solid var(--divider);
        vertical-align: middle;
    }
    .table tr:last-child td {
        border-bottom: none;
    }
    .combo {
        white-space: nowrap;
        width: 1%;
    }
    .key {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        min-width: 24px;
        height: 24px;
        padding: 0 6px;
        margin-right: 4px;
        border: 1px solid var(--stroke);
        border-bottom-color: var(--stroke-strong);
        border-radius: var(--r-control);
        background: var(--control);
        font-family: inherit;
        font-size: 12px;
    }
    .empty {
        margin: 0;
        color: var(--text-2);
    }
    .stack {
        display: flex;
        flex-direction: column;
        gap: 24px;
    }
</style>
