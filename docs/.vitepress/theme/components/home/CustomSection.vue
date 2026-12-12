<script setup lang="ts">
// 单独设置：与应用里的逻辑一致（见 docs/guide/workspaces.md「全局配置与单独设置」）。
// - 工作区的每一项默认跟随全局配置，全局改了它也跟着变。
// - 在工作区里动过一次，这一项就成为「单独设置」：哪怕改回了和全局一样的值，
//   它也不再跟随全局。
// - 只有点「改回全局」才重新跟随。
import { ref } from 'vue'
import { useHomeCopy } from './copy'

const { copy } = useHomeCopy()

// 每行一项开关，行序对应 copy.custom.rows。
const globals = ref([true, true, false, true, false, true])

// 三个工作区各自的单独设置；null 表示没有单独设置，跟随全局。列序对应 copy.custom.cols 的后三项。
const own = ref<(boolean | null)[][]>([
  [null, null, null],
  [null, null, false],
  [null, true, null],
  [null, false, null],
  [true, null, null],
  [null, null, null],
])

const value = (r: number, c: number) => own.value[r][c] ?? globals.value[r]
</script>

<template>
  <section id="custom" class="zd-screen">
    <div class="zd-wrap">
      <h2 class="zd-h2">{{ copy.custom.title }}</h2>
      <p class="zd-lead" style="max-width: 620px">{{ copy.custom.text }}</p>
      <div class="zd-matrix-scroll">
        <div class="zd-matrix">
          <div class="zd-matrix-row is-head">
            <span /><span v-for="col in copy.custom.cols" :key="col">{{ col }}</span>
          </div>
          <div v-for="(label, r) in copy.custom.rows" :key="label" class="zd-matrix-row">
            <span>{{ label }}</span>
            <span class="zd-cell">
              <button
                type="button"
                role="switch"
                :aria-checked="globals[r]"
                :aria-label="`${copy.custom.cols[0]}: ${label}`"
                @click="globals[r] = !globals[r]"
              ><span class="zd-switch" /></button>
              <span class="zd-reset" />
            </span>
            <span v-for="c in [0, 1, 2]" :key="c" class="zd-cell">
              <button
                type="button"
                role="switch"
                :aria-checked="value(r, c)"
                :aria-label="`${copy.custom.cols[c + 1]}: ${label}`"
                @click="own[r][c] = !value(r, c)"
              ><span class="zd-switch" /></button>
              <button
                type="button"
                class="zd-reset"
                :class="{ 'is-on': own[r][c] !== null }"
                :disabled="own[r][c] === null"
                :aria-label="`${copy.custom.reset}: ${copy.custom.cols[c + 1]}, ${label}`"
                :title="copy.custom.reset"
                @click="own[r][c] = null"
              >
                <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 12a9 9 0 109-9 9 9 0 00-6.4 2.6L3 8M3 3v5h5" /></svg>
              </button>
            </span>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>
