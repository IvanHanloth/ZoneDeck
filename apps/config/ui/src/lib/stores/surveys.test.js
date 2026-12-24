import { beforeEach, describe, expect, it, vi } from "vitest";

const mockCalls = [];
/** verhub_submit_survey 的应答：正常返回，或抛出后端的错误对象。 */
let mockSubmit = () => null;

vi.mock("../ipc/index.js", () => ({
  IN_TAURI: false,
  invoke: async (cmd, args) => {
    mockCalls.push([cmd, args]);
    return cmd === "verhub_submit_survey" ? mockSubmit() : null;
  },
}));

const { app } = await import("./app.svelte.js");
const { toastState } = await import("./toast.svelte.js");
const { openLayer } = await import("../ui/modal.js");
const { dismissSurvey, nextSurvey, receiveSurvey, submitSurvey } = await import("./surveys.svelte.js");
const { PRIVACY_VERSION, setAnalyticsConsent } = await import("./telemetry.svelte.js");

const survey = (id) => ({ id, title: id, questions: [] });
const fail = (error) => () => {
  throw error;
};

beforeEach(() => {
  mockCalls.length = 0;
  mockSubmit = () => null;
  app.surveys = [];
  app.config = { verhub: { analytics: true, privacy_version: PRIVACY_VERSION } };
});

describe("快速调查的排队", () => {
  it("先到先展示，同一条不重复排", () => {
    receiveSurvey(survey("a"));
    receiveSurvey(survey("b"));
    receiveSurvey(survey("a"));
    expect(app.surveys.map((s) => s.id)).toEqual(["a", "b"]);
    expect(nextSurvey().id).toBe("a");
  });

  it("等其他对话框与隐私声明提示关闭后才展示", () => {
    receiveSurvey(survey("a"));
    const layer = openLayer();
    expect(nextSurvey()).toBeNull();
    layer.close();
    expect(nextSurvey().id).toBe("a");
    app.config.verhub.privacy_version = 0;
    expect(nextSurvey()).toBeNull();
  });

  it("退出匿名统计后不再展示", async () => {
    receiveSurvey(survey("a"));
    await setAnalyticsConsent(false, "settings");
    expect(app.surveys).toEqual([]);
  });
});

describe("提交与关闭", () => {
  it("提交成功后移出队列", async () => {
    receiveSurvey(survey("a"));
    expect(await submitSurvey("a", { ok: false })).toEqual({ done: true, error: "" });
    expect(mockCalls).toContainEqual(["verhub_submit_survey", { id: "a", answers: { ok: false } }]);
    expect(app.surveys).toEqual([]);
  });

  it("答案不合法时留着，让用户改", async () => {
    receiveSurvey(survey("a"));
    mockSubmit = fail({ message: "请选择有效的选项", retryable: true });
    expect(await submitSurvey("a", {})).toEqual({ done: false, error: "请选择有效的选项" });
    expect(app.surveys).toHaveLength(1);
  });

  it("重填也没用的失败直接了结并提示", async () => {
    receiveSurvey(survey("a"));
    mockSubmit = fail({ message: "不在投放范围", retryable: false });
    expect((await submitSurvey("a", {})).done).toBe(true);
    expect(app.surveys).toEqual([]);
    expect(toastState.error).toBe(true);
    expect(toastState.message).toContain("不在投放范围");
  });

  it("跳过时告知后端", () => {
    receiveSurvey(survey("a"));
    dismissSurvey("a");
    expect(app.surveys).toEqual([]);
    expect(mockCalls).toContainEqual(["verhub_dismiss_survey", { id: "a" }]);
  });
});
