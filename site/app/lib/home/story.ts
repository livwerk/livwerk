import type { Clock, Story } from './clock'
import { HOME } from './teeth'

export function useStory() {
  const story = reactive<Story>({ scroll: 0, out: [], teeth: HOME, wide: false, over: '', rays: 16, halo: false, still: false })
  const clock = shallowRef<Clock>()
  const scene = computed(() => Math.round(story.scroll))
  const touched = reactive({ pull: false, teeth: false, rays: false })
  const timers = new Set<ReturnType<typeof setTimeout>>()
  let calm = false
  let widen: ReturnType<typeof setTimeout> | undefined

  const later = (secs: number, run: () => void) => {
    const id = setTimeout(() => { timers.delete(id); run() }, secs * 1000)
    timers.add(id)
    return id
  }

  function toggle(name: string) {
    touched.pull = true
    story.still = false
    story.out = story.out.includes(name) ? story.out.filter(n => n !== name) : [...story.out, name]
  }

  function setTeeth(n: number) {
    touched.teeth = true
    story.still = false
    story.teeth = n
  }

  function setRays(n: number) {
    touched.rays = true
    story.rays = n
  }

  watch(() => story.teeth, (n) => {
    clearTimeout(widen)
    widen = later(1.5, () => { story.wide = n !== HOME })
  })

  watch(scene, (now) => {
    if (now !== 0) story.out = []
    if (now !== 2) story.over = ''
    if (now >= 2) void clock.value?.prepare()
    story.halo = now === 4
    if (calm) return
    if (now === 1) later(2.2, () => { if (scene.value === 1 && !touched.teeth) story.teeth = 26 })
    if (now === 3) later(1.6, () => { if (scene.value >= 3 && !touched.rays) story.rays = 24 })
  })

  onMounted(() => { calm = story.still = matchMedia('(prefers-reduced-motion: reduce)').matches })
  onBeforeUnmount(() => timers.forEach(clearTimeout))
  return { story, clock, scene, touched, toggle, setTeeth, setRays }
}
