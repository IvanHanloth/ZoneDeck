<script>
  import { t } from "../../lib/stores/i18n.svelte.js";
  // 录制期独占键盘，并暂停核心的全局热键监控，结束后一并恢复。
  import { onDestroy } from "svelte";
  import IconPencil from "~icons/lucide/pencil";
  import IconBan from "~icons/lucide/ban";
  import IconKeyboard from "~icons/lucide/keyboard";
  import { isBareEscape, startCapture } from "../../lib/domain/capture.js";
  import {
    collectHotkeys,
    findDuplicate,
    isModifierOnly,
    joinCombo,
    requiresHook,
  } from "../../lib/domain/hotkey.js";
  import { initRecorder, stepRecorder } from "../../lib/domain/recorder.js";
  import { invoke } from "../../lib/ipc/index.js";
  import { comboParts, keyLabel, sidesOn } from "../../lib/stores/keylabels.svelte.js";
  import {resumeMonitoring, suspendMonitoring} from "../../lib/stores/core.svelte.js";
  import { app } from "../../lib/stores/app.svelte.js";
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import SettingsCard from "../fluent/SettingsCard.svelte";
  import SettingsExpander from "../fluent/SettingsExpander.svelte";
  import ToggleSwitch from "../fluent/ToggleSwitch.svelte";

  let {
    icon = null,
    label,
    /** 行内说明，显示在标题下方；留空则只有标题。 */
    description = "",
    value = $bindable(""),
    hook = $bindable(false),
    intercept = $bindable(false),
    /** 是否带「低级键盘钩子」「不传递」两个开关；工作区直达热键不带，核心按需自动走钩子。 */
    switches = true,
    /** 这条热键的归属，查重时排除自身：「热键」页为 `hotkey:<字段前缀>`，直达热键为 `deck:<工作区 id>`。 */
    owner = "",
    /** 同 SettingsCard 的 variant，只在不带开关时有效。 */
    variant = "card",
  } = $props();

  // 独立理由，避免多个录制器互相撤销停用。
  const REASON = { recorder: "hotkey" };

  let open = $state(false);
  // 录制状态机，见 lib/recorder.js。保存前不碰 value。
  let rec = $state(initRecorder());
  // 没能独占键盘，按键仍会漏给其他程序。
  let degraded = $state(false);
  // 核心的热键已经撤掉，可以开始探测占用。
  let probeReady = $state(false);
  // 探到被别的程序占用的那个组合；为空表示当前草稿没冲突。
  let taken = $state("");

  let stop = null;

  const keys = $derived(comboParts(value));
  const held = $derived(joinCombo(rec.live.modifiers, rec.live.keys));
  // 手按着就跟着手走，录完与全松开后停在已录到的组合上。
  const stage = $derived(rec.committed ? rec.draft : held || rec.draft);
  const stageKeys = $derived(comboParts(stage));
  // 纯修饰键组合不支持「不传递」。
  const modifierOnly = $derived(isModifierOnly(value));
  // 待保存的组合只有钩子承载得了，保存时会自动打开钩子开关。
  const willEnableHook = $derived(!!rec.draft && !hook && requiresHook(rec.draft, sidesOn()));
  // 只探测走系统注册的组合。
  const probe = $derived(
    probeReady && rec.draft && !hook && !requiresHook(rec.draft, sidesOn()) ? rec.draft : "",
  );
  // 与 ZoneDeck 自己的另一条热键组合相同，保存了也不会生效。
  const duplicate = $derived(
    rec.draft ? findDuplicate(rec.draft, collectHotkeys(app.config, t), owner, sidesOn()) : null,
  );

  // 草稿落定即试注册一次，当场提示冲突。
  $effect(() => {
    const combo = probe;
    taken = "";
    if (!combo) return;
    let alive = true;
    invoke("hotkey_taken", { combo }).then(
      (hit) => alive && hit && (taken = combo),
      () => {},
    );
    return () => (alive = false);
  });

  // 「不传递」离不开钩子，也管不到纯修饰键组合。
  $effect(() => {
    if ((!hook || modifierOnly) && intercept) intercept = false;
  });

  function onState(s) {
    // 键盘被独占时裸 Esc 是唯一的键盘退路；Win+Esc 等带修饰键的组合照常录。
    if (isBareEscape(s)) return (open = false);
    rec = stepRecorder(rec, s);
  }

  function edit() {
    rec = initRecorder(value);
    degraded = false;
    taken = "";
    probeReady = false;
    open = true;
    Promise.resolve(suspendMonitoring(REASON)).then(() => {
      if (open) probeReady = true;
    });
    stop = startCapture({
      onState,
      sided: sidesOn(),
      onLost: () => (open = false),
      onDegraded: () => (degraded = true),
    });
  }

  function teardown() {
    stop?.();
    stop = null;
    rec = initRecorder();
    probeReady = false;
    resumeMonitoring(REASON);
  }

  function save() {
    value = rec.draft;
    // RegisterHotKey 表达不了的组合只能走钩子，替用户开上。
    if (rec.draft && requiresHook(rec.draft, sidesOn())) hook = true;
    open = false;
  }

  // 对话框走 Esc / 遮罩 / 取消关闭时同样要收摊子。
  $effect(() => {
    if (!open) teardown();
  });

  onDestroy(teardown);
</script>

{#snippet recorderControl()}
    {#if keys.length}
    <span class="keys">
      {#each keys as k, i (i)}<kbd class="key" title={k}>{keyLabel(k)}</kbd>{/each}
    </span>
    {:else}
        <span class="none">{t("recorder.notSet")}</span>
    {/if}
    <button
            class="btn icon"
            type="button"
            onclick={edit}
            title={t("recorder.edit")}
            aria-label={t("recorder.edit")}
    >
        <IconPencil width="14" height="14"/>
    </button>
{/snippet}

{#if switches}
    <SettingsExpander {icon} {label} {description} control={recorderControl}>
        <SettingsCard
                variant="sub"
                icon={IconKeyboard}
                label={t("hotkeys.hookShort")}
                description={t("hotkeys.hookDesc")}
                disabled={!value}
        >
            {#snippet control()}
                <ToggleSwitch bind:checked={hook} disabled={!value}/>
            {/snippet}
        </SettingsCard>

        <SettingsCard
                variant="sub"
                icon={IconBan}
                label={t("hotkeys.interceptShort")}
                description={modifierOnly ? t("hotkeys.interceptModifierOnly") : t("hotkeys.interceptDesc")}
                disabled={!value || !hook || modifierOnly}
        >
            {#snippet control()}
                <ToggleSwitch bind:checked={intercept} disabled={!value || !hook || modifierOnly}/>
            {/snippet}
        </SettingsCard>
    </SettingsExpander>
{:else}
    <SettingsCard {variant} {icon} {label} {description} control={recorderControl}/>
{/if}

<ContentDialog bind:open title={label}>
  <p class="hint">{t("recorder.dialogHint")}</p>
  <div class="stage" class:live={!!held}>
    {#if stageKeys.length}
      {#each stageKeys as k, i (i)}<kbd class="key big" title={k}>{keyLabel(k)}</kbd>{/each}
    {:else}
      <span class="waiting">{t("recorder.waiting")}</span>
    {/if}
  </div>
  {#if rec.unsupported}
    <p class="note">{t("recorder.unsupportedKey")}</p>
  {/if}
  {#if willEnableHook}
    <p class="note">{t("recorder.hookAutoEnabled")}</p>
  {/if}
  {#if duplicate}
    <p class="note warn">{t("recorder.duplicate", { name: duplicate.name })}</p>
  {:else if taken}
    <p class="note warn">{t("recorder.hotkeyTaken")}</p>
  {/if}
  {#if degraded}
    <p class="note">{t("recorder.captureFailed")}</p>
  {/if}

  {#snippet footer()}
    <button class="btn primary" type="button" onclick={save} disabled={!!duplicate}>
      {t("common.save")}
    </button>
    <button class="btn" type="button" onclick={() => (rec.draft = "")} disabled={!rec.draft}>
      {t("common.clear")}
    </button>
    <button class="btn" type="button" onclick={() => (open = false)}>{t("common.cancel")}</button>
  {/snippet}
</ContentDialog>

<style>
  .keys {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  /* 键帽：中性的控件面 + 底边加深的描边，一键一块。
     不用 accent 实心块：一页十几条热键会刷成一片绿，主色就不再代表「主要动作」。 */
  .key {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--stroke);
    border-bottom-color: var(--stroke-strong);
    border-radius: var(--r-control);
    background: var(--control);
    color: var(--text);
    font-family: inherit;
    font-size: 12px;
    line-height: 16px;
    font-weight: 600;
    white-space: nowrap;
  }
  .key.big {
    min-width: 56px;
    height: 56px;
    padding: 0 18px;
    font-family: var(--font-display);
    font-size: 20px;
    line-height: 28px;
    border-radius: var(--r-card);
    transition:
      border-color var(--dur-fast) var(--ease-standard),
      color var(--dur-fast) var(--ease-standard);
  }
  /* 手按着键时键帽跟着点亮，松开后回到中性 */
  .stage.live .key.big {
    border-color: var(--accent);
    color: var(--accent);
  }
  .none {
    color: var(--text-2);
  }

  .stage {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: 10px;
    min-height: 96px;
    margin-top: 20px;
    padding: 20px;
    border-radius: var(--r-card);
    background: var(--card-2);
    border: 1px solid transparent;
    transition: border-color var(--dur-fast) var(--ease-standard);
  }
  /* 手按着键时描边点亮 */
  .stage.live {
    border-color: var(--accent);
  }
  .waiting {
    color: var(--text-2);
  }
  .note {
    margin-top: 10px;
    font-size: 12px;
    color: var(--text-2);
    text-align: center;
  }
  .note.warn {
    color: var(--warn);
  }
</style>
