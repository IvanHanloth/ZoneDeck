<script>
    // 名称后面的小锁：这一组设了访问密码。没设就什么都不画。
    import IconLock from "~icons/lucide/lock";
    import {t} from "../../lib/stores/i18n.svelte.js";

    let {group, size = 14} = $props();
</script>

{#if group?.guard}
    <span class="lock" role="img" aria-label={t("guard.mark")} title={t("guard.mark")}>
        <IconLock height={size} width={size}/>
    </span>
{/if}

<style>
    .lock {
        flex: none;
        display: inline-flex;
        color: var(--text-2);
    }
</style>
