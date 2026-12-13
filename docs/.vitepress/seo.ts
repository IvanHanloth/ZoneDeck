// 每页的 canonical、hreflang、社交卡片与首页结构化数据，由 config.mts 的 transformHead 调用。
import type { HeadConfig, TransformContext } from 'vitepress'

export const SITE = 'https://zonedeck.ivan-hanloth.cn'
const REPO = 'https://github.com/IvanHanloth/ZoneDeck'

const LOCALES = [
  { dir: '', lang: 'zh-CN', og: 'zh_CN' },
  { dir: 'en/', lang: 'en', og: 'en_US' },
  { dir: 'zh-tw/', lang: 'zh-TW', og: 'zh_TW' },
]

/** 页面源文件路径（如 `en/guide/index.md`）对应的公开地址。 */
function urlOf(page: string): string {
  return `${SITE}/${page.replace(/(^|\/)index\.md$/, '$1').replace(/\.md$/, '')}`
}

// 旧名写进 alternateName，搜索「Boss-Key」「老板键」时搜索引擎才知道说的是同一个程序。
function softwareJsonLd(description: string): HeadConfig {
  return [
    'script',
    { type: 'application/ld+json' },
    JSON.stringify({
      '@context': 'https://schema.org',
      '@type': 'SoftwareApplication',
      name: 'ZoneDeck',
      alternateName: ['Boss-Key', 'Boss Key', '老板键', '老闆鍵'],
      description,
      url: `${SITE}/`,
      image: `${SITE}/static/logo.png`,
      applicationCategory: 'UtilitiesApplication',
      operatingSystem: 'Windows 10, Windows 11',
      downloadUrl: `${REPO}/releases/latest`,
      license: `${REPO}/blob/main/LICENSE`,
      sameAs: [REPO],
      offers: { '@type': 'Offer', price: '0', priceCurrency: 'CNY' },
      author: { '@type': 'Person', name: 'IvanHanloth', url: 'https://www.ivan-hanloth.cn' },
    }),
  ]
}

export function seoHead({ page, pageData, title, description, siteConfig }: TransformContext): HeadConfig[] {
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

  if (bare === 'index.md' || bare === 'boss-key.md') head.push(softwareJsonLd(description))
  return head
}
