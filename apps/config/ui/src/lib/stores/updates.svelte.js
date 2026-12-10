// VerHub 下发的内容：更新检查、公告、项目链接。
//
// 都是「拉不到就算了」的东西：失败一律静默，界面另有内置回退。

import * as verhub from "../services/verhub.js";
import * as analytics from "../services/analytics.js";
import {t} from "./i18n.svelte.js";
import {app} from "./app.svelte.js";
import {toast} from "./toast.svelte.js";
import {scheduleSave} from "./save.svelte.js";

/** 项目公开链接；拉取失败静默，「关于」页有内置回退链接。 */
export function loadProjectLinks() {
    verhub
        .projectLinks()
        .then((v) => {
            app.project = v;
        })
        .catch(() => {});
}

/** 检查更新；`manual` 为 true 时无论结果都给出提示，自动检查失败静默。 */
export async function checkForUpdate(manual = false) {
  if (app.updateChecking) return;
  app.updateChecking = true;
  try {
    const preview = app.config?.verhub?.include_preview ?? false;
    const result = await verhub.checkUpdate(preview);
    app.update = result;
    analytics.track("update_checked", {
      manual,
      preview,
      should_update: !!result.should_update,
      required: !!result.required,
    });
    if (result.should_update) app.updateOpen = true;
    else if (manual) toast(t("state.upToDate"));
  } catch (err) {
    app.update = null;
    if (manual) toast(t("state.checkUpdateFailed", { err }), true);
  } finally {
    app.updateChecking = false;
  }
}

/** 拉公告；启动时挑出比已读那条更新的一条弹给用户。 */
export async function loadAnnouncements({ popNew = false } = {}) {
  try {
    const list = await verhub.announcements(20);
    app.announcements = list;
    if (!popNew) return;
    const seen = app.config?.verhub?.seen_announcement_id ?? "";
    // 置顶公告优先，否则取最新一条。
    const newest = list.find((a) => a.is_pinned) ?? list[0];
    if (newest && newest.id !== seen) app.pendingAnnouncement = newest;
  } catch {
    /* 公告拉取失败时静默 */
  }
}

/** 记住这条公告已读。 */
export function markAnnouncementSeen(id) {
  app.pendingAnnouncement = null;
  if (!app.config || !id) return;
  app.config.verhub.seen_announcement_id = id;
  scheduleSave(0);
}

/** 界面语言切换后按新语言重取服务端下发的内容：项目信息、公告与更新说明。 */
export async function refreshLocalizedContent() {
  loadProjectLinks();
  loadAnnouncements();
  // 只重取已有的结果，免得换个语言就弹一次更新提示。
  if (!app.update || app.updateChecking) return;
  app.updateChecking = true;
  try {
    app.update = await verhub.checkUpdate(app.config?.verhub?.include_preview ?? false);
  } catch {
    /* 拉取失败时保留原语言的内容 */
  } finally {
    app.updateChecking = false;
  }
}
