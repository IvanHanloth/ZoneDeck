<script setup lang="ts">
// 四种触发方式，各配一个纯 CSS 的循环小动画（关键帧在 home.css）。
import { useHomeCopy } from './copy'

const { copy } = useHomeCopy()
</script>

<template>
  <section id="triggers" class="zd-screen">
    <div class="zd-wrap">
      <h2 class="zd-h2">{{ copy.triggers.title }}</h2>
      <div class="zd-tiles">
        <div class="zd-tile">
          <div class="zd-tile-art" aria-hidden="true">
            <span class="zd-cap">Ctrl</span><span class="zd-cap">Q</span>
          </div>
          <h3>{{ copy.triggers.items[0].name }}</h3>
          <p>{{ copy.triggers.items[0].text }}</p>
        </div>

        <div class="zd-tile">
          <div class="zd-tile-art" aria-hidden="true">
            <svg width="78" height="118" viewBox="0 0 78 118" fill="none">
              <rect x="3" y="3" width="72" height="112" rx="36" fill="var(--zd-card)" stroke="currentColor" stroke-width="3" />
              <path d="M39 3v44M3 47h72" stroke="currentColor" stroke-width="3" />
              <rect class="zd-wheel" x="32" y="16" width="14" height="24" rx="7" fill="#10B981" />
            </svg>
          </div>
          <h3>{{ copy.triggers.items[1].name }}</h3>
          <p>{{ copy.triggers.items[1].text }}</p>
        </div>

        <div class="zd-tile">
          <div class="zd-tile-art" aria-hidden="true">
            <div class="zd-corner" />
          </div>
          <h3>{{ copy.triggers.items[2].name }}</h3>
          <p>{{ copy.triggers.items[2].text }}</p>
        </div>

        <div class="zd-tile">
          <div class="zd-tile-art" aria-hidden="true">
            <svg width="112" height="112" viewBox="0 0 112 112" fill="none">
              <circle cx="56" cy="56" r="42" stroke="var(--zd-line)" stroke-width="8" />
              <circle
                class="zd-ring"
                cx="56"
                cy="56"
                r="42"
                stroke="#10B981"
                stroke-width="8"
                stroke-linecap="round"
                stroke-dasharray="264"
                transform="rotate(-90 56 56)"
              />
              <path d="M56 34v22l13 9" stroke="currentColor" stroke-width="4" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
          </div>
          <h3>{{ copy.triggers.items[3].name }}</h3>
          <p>{{ copy.triggers.items[3].text }}</p>
        </div>
      </div>
    </div>
  </section>
</template>
