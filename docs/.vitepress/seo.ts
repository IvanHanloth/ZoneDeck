// 每页的 canonical、hreflang、社交卡片与结构化数据，由 config.mts 的 transformHead 调用。
import type { DefaultTheme, HeadConfig, TransformContext } from 'vitepress'
import { SITE, faqItems, hasMarkdown, urlOf } from './geo'
import { getReleases } from './utils/releases'

const REPO = 'https://github.com/IvanHanloth/ZoneDeck'

const LOCALES = [
  { key: 'root', dir: '', lang: 'zh-CN', og: 'zh_CN' },
  { key: 'en', dir: 'en/', lang: 'en', og: 'en_US' },
  { key: 'zh-tw', dir: 'zh-tw/', lang: 'zh-TW', og: 'zh_TW' },
]
type Locale = (typeof LOCALES)[number]

const APP_ID = `${SITE}/#app`
const SITE_ID = `${SITE}/#website`
const AUTHOR = { '@type': 'Person', name: 'IvanHanloth', url: 'https://www.ivan-hanloth.cn' }

const FEATURES: Record<string, string[]> = {
  'zh-CN': [
    '一键隐藏任意数量的窗口或整个程序，再按一次恢复',
    '隐藏其他程序创建的托盘图标，恢复窗口时一并还原',
    '隐藏时静音、暂停播放',
    '工作区：按场景切换多组窗口',
    '窗口组：独立显示或隐藏的一组窗口',
    '键盘热键、鼠标按键、屏幕四角、空闲自动隐藏',
    '隐藏期间冻结进程或降低功耗',
    '工作区与窗口组的访问密码',
  ],
  en: [
    'Hide any number of windows or whole programs with one hotkey, and restore them with another press',
    'Hide the tray icons created by other programs, and bring them back with their windows',
    'Mute and pause playback when hiding',
    'Workspaces: switch between sets of windows',
    'Window groups: sets of windows shown or hidden on their own',
    'Keyboard hotkeys, mouse buttons, screen corners and idle auto-hide',
    'Freeze hidden processes or lower their power use',
    'Access passwords for workspaces and window groups',
  ],
  'zh-TW': [
    '一鍵隱藏任意數量的視窗或整個程式，再按一次復原',
    '隱藏其他程式建立的通知區域圖示，復原視窗時一併還原',
    '隱藏時靜音、暫停播放',
    '工作區：依情境切換多組視窗',
    '視窗組：獨立顯示或隱藏的一組視窗',
    '鍵盤快速鍵、滑鼠按鍵、螢幕四角、閒置自動隱藏',
    '隱藏期間凍結處理程序或降低功耗',
    '工作區與視窗組的存取密碼',
  ],
}

// 旧名写进 alternateName，搜索「Boss-Key」「老板键」时搜索引擎才知道说的是同一个程序。
async function softwareNode(description: string, { lang, dir }: Locale) {
  // 带连字符的是预发布版本。
  const latest = (await getReleases()).find((r) => !r.tag_name.includes('-'))
  return {
    '@type': 'SoftwareApplication',
    '@id': APP_ID,
    name: 'ZoneDeck',
    alternateName: ['Boss-Key', 'Boss Key', '老板键', '老闆鍵'],
    description,
    featureList: FEATURES[lang],
    url: `${SITE}/`,
    image: `${SITE}/static/logo.png`,
    screenshot: `${SITE}/static/v4/${dir}workspaces.png`,
    applicationCategory: 'UtilitiesApplication',
    operatingSystem: 'Windows 10, Windows 11',
    inLanguage: LOCALES.map((l) => l.lang),
    ...(latest && {
      softwareVersion: latest.tag_name.replace(/^v/, ''),
      dateModified: latest.published_at,
      releaseNotes: `${SITE}/${dir}changelog/${latest.tag_name}`,
    }),
    downloadUrl: `${REPO}/releases/latest`,
    softwareHelp: `${SITE}/${dir}guide/`,
    license: `${REPO}/blob/main/LICENSE`,
    sameAs: [REPO],
    isAccessibleForFree: true,
    offers: { '@type': 'Offer', price: '0', priceCurrency: 'CNY' },
    author: AUTHOR,
  }
}

function websiteNode() {
  return {
    '@type': 'WebSite',
    '@id': SITE_ID,
    name: 'ZoneDeck',
    url: `${SITE}/`,
    inLanguage: LOCALES.map((l) => l.lang),
    about: { '@id': APP_ID },
    publisher: AUTHOR,
  }
}

function articleNode({ pageData, description }: TransformContext, url: string, { lang }: Locale, faq: boolean) {
  return {
    '@type': faq ? 'FAQPage' : 'TechArticle',
    '@id': `${url}#article`,
    ...(faq ? { name: pageData.title } : { headline: pageData.title }),
    description,
    url,
    inLanguage: lang,
    ...(pageData.lastUpdated && { dateModified: new Date(pageData.lastUpdated).toISOString() }),
    isPartOf: { '@id': SITE_ID },
    about: { '@type': 'SoftwareApplication', '@id': APP_ID, name: 'ZoneDeck', url: `${SITE}/` },
    author: AUTHOR,
  }
}

/** 首页 › 栏目 › 本页；栏目名取自导航栏。 */
function breadcrumbNode({ page, pageData, siteConfig }: TransformContext, { key, dir }: Locale) {
  const nav = (siteConfig.site.locales[key].themeConfig as DefaultTheme.Config).nav as DefaultTheme.NavItemWithLink[]
  const section = `/${dir}${page.slice(dir.length).split('/')[0]}/`
  const crumbs = [
    { name: 'ZoneDeck', item: `${SITE}/${dir}` },
    ...nav.filter((n) => n.link === section).map((n) => ({ name: n.text, item: SITE + section })),
  ]
  const url = urlOf(page)
  if (crumbs.at(-1)!.item !== url) crumbs.push({ name: pageData.title, item: url })
  return {
    '@type': 'BreadcrumbList',
    itemListElement: crumbs.map((crumb, i) => ({ '@type': 'ListItem', position: i + 1, ...crumb })),
  }
}

async function jsonLd(ctx: TransformContext, locale: Locale, bare: string): Promise<HeadConfig[]> {
  const { page, siteConfig } = ctx
  const graph: object[] = []
  if (bare === 'index.md') graph.push(websiteNode())
  if (bare === 'index.md' || bare === 'boss-key.md') graph.push(await softwareNode(ctx.description, locale))
  if (/^(guide|dev)\//.test(bare)) {
    const faq = bare === 'guide/faq.md'
    graph.push({
      ...articleNode(ctx, urlOf(page), locale, faq),
      ...(faq && {
        mainEntity: faqItems(siteConfig.srcDir, page).map(({ question, answer }) => ({
          '@type': 'Question',
          name: question,
          acceptedAnswer: { '@type': 'Answer', text: answer },
        })),
      }),
    })
    graph.push(breadcrumbNode(ctx, locale))
  }
  if (!graph.length) return []
  // 转义 <，正文里出现 </script> 也不会提前结束标签。
  const json = JSON.stringify({ '@context': 'https://schema.org', '@graph': graph }).replace(/</g, '\\u003c')
  return [['script', { type: 'application/ld+json' }, json]]
}

export async function seoHead(ctx: TransformContext): Promise<HeadConfig[]> {
  const { page, pageData, title, description, siteConfig } = ctx
  if (page === '404.md') return [['meta', { name: 'robots', content: 'noindex' }]]

  // 只为保住旧网址而留的跳转页：把权重指给新页面，其余都不写。
  const { canonical } = pageData.frontmatter
  if (canonical) return [['link', { rel: 'canonical', href: SITE + canonical }]]

  const locale = LOCALES.find((l) => l.dir && page.startsWith(l.dir)) ?? LOCALES[0]
  const bare = page.slice(locale.dir.length)
  const url = urlOf(page)

  const head: HeadConfig[] = [
    ['link', { rel: 'canonical', href: url }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:site_name', content: 'ZoneDeck' }],
    ['meta', { property: 'og:title', content: title }],
    ['meta', { property: 'og:description', content: description }],
    ['meta', { property: 'og:url', content: url }],
    ['meta', { property: 'og:locale', content: locale.og }],
    ['meta', { property: 'og:image', content: `${SITE}/static/logo.png` }],
    ['meta', { name: 'twitter:card', content: 'summary' }],
  ]

  // 三语互指；只有一种语言的页面（如 v2 归档）不写。
  const versions = LOCALES.filter((l) => siteConfig.pages.includes(l.dir + bare))
  if (versions.length > 1) {
    for (const l of versions) {
      head.push(['link', { rel: 'alternate', hreflang: l.lang, href: urlOf(l.dir + bare) }])
    }
    head.push(['link', { rel: 'alternate', hreflang: 'x-default', href: urlOf(bare) }])
  }

  if (hasMarkdown(page)) {
    head.push(['link', { rel: 'alternate', type: 'text/markdown', href: `${SITE}/${page}` }])
  }
  return [...head, ...(await jsonLd(ctx, locale, bare))]
}
