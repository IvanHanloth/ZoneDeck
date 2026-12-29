// 首页文案。三种语言共用同一套组件，文案只在这里改。
// 简体是定稿（见 design/BRAND.md 第三节），繁體与 English 逐条对应翻译。
import { computed } from 'vue'
import { useData } from 'vitepress'

export interface HomeCopy {
  nav: { label: string; guide: string; changelog: string; download: string; language: string; theme: string }
  rail: { label: string; names: string[] }
  hero: { title: string; sub: string; download: string; start: string; switchLabel: string }
  workspaces: [string, string, string]
  wins: Record<
    'report' | 'budget' | 'mail' | 'game' | 'voice' | 'meeting' | 'slides' | 'video' | 'chat' | 'music',
    string
  >
  hide: { title: [string, string]; text: string; keyLabel: string; effects: string[] }
  triggers: { title: string; items: { name: string; text: string }[] }
  groups: {
    title: [string, string]
    text: [string, string]
    workspace: string
    group: string
    tag: string
  }
  freeze: { title: [string, string]; text: string; label: string; modes: string[]; status: string[]; cpu: string }
  custom: { title: string; text: string; cols: string[]; rows: string[]; reset: string }
  features: { title: string; prev: string; next: string; items: [string, string][] }
  download: { title: string; installer: string; portable: string; note: string }
  footer: { facts: { name: string; text: string }[]; privacy: string; dev: string; formerly: string }
}

const zhCN: HomeCopy = {
  nav: { label: '站点导航', guide: '使用文档', changelog: '更新日志', download: '下载', language: '切换语言', theme: '切换亮色或暗色' },
  rail: {
    label: '页面章节',
    names: ['首屏', '一键收起', '触发方式', '工作区与窗口组', '进程冻结', '单独设置', '更多功能', '下载'],
  },
  hero: {
    title: '生活工作，无缝切换',
    sub: '专业的桌面窗口工作区管理助手',
    download: '下载 Windows 版',
    start: '快速上手',
    switchLabel: '切换工作区',
  },
  workspaces: ['工作', '游戏', '会议'],
  wins: {
    report: '周报.docx',
    budget: '预算表',
    mail: '邮件',
    game: '游戏',
    voice: '语音聊天',
    meeting: '视频会议',
    slides: '演示文稿',
    video: '视频',
    chat: '聊天',
    music: '音乐',
  },
  hide: {
    title: ['一键收起', '不留痕迹'],
    text: '窗口连同其他程序的托盘图标一起消失，声音静音、视频暂停。再按一次，全部恢复。',
    keyLabel: '按 Ctrl + Q 隐藏或显示窗口',
    effects: ['隐藏窗口', '隐藏其他程序的托盘图标', '静音', '暂停播放'],
  },
  triggers: {
    title: '超多姿势，随时触发',
    items: [
      { name: '键盘热键', text: '任意按键组合触发' },
      { name: '鼠标连击', text: '左键、中键、右键、侧键都能使用' },
      { name: '屏幕四角', text: '把鼠标移动到角落直接隐藏。' },
      { name: '空闲自动隐藏', text: '离开一会儿，自动隐藏。' },
    ],
  },
  groups: {
    title: ['该换就换', '想留就留'],
    text: ['工作区同时只有一个生效。', '窗口组各自开关，随时可换。'],
    workspace: '工作区',
    group: '窗口组',
    tag: '（窗口组）',
  },
  freeze: {
    title: ['收起即停', '解放资源'],
    text: '冻结收起的进程，腾出 CPU；或降级效率模式。切回来，恢复运行。',
    label: '收起后的进程状态',
    modes: ['正常运行', '效率模式', '冻结'],
    status: ['运行中', '效率模式', '已冻结'],
    cpu: 'CPU 占用',
  },
  custom: {
    title: '一区一策，随心定制',
    text: '每个工作区和窗口组支持独立控制各项开关，超高自定义度',
    cols: ['全局配置', '工作', '游戏', '会议'],
    rows: ['隐藏时静音', '暂停播放', '冻结进程', '鼠标触发', '屏幕四角', '空闲自动隐藏'],
    reset: '改回全局',
  },
  features: {
    title: '更多功能，尽在掌握',
    prev: '上一组功能',
    next: '下一组功能',
    items: [
      ['多工作区', '不同场景，热键直达'],
      ['窗口组', '独立开关，随心显示'],
      ['隐藏托盘图标', '其他程序的托盘图标也能藏'],
      ['访问密码', '切换或显示前，先验证密码'],
      ['一键隐藏', '多个窗口、多个进程一起隐藏'],
      ['隐藏时静音', '收起的窗口立即静音'],
      ['暂停播放', '隐藏前先暂停视频和音乐'],
      ['进程冻结', '收起后不再占用 CPU'],
      ['正则匹配', '按标题、进程名或路径绑定'],
      ['白名单', '指定的窗口跳过隐藏'],
      ['切换提示', '切换时可在屏幕中央显示提示'],
      ['崩溃恢复', '多级防护预防窗口丢失'],
      ['开机自启', '登录 Windows 后自动待命'],
      ['亮暗主题', '亮色、暗色，或跟随系统'],
      ['多种语言', '简体/繁体中文、English...'],
    ],
  },
  download: {
    title: '即刻下载，免费使用',
    installer: '下载安装版',
    portable: '下载便携版',
    note: 'ZoneDeck 4.0，适用于 Windows 10 及以上',
  },
  footer: {
    facts: [
      { name: '极低内存', text: 'Rust 原生实现，常驻仅占 1 MB 内存' },
      { name: '极速切换', text: '保护你的个人隐私' },
      { name: '后台离线', text: '后台服务完全离线，隐私安全' },
      { name: '开源免费', text: 'GPL-3.0 许可开源，永久免费' },
    ],
    privacy: '隐私声明',
    dev: '开发文档',
    formerly: '原名 Boss-Key 老板键',
  },
}

const zhTW: HomeCopy = {
  nav: { label: '網站導覽', guide: '使用說明', changelog: '更新日誌', download: '下載', language: '切換語言', theme: '切換淺色或深色' },
  rail: {
    label: '頁面章節',
    names: ['首屏', '一鍵收起', '觸發方式', '工作區與視窗組', '處理程序凍結', '單獨設定', '更多功能', '下載'],
  },
  hero: {
    title: '生活工作，無縫切換',
    sub: '專業的桌面視窗工作區管理助手',
    download: '下載 Windows 版',
    start: '快速上手',
    switchLabel: '切換工作區',
  },
  workspaces: ['工作', '遊戲', '會議'],
  wins: {
    report: '週報.docx',
    budget: '預算表',
    mail: '郵件',
    game: '遊戲',
    voice: '語音聊天',
    meeting: '視訊會議',
    slides: '簡報',
    video: '影片',
    chat: '聊天',
    music: '音樂',
  },
  hide: {
    title: ['一鍵收起', '不留痕跡'],
    text: '視窗連同其他程式的通知區域圖示一起消失，聲音靜音、影片暫停。再按一次，全部復原。',
    keyLabel: '按 Ctrl + Q 隱藏或顯示視窗',
    effects: ['隱藏視窗', '隱藏其他程式的通知區域圖示', '靜音', '暫停播放'],
  },
  triggers: {
    title: '超多姿勢，隨時觸發',
    items: [
      { name: '鍵盤快速鍵', text: '任意按鍵組合觸發' },
      { name: '滑鼠連按', text: '左鍵、中鍵、右鍵、側鍵都能使用' },
      { name: '螢幕四角', text: '把滑鼠移到角落直接隱藏。' },
      { name: '閒置自動隱藏', text: '離開一會兒，自動隱藏。' },
    ],
  },
  groups: {
    title: ['該換就換', '想留就留'],
    text: ['工作區同時只有一個生效。', '視窗組各自開關，隨時可換。'],
    workspace: '工作區',
    group: '視窗組',
    tag: '（視窗組）',
  },
  freeze: {
    title: ['收起即停', '解放資源'],
    text: '凍結收起的處理程序，騰出 CPU；或降級效率模式。切回來，恢復執行。',
    label: '收起後的處理程序狀態',
    modes: ['正常執行', '效率模式', '凍結'],
    status: ['執行中', '效率模式', '已凍結'],
    cpu: 'CPU 使用率',
  },
  custom: {
    title: '一區一策，隨心訂製',
    text: '每個工作區和視窗組支援獨立控制各項開關，超高自訂度',
    cols: ['全域設定', '工作', '遊戲', '會議'],
    rows: ['隱藏時靜音', '暫停播放', '凍結處理程序', '滑鼠觸發', '螢幕四角', '閒置自動隱藏'],
    reset: '改回全域',
  },
  features: {
    title: '更多功能，盡在掌握',
    prev: '上一組功能',
    next: '下一組功能',
    items: [
      ['多工作區', '不同情境，快速鍵直達'],
      ['視窗組', '獨立開關，隨心顯示'],
      ['隱藏通知區域圖示', '其他程式的圖示也能一起藏'],
      ['存取密碼', '切換或顯示前，先驗證密碼'],
      ['一鍵隱藏', '多個視窗、多個處理程序一起隱藏'],
      ['隱藏時靜音', '收起的視窗立即靜音'],
      ['暫停播放', '隱藏前先暫停影片和音樂'],
      ['處理程序凍結', '收起後不再佔用 CPU'],
      ['正規表示式', '按標題、處理程序名稱或路徑綁定'],
      ['白名單', '指定的視窗跳過隱藏'],
      ['切換提示', '切換時可在螢幕中央顯示提示'],
      ['當機復原', '多級防護預防視窗遺失'],
      ['開機自動啟動', '登入 Windows 後自動待命'],
      ['佈景主題', '淺色、深色，或跟隨系統'],
      ['多種語言', '簡體/繁體中文、English...'],
    ],
  },
  download: {
    title: '即刻下載，免費使用',
    installer: '下載安裝版',
    portable: '下載可攜版',
    note: 'ZoneDeck 4.0，適用於 Windows 10 以上',
  },
  footer: {
    facts: [
      { name: '極低記憶體', text: 'Rust 原生實作，常駐僅佔 1 MB 記憶體' },
      { name: '極速切換', text: '保護你的個人隱私' },
      { name: '背景離線', text: '背景服務完全離線，隱私安全' },
      { name: '開源免費', text: 'GPL-3.0 授權開源，永久免費' },
    ],
    privacy: '隱私權聲明',
    dev: '開發文件',
    formerly: '原名 Boss-Key 老闆鍵',
  },
}

const en: HomeCopy = {
  nav: { label: 'Site navigation', guide: 'Guide', changelog: 'Changelog', download: 'Download', language: 'Language', theme: 'Switch between light and dark' },
  rail: {
    label: 'Page sections',
    names: ['Top', 'Hide', 'Triggers', 'Workspaces and groups', 'Freezing', 'Per-workspace settings', 'Features', 'Download'],
  },
  hero: {
    title: 'Switch between work and life, seamlessly',
    sub: 'The Ultimate Workspace Manager',
    download: 'Download for Windows',
    start: 'Quick start',
    switchLabel: 'Switch workspace',
  },
  workspaces: ['Work', 'Games', 'Meeting'],
  wins: {
    report: 'Report.docx',
    budget: 'Budget',
    mail: 'Mail',
    game: 'Game',
    voice: 'Voice chat',
    meeting: 'Video call',
    slides: 'Slides',
    video: 'Video',
    chat: 'Chat',
    music: 'Music',
  },
  hide: {
    title: ['One key hides it all.', 'No trace left.'],
    text: "Windows and other apps' tray icons disappear, sound mutes and video pauses. Press again and everything comes back.",
    keyLabel: 'Press Ctrl + Q to hide or show the windows',
    effects: ['Hide windows', "Hide other apps' tray icons", 'Mute', 'Pause playback'],
  },
  triggers: {
    title: 'Trigger it any way you like',
    items: [
      { name: 'Keyboard hotkeys', text: 'Any key combination works.' },
      { name: 'Mouse clicks', text: 'Left, middle, right or side buttons.' },
      { name: 'Screen corners', text: 'Move the pointer into a corner to hide.' },
      { name: 'Idle auto-hide', text: 'Step away and it hides by itself.' },
    ],
  },
  groups: {
    title: ['Swap what changes.', 'Keep what stays.'],
    text: ['Only one workspace is active at a time.', 'Window groups switch on and off on their own.'],
    workspace: 'Workspace',
    group: 'Window groups',
    tag: ' (group)',
  },
  freeze: {
    title: ['Hidden means stopped.', 'Resources freed.'],
    text: 'Freeze hidden processes to free the CPU, or drop them to efficiency mode. Switch back and they resume.',
    label: 'Process state after hiding',
    modes: ['Running', 'Efficiency mode', 'Frozen'],
    status: ['Running', 'Efficiency mode', 'Frozen'],
    cpu: 'CPU usage',
  },
  custom: {
    title: 'Every workspace, its own rules',
    text: 'Each workspace and window group controls every switch independently.',
    cols: ['Global settings', 'Work', 'Games', 'Meeting'],
    rows: ['Mute when hidden', 'Pause playback', 'Freeze processes', 'Mouse trigger', 'Screen corners', 'Idle auto-hide'],
    reset: 'Back to global',
  },
  features: {
    title: 'More features, all within reach',
    prev: 'Previous features',
    next: 'Next features',
    items: [
      ['Workspaces', 'One per scenario, each with its own hotkey'],
      ['Window groups', 'Independent switches, shown when you want'],
      ['Hide tray icons', "Other apps' tray icons hide with their windows"],
      ['Access password', 'Asks before opening a workspace or group'],
      ['One-key hide', 'Hide many windows and processes at once'],
      ['Mute when hidden', 'Hidden windows go silent at once'],
      ['Pause playback', 'Pauses video and music before hiding'],
      ['Process freezing', 'Hidden apps stop using the CPU'],
      ['Regex matching', 'Bind by title, process name or path'],
      ['Whitelist', 'Chosen windows are never hidden'],
      ['Switch notice', 'Optional on-screen notice when switching'],
      ['Crash recovery', 'Layers of protection against lost windows'],
      ['Start with Windows', 'Ready as soon as you sign in'],
      ['Light and dark', 'Light, dark, or follow the system'],
      ['Languages', '简体中文, 繁體中文, English'],
    ],
  },
  download: {
    title: 'Download now. Free to use.',
    installer: 'Download installer',
    portable: 'Download portable',
    note: 'ZoneDeck 4.0, for Windows 10 and later',
  },
  footer: {
    facts: [
      { name: 'Tiny footprint', text: 'Native Rust, about 1 MB of memory in the background' },
      { name: 'Instant switching', text: 'Protects your privacy' },
      { name: 'Offline background', text: 'The background service never goes online' },
      { name: 'Free and open source', text: 'GPL-3.0 licensed, free forever' },
    ],
    privacy: 'Privacy Statement',
    dev: 'Development docs',
    formerly: 'Formerly Boss-Key',
  },
}

const all: Record<string, HomeCopy> = { 'zh-CN': zhCN, 'zh-TW': zhTW, en }

/** 当前语言的首页文案，以及该语言站内链接的前缀（简体为空）。 */
export function useHomeCopy() {
  const { lang, localeIndex } = useData()
  const copy = computed(() => all[lang.value] ?? zhCN)
  const prefix = computed(() => (localeIndex.value === 'root' ? '' : `/${localeIndex.value}`))
  return { copy, prefix }
}
