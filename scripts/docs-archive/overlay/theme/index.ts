// 旧版归档的主题：在标签里的原主题上加一条「这是旧版文档」的提示。
import { h } from 'vue'
import type { Theme } from 'vitepress'
import Base from './base'
import ArchiveNotice from './ArchiveNotice.vue'

export default {
  ...Base,
  Layout: () => h((Base.extends ?? Base).Layout!, null, { 'doc-before': () => h(ArchiveNotice) }),
} satisfies Theme
