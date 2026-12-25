// 启动装配：把配置、窗口、自启状态、程序信息等一并读回来。
//
// 各项并行，任一失败只提示不中断 —— 界面缺一两项仍然可用，全挡下来反而更糟。
// 核心状态不在此列，由 core store 的轮询单独负责。

import {invoke} from "../ipc/index.js";
import {setLangPref, t} from "./i18n.svelte.js";
import {sanitizeConfig} from "../ui/sanitize.js";
import {normalizeGestures} from "../domain/gestures.js";
import {app, reportError} from "./app.svelte.js";
import {toast} from "./toast.svelte.js";
import {resetTrackingBaseline} from "./save.svelte.js";
import {refreshWindows} from "./windows.svelte.js";
import {refreshAutostart, remindAutostartApproval} from "./core.svelte.js";
import {loadProjectLinks} from "./updates.svelte.js";

export async function loadAll() {
  // 各项并行加载；核心状态由轮询单独负责。
  const tasks = [
    invoke("load_config").then((loaded) => {
      // 手势字段按当前形状补齐；后端已写全时不改动。
      app.config = normalizeGestures(loaded.config);
      // 界面语言先于首帧生效。
      setLangPref(loaded.config?.setting?.language);
      // 配置损坏已回退默认值，原因与备份去向必须让用户看到。
      if (loaded.fallback) reportError(t("state.configFallback"), loaded.fallback);
      // 配置来自更高版本：本次照常生效，但保存后新版设置项会丢。
      if (loaded.schema_note) reportError(t("state.configSchemaNewer"), loaded.schema_note);
      // 埋点的比较基线：启动时的配置不算「刚改过」。
      resetTrackingBaseline(sanitizeConfig(structuredClone($state.snapshot(loaded.config))));
      // 语言定下来之后再拉，项目信息才会是当前语言的译文。
      loadProjectLinks();
      return refreshWindows();
    }),
    refreshAutostart(),
    invoke("app_info").then((info) => {
      app.info = info;
    }),
    invoke("pssuspend_available").then((v) => (app.pssuspend = !!v)),
    invoke("whitelist_builtins").then((v) => {
      app.whitelistBuiltins = v ?? [];
    }),
    invoke("data_location").then((loc) => {
      app.dataLocation = loc;
      // 回退即程序目录写不进去。
      app.dataNoticeOpen = loc?.kind === "portable_fallback";
    }),
  ];
  const results = await Promise.allSettled(tasks);
  const failed = results.find((r) => r.status === "rejected");
  if (failed) toast(t("state.partialLoadFailed", { reason: failed.reason }), true);
  else remindAutostartApproval();
}
