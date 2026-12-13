<script setup lang="ts">
// 最后一屏：下载入口，下面是四条事实与版权行（首页不显示 VitePress 自带页脚）。
import { withBase } from 'vitepress'
import { useHomeCopy } from './copy'

const { copy, prefix } = useHomeCopy()

const REPO = 'https://github.com/IvanHanloth/ZoneDeck'

// 与 copy.footer.facts 逐项对应的图标。
const icons = [
  'M20 4C10 4 4 9 4 17c0 1 .2 2 .5 3C13 20 20 15 20 4zM4 20c3-6 7-9 11-11',
  'M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6l8-3zM8.5 12l2.5 2.5 4.5-5',
  'M7.5 10h9A2.5 2.5 0 0119 12.5v5a2.5 2.5 0 01-2.5 2.5h-9A2.5 2.5 0 015 17.5v-5A2.5 2.5 0 017.5 10zM8 10V7a4 4 0 018 0v3',
  'M9 7l-5 5 5 5M15 7l5 5-5 5',
]
</script>

<template>
  <section id="download" class="zd-screen zd-download">
    <div class="zd-wrap">
      <div class="zd-download-card">
        <img :src="withBase('/static/logo.svg')" alt="ZoneDeck" width="104" height="104">
        <h2 class="zd-h2">{{ copy.download.title }}</h2>
        <div class="zd-actions">
          <a class="zd-btn is-primary" :href="`${REPO}/releases/latest`" target="_blank" rel="noreferrer">{{ copy.download.installer }}</a>
          <a class="zd-btn is-card" :href="`${REPO}/releases/latest`" target="_blank" rel="noreferrer">{{ copy.download.portable }}</a>
        </div>
        <p class="zd-download-note">{{ copy.download.note }}</p>
      </div>

      <footer class="zd-footer">
        <div class="zd-facts">
          <div v-for="(fact, i) in copy.footer.facts" :key="fact.name" class="zd-fact">
            <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path :d="icons[i]" /></svg>
            <div>
              <h3>{{ fact.name }}</h3>
              <p>{{ fact.text }}</p>
            </div>
          </div>
        </div>
        <div class="zd-legal">
          <span>Copyright © 2022-present IvanHanloth</span>
          <nav>
            <a :href="withBase(`${prefix}/boss-key`)">{{ copy.footer.formerly }}</a>
            <a :href="withBase(`${prefix}/privacy`)">{{ copy.footer.privacy }}</a>
            <a :href="withBase(`${prefix}/dev/`)">{{ copy.footer.dev }}</a>
            <a :href="REPO" target="_blank" rel="noreferrer">GitHub</a>
          </nav>
        </div>
      </footer>
    </div>
  </section>
</template>
