<script setup lang="ts">
// 功能轮播：横向滚动的功能卡，自动向前走；用户碰过之后不再自动滚。
import { ref, watch } from 'vue'
import { useHomeCopy } from './copy'
import { useAutoplay } from './useAutoplay'

const { copy } = useHomeCopy()
const root = ref<HTMLElement | null>(null)
const track = ref<HTMLElement | null>(null)
const tick = useAutoplay(root)

// 与 copy.features.items 逐项对应的图标（24 网格、描边）。
const icons = [
  'M12 3l9 5-9 5-9-5 9-5zM3 13l9 5 9-5M3 17l9 5 9-5',
  'M3 5h13v10H3zM8 15v4h13V9h-5',
  'M5 11h14v10H5zM8 11V7a4 4 0 018 0v4M12 15v2',
  'M3 3l18 18M10.6 6.2A9.8 9.8 0 0112 6c5 0 9 6 9 6a15 15 0 01-2.6 3.1M6.5 7.6C4.3 9.2 3 12 3 12s4 6 9 6c1.3 0 2.5-.3 3.6-.8',
  'M4 9v6h4l5 4V5L8 9H4zM17 9l4 6M21 9l-4 6',
  'M8 5v14M16 5v14',
  'M12 2v20M3.3 7l17.4 10M20.7 7L3.3 17',
  'M16 3v10M11.7 5.5l8.6 5M20.3 5.5l-8.6 5M5 19h3',
  'M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6l8-3zM8.5 12l2.5 2.5 4.5-5',
  'M3 6h18v12H3zM3 14h18M15 16h3',
  'M3 5h18v12H3zM8 21h8M9 11h6',
  'M3 12a9 9 0 109-9 9 9 0 00-6.4 2.6L3 8M3 3v5h5',
  'M12 3v9M6.3 7.3a8 8 0 1011.4 0',
  'M20 14A8 8 0 1110 4a6.5 6.5 0 0010 10z',
  'M12 3a9 9 0 100 18 9 9 0 000-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18',
]

let touched = false

function move(direction: 1 | -1) {
  const el = track.value
  if (!el) return
  // 一张卡 264 宽 + 20 间距。走到末尾后回到开头。
  const step = 284
  const atEnd = el.scrollLeft + el.clientWidth >= el.scrollWidth - 8
  const left = direction > 0 ? (atEnd ? 0 : el.scrollLeft + step) : Math.max(0, el.scrollLeft - step)
  el.scrollTo({ left, behavior: 'smooth' })
}

function step(direction: 1 | -1) {
  touched = true
  move(direction)
}

watch(tick, () => {
  if (!touched) move(1)
})
</script>

<template>
  <section id="features" ref="root" class="zd-screen zd-features">
    <div class="zd-wrap">
      <div class="zd-features-head">
        <h2 class="zd-h2">{{ copy.features.title }}</h2>
        <div class="zd-arrows">
          <button type="button" :aria-label="copy.features.prev" @click="step(-1)">
            <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M15 5l-7 7 7 7" /></svg>
          </button>
          <button type="button" :aria-label="copy.features.next" @click="step(1)">
            <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 5l7 7-7 7" /></svg>
          </button>
        </div>
      </div>
      <div ref="track" class="zd-track" @pointerdown="touched = true" @wheel.passive="touched = true">
        <div v-for="(item, i) in copy.features.items" :key="item[0]" class="zd-feat">
          <svg width="44" height="44" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path :d="icons[i]" /></svg>
          <h3>{{ item[0] }}</h3>
          <p>{{ item[1] }}</p>
        </div>
      </div>
    </div>
  </section>
</template>
