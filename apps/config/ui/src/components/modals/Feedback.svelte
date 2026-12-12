<script>
  // 反馈表单。填到一半关掉不清空，重新打开接着写；提交成功后才清空并关闭。
  import IconStar from "~icons/lucide/star";
  import CheckBox from "../fluent/CheckBox.svelte";
  import TextBox from "../fluent/TextBox.svelte";
  import ContentDialog from "../fluent/ContentDialog.svelte";
  import { toast } from "../../lib/stores/toast.svelte.js";
  import { feedbackOptions, submitFeedback } from "../../lib/services/verhub.js";
  import { t } from "../../lib/stores/i18n.svelte.js";

  let { open = $bindable(false) } = $props();

  let content = $state("");
  let rating = $state(0);
  let hoverRating = $state(0);
  let contact = $state("");
  let sending = $state(false);
  // 项目未开放转换时不显示该选项；拉取失败按未开放处理。
  let forwardAvailable = $state(false);
  let forwardToGithub = $state(false);
  // 勾选转 Issue 时弹一次使用须知：转出去的内容是公开的，且占用问题列表。
  let issueGuideOpen = $state(false);

  const litStars = $derived(hoverRating || rating);
  const forwardNeedsContact = $derived(forwardToGithub && !contact.trim());

  async function sendFeedback() {
    if (!content.trim()) return toast(t("about.writeSomething"), true);
    if (forwardNeedsContact) return toast(t("about.contactRequiredForIssue"), true);
    sending = true;
    const asIssue = forwardToGithub;
    try {
      await submitFeedback({
        content: content.trim(),
        rating: rating || null,
        contact: contact.trim(),
        forwardToGithub: asIssue,
      });
      content = "";
      rating = 0;
      forwardToGithub = false;
      open = false;
      toast(t(asIssue ? "about.issueThanks" : "about.feedbackThanks"));
    } catch (err) {
      toast(t("about.feedbackFailed", { err }), true);
    } finally {
      sending = false;
    }
  }

  // 第一次打开时问一次服务端有没有开放转换为 Issue；失败静默。
  let asked = false;
  $effect(() => {
    if (!open || asked) return;
    asked = true;
    feedbackOptions()
      .then((o) => (forwardAvailable = !!o?.github_forward_available))
      .catch(() => (forwardAvailable = false));
  });
</script>

<ContentDialog title={t("about.feedbackCard")} bind:open>
  <div class="fb-card">
    <div
      class="stars"
      role="radiogroup"
      tabindex="-1"
      aria-label={t("about.ratingAria")}
      onpointerleave={() => (hoverRating = 0)}
    >
      {#each [1, 2, 3, 4, 5] as n (n)}
        <button
          type="button"
          class="star"
          class:on={litStars >= n}
          role="radio"
          aria-checked={rating === n}
          aria-label={t("about.starAria", { n })}
          onpointerenter={() => (hoverRating = n)}
          onfocus={() => (hoverRating = n)}
          onblur={() => (hoverRating = 0)}
          onclick={() => (rating = rating === n ? 0 : n)}
        >
          <IconStar width="20" height="20" fill={litStars >= n ? "currentColor" : "none"} />
        </button>
      {/each}
      <span class="muted rating-hint">
        {rating ? t("about.stars", { n: rating }) : t("about.ratingOptional")}
      </span>
    </div>

    <div class="field">
      <label class="type-body-strong" for="fb-content">{t("about.feedbackLabel")}</label>
      <textarea
        id="fb-content"
        class="input fb"
        rows="5"
        maxlength="4000"
        data-autofocus
        placeholder={t("about.feedbackPlaceholder")}
        bind:value={content}
      ></textarea>
    </div>

    <!-- TextBox 的 input 在组件里面，标签靠 <label> 包住它来关联 -->
    <div class="field">
      <label class="field">
        <span class="type-body-strong">
          {t(forwardToGithub ? "about.contactLabelGithub" : "about.contactLabel")}
        </span>
        <TextBox
          maxlength={120}
          invalid={forwardNeedsContact}
          placeholder={t(forwardToGithub ? "about.contactPlaceholderGithub" : "about.contactPlaceholder")}
          bind:value={contact}
        />
      </label>
      <p class="hint">{t("about.contactNotice")}</p>
    </div>

    {#if forwardAvailable}
      <div class="field" role="group" aria-describedby="fb-issue-desc">
        <CheckBox
          bind:checked={forwardToGithub}
          label={t("about.forwardToIssue")}
          onchange={(e) => e.currentTarget.checked && (issueGuideOpen = true)}
        />
        <p class="hint fb-issue-desc" id="fb-issue-desc">{t("about.forwardToIssueDesc")}</p>
      </div>
    {/if}
  </div>

  {#snippet footer()}
    <span class="type-caption muted count">{content.length} / 4000</span>
    <button class="btn" type="button" onclick={() => (open = false)}>{t("common.cancel")}</button>
    <button
      class="btn primary"
      type="button"
      onclick={sendFeedback}
      disabled={sending || !content.trim() || forwardNeedsContact}
    >
      {t(sending ? "about.submitting" : forwardToGithub ? "about.submitAsIssue" : "about.submitFeedback")}
    </button>
  {/snippet}
</ContentDialog>

<!-- 写在反馈框之后：同一层级里后出现的盖在上面 -->
<ContentDialog bind:open={issueGuideOpen} title={t("about.issueGuideTitle")}>
  <ul class="guide">
    <li>{t("about.issueGuideScope")}</li>
    <li>{t("about.issueGuideBot")}</li>
    <li>{t("about.issueGuideContact")}</li>
    <li>{t("about.issueGuidePrivacy")}</li>
  </ul>
  <p class="hint guide-why">{t("about.issueGuideWhy")}</p>

  {#snippet footer()}
    <button class="btn primary" type="button" onclick={() => (issueGuideOpen = false)}>
      {t("about.issueGuideAgree")}
    </button>
  {/snippet}
</ContentDialog>

<style>
  .fb-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .stars {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .star {
    display: inline-flex;
    line-height: 1;
    color: var(--text-3);
    padding: 2px;
    border-radius: var(--r-control);
    transition: color var(--dur-fast) var(--ease-standard);
  }
  .star:hover {
    color: var(--warn);
  }
  .star.on {
    color: var(--warn);
  }
  .rating-hint {
    margin-left: 8px;
    font-size: 12px;
  }

  /* 标签在上、控件在下的一栏；控件撑满对话框宽度 */
  .field {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
    min-width: 0;
  }

  /* 外观来自全局 .input，这里只补多行输入要的几项 */
  .fb {
    resize: vertical;
    min-height: 112px;
    padding: 8px 10px;
    line-height: 20px;
  }

  /* 说明缩进到与复选框的文字对齐（20px 方框 + 8px 间距） */
  .fb-issue-desc {
    padding-left: 28px;
  }

  /* 字数靠左，按钮留在右侧 */
  .count {
    margin-right: auto;
    align-self: center;
  }

  .guide {
    margin: 0;
    padding-left: 20px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    line-height: 20px;
  }
  .guide li::marker {
    color: var(--text-3);
  }
  .guide-why {
    margin-top: 16px;
  }
</style>
