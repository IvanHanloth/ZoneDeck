<script>
    // 列表标题栏右侧在有选中项时换上的工具：已选几项、删除、取消选择。
    // 删除只在选中之后出现，平时标题栏只放添加类按钮。
    import IconTrash from "~icons/lucide/trash-2";
    import IconX from "~icons/lucide/x";
    import {t} from "../../lib/stores/i18n.svelte.js";

    // actions：可选，放在删除左边的额外批量操作（如绑定页的「管理」）。
    let {count, onremove, onclear, actions} = $props();
</script>

<div class="tools selection" role="group" aria-label={t("selection.aria")}>
    <span class="picked" aria-live="polite">{t("selection.count", {n: count})}</span>
    {@render actions?.()}
    <button class="mini danger" onclick={() => onremove?.()}>
        <IconTrash height="14" width="14"/> {t("common.delete")}
    </button>
    <button class="mini icon" title={t("selection.clear")} aria-label={t("selection.clear")} onclick={() => onclear?.()}>
        <IconX height="14" width="14"/>
    </button>
</div>

<style>
    .selection {
        align-items: center;
    }

    .picked {
        color: var(--text-2);
        font-size: 12px;
        white-space: nowrap;
        margin-right: 2px;
    }
</style>
