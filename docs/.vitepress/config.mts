import { defineConfig, type DefaultTheme } from 'vitepress'
import { getReleases } from './utils/releases'
import { SITE, writeGeoFiles } from './geo'
import { seoHead } from './seo'

const REPO = 'https://github.com/IvanHanloth/ZoneDeck'

// 更新日志侧边栏在构建时从 GitHub Releases 动态生成，见 changelog/[version].paths.ts。
// 三种语言共用同一份 Release 列表，仅前缀与「更早版本」一项的文案不同。
function changelogSidebar(
  releases: Awaited<ReturnType<typeof getReleases>>,
  prefix: string,
  legacyText: string,
): DefaultTheme.SidebarItem[] {
  const items = releases.map((release) => ({
    text: release.name,
    link: `${prefix}/changelog/${release.tag_name}`,
  }))
  // 迁移到 GitHub Releases 之前的版本，没有 Release 记录可查，归档在单独的静态页面。
  items.push({ text: legacyText, link: `${prefix}/changelog/legacy` })
  return items
}

// 使用文档侧边栏。末项的隐私声明不在 /guide/ 下，故该路径也挂同一份，
// 从使用文档点进去不会丢掉导航。
const guideSidebarZh: DefaultTheme.SidebarItem[] = [
  {
    text: '开始使用',
    items: [
      { text: '简介', link: '/guide/' },
      { text: '安装与版本选择', link: '/guide/installation' },
      { text: '快速上手', link: '/guide/getting-started' },
      { text: '从 v3 升级', link: '/guide/upgrade-v3' },
    ],
  },
  {
    text: '管理窗口',
    items: [
      { text: '工作区还是窗口组', link: '/guide/workspaces-and-groups' },
      { text: '工作区', link: '/guide/workspaces' },
      { text: '窗口组', link: '/guide/window-groups' },
      { text: '绑定窗口与程序', link: '/guide/binding' },
      { text: '访问密码', link: '/guide/access-password' },
    ],
  },
  {
    text: '触发与隐藏',
    items: [
      { text: '热键、鼠标与空闲', link: '/guide/hotkeys' },
      { text: '隐藏设置', link: '/guide/hiding' },
      { text: '白名单', link: '/guide/whitelist' },
      { text: '进程冻结与能效', link: '/guide/freeze' },
    ],
  },
  {
    text: '设置',
    items: [
      { text: '通用设置', link: '/guide/options' },
      { text: '托盘与通知', link: '/guide/notifications' },
    ],
  },
  {
    text: '维护与排障',
    items: [
      { text: '更新与反馈', link: '/guide/update' },
      { text: '窗口恢复与崩溃防护', link: '/guide/recovery' },
      { text: '常见问题', link: '/guide/faq' },
    ],
  },
  { text: '隐私声明', link: '/privacy' },
]

const guideSidebarEn: DefaultTheme.SidebarItem[] = [
  {
    text: 'Getting started',
    items: [
      { text: 'Introduction', link: '/en/guide/' },
      { text: 'Installation & editions', link: '/en/guide/installation' },
      { text: 'Quick start', link: '/en/guide/getting-started' },
      { text: 'Upgrading from v3', link: '/en/guide/upgrade-v3' },
    ],
  },
  {
    text: 'Managing windows',
    items: [
      { text: 'Workspace or window group?', link: '/en/guide/workspaces-and-groups' },
      { text: 'Workspaces', link: '/en/guide/workspaces' },
      { text: 'Window groups', link: '/en/guide/window-groups' },
      { text: 'Binding windows & programs', link: '/en/guide/binding' },
      { text: 'Access password', link: '/en/guide/access-password' },
    ],
  },
  {
    text: 'Triggers & hiding',
    items: [
      { text: 'Hotkeys, mouse & idle', link: '/en/guide/hotkeys' },
      { text: 'Hiding options', link: '/en/guide/hiding' },
      { text: 'Whitelist', link: '/en/guide/whitelist' },
      { text: 'Process freezing & power saving', link: '/en/guide/freeze' },
    ],
  },
  {
    text: 'Settings',
    items: [
      { text: 'General settings', link: '/en/guide/options' },
      { text: 'Tray & notifications', link: '/en/guide/notifications' },
    ],
  },
  {
    text: 'Maintenance & troubleshooting',
    items: [
      { text: 'Updates & feedback', link: '/en/guide/update' },
      { text: 'Window recovery & crash protection', link: '/en/guide/recovery' },
      { text: 'FAQ', link: '/en/guide/faq' },
    ],
  },
  { text: 'Privacy Statement', link: '/en/privacy' },
]

const guideSidebarTw: DefaultTheme.SidebarItem[] = [
  {
    text: '開始使用',
    items: [
      { text: '簡介', link: '/zh-tw/guide/' },
      { text: '安裝與版本選擇', link: '/zh-tw/guide/installation' },
      { text: '快速上手', link: '/zh-tw/guide/getting-started' },
      { text: '從 v3 升級', link: '/zh-tw/guide/upgrade-v3' },
    ],
  },
  {
    text: '管理視窗',
    items: [
      { text: '工作區還是視窗組', link: '/zh-tw/guide/workspaces-and-groups' },
      { text: '工作區', link: '/zh-tw/guide/workspaces' },
      { text: '視窗組', link: '/zh-tw/guide/window-groups' },
      { text: '綁定視窗與程式', link: '/zh-tw/guide/binding' },
      { text: '存取密碼', link: '/zh-tw/guide/access-password' },
    ],
  },
  {
    text: '觸發與隱藏',
    items: [
      { text: '快速鍵、滑鼠與閒置', link: '/zh-tw/guide/hotkeys' },
      { text: '隱藏設定', link: '/zh-tw/guide/hiding' },
      { text: '白名單', link: '/zh-tw/guide/whitelist' },
      { text: '處理程序凍結與能效', link: '/zh-tw/guide/freeze' },
    ],
  },
  {
    text: '設定',
    items: [
      { text: '通用設定', link: '/zh-tw/guide/options' },
      { text: '通知區域圖示與通知', link: '/zh-tw/guide/notifications' },
    ],
  },
  {
    text: '維護與排障',
    items: [
      { text: '更新與意見回饋', link: '/zh-tw/guide/update' },
      { text: '視窗復原與當機防護', link: '/zh-tw/guide/recovery' },
      { text: '常見問題', link: '/zh-tw/guide/faq' },
    ],
  },
  { text: '隱私權聲明', link: '/zh-tw/privacy' },
]

// 文档版本下拉。v3 由 scripts/docs-archive/ 从标签单独构建，跳过去要整页加载，
// 故写 target 让路由放行；v2 只有简体中文，是本站里的普通页面。
function versionNav(text: string, prefix: string, current: string): DefaultTheme.NavItemWithChildren {
  return {
    text,
    items: [
      { text: `v4${current}`, link: `${prefix}/guide/` },
      { text: 'v3', link: `/v3${prefix}/guide/`, target: '_self' },
      { text: 'v2（Boss-Key）', link: '/v2/' },
    ],
  }
}

// https://vitepress.dev/reference/site-config
export default defineConfig(async () => {
  const releases = await getReleases()

  return {
    // 动态路由的 frontmatter 是静态 YAML，不会解析 {{ $params.* }}；
    // 这里用 params 直接改写页面标题（<title> 标签），配合 changelog/[version].md 里的 H1 使用。
    transformPageData(pageData) {
      if (pageData.params?.title) {
        pageData.title = String(pageData.params.title)
      }
    },
    title: 'ZoneDeck',

    base: '/',
    lastUpdated: true,
    cleanUrls: true,
    ignoreDeadLinks: true,

    // 构建时生成 /sitemap.xml；三语对应页面会自动互标 hreflang，lastmod 取自 git 提交时间。
    sitemap: {
      hostname: SITE,
      // promote/ 下只剩跳转页，见 seo.ts。
      transformItems: (items) => items.filter((item) => !item.url.includes('promote/')),
    },
    transformHead: seoHead,
    // 生成 llms.txt 与每页的 Markdown 副本，见 geo.ts。
    buildEnd: writeGeoFiles,

    head: [
      ['link', { rel: 'icon', href: '/static/logo.svg', type: 'image/svg+xml' }],
      ['link', { rel: 'icon', href: '/static/icon.png', sizes: 'any' }],
    ],

    themeConfig: {
      logo: '/static/logo.svg',
      socialLinks: [{ icon: 'github', link: REPO }],
      search: {
        provider: 'local',
        options: {
          // v2 归档不进搜索，免得旧说明混进新版结果。
          _render(src, env, md) {
            const html = md.render(src, env)
            return env.relativePath.startsWith('v2/') ? '' : html
          },
        },
      },
    },

    locales: {
      root: {
        label: '简体中文',
        lang: 'zh-CN',
        description: 'ZoneDeck — 生活工作无缝切换，专业的桌面工作区管理助手',
        themeConfig: {
          nav: [
            { text: '首页', link: '/' },
            { text: '使用文档', link: '/guide/', activeMatch: '/guide/' },
            { text: '开发文档', link: '/dev/', activeMatch: '/dev/' },
            { text: '更新日志', link: '/changelog/', activeMatch: '/changelog/' },
            versionNav('版本', '', '（当前）'),
            {
              text: '下载',
              items: [
                { text: 'Release 下载页', link: `${REPO}/releases` },
                { text: '最新版本', link: `${REPO}/releases/latest` },
              ],
            },
          ],
          sidebar: {
              '/guide/': guideSidebarZh,
              '/privacy': guideSidebarZh,
            '/v2/': [
              {
                text: 'Boss-Key v2（旧版）',
                items: [
                  { text: '简介与安装', link: '/v2/' },
                  { text: '使用说明', link: '/v2/usage' },
                  { text: '常见问题', link: '/v2/faq' },
                  { text: '更名为 ZoneDeck', link: '/boss-key' },
                ],
              },
            ],
            '/dev/': [
              {
                text: '概览',
                items: [
                  { text: '开发文档导览', link: '/dev/' },
                  { text: '本地运行', link: '/dev/getting-started' },
                ],
              },
              {
                text: '参与贡献',
                items: [
                  { text: '贡献指南', link: '/dev/contributing' },
                  { text: '项目管理策略', link: '/dev/project-management' },
                ],
              },
              {
                text: '深入项目',
                items: [
                  { text: '系统架构', link: '/dev/architecture' },
                  { text: '前端与配置界面', link: '/dev/frontend' },
                  { text: '测试策略', link: '/dev/testing' },
                  { text: '打包与发布', link: '/dev/release' },
                  { text: '文档站维护', link: '/dev/docs-site' },
                ],
              },
              {
                text: '参考',
                items: [
                  { text: '配置文件字段', link: '/dev/config-reference' },
                  { text: 'IPC 协议', link: '/dev/ipc-protocol' },
                ],
              },
            ],
            '/changelog/': [
              { text: '版本', items: changelogSidebar(releases, '', '更早版本') },
            ],
          },
          editLink: {
            pattern: `${REPO}/edit/main/docs/:path`,
            text: '在 GitHub 上编辑此页',
          },
          footer: {
              message: '基于 GPL-3.0 许可发布 · <a href="/privacy">隐私声明</a>',
            copyright:
              'Copyright © 2022-present <a href="https://www.ivan-hanloth.cn">IvanHanloth</a>',
          },
          docFooter: { prev: '上一页', next: '下一页' },
          outline: { label: '页面导航', level: [2, 3] },
          lastUpdated: { text: '最后更新于' },
          returnToTopLabel: '回到顶部',
          sidebarMenuLabel: '菜单',
          darkModeSwitchLabel: '主题',
          lightModeSwitchTitle: '切换到浅色模式',
          darkModeSwitchTitle: '切换到深色模式',
          langMenuLabel: '切换语言',
        },
      },

      en: {
        label: 'English',
        lang: 'en',
        link: '/en/',
        description: 'ZoneDeck — Switch between work and life, seamlessly. The Ultimate Workspace Manager.',
        themeConfig: {
          nav: [
            { text: 'Home', link: '/en/' },
            { text: 'Guide', link: '/en/guide/', activeMatch: '/en/guide/' },
            { text: 'Development', link: '/en/dev/', activeMatch: '/en/dev/' },
            { text: 'Changelog', link: '/en/changelog/', activeMatch: '/en/changelog/' },
            versionNav('Versions', '/en', ' (current)'),
            {
              text: 'Download',
              items: [
                { text: 'Releases', link: `${REPO}/releases` },
                { text: 'Latest release', link: `${REPO}/releases/latest` },
              ],
            },
          ],
          sidebar: {
              '/en/guide/': guideSidebarEn,
              '/en/privacy': guideSidebarEn,
            '/en/dev/': [
              {
                text: 'Overview',
                items: [
                  { text: 'Development docs', link: '/en/dev/' },
                  { text: 'Running locally', link: '/en/dev/getting-started' },
                ],
              },
              {
                text: 'Contributing',
                items: [
                  { text: 'Contribution guide', link: '/en/dev/contributing' },
                  { text: 'Project management', link: '/en/dev/project-management' },
                ],
              },
              {
                text: 'Deep dive',
                items: [
                  { text: 'Architecture', link: '/en/dev/architecture' },
                  { text: 'Frontend & settings UI', link: '/en/dev/frontend' },
                  { text: 'Testing strategy', link: '/en/dev/testing' },
                  { text: 'Packaging & releasing', link: '/en/dev/release' },
                  { text: 'Docs site', link: '/en/dev/docs-site' },
                ],
              },
              {
                text: 'Reference',
                items: [
                  { text: 'Configuration fields', link: '/en/dev/config-reference' },
                  { text: 'IPC protocol', link: '/en/dev/ipc-protocol' },
                ],
              },
            ],
            '/en/changelog/': [
              { text: 'Versions', items: changelogSidebar(releases, '/en', 'Earlier versions') },
            ],
          },
          editLink: {
            pattern: `${REPO}/edit/main/docs/:path`,
            text: 'Edit this page on GitHub',
          },
          footer: {
              message: 'Released under the GPL-3.0 License · <a href="/en/privacy">Privacy Statement</a>',
            copyright:
              'Copyright © 2022-present <a href="https://www.ivan-hanloth.cn">IvanHanloth</a>',
          },
            // 与另两种语言取齐：默认只收 h2，隐私声明这类只有 h3 的页面大纲会是空的。
            // 其余文案用 VitePress 的英文默认值，无须逐条覆盖。
            outline: {level: [2, 3]},
        },
      },

      'zh-tw': {
        label: '繁體中文',
        lang: 'zh-TW',
        link: '/zh-tw/',
        description: 'ZoneDeck — 生活工作無縫切換，專業的桌面工作區管理助手',
        themeConfig: {
          nav: [
            { text: '首頁', link: '/zh-tw/' },
            { text: '使用說明', link: '/zh-tw/guide/', activeMatch: '/zh-tw/guide/' },
            { text: '開發文件', link: '/zh-tw/dev/', activeMatch: '/zh-tw/dev/' },
            { text: '更新日誌', link: '/zh-tw/changelog/', activeMatch: '/zh-tw/changelog/' },
            versionNav('版本', '/zh-tw', '（目前）'),
            {
              text: '下載',
              items: [
                { text: 'Release 下載頁', link: `${REPO}/releases` },
                { text: '最新版本', link: `${REPO}/releases/latest` },
              ],
            },
          ],
          sidebar: {
              '/zh-tw/guide/': guideSidebarTw,
              '/zh-tw/privacy': guideSidebarTw,
            '/zh-tw/dev/': [
              {
                text: '概覽',
                items: [
                  { text: '開發文件導覽', link: '/zh-tw/dev/' },
                  { text: '本機執行', link: '/zh-tw/dev/getting-started' },
                ],
              },
              {
                text: '參與貢獻',
                items: [
                  { text: '貢獻指南', link: '/zh-tw/dev/contributing' },
                  { text: '專案管理策略', link: '/zh-tw/dev/project-management' },
                ],
              },
              {
                text: '深入專案',
                items: [
                  { text: '系統架構', link: '/zh-tw/dev/architecture' },
                  { text: '前端與設定介面', link: '/zh-tw/dev/frontend' },
                  { text: '測試策略', link: '/zh-tw/dev/testing' },
                  { text: '打包與發布', link: '/zh-tw/dev/release' },
                  { text: '文件站維護', link: '/zh-tw/dev/docs-site' },
                ],
              },
              {
                text: '參考',
                items: [
                  { text: '設定檔欄位', link: '/zh-tw/dev/config-reference' },
                  { text: 'IPC 協定', link: '/zh-tw/dev/ipc-protocol' },
                ],
              },
            ],
            '/zh-tw/changelog/': [
              { text: '版本', items: changelogSidebar(releases, '/zh-tw', '更早版本') },
            ],
          },
          editLink: {
            pattern: `${REPO}/edit/main/docs/:path`,
            text: '在 GitHub 上編輯此頁',
          },
          footer: {
              message: '基於 GPL-3.0 授權條款發布 · <a href="/zh-tw/privacy">隱私權聲明</a>',
            copyright:
              'Copyright © 2022-present <a href="https://www.ivan-hanloth.cn">IvanHanloth</a>',
          },
          docFooter: { prev: '上一頁', next: '下一頁' },
          outline: { label: '本頁導覽', level: [2, 3] },
          lastUpdated: { text: '最後更新於' },
          returnToTopLabel: '回到頂端',
          sidebarMenuLabel: '選單',
          darkModeSwitchLabel: '佈景主題',
          lightModeSwitchTitle: '切換至淺色模式',
          darkModeSwitchTitle: '切換至深色模式',
          langMenuLabel: '切換語言',
        },
      },
    },
  }
})
