// 日志阅读器的筛选与排版；日志的读取与拆条在后端完成。
// 每条日志为 `{date, time, tag, message}`，tag 是等级或会话标记。

/** 筛选用的类别，由重到轻；启动与退出标记归为 session。 */
export const LOG_KINDS = ["error", "warn", "info", "debug", "session"];

const TAG_KIND = {
  ERROR: "error",
  WARN: "warn",
  INFO: "info",
  DEBUG: "debug",
  START: "session",
  EXIT: "session",
};

/** 日志所属类别；认不出的标签按 info 处理，不让它从界面上消失。 */
export function kindOf(entry) {
  return TAG_KIND[entry.tag] ?? "info";
}

const terms = (query) =>
  String(query ?? "").toLowerCase().split(/\s+/).filter(Boolean);

/** 按关键字过滤：空格隔开的词须全部出现在时间、标签或正文里，不分大小写。 */
export function searchLog(entries, query) {
  const words = terms(query);
  if (!words.length) return entries;
  return entries.filter((e) => {
    const text = formatEntry(e).toLowerCase();
    return words.every((w) => text.includes(w));
  });
}

/** 各类别的条数。 */
export function countKinds(entries) {
  const counts = Object.fromEntries(LOG_KINDS.map((k) => [k, 0]));
  for (const e of entries) counts[kindOf(e)]++;
  return counts;
}

/** 只留选中的类别；一个都没选等于不限。 */
export function filterKinds(entries, kinds) {
  return kinds.length ? entries.filter((e) => kinds.includes(kindOf(e))) : entries;
}

/** 还原成日志文件里的写法。 */
export function formatEntry(e) {
  return `${e.date} ${e.time} [${e.tag}] ${e.message}`;
}

/** 把正文按命中的关键字切成 `{text, hit}` 片段，供界面高亮。 */
export function highlight(text, query) {
  const words = terms(query).map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  if (!words.length) return [{ text, hit: false }];
  // 长词在前，避免短词抢先匹配；带捕获组的 split 把命中放在奇数位。
  words.sort((a, b) => b.length - a.length);
  return text
    .split(new RegExp(`(${words.join("|")})`, "gi"))
    .map((part, i) => ({ text: part, hit: i % 2 === 1 }))
    .filter((p) => p.text);
}
