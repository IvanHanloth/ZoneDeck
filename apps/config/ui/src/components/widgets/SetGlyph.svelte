<script>
    // 窗口组的小图标：最多三扇小窗口扇形叠放，显示着时展开，隐藏时收进底下的一道槽里。
    // 这是窗口组列表里唯一的动效，只在显示 / 隐藏状态变化时发生，告诉用户刚才收起了什么。
    import IconAppWindow from "~icons/lucide/app-window";
    import IconBoxes from "~icons/lucide/boxes";
    import IconRegex from "~icons/lucide/regex";
    import {app} from "../../lib/stores/app.svelte.js";
    import {previewItems} from "../../lib/domain/decks.js";
    import {deckRules} from "../../lib/stores/decks.svelte.js";

    /** 画哪个窗口组；`hidden` 为它此刻是否隐藏着。 */
    let {set, hidden = false} = $props();

    const items = $derived(previewItems(deckRules(set), 3).shown);
</script>

<span class="glyph" class:hidden class:empty={items.length === 0} aria-hidden="true">
    <span class="slot"></span>
    {#each items as item, i}
        <span class="win" style="--i: {i - (items.length - 1) / 2}; z-index: {i + 1};">
            {#if app.icons[item.rule.path]}
                <img alt="" src={app.icons[item.rule.path]}/>
            {:else if item.rule.regex != null}
                <IconRegex height="12" width="12"/>
            {:else if item.kind === "process"}
                <IconBoxes height="12" width="12"/>
            {:else}
                <IconAppWindow height="12" width="12"/>
            {/if}
        </span>
    {/each}
</span>

<style>
    .glyph {
        position: relative;
        flex: none;
        display: block;
        width: 64px;
        height: 44px;
    }

    /* 收纳槽：一直在，隐藏时窗口落进去 */
    .slot {
        position: absolute;
        left: 10px;
        right: 10px;
        bottom: 2px;
        height: 3px;
        border-radius: 2px;
        background: var(--stroke-control-strong);
        opacity: 0.35;
        transition: opacity var(--dur-slow) var(--ease-standard);
    }

    .glyph.empty .slot {
        left: 14px;
        right: 14px;
        background: none;
        border-top: 1px dashed var(--stroke-control-strong);
        height: 0;
    }

    .win {
        position: absolute;
        left: 50%;
        bottom: 7px;
        width: 30px;
        height: 25px;
        margin-left: -15px;
        display: grid;
        place-items: center;
        background: var(--flyout-solid);
        border: 1px solid var(--text-3);
        border-top-width: 4px;
        border-radius: 3px;
        box-shadow: var(--shadow-card);
        color: var(--text-2);
        transform-origin: 50% 100%;
        transform: translateX(calc(var(--i) * 13px)) rotate(calc(var(--i) * 10deg));
        transition:
            transform var(--dur-slow) var(--ease-standard),
            opacity var(--dur-slow) var(--ease-standard);
    }

    .win img {
        width: 14px;
        height: 14px;
    }

    /* 隐藏：三扇窗口并拢、压扁，沉进槽里 */
    .glyph.hidden .win {
        transform: translateX(calc(var(--i) * 3px)) translateY(7px) scaleY(0.16);
        opacity: 0.5;
    }

    .glyph.hidden .slot {
        opacity: 1;
    }

    @media (prefers-reduced-motion: reduce) {
        .win {
            transition: none;
        }
    }
</style>
