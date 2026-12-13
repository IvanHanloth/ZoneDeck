<script>
    // 工作区 / 窗口组的「访问密码」设置卡。它是组自己的属性，不参与「单独设置 / 改回全局」。
    // 更改与关闭都先要输对当前密码。
    import {tick} from "svelte";
    import IconLock from "~icons/lucide/lock";
    import SettingsCard from "../fluent/SettingsCard.svelte";
    import GuardSetupDialog from "../modals/GuardSetup.svelte";
    import GuardVerifyDialog from "../modals/GuardVerify.svelte";
    import {methodOf} from "../../lib/domain/guard.js";
    import {deckName, kindOf} from "../../lib/stores/decks.svelte.js";
    import {clearGuard} from "../../lib/stores/guard.svelte.js";
    import {t} from "../../lib/stores/i18n.svelte.js";
    import {toast} from "../../lib/stores/toast.svelte.js";

    /** variant 同 SettingsCard：放进大方框里时传 "sub"。 */
    let {group, variant = "card"} = $props();

    const name = $derived(deckName(group));
    const method = $derived(methodOf(group.guard));
    const description = $derived.by(() => {
        if (group.guard) return method ? t("guard.current", {method: t(method.labelKey)}) : t("guard.unsupported");
        return t(kindOf(group) === "set" ? "guard.setDesc" : "deckHome.guardDesc");
    });

    /** 打开着的对话框："setup" | "change" | "clear"；null 表示没有。 */
    let step = $state(null);
    /** 卡片上的第一个按钮；设好或关闭后按钮会换一个，焦点落回这里。 */
    let button = $state(null);

    /** 换到下一个对话框：先让上一个收起并归还焦点，否则关闭后焦点没有去处。 */
    async function go(next) {
        step = null;
        await tick();
        step = next;
    }

    async function close() {
        step = null;
        await tick();
        if (!document.activeElement || document.activeElement === document.body) button?.focus();
    }

    async function clear() {
        await close();
        if (await clearGuard(group.id)) toast(t("guard.cleared", {name}));
        await tick();
        button?.focus();
    }
</script>

<SettingsCard {variant} {description} icon={IconLock} label={t("deckHome.guard")}>
    {#snippet control()}
        {#if !group.guard}
            <button bind:this={button} class="btn" onclick={() => (step = "setup")}>{t("guard.set")}</button>
        {:else if method}
            <button bind:this={button} class="btn" onclick={() => (step = "change")}>{t("guard.change")}</button>
            <button class="btn" onclick={() => (step = "clear")}>{t("guard.clear")}</button>
        {/if}
    {/snippet}
</SettingsCard>

{#if step === "setup"}
    <GuardSetupDialog {group} {name} onclose={close}/>
{:else if step === "change"}
    <GuardVerifyDialog {group} {name} onclose={close} onpass={() => go("setup")} title={t("guard.changeTitle")}/>
{:else if step === "clear"}
    <GuardVerifyDialog {group} {name} onclose={close} onpass={clear} title={t("guard.clearTitle")}/>
{/if}
