<script>
  // 设置或更改访问密码：选验证方式，密码输两遍，按键序列录两遍。
  // 用到时才挂载、关掉即卸载，输入的明文随组件一起消失。
  import { tick } from "svelte";
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import TextBox from "../fluent/TextBox.svelte";
  import KeySequence from "../widgets/KeySequence.svelte";
  import {
    GUARD_KEYS,
    GUARD_METHODS,
    GUARD_TEXT,
    MAX_KEYS,
    MIN_KEYS,
    methodOf,
    sameSequence,
  } from "../../lib/domain/guard.js";
  import { setGuard } from "../../lib/stores/guard.svelte.js";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import { toast } from "../../lib/stores/toast.svelte.js";

  let {
    /** 要设密码的工作区或窗口组。 */
    group,
    /** 它的显示名。 */
    name,
    onclose,
  } = $props();

  // 取打开那一刻的值：保存会让 group 变样，标题不该跟着变。
  // svelte-ignore state_referenced_locally
  const id = group.id;
  // svelte-ignore state_referenced_locally
  const changing = !!group.guard;
  // svelte-ignore state_referenced_locally
  let method = $state(methodOf(group.guard)?.value ?? GUARD_TEXT);

  let first = $state("");
  let second = $state("");

  /** 录制进行到哪："idle" 还没开始、"first" 第一遍、"second" 第二遍。 */
  let phase = $state("idle");
  let keys = $state([]);
  let firstKeys = [];
  let recorder = $state(null);

  let error = $state("");
  let busy = $state(false);
  let primary = $state(null);

  const ready = $derived(
    method === GUARD_TEXT ? !!first && !!second : phase === "idle" || keys.length >= MIN_KEYS,
  );
  const action = $derived(
    method === GUARD_TEXT || phase === "second"
      ? t("guard.save")
      : t(phase === "idle" ? "guard.record" : "guard.next"),
  );

  /** 换了方式就从头来。 */
  function pickMethod(value) {
    method = value;
    first = second = error = "";
    firstKeys = [];
    keys = [];
    phase = "idle";
  }

  async function save(steps) {
    busy = true;
    try {
      // 没写成时保存那边已提示过。
      if (await setGuard(id, method, steps)) toast(t("guard.done", { name }));
      onclose();
    } catch {
      redo();
      error = t("guard.failed");
    } finally {
      busy = false;
    }
  }

  function submitText() {
    if (first !== second) error = t("guard.mismatch");
    else save([first]);
  }

  function submitKeys() {
    if (phase === "idle") {
      phase = "first";
    } else if (phase === "first") {
      firstKeys = [...keys];
      phase = "second";
      recorder.restart();
    } else if (sameSequence(firstKeys, keys)) {
      save([...keys]);
    } else {
      redo();
      error = t("guard.keysMismatch");
    }
  }

  /** 回到第一遍重新录。 */
  function redo() {
    error = "";
    if (method !== GUARD_KEYS || phase === "idle") return;
    firstKeys = [];
    phase = "first";
    recorder?.restart();
  }

  /** 窗口矮时出错提示会落在可见范围之外，出现时滚过去。 */
  function reveal(node) {
    node.scrollIntoView({ block: "nearest" });
  }

  function submit(e) {
    e.preventDefault();
    if (!ready || busy) return;
    error = "";
    if (method === GUARD_TEXT) submitText();
    else submitKeys();
  }

  /** 按 Esc 结束录制：焦点交给主按钮；一个键都没按就当取消。 */
  async function onended() {
    if (keys.length === 0) return onclose();
    await tick();
    primary?.focus();
  }
</script>

<ContentDialog bind:open={() => true, onclose} title={t(changing ? "guard.changeTitle" : "guard.setTitle")}>
  <form id="guard-setup" onsubmit={submit}>
    <div class="methods" role="radiogroup" aria-label={t("guard.methodAria")}>
      {#each GUARD_METHODS as m (m.value)}
        <label class="method" class:sel={method === m.value}>
          <input
            type="radio"
            name="guard-method"
            value={m.value}
            checked={method === m.value}
            disabled={busy}
            onchange={() => pickMethod(m.value)}
          />
          <span class="icon" aria-hidden="true"><m.icon width="18" height="18" /></span>
          <span class="text">
            <span class="type-body-strong">{t(m.labelKey)}</span>
            <span class="desc">{t(m.descKey)}</span>
          </span>
        </label>
      {/each}
    </div>

    {#if method === GUARD_TEXT}
      <label class="field">
        <span>{t("guard.password")}</span>
        <TextBox autofocus bind:value={first} oninput={() => (error = "")} type="password" width="260px" />
      </label>
      <label class="field">
        <span>{t("guard.passwordAgain")}</span>
        <TextBox
          bind:value={second}
          invalid={!!error}
          oninput={() => (error = "")}
          type="password"
          width="260px"
        />
      </label>
    {:else if method === GUARD_KEYS}
      <p>
        {phase === "second"
          ? t("guard.keysAgain")
          : t("guard.keysHint", { min: MIN_KEYS, max: MAX_KEYS })}
      </p>
      {#if phase !== "idle"}
        <KeySequence bind:this={recorder} bind:keys {onended} />
      {/if}
    {/if}

    {#if error}<p class="error" role="alert" use:reveal>{error}</p>{/if}
    <p class="desc">{t("guard.forgot")}</p>
  </form>

  {#snippet footer()}
    <button bind:this={primary} class="btn primary" disabled={!ready || busy} form="guard-setup" type="submit">
      {action}
    </button>
    {#if method === GUARD_KEYS && phase !== "idle"}
      <button class="btn" disabled={busy} onclick={redo} type="button">{t("guard.redo")}</button>
    {/if}
    <button class="btn" onclick={onclose} type="button">{t("common.cancel")}</button>
  {/snippet}
</ContentDialog>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .methods {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .method {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 10px 14px;
    border: 1px solid var(--stroke);
    border-radius: var(--r-card);
    background: var(--card);
    transition:
      background var(--dur-fast) var(--ease-standard),
      border-color var(--dur-fast) var(--ease-standard);
  }
  .method:hover {
    background: var(--subtle-hover);
  }
  .method.sel {
    border-color: var(--accent);
  }
  .method input {
    flex: none;
    width: 16px;
    height: 16px;
    margin: 2px 0;
    accent-color: var(--accent);
  }
  .icon {
    flex: none;
    display: inline-flex;
    margin-top: 1px;
    color: var(--text-2);
  }
  .text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .desc {
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
  }
  .field {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 12px;
  }
  .error {
    color: var(--danger);
  }
</style>
