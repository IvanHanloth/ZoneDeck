<script setup lang="ts">
// 工作区与窗口组：工作区单选，换走一组换来一组；窗口组各自开关，不受切换影响。
import { computed, ref } from 'vue'
import { useHomeCopy } from './copy'

const { copy } = useHomeCopy()

const workspace = ref(0)
const groups = ref([true, true])

const wins = computed(() => {
  const w = copy.value.wins
  const tag = copy.value.groups.tag
  const work = workspace.value === 0
  return [
    { title: w.report, l: '5%', t: '8%', w: '40%', h: '46%', on: work, ink: false },
    { title: w.budget, l: '28%', t: '30%', w: '38%', h: '44%', on: work, ink: false },
    { title: w.game, l: '5%', t: '8%', w: '58%', h: '66%', on: !work, ink: false },
    { title: w.music + tag, l: '62%', t: '10%', w: '33%', h: '34%', on: groups.value[0], ink: true },
    { title: w.chat + tag, l: '56%', t: '54%', w: '39%', h: '38%', on: groups.value[1], ink: true },
  ]
})
</script>

<template>
  <section id="groups" class="zd-screen">
    <div class="zd-wrap zd-split is-reverse">
      <div class="zd-demo">
        <div class="zd-desk" aria-hidden="true">
          <div
            v-for="win in wins"
            :key="win.title"
            class="zd-win"
            :class="{ 'is-gone': !win.on, 'is-ink': win.ink }"
            :style="{ left: win.l, top: win.t, width: win.w, height: win.h }"
          >
            {{ win.title }}
          </div>
        </div>
      </div>
      <div class="zd-copy">
        <h2 class="zd-h2">{{ copy.groups.title[0] }}<br>{{ copy.groups.title[1] }}</h2>
        <p class="zd-lead">{{ copy.groups.text[0] }}<br>{{ copy.groups.text[1] }}</p>

        <p class="zd-label">{{ copy.groups.workspace }}</p>
        <div class="zd-seg" role="group" :aria-label="copy.groups.workspace">
          <button
            v-for="i in [0, 1]"
            :key="i"
            type="button"
            :aria-pressed="workspace === i"
            @click="workspace = i"
          >{{ copy.workspaces[i] }}</button>
        </div>

        <p class="zd-label">{{ copy.groups.group }}</p>
        <div class="zd-toggles">
          <button
            v-for="(name, i) in [copy.wins.music, copy.wins.chat]"
            :key="i"
            type="button"
            class="zd-toggle"
            role="switch"
            :aria-checked="groups[i]"
            @click="groups[i] = !groups[i]"
          >{{ name }}<span class="zd-switch" /></button>
        </div>
      </div>
    </div>
  </section>
</template>
