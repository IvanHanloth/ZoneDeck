// 旧版归档的站点配置：沿用标签里的原配置（config.base.mts），只改与归档有关的部分。
import base from './config.base.mts'
import { version, tag } from './archive.json'

const SITE = 'https://zonedeck.ivan-hanloth.cn'

// 归档与主站是两次构建，跳回主站要整页加载：写完整地址，并用 target 让路由放行。
const external = (text: string, path: string) => ({ text, link: SITE + path, target: '_self' })

const LATEST: Record<string, { prefix: string; latest: string; changelog: string }> = {
  root: { prefix: '', latest: '最新版', changelog: '更新日志' },
  en: { prefix: '/en', latest: 'Latest', changelog: 'Changelog' },
  'zh-tw': { prefix: '/zh-tw', latest: '最新版', changelog: '更新日誌' },
}

export default async (env: any) => {
  const config: any = typeof base === 'function' ? await (base as any)(env) : base

  for (const [key, { prefix, latest, changelog }] of Object.entries(LATEST)) {
    const theme = config.locales[key].themeConfig
    theme.nav = [
      ...theme.nav.map((item: any) =>
        item.link?.endsWith('/changelog/') ? external(changelog, `${prefix}/changelog/`) : item,
      ),
      {
        text: tag,
        items: [
          external(latest, `${prefix}/guide/`),
          { text: tag, link: `${prefix}/guide/` },
          external('Boss-Key v2', '/v2/'),
        ],
      },
    ]
    delete theme.sidebar[`${prefix}/changelog/`]
    delete theme.editLink
  }

  return {
    ...config,
    base: `/${version}/`,
    // 归档文件不在 git 里，取不到提交时间。
    lastUpdated: false,
    sitemap: undefined,
    titleTemplate: `:title | ZoneDeck ${version}`,
    head: [
      ...config.head.map(([el, attrs]: any) => [
        el,
        attrs.href?.startsWith('/') ? { ...attrs, href: `/${version}${attrs.href}` } : attrs,
      ]),
      // 旧版与新版大量同题，不让它在搜索结果里盖过新版。
      ['meta', { name: 'robots', content: 'noindex, follow' }],
    ],
  }
}
