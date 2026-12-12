<script setup lang="ts">
// 首页骨架：八屏内容 + 桌面端的楼层条与整屏吸附。
// 各屏是独立组件；文案在 copy.ts，样式在 home.css。
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useHomeCopy } from './copy'
import HomeNav from './HomeNav.vue'
import DeckHero from './DeckHero.vue'
import HideSection from './HideSection.vue'
import TriggerSection from './TriggerSection.vue'
import GroupSection from './GroupSection.vue'
import FreezeSection from './FreezeSection.vue'
import CustomSection from './CustomSection.vue'
import FeatureSection from './FeatureSection.vue'
import DownloadSection from './DownloadSection.vue'
import './home.css'

const { copy } = useHomeCopy()

// 与各屏根元素的 id 一一对应，顺序即楼层顺序。
const floors = ['top', 'hide', 'triggers', 'groups', 'freeze', 'custom', 'features', 'download']
const current = ref(0)
// 导航栏下方此刻压着的是不是深色的那一屏（一键收起）。
const navDark = ref(false)

function updateNavTone() {
  const rect = document.getElementById('hide')?.getBoundingClientRect()
  // 32 是导航栏高度的一半：以导航栏中线落在哪一屏为准。
  navDark.value = !!rect && rect.top <= 32 && rect.bottom > 32
}
let observer: IntersectionObserver | undefined

onMounted(() => {
  // 吸附只在首页生效：类挂在 <html> 上，离开首页时摘掉。
  document.documentElement.classList.add('zd-snap')
  window.addEventListener('scroll', updateNavTone, { passive: true })
  updateNavTone()
  observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) current.value = floors.indexOf(entry.target.id)
      }
    },
    // 只把视口正中的一条窄带算作「当前屏」。
    { rootMargin: '-45% 0px -45% 0px' },
  )
  for (const id of floors) {
    const el = document.getElementById(id)
    if (el) observer.observe(el)
  }
})

onBeforeUnmount(() => {
  document.documentElement.classList.remove('zd-snap')
  window.removeEventListener('scroll', updateNavTone)
  observer?.disconnect()
})
</script>

<template>
  <div class="zd-home">
    <HomeNav :dark="navDark" />
    <nav class="zd-rail" :aria-label="copy.rail.label">
      <a
        v-for="(id, i) in floors"
        :key="id"
        :href="`#${id}`"
        :class="{ 'is-on': i === current }"
        :aria-label="copy.rail.names[i]"
        :title="copy.rail.names[i]"
        :aria-current="i === current ? 'true' : undefined"
      ><span /></a>
    </nav>

    <DeckHero />
    <HideSection />
    <TriggerSection />
    <GroupSection />
    <FreezeSection />
    <CustomSection />
    <FeatureSection />
    <DownloadSection />
  </div>
</template>
