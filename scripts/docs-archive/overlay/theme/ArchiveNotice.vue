<script setup lang="ts">
import { computed } from 'vue'
import { useData } from 'vitepress'
import { tag } from '../archive.json'

const SITE = 'https://zonedeck.ivan-hanloth.cn'
// 旧文档里写着「不能隐藏其他程序的托盘图标」，AI 搜索会照着引用，在提示里一并更正。
const TEXT: Record<string, { body: string; link: string; href: string }> = {
  'zh-CN': { body: `这是 ${tag} 的旧版文档，不再更新。从 4.0 起，ZoneDeck 已经可以隐藏其他程序的托盘图标。`, link: '查看最新文档', href: '/guide/' },
  en: { body: `These docs cover the older ${tag} and are no longer updated. Since 4.0, ZoneDeck can also hide other programs' tray icons.`, link: 'Read the latest docs', href: '/en/guide/' },
  'zh-TW': { body: `這是 ${tag} 的舊版文件，不再更新。從 4.0 起，ZoneDeck 已經可以隱藏其他程式的通知區域圖示。`, link: '查看最新文件', href: '/zh-tw/guide/' },
}

const { lang } = useData()
const t = computed(() => TEXT[lang.value] ?? TEXT['zh-CN'])
</script>

<template>
  <p class="archive-notice">
    {{ t.body }}
    <a :href="SITE + t.href" target="_self">{{ t.link }}</a>
  </p>
</template>

<style scoped>
.archive-notice {
  margin: 0 0 24px;
  padding: 12px 16px;
  border-radius: 8px;
  background: var(--vp-c-warning-soft);
  color: var(--vp-c-text-1);
  font-size: 14px;
  line-height: 1.6;
}
.archive-notice a {
  font-weight: 600;
  color: var(--vp-c-brand-1);
  text-decoration: underline;
  text-underline-offset: 2px;
}
</style>
