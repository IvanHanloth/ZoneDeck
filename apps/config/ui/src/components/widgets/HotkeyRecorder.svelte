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
  import { keyLabel } from "../../lib/stores/keylabels.svelte.js";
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
  } = $props();

  // 独立理由，避免多个录制器互相撤销停用。
  const REASON = { recorder: "hotkey" };

  let open = $state(false);
  // 录制状态机，见 lib/recorder.js。保存前不碰 value。
  let rec = $state(initRecorder());
  // 没能独占键盘，按键仍会漏给其他程序。
  let degraded = $state(false);
  // 核心的热键确实撤掉了，占用探测才不会探到 ZoneDeck 自己。
  let probeReady = $state(false);
  // 探到被别的程序占用的那个组合；为空表示当前草稿没冲突。
  let taken = $state("");

  let stop = null;

  const keys = $derived(value ? value.split("+") : []);
  const held = $derived(joinCombo(rec.live.modifiers, rec.live.keys));
  // 手按着就跟着手走，录完与全松开后停在已录到的组合上。
  const stage = $derived(rec.committed ? rec.draft : held || rec.draft);
  const stageKeys = $derived(stage ? stage.split("+") : []);
  // 纯修饰键的按下抬起早已传给前台，「不传递」对它没有意义。
  const modifierOnly = $derived(isModifierOnly(value));
  // 待保存的组合只有钩子承载得了，保存时会自动打开钩子开关。
  const willEnableHook = $derived(!!rec.draft && !hook && requiresHook(rec.draft));
  // 只有走系统注册的组合才谈得上被占用；走钩子的不受影响，不必探。
  const probe = $derived(
    probeReady && rec.draft && !hook && !requiresHook(rec.draft) ? rec.draft : "",
  );
  // 与 ZoneDeck 自己的另一条热键组合相同，保存了也不会生效。
  const duplicate = $derived(
    rec.draft ? findDuplicate(rec.draft, collectHotkeys(app.config, t), owner) : null,
  );

  // 草稿一落定就试注册一次，把冲突当场告诉用户，而不是等保存后热键悄悄失灵。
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
    if (rec.draft && requiresHook(rec.draft)) hook = true;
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
    <SettingsCard {icon} {label} {description} control={recorderControl}/>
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
  /* 键帽：accent 实心块，一键一块，和 PowerToys 的快捷键展示一致 */
  .key {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 32px;
    height: 32px;
    padding: 0 10px;
    border-radius: var(--r-control);
    background: var(--accent);
    color: var(--on-accent);
    font-family: inherit;
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
  }
  .key.big {
    min-width: 56px;
    height: 56px;
    padding: 0 18px;
    font-size: 17px;
    border-radius: var(--r-card);
  }
  .none {
    color: var(--text-2);
    font-size: 13px;
  }

  .stage {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    min-height: 96px;
    margin-top: 20px;
    padding: 20px;
    border-radius: var(--r-card);
    background: var(--card-2);
    border: 1px solid transparent;
    transition: border-color var(--dur-fast) var(--ease-standard);
  }
  /* 手按着键时描边点亮，让「程序收到了」这件事看得见 */
  .stage.live {
    border-color: var(--accent);
  }
  .waiting {
    color: var(--text-3);
  }
  .note {
    margin-top: 10px;
    font-size: 12px;
    color: var(--text-2);
    text-align: center;
  }
  /* 被占用或重复都是「保存了也不生效」，比其余提示更醒目 */
  .note.warn {
    color: var(--warn);
  }
</style>
