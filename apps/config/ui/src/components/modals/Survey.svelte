<script>
  // 快速调查：题目由服务端下发，一次展示一条。
  import CheckBox from "../fluent/CheckBox.svelte";
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import SegmentedControl from "../fluent/SegmentedControl.svelte";
  import {
    answerPayload,
    blankAnswer,
    blankAnswers,
    isAnswered,
    isComplete,
    optionLocked,
    ratingScale,
  } from "../../lib/domain/survey.js";
  import { app } from "../../lib/stores/app.svelte.js";
  import { t } from "../../lib/stores/i18n.svelte.js";
  import { dismissSurvey, nextSurvey, submitSurvey } from "../../lib/stores/surveys.svelte.js";

  let survey = $state(null);
  let answers = $state({});
  let error = $state("");
  let sending = $state(false);

  // 展示中的不会被后来的顶掉；撤回授权清空队列时一并收起。
  $effect(() => {
    if (survey) {
      if (!app.surveys.some((s) => s.id === survey.id)) survey = null;
      return;
    }
    const next = nextSurvey();
    if (!next) return;
    answers = blankAnswers(next.questions);
    error = "";
    survey = next;
  });

  const touched = $derived(Object.values(answers).some(isAnswered));
  const ready = $derived(!!survey && isComplete(survey.questions, answers));
  const hasText = $derived(!!survey?.questions.some((q) => q.type === "text"));

  const booleanOptions = (q) => [
    { value: true, label: q.true_label || t("survey.yes") },
    { value: false, label: q.false_label || t("survey.no") },
  ];
  const ratingOptions = (q) => ratingScale(q).map((n) => ({ value: n, label: String(n) }));

  async function submit() {
    if (!ready || sending) return;
    sending = true;
    error = "";
    try {
      const payload = answerPayload(survey.questions, $state.snapshot(answers));
      error = (await submitSurvey(survey.id, payload)).error;
    } finally {
      sending = false;
    }
  }

  function close() {
    if (survey && !sending) dismissSurvey(survey.id);
  }
</script>

{#if survey}
  <!-- 答过题之后点遮罩与 Esc 不再关闭，免得误触丢掉答案 -->
  <ContentDialog title={survey.title} dismissible={!touched} bind:open={() => true, close}>
    <div class="survey">
      {#if survey.description}<p class="intro">{survey.description}</p>{/if}

      {#each survey.questions as q (q.key)}
        {@const titleId = `survey-q-${q.key}`}
        <div class="question" role="group" aria-labelledby={titleId}>
          <div class="q-head">
            <p id={titleId} class="type-body-strong">
              {q.title}
              {#if !q.required}<span class="optional">{t("survey.optional")}</span>{/if}
            </p>
            {#if !q.required && q.type !== "text" && isAnswered(answers[q.key])}
              <button
                class="clear"
                type="button"
                disabled={sending}
                onclick={() => (answers[q.key] = blankAnswer(q))}
              >
                {t("common.clear")}
              </button>
            {/if}
          </div>
          {#if q.description}<p class="hint">{q.description}</p>{/if}

          {#if q.type === "boolean"}
            <SegmentedControl
              radio
              ariaLabel={q.title}
              options={booleanOptions(q)}
              bind:value={answers[q.key]}
            />
          {:else if q.type === "rating"}
            <div class="rating">
              <SegmentedControl
                radio
                ariaLabel={q.title}
                options={ratingOptions(q)}
                bind:value={answers[q.key]}
              />
              {#if q.min_label || q.max_label}
                <div class="ends hint">
                  <span>{q.min_label}</span>
                  <span>{q.max_label}</span>
                </div>
              {/if}
            </div>
          {:else if q.type === "single_choice"}
            {#each q.options as o (o.key)}
              <label class="radio">
                <input type="radio" name={titleId} value={o.key} bind:group={answers[q.key]} />
                <span>{o.label}</span>
              </label>
            {/each}
          {:else if q.type === "multiple_choice"}
            {#if q.max_selections != null}
              <p class="hint">{t("survey.maxSelections", { n: q.max_selections })}</p>
            {/if}
            {#each q.options as o (o.key)}
              <CheckBox
                bind:group={answers[q.key]}
                value={o.key}
                label={o.label}
                disabled={optionLocked(q, answers[q.key], o.key)}
              />
            {/each}
          {:else if q.type === "text"}
            <textarea
              class="input"
              rows="3"
              maxlength={q.max_length}
              placeholder={q.placeholder}
              aria-labelledby={titleId}
              bind:value={answers[q.key]}
            ></textarea>
          {/if}
        </div>
      {/each}

      {#if hasText}<p class="hint">{t("survey.privacy")}</p>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>

    {#snippet footer()}
      <button class="btn" type="button" disabled={sending} onclick={close}>{t("survey.skip")}</button>
      <button class="btn primary" type="button" disabled={!ready || sending} onclick={submit}>
        {t(sending ? "about.submitting" : "survey.submit")}
      </button>
    {/snippet}
  </ContentDialog>
{/if}

<style>
  .survey {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  /* 文案来自服务端，长词与换行都要兜住 */
  .intro,
  .question {
    overflow-wrap: anywhere;
  }
  .intro {
    white-space: pre-line;
  }

  .question {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    min-width: 0;
  }
  .q-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
  }
  .optional {
    margin-left: 4px;
    font-size: 12px;
    font-weight: 400;
    color: var(--text-2);
  }
  .clear {
    flex: none;
    padding: 0;
    font-size: 12px;
    color: var(--accent);
  }
  .clear:hover {
    text-decoration: underline;
  }

  .rating {
    max-width: 100%;
  }
  .ends {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    margin-top: 4px;
  }

  .radio {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .radio input {
    flex: none;
    width: 18px;
    height: 18px;
    margin: 1px;
    accent-color: var(--accent);
  }

  textarea {
    width: 100%;
    min-height: 76px;
    padding: 8px 10px;
    line-height: 20px;
    resize: vertical;
  }

  .error {
    color: var(--danger);
  }
</style>
