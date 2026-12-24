// 快速调查：后端判定该弹出时发来题目，在这里排队，等界面空下来再展示。

import * as verhub from "../services/verhub.js";
import { anyLayerOpen } from "../ui/modal.js";
import { app } from "./app.svelte.js";
import { t } from "./i18n.svelte.js";
import { onboarding } from "./onboarding.svelte.js";
import { analyticsUnanswered, privacyNoticeDue } from "./telemetry.svelte.js";
import { toast } from "./toast.svelte.js";

/** 开始接收调查；切换语言后再调一次，按新语言取题目。没同意匿名统计时不会有调查。 */
export function listenSurveys() {
  verhub.listenSurveys().catch(() => {});
}

/** 收到一条调查，排到队尾。 */
export function receiveSurvey(survey) {
  if (app.surveys.some((s) => s.id === survey.id)) return;
  app.surveys.push(survey);
}

/** 此刻能展示的调查：不叠在新手引导、征询弹窗或任何已打开的对话框上。 */
export function nextSurvey() {
  if (onboarding.open || analyticsUnanswered() || privacyNoticeDue() || anyLayerOpen()) return null;
  return app.surveys[0] ?? null;
}

function remove(id) {
  app.surveys = app.surveys.filter((s) => s.id !== id);
}

/**
 * 提交答案。返回 `{done, error}`：`done` 为假时对话框留着，`error` 是要改正的原因；
 * 重填也没用的失败直接了结，只弹一条提示。
 */
export async function submitSurvey(id, answers) {
  try {
    await verhub.submitSurvey(id, answers);
    toast(t("survey.thanks"));
  } catch (err) {
    const message = err?.message ?? String(err);
    if (err?.retryable) return { done: false, error: message };
    toast(t("survey.failed", { err: message }), true);
  }
  remove(id);
  return { done: true, error: "" };
}

/** 没作答就关掉，这一条以后不再弹出。 */
export function dismissSurvey(id) {
  remove(id);
  verhub.dismissSurvey(id).catch(() => {});
}
