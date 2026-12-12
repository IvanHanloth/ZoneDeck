<script setup lang="ts">
// 首屏：把 logo 的三张牌做成会翻的牌堆，每张牌是一个工作区。
import { computed, ref } from 'vue'
import { withBase } from 'vitepress'
import { useHomeCopy } from './copy'
import { useAutoplay } from './useAutoplay'

const { copy, prefix } = useHomeCopy()
const root = ref<HTMLElement | null>(null)
const tick = useAutoplay(root)

// 点过工作区按钮后以用户的选择为准，不再自动翻牌。
const picked = ref<number | null>(null)
const active = computed(() => picked.value ?? tick.value % 3)

const cards = computed(() => {
  const w = copy.value.wins
  return [
    [
      { title: w.report, l: '6%', t: '9%', w: '46%', h: '50%' },
      { title: w.budget, l: '44%', t: '26%', w: '48%', h: '52%' },
      { title: w.mail, l: '18%', t: '48%', w: '42%', h: '44%' },
    ],
    [
      { title: w.game, l: '7%', t: '10%', w: '66%', h: '70%' },
      { title: w.voice, l: '58%', t: '46%', w: '35%', h: '44%' },
    ],
    [
      { title: w.meeting, l: '6%', t: '12%', w: '52%', h: '62%' },
      { title: w.slides, l: '42%', t: '34%', w: '50%', h: '56%' },
    ],
  ]
})

// 槽位 0 是最前面那张，1、2 依次退后。
const slot = (i: number) => (i - active.value + 3) % 3
</script>

<template>
  <section id="top" ref="root" class="zd-screen zd-hero">
    <div class="zd-wrap">
      <h1 class="zd-h1">{{ copy.hero.title }}</h1>
      <p class="zd-hero-sub">{{ copy.hero.sub }}</p>
      <div class="zd-actions">
        <a class="zd-btn is-primary" href="#download">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M3 5.5l7.5-1v7H3zM11.5 4.3L21 3v8.5h-9.5zM3 12.5h7.5v7L3 18.5zM11.5 12.5H21V21l-9.5-1.3z" /></svg>
          {{ copy.hero.download }}
        </a>
        <a class="zd-btn is-quiet" :href="withBase(`${prefix}/guide/getting-started`)">{{ copy.hero.start }}</a>
      </div>

      <div class="zd-stage" aria-hidden="true">
        <div class="zd-stage-tilt">
          <div v-for="(wins, i) in cards" :key="i" class="zd-deck-card" :class="`is-slot${slot(i)}`">
            <div
              v-for="win in wins"
              :key="win.title"
              class="zd-win"
              :style="{ left: win.l, top: win.t, width: win.w, height: win.h }"
            >
              {{ win.title }}<i /><i /><i />
            </div>
          </div>
        </div>
      </div>

      <div class="zd-pills" role="group" :aria-label="copy.hero.switchLabel">
        <button
          v-for="(name, i) in copy.workspaces"
          :key="name"
          type="button"
          class="zd-pill"
          :aria-pressed="slot(i) === 0"
          @click="picked = i"
        >
          {{ name }}<kbd>Alt {{ i + 1 }}</kbd>
        </button>
      </div>
    </div>
  </section>
</template>
