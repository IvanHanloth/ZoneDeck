// 给 AI 搜索与大模型读的内容，构建结束时从文档源文件生成，仓库里不留副本：
//   /llms.txt        站点索引（https://llmstxt.org），英文、繁中在各自目录下另有一份
//   /llms-full.txt   使用文档全文
//   /<页面>.md       单页的 Markdown 原文
import fs from 'node:fs'
import path from 'node:path'
import type { DefaultTheme, SiteConfig } from 'vitepress'

export const SITE = 'https://zonedeck.ivan-hanloth.cn'

const REPO = 'https://github.com/IvanHanloth/ZoneDeck'

const TEXT = {
  root: {
    dir: '',
    language: '简体中文',
    guide: '使用文档',
    full: '使用文档全文',
    project: '项目',
    source: '源代码',
    download: '下载',
    other: '其他语言',
  },
  en: {
    dir: 'en/',
    language: 'English',
    guide: 'Guide',
    full: 'Full user guide',
    project: 'Project',
    source: 'Source code',
    download: 'Downloads',
    other: 'Other languages',
  },
  'zh-tw': {
    dir: 'zh-tw/',
    language: '繁體中文',
    guide: '使用說明',
    full: '使用說明全文',
    project: '專案',
    source: '原始碼',
    download: '下載',
    other: '其他語言',
  },
}

interface Page {
  title: string
  description: string
  /** 正文，已去掉 frontmatter。 */
  body: string
}

/** 页面源文件路径（如 `en/guide/index.md`）对应的公开地址。 */
export function urlOf(page: string): string {
  return `${SITE}/${page.replace(/(^|\/)index\.md$/, '$1').replace(/\.md$/, '')}`
}

/** 该页是否有 Markdown 副本。首页由组件画出，更新日志由 Release 动态生成，都没有可用的原文。 */
export function hasMarkdown(page: string): boolean {
  return /^((en|zh-tw)\/)?((guide|dev|v2)\/.+|boss-key|privacy|changelog\/legacy)\.md$/.test(page)
}

function readPage(srcDir: string, page: string): Page {
  const text = fs.readFileSync(path.join(srcDir, page), 'utf8').replace(/\r\n/g, '\n')
  const [, front = '', body = text] = text.match(/^---\n([\s\S]*?)\n---\n([\s\S]*)$/) ?? []
  const field = (name: string) =>
    front.match(new RegExp(`^${name}:\\s*(.+)$`, 'm'))?.[1].trim().replace(/^(['"])(.*)\1$/, '$2') ?? ''
  return {
    title: field('title') || (body.match(/^# (.+)$/m)?.[1] ?? page),
    description: field('description'),
    body: body.trim(),
  }
}

/** 去掉只在网页上有意义的写法（Vue 组件、提示框标记），站内链接补成完整地址。 */
function portable(body: string, page: string): string {
  return body
    .split(/(```[\s\S]*?```|`[^`\n]*`)/)
    .map((part, i) =>
      // 奇数项是代码，原样保留。
      i % 2
        ? part
        : part
            .replace(/^::: *\w+ +(.+)$/gm, '**$1**\n')
            .replace(/^:::.*\n?/gm, '')
            .replace(/<[A-Z]\w*\b[^>]*\/>[ \t]*/g, '')
            .replace(/\]\(\//g, `](${SITE}/`)
            .replace(/\]\(#/g, `](${urlOf(page)}#`),
    )
    .join('')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
}

/** 常见问题页的问答，供 FAQPage 结构化数据使用；每个三级标题是一问。 */
export function faqItems(srcDir: string, page: string): { question: string; answer: string }[] {
  return readPage(srcDir, page)
    .body.split(/^(?=#{2,3} )/m)
    .filter((block) => block.startsWith('### '))
    .map((block) => {
      const [heading, ...rest] = block.split('\n')
      return {
        question: heading.slice(4).trim(),
        answer: portable(rest.join('\n'), page)
          .replace(/^```.*\n?/gm, '')
          .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
          .replace(/\*\*|`/g, '')
          .trim(),
      }
    })
}

/** 侧边栏里的页面，按显示顺序排列。 */
function sidebarPages(theme: DefaultTheme.Config, section: string): string[] {
  const sidebar = (theme.sidebar as DefaultTheme.SidebarMulti)[section] as DefaultTheme.SidebarItem[]
  return sidebar
    .flatMap((group) => group.items ?? [group])
    .map(({ link = '' }) => `${link.slice(1)}${link.endsWith('/') ? 'index' : ''}.md`)
}

export function writeGeoFiles({ srcDir, outDir, pages, site }: SiteConfig): void {
  const write = (file: string, content: string) => {
    const target = path.join(outDir, file)
    fs.mkdirSync(path.dirname(target), { recursive: true })
    fs.writeFileSync(target, `${content}\n`)
  }

  for (const page of pages.filter(hasMarkdown)) {
    const { title, description, body } = readPage(srcDir, page)
    const front = [
      `title: ${JSON.stringify(title)}`,
      ...(description ? [`description: ${JSON.stringify(description)}`] : []),
      `url: ${urlOf(page)}`,
    ]
    write(page, `---\n${front.join('\n')}\n---\n\n${portable(body, page)}`)
  }

  for (const [key, text] of Object.entries(TEXT)) {
    const { dir } = text
    const theme = site.locales[key].themeConfig as DefaultTheme.Config
    const guide = [...sidebarPages(theme, `/${dir}guide/`), `${dir}boss-key.md`]
    const dev = sidebarPages(theme, `/${dir}dev/`)
    const link = (page: string) => {
      const { title, description } = readPage(srcDir, page)
      return `- [${title}](${SITE}/${page})${description ? `: ${description}` : ''}`
    }
    const home = readPage(srcDir, `${dir}index.md`)
    const intro = readPage(srcDir, `${dir}guide/index.md`)
    // 简介页第一个二级标题是功能清单，直接拿来当摘要，不另写一份。
    const features = portable(intro.body.split(/^## .*$/m)[1], `${dir}guide/index.md`)
    const others = Object.values(TEXT).filter((other) => other.dir !== dir)

    write(
      `${dir}llms.txt`,
      [
        '# ZoneDeck',
        `> ${home.description}`,
        features,
        `## ${text.guide}`,
        [`- [${text.full}](${SITE}/${dir}llms-full.txt)`, ...guide.map(link)].join('\n'),
        `## ${text.project}`,
        `- [${text.source}](${REPO})\n- [${text.download}](${REPO}/releases/latest)`,
        `## ${text.other}`,
        others.map((other) => `- [${other.language}](${SITE}/${other.dir}llms.txt)`).join('\n'),
        // 「Optional」是 llms.txt 约定的标题，表示篇幅不够时可以略过，不翻译。
        '## Optional',
        dev.map(link).join('\n'),
      ].join('\n\n'),
    )
    write(
      `${dir}llms-full.txt`,
      [
        `# ZoneDeck\n\n> ${home.description}`,
        ...guide.map((page) => `<!-- ${urlOf(page)} -->\n\n${portable(readPage(srcDir, page).body, page)}`),
      ].join('\n\n---\n\n'),
    )
  }
}
