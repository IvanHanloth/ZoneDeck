<script setup lang="ts">
// 进程冻结：同一个进程在「正常运行 / 效率模式 / 冻结」下的 CPU 柱状图。
// 柱子只是示意，不代表实测数据。
import { computed, ref } from 'vue'
import { useHomeCopy } from './copy'
import { useAutoplay } from './useAutoplay'

const { copy } = useHomeCopy()
const root = ref<HTMLElement | null>(null)
const tick = useAutoplay(root)

const picked = ref<number | null>(null)
const mode = computed(() => picked.value ?? tick.value % 3)

const bars = [62, 88, 45, 96, 70, 54, 82, 100, 66, 90, 48, 76, 94, 58, 84, 72].map((height, i) => ({
  height: `${height}%`,
  // 负的延迟让每根柱子从动画的不同位置起步，看起来各跳各的。
  animationDelay: `-${((i * 0.37) % 1).toFixed(2)}s`,
}))
</script>

<template>
  <section id="freeze" ref="root" class="zd-screen zd-freeze">
    <div class="zd-wrap zd-split">
      <div class="zd-copy">
        <h2 class="zd-h2">{{ copy.freeze.title[0] }}<br>{{ copy.freeze.title[1] }}</h2>
        <p class="zd-lead">{{ copy.freeze.text }}</p>
        <div class="zd-seg is-on-panel" role="group" :aria-label="copy.freeze.label">
          <button
            v-for="(name, i) in copy.freeze.modes"
            :key="name"
            type="button"
            :aria-pressed="mode === i"
            @click="picked = i"
          >{{ name }}</button>
        </div>
      </div>
      <div class="zd-demo">
        <div class="zd-desk" aria-hidden="true">
          <div class="zd-proc">
            <div class="zd-proc-head">
              <span>{{ copy.wins.game }}.exe</span><span>{{ copy.freeze.status[mode] }}</span>
            </div>
            <div class="zd-proc-sub">{{ copy.freeze.cpu }}</div>
            <div class="zd-bars" :class="`is-mode${mode}`">
              <span v-for="(bar, i) in bars" :key="i" :style="bar" />
            </div>
            <div class="zd-frost" :class="{ 'is-on': mode === 2 }">
              <svg width="84" height="84" viewBox="0 0 24 24" fill="none" stroke="#047857" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
                <path d="M12 2v20M3.3 7l17.4 10M20.7 7L3.3 17M9.5 3.5L12 6l2.5-2.5M9.5 20.5L12 18l2.5 2.5M3.2 10.4l3.4-.9-.9-3.4M20.8 13.6l-3.4.9.9 3.4M20.8 10.4l-3.4-.9.9-3.4M3.2 13.6l3.4.9-.9 3.4" />
              </svg>
            </div>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>
