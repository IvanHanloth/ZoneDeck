import { describe, expect, it } from "vitest";
import {
  answerPayload,
  blankAnswers,
  isAnswered,
  isComplete,
  optionLocked,
  ratingScale,
} from "./survey.js";

const QUESTIONS = [
  { key: "like", type: "boolean", required: true },
  { key: "score", type: "rating", required: true, min: 0, max: 10 },
  { key: "plan", type: "single_choice", required: false, options: [] },
  { key: "features", type: "multiple_choice", required: false, options: [], max_selections: 2 },
  { key: "comment", type: "text", required: false, max_length: 500 },
];

describe("作答规则", () => {
  it("刚打开时一题都没答", () => {
    const answers = blankAnswers(QUESTIONS);
    expect(Object.values(answers).some(isAnswered)).toBe(false);
    expect(isComplete(QUESTIONS, answers)).toBe(false);
    expect(answerPayload(QUESTIONS, answers)).toEqual({});
  });

  it("「否」与 0 分都是有效答案", () => {
    const answers = { ...blankAnswers(QUESTIONS), like: false, score: 0 };
    expect(isComplete(QUESTIONS, answers)).toBe(true);
    expect(answerPayload(QUESTIONS, answers)).toEqual({ like: false, score: 0 });
  });

  it("文本去掉首尾空白，只有空白等于没答", () => {
    const base = { ...blankAnswers(QUESTIONS), like: true, score: 5 };
    expect(answerPayload(QUESTIONS, { ...base, comment: " 很好 \n" }).comment).toBe("很好");
    expect(answerPayload(QUESTIONS, { ...base, comment: " \n " })).not.toHaveProperty("comment");
  });

  it("必答的文本题只填空白不能提交", () => {
    const text = [{ key: "why", type: "text", required: true }];
    expect(isComplete(text, { why: "  " })).toBe(false);
    expect(isComplete(text, { why: "因为" })).toBe(true);
  });

  it("评分档位含两端", () => {
    expect(ratingScale({ min: 1, max: 5 })).toEqual([1, 2, 3, 4, 5]);
    expect(ratingScale({ min: 0, max: 10 })).toHaveLength(11);
  });

  it("多选选满后只能取消已选的", () => {
    const q = QUESTIONS[3];
    expect(optionLocked(q, ["a"], "b")).toBe(false);
    expect(optionLocked(q, ["a", "b"], "c")).toBe(true);
    expect(optionLocked(q, ["a", "b"], "a")).toBe(false);
    expect(optionLocked({ ...q, max_selections: undefined }, ["a", "b"], "c")).toBe(false);
  });
});
