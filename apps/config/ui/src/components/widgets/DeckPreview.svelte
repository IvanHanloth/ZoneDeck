<script>
    // 绑定预览：线框图 + 图标展示工作区绑定的窗口 / 进程的堆叠关系，首页与概览共用。
    import IconAppWindow from "~icons/lucide/app-window";
    import IconBoxes from "~icons/lucide/boxes";
    import IconRegex from "~icons/lucide/regex";
    import {app} from "../../lib/stores/app.svelte.js";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {deckRules} from "../../lib/stores/decks.svelte.js";
    import {cascadeStyle, itemLabel, previewItems} from "../../lib/domain/decks.js";

    /** 画哪个工作区；`onbind` 为空状态下主按钮的动作，不传则不显示按钮。 */
    let {deck = null, onbind = null} = $props();

    const items = $derived(previewItems(deckRules(deck)));
    let height = $state(0);
</script>

<div class="preview" bind:clientHeight={height}>
    {#if items.shown.length === 0}
        <div class="empty">
            <p class="hint">{t("home.empty")}</p>
            {#if onbind}
                <button class="btn" onclick={onbind}>{t("home.goBind")}</button>
            {/if}
        </div>
    {:else}
        {#each items.shown as item, j}
            <div
                    class="mini-win"
                    class:process={item.kind === "process"}
                    style={cascadeStyle(j, items.shown.length, height)}
            >
                <div class="mw-bar">
                    {#if app.icons[item.rule.path]}
                        <img alt="" class="mw-ico" src={app.icons[item.rule.path]}/>
                    {:else if item.rule.regex != null}
                        <IconRegex height="12" width="12"/>
                    {:else if item.kind === "process"}
                        <IconBoxes height="12" width="12"/>
                    {:else}
                        <IconAppWindow height="12" width="12"/>
                    {/if}
                    <span class="mw-title">{itemLabel(item)}</span>
                    <span aria-hidden="true" class="mw-dots"><i></i><i></i><i></i></span>
                </div>
                <div class="mw-body">
                    <span class="sk w-60"></span>
                    <span class="sk w-40"></span>
                </div>
            </div>
        {/each}
        {#if items.extra > 0}
            <span class="extra">+{items.extra}</span>
        {/if}
    {/if}
</div>

<style>
    /* 线框预览区 */
    .preview {
        flex: 1;
        position: relative;
        border: 1px dashed var(--stroke);
        border-radius: var(--r-control);
        background: var(--card-2);
        min-height: 0;
        overflow: hidden;
    }

    .empty {
        height: 100%;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 12px;
        padding: 8px;
        text-align: center;
    }

    .mini-win {
        position: absolute;
        width: 46%;
        height: 55%;
        display: flex;
        flex-direction: column;
        background: var(--solid-bg);
        border: 1px solid var(--stroke);
        border-radius: var(--r-control);
        box-shadow: var(--shadow-card);
    }

    .mw-bar {
        flex: none;
        display: flex;
        align-items: center;
        gap: 6px;
        padding: 4px 8px;
        border-bottom: 1px solid var(--divider);
        color: var(--text-2);
        font-size: 12px;
        line-height: 16px;
    }

    /* 进程规则：标题栏斜纹提示「整组进程」而非单个窗口 */
    .mini-win.process .mw-bar {
        background: repeating-linear-gradient(
                -45deg,
                transparent 0 6px,
                var(--subtle-hover) 6px 12px
        );
    }

    .mw-ico {
        width: 14px;
        height: 14px;
    }

    .mw-title {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: var(--text);
    }

    .mw-dots {
        margin-left: auto;
        display: inline-flex;
        gap: 3px;
    }

    .mw-dots i {
        width: 4px;
        height: 4px;
        border-radius: 50%;
        background: var(--stroke);
    }

    .mw-body {
        flex: 1;
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 8px;
    }

    .sk {
        height: 6px;
        border-radius: 3px;
        background: var(--subtle-hover);
    }

    .sk.w-60 {
        width: 60%;
    }

    .sk.w-40 {
        width: 40%;
    }

    .extra {
        position: absolute;
        right: 10px;
        bottom: 10px;
        z-index: var(--z-raised);
        display: inline-flex;
        align-items: center;
        padding: 3px 10px;
        border-radius: 999px;
        border: 1px solid var(--stroke);
        background: var(--card);
        color: var(--text-2);
        font-size: 12px;
        line-height: 18px;
    }
</style>
