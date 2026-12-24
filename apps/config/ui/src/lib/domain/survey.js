// 快速调查的作答规则：初始答案、哪些题算答了、提交时带什么。

/** 每题的初始答案：多选是空数组，文本是空串，其余未选为 null。 */
export function blankAnswers(questions) {
  return Object.fromEntries(questions.map((q) => [q.key, blankAnswer(q)]));
}

/** 单题的初始答案，「清除」也用它。 */
export function blankAnswer(question) {
  if (question.type === "multiple_choice") return [];
  return question.type === "text" ? "" : null;
}

/** 这一题答了没有；「否」与 0 分都算答了，只有空白的文本不算。 */
export function isAnswered(answer) {
  if (Array.isArray(answer)) return answer.length > 0;
  if (typeof answer === "string") return answer.trim() !== "";
  return answer != null;
}

/** 必答题是否都答了。 */
export function isComplete(questions, answers) {
  return questions.every((q) => !q.required || isAnswered(answers[q.key]));
}

/** 提交的内容：没答的题不带，文本去掉首尾空白。 */
export function answerPayload(questions, answers) {
  return Object.fromEntries(
    questions
      .filter((q) => isAnswered(answers[q.key]))
      .map((q) => {
        const answer = answers[q.key];
        return [q.key, typeof answer === "string" ? answer.trim() : answer];
      }),
  );
}

/** 评分题的各档分数，从低到高。 */
export function ratingScale({ min, max }) {
  return Array.from({ length: max - min + 1 }, (_, i) => min + i);
}

/** 多选题选满后，还没选的选项不能再选。 */
export function optionLocked(question, answer, key) {
  const max = question.max_selections;
  return max != null && answer.length >= max && !answer.includes(key);
}
