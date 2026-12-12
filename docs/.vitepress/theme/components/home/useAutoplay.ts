import { onBeforeUnmount, onMounted, ref, type Ref } from 'vue'

/**
 * 演示的自动播放节拍：元素进入视口后每 interval 毫秒加一，离开视口即停。
 * 系统开启「减少动态效果」时不启动，演示只响应点击。
 */
export function useAutoplay(el: Ref<HTMLElement | null>, interval = 2600) {
  const tick = ref(0)
  let timer: number | undefined
  let observer: IntersectionObserver | undefined

  const stop = () => {
    if (timer !== undefined) {
      window.clearInterval(timer)
      timer = undefined
    }
  }
  const start = () => {
    if (timer === undefined) timer = window.setInterval(() => tick.value++, interval)
  }

  onMounted(() => {
    if (!el.value || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return
    observer = new IntersectionObserver(([entry]) => (entry.isIntersecting ? start() : stop()), {
      threshold: 0.35,
    })
    observer.observe(el.value)
  })

  onBeforeUnmount(() => {
    stop()
    observer?.disconnect()
  })

  return tick
}
