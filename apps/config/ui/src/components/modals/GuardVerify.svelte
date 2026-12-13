<script>
  // 输对当前的访问密码才放行：更改、关闭密码与删除受保护的组之前都要过这一关。
  // 用到时才挂载、关掉即卸载，输入的明文随组件一起消失。
  import { tick } from "svelte";
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import InfoBar from "../fluent/InfoBar.svelte";
  import TextBox from "../fluent/TextBox.svelte";
  import KeySequence from "../widgets/KeySequence.svelte";
  import { GUARD_KEYS, GUARD_TEXT, methodOf } from "../../lib/domain/guard.js";
  import { verifyGuard } from "../../lib/stores/guard.svelte.js";
  import { t } from "../../lib/stores/i18n.svelte.js";

  let {
    /** 对话框标题：接下来要做的事。 */
    title,
    /** 受保护的工作区或窗口组。 */
    group,
    /** 它的显示名。 */
    name,
    /** 输对之后调用。 */
    onpass,
    onclose,
  } = $props();

  // svelte-ignore state_referenced_locally
  const id = group.id;
  // svelte-ignore state_referenced_locally
  const method = methodOf(group.guard)?.value ?? null;

  let text = $state("");
  let keys = $state([]);
  let error = $state("");
  let busy = $state(false);
  let recorder = $state(null);
  let primary = $state(null);
  let form = $state(null);

  const ready = $derived(method === GUARD_KEYS ? keys.length > 0 : !!text);

  async function submit(e) {
    e.preventDefault();
    if (!ready || busy) return;
    busy = true;
    error = "";
    const steps = method === GUARD_KEYS ? [...keys] : [text];
    const ok = await verifyGuard(id, steps).catch(() => false);
    busy = false;
    if (ok) return onpass();
    text = "";
    redo();
    error = t(method === GUARD_KEYS ? "guard.wrongKeys" : "guard.wrong");
    await tick();
    form?.querySelector("input")?.focus();
  }

  function redo() {
    error = "";
    recorder?.restart();
  }

  /** 按 Esc 结束录制：焦点交给主按钮；一个键都没按就当取消。 */
  async function onended() {
    if (keys.length === 0) return onclose();
    await tick();
    primary?.focus();
  }
</script>

<ContentDialog bind:open={() => true, onclose} {title}>
  {#if method === null}
    <InfoBar severity="warning">{t("guard.unsupported")}</InfoBar>
  {:else}
    <form bind:this={form} id="guard-verify" onsubmit={submit}>
      {#if method === GUARD_TEXT}
        <label class="field">
          <span>{t("guard.enterText", { name })}</span>
          <TextBox
            autofocus
            bind:value={text}
            invalid={!!error}
            oninput={() => (error = "")}
            type="password"
            width="100%"
          />
        </label>
      {:else}
        <p>{t("guard.enterKeys", { name })}</p>
        <KeySequence bind:this={recorder} bind:keys verifying {onended} />
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </form>
  {/if}

  {#snippet footer()}
    {#if method !== null}
      <button bind:this={primary} class="btn primary" disabled={!ready || busy} form="guard-verify" type="submit">
        {t("guard.confirm")}
      </button>
    {/if}
    {#if method === GUARD_KEYS}
      <button class="btn" disabled={busy} onclick={redo} type="button">{t("guard.redo")}</button>
    {/if}
    <button class="btn" onclick={onclose} type="button">
      {t(method === null ? "common.close" : "common.cancel")}
    </button>
  {/snippet}
</ContentDialog>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .error {
    color: var(--danger);
  }
</style>
