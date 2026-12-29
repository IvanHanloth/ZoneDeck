<script setup lang="ts">
// 一键收起：按 Ctrl + Q，窗口与各程序的托盘图标消失，四项附带效果依次点亮。
import { computed, ref } from 'vue'
import { useHomeCopy } from './copy'
import { useAutoplay } from './useAutoplay'

const { copy } = useHomeCopy()
const root = ref<HTMLElement | null>(null)
const tick = useAutoplay(root)

const picked = ref<boolean | null>(null)
const hidden = computed(() => picked.value ?? tick.value % 2 === 1)

const wins = computed(() => {
  const w = copy.value.wins
  return [
    { title: w.video, l: '6%', t: '10%', w: '50%', h: '56%' },
    { title: w.chat, l: '48%', t: '28%', w: '44%', h: '50%' },
    { title: w.music, l: '20%', t: '46%', w: '40%', h: '38%' },
  ]
})

// 任务栏右侧的托盘图标，与上面三个窗口逐一对应；音量是系统图标，不会被隐藏。
const trayIcons = [
  'M4 6h16v12H4zM10 9.5v5l4-2.5z',
  'M4 5h16v11H11l-5 4v-4H4z',
  'M9 18V6l10-2v12M9 18a2.5 2.5 0 11-5 0 2.5 2.5 0 015 0zM19 16a2.5 2.5 0 11-5 0 2.5 2.5 0 015 0z',
]
const volumeIcon = 'M4 9v6h4l5 4V5L8 9H4zM17 9a4 4 0 010 6'
</script>

<template>
  <section id="hide" ref="root" class="zd-screen zd-hide">
    <div class="zd-wrap zd-split">
      <div class="zd-copy">
        <h2 class="zd-h2">{{ copy.hide.title[0] }}<br>{{ copy.hide.title[1] }}</h2>
        <p class="zd-lead">{{ copy.hide.text }}</p>
        <button
          type="button"
          class="zd-keys"
          :aria-pressed="hidden"
          :aria-label="copy.hide.keyLabel"
          @click="picked = !hidden"
        >
          <span>Ctrl</span><span>Q</span>
        </button>
      </div>
      <div class="zd-demo">
        <div class="zd-desk" aria-hidden="true">
          <div
            v-for="(win, i) in wins"
            :key="win.title"
            class="zd-win"
            :class="{ 'is-gone': hidden }"
            :style="{ left: win.l, top: win.t, width: win.w, height: win.h, transitionDelay: `${i * 60}ms` }"
          >
            {{ win.title }}<i /><i /><i />
          </div>
          <div class="zd-taskbar">
            <svg
              v-for="(icon, i) in trayIcons"
              :key="icon"
              :class="{ 'is-gone': hidden }"
              :style="{ transitionDelay: `${i * 60}ms` }"
              viewBox="0 0 24 24"
            ><path :d="icon" /></svg>
            <svg viewBox="0 0 24 24"><path :d="volumeIcon" /></svg>
          </div>
        </div>
        <div class="zd-effects" :class="{ 'is-on': hidden }">
          <span
            v-for="(label, i) in copy.hide.effects"
            :key="label"
            :style="{ transitionDelay: `${i * 120}ms` }"
          >{{ label }}</span>
        </div>
      </div>
    </div>
  </section>
</template>
