<script setup lang="ts">
// 首页专用导航栏（其余页面仍用 VitePress 自带的）。
// 保留语言切换与亮暗切换；搜索在文档页里用。
import { useData, useRouter, withBase } from 'vitepress'
import { useHomeCopy } from './copy'

const { copy, prefix } = useHomeCopy()
const { isDark, lang } = useData()
const router = useRouter()

// 导航栏是透明的，压在深色的一屏上时由 HomePage 传入 dark，文字换成浅色。
defineProps<{ dark: boolean }>()

const REPO = 'https://github.com/IvanHanloth/ZoneDeck'

const locales = [
  { code: 'zh-CN', label: '简体中文', href: '/' },
  { code: 'zh-TW', label: '繁體中文', href: '/zh-tw/' },
  { code: 'en', label: 'English', href: '/en/' },
]

function switchLocale(event: Event) {
  const code = (event.target as HTMLSelectElement).value
  const target = locales.find((locale) => locale.code === code)
  if (target && code !== lang.value) router.go(withBase(target.href))
}
</script>

<template>
  <header class="zd-nav" :class="{ 'is-dark': dark }">
    <div class="zd-nav-in">
      <a class="zd-brand" :href="withBase(`${prefix}/`)">
        <img :src="withBase('/static/logo.svg')" alt="" width="30" height="30">ZoneDeck
      </a>
      <nav class="zd-nav-links" :aria-label="copy.nav.label">
        <a :href="withBase(`${prefix}/guide/`)">{{ copy.nav.guide }}</a>
        <a :href="withBase(`${prefix}/changelog/`)">{{ copy.nav.changelog }}</a>
        <a :href="REPO" target="_blank" rel="noreferrer">GitHub</a>
      </nav>
      <div class="zd-nav-tools">
        <label class="zd-lang">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3a9 9 0 100 18 9 9 0 000-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18" /></svg>
          <select :value="lang" :aria-label="copy.nav.language" @change="switchLocale">
            <option v-for="locale in locales" :key="locale.code" :value="locale.code" :lang="locale.code">{{ locale.label }}</option>
          </select>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
        </label>
        <button type="button" class="zd-theme" :aria-label="copy.nav.theme" :aria-pressed="isDark" @click="isDark = !isDark">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path v-if="isDark" d="M20 14A8 8 0 1110 4a6.5 6.5 0 0010 10z" />
            <path v-else d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6L7 7M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4-1.4M12 8a4 4 0 100 8 4 4 0 000-8z" />
          </svg>
        </button>
        <a class="zd-nav-dl" href="#download">{{ copy.nav.download }}</a>
      </div>
    </div>
  </header>
</template>
