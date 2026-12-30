// 应用状态的单一数据源：config.json 的内存副本、窗口列表、核心状态与各弹窗开关。
//
// 只放状态与直接改状态的小动作（导航、报错）。会发起 IPC 的行为按主题分在
// 同目录的其他 store 里：core / windows / save / updates / telemetry / session。

import {DECK_HOME, GLOBAL_SECTIONS, ROOT_HOME, levelOf} from "../ui/nav.js";

export const app = $state({
  /** config.json 的完整内容；表单直接 bind 到它的字段。 */
  config: null,
  /** 当前所有存活窗口。 */
  available: [],
  /** 进程列表搜索关键字。 */
  search: "",
  /** 现有窗口过滤开关：默认只显示有标题的可见窗口。 */
  showBackground: false,
  showUntitled: false,
  /** exe 路径 → PNG data URI；null 表示查询过但无图标。 */
  icons: {},
  /** 核心状态；running 为 null 表示首次检测尚未返回。 */
  status: {
    /** 核心是否在运行；null 表示还没问到。 */
    running: null,
    /** 核心在运行，但连着几次都没问出状态；其余字段是上一次的。 */
    unresponsive: false,
    hidden: false,
    elevated: false,
    monitoring: true,
    auto_hide_enabled: false,
    active_deck: "",
    /** 此刻处于隐藏状态的窗口组 id。 */
    hidden_sets: [],
    /** 核心正在等用户输入访问密码。 */
    auth_pending: false,
  },
  autostart: false,
  /** 当前自启注册方式："task"｜"registry"｜null。 */
  autostartMethod: null,
  /** 登录时是否以管理员身份启动；null 表示没开自启或读不出来。 */
  autostartElevated: null,
  /** 免确认提权任务的状态："ready"｜"stale"｜"missing"；null 表示还没查过。 */
  alwaysAdmin: null,
  info: null,
  /** Verhub 上的项目公开链接；null 时用内置回退链接。 */
  project: null,
  maximized: false,
  saving: false,
  /** 程序目录下是否存在 pssuspend64.exe。 */
  pssuspend: false,
  /** 当前分页。 */
  tab: "home",
    /** 当前所在层："root" 管工作区，"deck" 管单个工作区的配置。 */
    level: "root",
    /** 工作区层正在编辑哪个工作区；不要求是启用中的那个。 */
    editingDeck: "",
    /** 「全局配置」当前显示的分段。 */
    globalSection: GLOBAL_SECTIONS[0],
    /** 上一次换层的方向，决定进场动画朝哪边推："in" 进入工作区层，"out" 回根层。 */
    navDir: "in",
  /** 窗口恢复工具弹窗，可由托盘菜单直接拉起。 */
  restoreOpen: false,
  /** 日志阅读器弹窗。 */
  logOpen: false,
  /** 停用请求已发出、核心尚未确认的空档。 */
  monitorPending: false,

  /** check-update 的结果；required 为 true 即强制更新。 */
  update: null,
  /** 更新弹窗是否打开；强制更新时关不掉。 */
  updateOpen: false,
  updateChecking: false,
  /** 公告列表（从新到旧）。 */
  announcements: [],
  /** 启动时弹出的未读公告；null 表示没有新公告。 */
  pendingAnnouncement: null,
  /** 等着展示的快速调查 [{ id, title, description, questions }]，先到先展示。 */
  surveys: [],
  /** 出错报告 { message, detail }；有值即弹出错误框。 */
  errorReport: null,
  /** 数据目录 { dir, program_dir, kind }。 */
  dataLocation: null,
  /** 便携版回退提示弹窗是否打开。 */
  dataNoticeOpen: false,
  /** 白名单里不可删除的内置项 [{ key, names }]。 */
  whitelistBuiltins: [],
  /** 待提示的过宽正则 [{ kind, pattern, hits }]；有值即弹窗。 */
  broadRegex: null,
  /** 判定为过宽且用户尚未确认的正则，界面据此标红。 */
  broadPatterns: new Set(),
});

/** 进入工作区层；`tab` 省略时停在概览。 */
export function enterDeck(tab = DECK_HOME) {
    app.navDir = "in";
    app.level = "deck";
    app.tab = tab;
}

/** 返回根层。`tab` 省略时回到工作区列表；窗口组的二级页返回窗口组列表。 */
export function exitDeck(tab = ROOT_HOME) {
    app.navDir = "out";
    app.level = "root";
    app.tab = tab;
}

/**
 * 跳到任意页签，自动切到它所属的那一层；`section` 指定「全局配置」的分段。
 * 搜索结果与托盘直达都走它。
 */
export function goTab(tab, {section} = {}) {
    if (section) app.globalSection = section;
    const level = levelOf(tab);
    if (level === app.level) {
        app.tab = tab;
        return;
    }
    if (level === "deck") enterDeck(tab);
    else exitDeck(tab);
}

/** 切到「关于与反馈」分页。 */
export function openAboutTab() {
    goTab("about");
}

/** 报告一次失败：弹出错误框，由用户决定是否上报日志。 */
export function reportError(message, detail = "") {
  app.errorReport = { message, detail: String(detail) };
}

/** 打开日志阅读器。 */
export function openLogViewer() {
  app.logOpen = true;
}

/** 打开「窗口恢复工具」并切到对应分页。 */
export function openRestoreTool() {
    goTab("options");
    app.restoreOpen = true;
}
