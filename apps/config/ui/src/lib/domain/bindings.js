// 绑定页按「程序」组织规则：用户选的是要藏哪个程序、或程序里的哪几个窗口，
// 不再挑「窗口规则 / 进程规则」。配置结构不变——程序整个绑上就是一条进程规则，
// 只绑其中几个窗口就是几条窗口规则；正则规则另列在「按名称匹配」里。

import {NO_TITLE, addWindowRules, hasProcessIdentity, isRegexRule, resolveWindowRule} from "./grouping.js";

/** 取路径里的文件名。 */
function basename(path) {
  return String(path ?? "").split(/[\\/]/).pop();
}

/** 程序的归组键：映像名（不分大小写），没有就退回路径里的文件名；都没有为空串。 */
export function programKey(item) {
  return (item?.process || basename(item?.path)).toLowerCase();
}

/** 规则在界面上的 id：`w:序号` 为窗口规则，`p:序号` 为进程规则。 */
export const windowRuleId = (index) => `w:${index}`;
export const processRuleId = (index) => `p:${index}`;

/**
 * 把两张规则表排成程序树。
 *
 * 返回 `{programs, patterns}`：
 * - `programs`：`[{key, process, path, processRules, windows}]`，按程序名排序。
 *   `processRules` 为整个程序绑上的那几条 `[{rule, index}]`，通常至多一条；
 *   旧配置里同一个程序可能按不同路径各有一条，都列出来，免得哪条看不见也删不掉。
 *   `windows` 为该程序下的窗口规则 `[{rule, index}]`。
 * - `patterns`：正则规则 `[{kind: "window"|"process", rule, index}]`，窗口在前。
 */
export function boundTree(windowRules = [], processRules = []) {
  const programs = new Map();
  const patterns = [];
  const programOf = (rule) => {
    const key = programKey(rule);
    if (!programs.has(key)) {
      programs.set(key, {
        key,
        process: rule.process || basename(rule.path),
        path: rule.path || "",
        processRules: [],
        windows: [],
      });
    }
    const program = programs.get(key);
    if (!program.path && rule.path) program.path = rule.path;
    return program;
  };

  processRules.forEach((rule, index) => {
    if (isRegexRule(rule)) patterns.push({kind: "process", rule, index});
    else programOf(rule).processRules.push({rule, index});
  });
  windowRules.forEach((rule, index) => {
    if (isRegexRule(rule)) patterns.push({kind: "window", rule, index});
    else programOf(rule).windows.push({rule, index});
  });
  patterns.sort((a, b) => (a.kind === b.kind ? 0 : a.kind === "window" ? -1 : 1));

  const sorted = [...programs.values()].sort((a, b) =>
    a.process.localeCompare(b.process, "zh-CN"),
  );
  return {programs: sorted, patterns};
}

/** 整个程序绑上时的进程规则：按文件名匹配，程序换了安装目录照样认得。 */
export function programRule(sample) {
  return {
    process: sample.process || basename(sample.path),
    path: sample.path || "",
    by_name: !!sample.process,
    include_untitled: false,
    include_background: false,
  };
}

/** 与核心一致：按文件名时只比映像名，否则比完整路径；都不分大小写（核心只折叠 ASCII）。 */
function sameTarget(rule, item) {
  const eq = (a, b) => !!a && !!b && a.toLowerCase() === b.toLowerCase();
  return rule.by_name ? eq(rule.process, item.process) : eq(rule.path, item.path);
}

/**
 * 这个窗口（或窗口规则）是不是已被某条整个程序的规则管着。
 * 无标题、后台窗口只在规则勾了对应范围时才算——它们原本是靠窗口规则单独绑上的。
 * `live` 为此刻的窗口列表，用来查后台窗口。
 */
export function coveredByProgram(processRules, item, live = []) {
  const untitled = !item.title || item.title === NO_TITLE;
  const background = live.find((w) => w.hwnd === item.hwnd && item.hwnd)?.visible === false
    || item.visible === false;
  return processRules.some(
    (r) =>
      !isRegexRule(r) &&
      sameTarget(r, item) &&
      (!untitled || r.include_untitled) &&
      (!background || r.include_background),
  );
}

/** 这个窗口所属的程序是不是已经整个绑上了。 */
export function programBound(processRules, sample) {
  return processRules.some((r) => !isRegexRule(r) && sameTarget(r, sample));
}

/**
 * 编译一条正则规则。核心用的是 Rust 正则，开头的 `(?i)` 之类在 JS 里是语法错误，
 * 换成等价的标志；仍编译不了的返回 null，当作没命中。
 */
function compilePattern(pattern) {
  const inline = /^\(\?([ims]+)\)/.exec(pattern);
  try {
    return inline
      ? new RegExp(pattern.slice(inline[0].length), `u${[...new Set(inline[1])].join("")}`)
      : new RegExp(pattern);
  } catch {
    return null;
  }
}

/** 规则的匹配范围是否包含这个窗口，与核心的 `in_scope` 一致。 */
function inScope(rule, w) {
  const untitled = !w.title || w.title === NO_TITLE;
  return (!untitled || rule.include_untitled) && (w.visible !== false || rule.include_background);
}

/**
 * 还没被这些规则绑上的窗口：「已打开的窗口」只列这些，与「已绑定」互斥。
 * 单个窗口、整个程序、按名称匹配三种绑定都算。
 */
export function unboundWindows(rules, live) {
  const exact = new Set(
    rules.window_rules.map((r) => resolveWindowRule(r, live).window?.hwnd).filter(Boolean),
  );
  const patterns = [];
  for (const [list, subject] of [
    [rules.window_rules, () => (w) => w.title],
    [rules.process_rules, (r) => (w) => (r.by_name ? w.process : w.path)],
  ]) {
    for (const rule of list) {
      const re = isRegexRule(rule) && rule.regex ? compilePattern(rule.regex) : null;
      if (re) patterns.push({rule, re, of: subject(rule)});
    }
  }
  return live.filter(
    (w) =>
      !exact.has(w.hwnd) &&
      !coveredByProgram(rules.process_rules, w, live) &&
      !patterns.some((p) => inScope(p.rule, w) && p.re.test(p.of(w) ?? "")),
  );
}

/** 所属程序还不在白名单里的窗口。白名单按程序生效，不看窗口是否可见、有没有标题。 */
export function windowsOutsideWhitelist(whitelist, live) {
  const tests = whitelist.map((rule) => {
    if (!isRegexRule(rule)) return (w) => sameTarget(rule, w);
    const re = rule.regex ? compilePattern(rule.regex) : null;
    return (w) => {
      const subject = rule.by_name ? w.process : w.path;
      return !!re && !!subject && re.test(subject);
    };
  });
  return live.filter((w) => !tests.some((hit) => hit(w)));
}

/**
 * 把左侧的选择加进规则。`programs` 为要整个绑上的程序，每项给一个该程序的窗口做样本；
 * `windows` 为单独勾的窗口，已被整个程序管着的会被略过。`live` 为此刻的窗口列表。
 * 只有这一次新绑上的程序，才顺手删掉它确实管得着的窗口规则；别的不动。
 * 返回 `{window_rules, process_rules, skipped}`，`skipped` 为查不到所属程序而没能整个绑上的个数。
 */
export function addSelection(rules, {programs = [], windows = [], live = []}) {
  const processRules = rules.process_rules.slice();
  const added = [];
  let skipped = 0;
  for (const sample of programs) {
    if (!hasProcessIdentity(sample)) {
      skipped++;
      continue;
    }
    const rule = programRule(sample);
    if (processRules.some((r) => !isRegexRule(r) && sameTarget(r, rule) && sameTarget(rule, r))) continue;
    if (processRules.some((r) => !isRegexRule(r) && r.by_name && sameTarget(r, sample))) continue;
    processRules.push(rule);
    added.push(rule);
  }
  const loose = windows.filter((w) => !coveredByProgram(processRules, w, live));
  const windowRules = addWindowRules(rules.window_rules, loose, live).filter(
    (r) => isRegexRule(r) || !coveredByProgram(added, r, live),
  );
  return {window_rules: windowRules, process_rules: processRules, skipped};
}

/** 把一个程序从「其中几个窗口」改为「整个程序」。 */
export function promoteProgram(rules, key, live = []) {
  const sample = rules.window_rules.find((r) => !isRegexRule(r) && programKey(r) === key);
  if (!sample) return rules;
  return addSelection(rules, {programs: [sample], live});
}

/** 选中的窗口规则里，能改为「整个程序」的那些程序：认得出程序、且还没整个绑上。 */
export function promotableKeys(rules, ids) {
  const set = new Set(ids);
  const keys = rules.window_rules
    .filter((r, i) => set.has(windowRuleId(i)) && !isRegexRule(r) && !programBound(rules.process_rules, r))
    .map(programKey)
    .filter(Boolean);
  return [...new Set(keys)];
}

/** 把几个程序一次改为「整个程序」。`ids` 为改完之后它们各自的规则 id。 */
export function promotePrograms(rules, keys, live = []) {
  let next = {window_rules: rules.window_rules, process_rules: rules.process_rules};
  for (const key of keys) next = promoteProgram(next, key, live);
  const ids = next.process_rules
    .map((r, i) => (!isRegexRule(r) && keys.includes(programKey(r)) ? processRuleId(i) : null))
    .filter(Boolean);
  return {window_rules: next.window_rules, process_rules: next.process_rules, ids};
}

/** 删掉选中的规则；`ids` 为 `w:序号` / `p:序号`。 */
export function removeRules(rules, ids) {
  const set = new Set(ids);
  return {
    window_rules: rules.window_rules.filter((_, i) => !set.has(windowRuleId(i))),
    process_rules: rules.process_rules.filter((_, i) => !set.has(processRuleId(i))),
  };
}

/** 此刻在运行的、属于这个程序的窗口数。 */
export function liveWindowCount(key, available) {
  return available.filter((w) => programKey(w) === key).length;
}
